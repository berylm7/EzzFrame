use crate::analyzer::detect_anticheat_for_game;
use crate::http::{clear_readonly_if_needed, download_file_with_progress, get_text_with_retry};
use crate::installer::is_game_exe_running;
use crate::models::{
    AppError, DlssManifestSummary, DownloadProgressEvent, GameSwappableDll, ManifestDllRecord,
    SwappableDllKind,
};
use md5::{Digest, Md5};
use pelite::pe64::{Pe, PeFile};
use serde::Deserialize;
use std::collections::HashSet;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use walkdir::WalkDir;
use zip::ZipArchive;

pub const DLSS_SWAPPER_MANIFEST_URL: &str =
    "https://raw.githubusercontent.com/beeradmoore/dlss-swapper-manifest-builder/main/manifest.json";

#[derive(Debug, Deserialize)]
struct RawManifestEntry {
    #[serde(default)]
    version: String,
    #[serde(default)]
    version_number: u64,
    #[serde(default)]
    md5_hash: String,
    #[serde(default)]
    zip_md5_hash: String,
    #[serde(default)]
    download_url: String,
    #[serde(default)]
    file_size: u64,
    #[serde(default)]
    zip_file_size: u64,
    #[serde(default)]
    signed_datetime: String,
    #[serde(default)]
    is_signature_valid: bool,
    #[serde(default)]
    is_dev_file: bool,
}

#[derive(Debug, Deserialize)]
struct RawManifest {
    #[serde(default)]
    dlss: Vec<RawManifestEntry>,
    #[serde(default)]
    dlss_g: Vec<RawManifestEntry>,
    #[serde(default)]
    dlss_d: Vec<RawManifestEntry>,
    #[serde(default)]
    xess: Vec<RawManifestEntry>,
    #[serde(default)]
    fsr_31_dx12: Vec<RawManifestEntry>,
}

pub fn md5_file(path: &Path) -> Result<String, AppError> {
    let mut f = File::open(path)?;
    let mut hasher = Md5::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode_upper(hasher.finalize()))
}

pub fn read_dll_version(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    let pe = PeFile::from_bytes(&bytes).ok()?;
    let resources = pe.resources().ok()?;
    let version_info = resources.version_info().ok()?;
    if let Some(fixed) = version_info.fixed() {
        return Some(format!(
            "{}.{}.{}.{}",
            fixed.dwFileVersion.Major,
            fixed.dwFileVersion.Minor,
            fixed.dwFileVersion.Patch,
            fixed.dwFileVersion.Build
        ));
    }
    None
}

fn cache_zip_path(cache_dir: &Path, kind: SwappableDllKind, version: &str, md5: &str) -> PathBuf {
    let clean_ver: String = version
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let clean_md5: String = md5
        .chars()
        .filter(|c| c.is_ascii_hexdigit())
        .take(32)
        .collect();
    cache_dir
        .join(kind.cache_key())
        .join(format!("{clean_ver}_{clean_md5}.zip"))
}

pub fn validate_swappable_target_path(
    game_root: &Path,
    target_path: &Path,
    kind: SwappableDllKind,
) -> Result<PathBuf, AppError> {
    let canon_root = std::fs::canonicalize(game_root).map_err(|_| {
        AppError::NotFound(format!("Game folder not found: {}", game_root.display()))
    })?;
    let canon_target = std::fs::canonicalize(target_path).map_err(|_| {
        AppError::NotFound(format!("Target DLL not found: {}", target_path.display()))
    })?;
    if !canon_target.starts_with(&canon_root) {
        return Err(AppError::Validation(
            "Target DLL path must reside inside the selected game folder".into(),
        ));
    }
    let leaf = canon_target
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    if !leaf.eq_ignore_ascii_case(kind.filename()) {
        return Err(AppError::Validation(format!(
            "Target filename {leaf} does not match expected {}",
            kind.filename()
        )));
    }
    Ok(canon_target)
}

pub fn resolve_authoritative_record(
    data_dir: &Path,
    requested: &ManifestDllRecord,
) -> Result<ManifestDllRecord, AppError> {
    let summary = fetch_or_load_manifest(data_dir, false)?;
    let list = match requested.kind {
        SwappableDllKind::Dlss => &summary.dlss,
        SwappableDllKind::DlssG => &summary.dlss_g,
        SwappableDllKind::DlssD => &summary.dlss_d,
        SwappableDllKind::Xess => &summary.xess,
        SwappableDllKind::Fsr31Dx12 => &summary.fsr_31_dx12,
    };
    list.iter()
        .find(|r| {
            r.version == requested.version
                && r.md5_hash.eq_ignore_ascii_case(&requested.md5_hash)
        })
        .cloned()
        .ok_or_else(|| {
            AppError::Validation(
                "Requested DLL version was not found in the verified DLSS Swapper catalog".into(),
            )
        })
}

fn legacy_backup_dll_path(backups_dir: &Path, game_id: &str, kind: SwappableDllKind) -> PathBuf {
    backups_dir
        .join(game_id)
        .join("swapper")
        .join(format!("{}_orig.dll", kind.cache_key()))
}

fn dll_rel_key_hash(game_root: &Path, target_path: &Path) -> String {
    let rel = target_path
        .strip_prefix(game_root)
        .map(Path::to_path_buf)
        .or_else(|_| {
            let c_root = std::fs::canonicalize(game_root)?;
            let c_target = std::fs::canonicalize(target_path)?;
            c_target
                .strip_prefix(&c_root)
                .map(Path::to_path_buf)
                .map_err(|_| std::io::Error::new(std::io::ErrorKind::Other, "outside root"))
        })
        .unwrap_or_else(|_| target_path.to_path_buf());
    let norm = rel
        .to_string_lossy()
        .replace('/', "\\")
        .to_ascii_lowercase();
    let digest = hex::encode_upper(Md5::digest(norm.as_bytes()));
    digest[..12].to_string()
}

pub fn specific_backup_dll_path(
    backups_dir: &Path,
    game_id: &str,
    game_root: &Path,
    target_path: &Path,
    kind: SwappableDllKind,
) -> PathBuf {
    let hash12 = dll_rel_key_hash(game_root, target_path);
    backups_dir
        .join(game_id)
        .join("swapper")
        .join(format!("{}_{hash12}_orig.dll", kind.cache_key()))
}

pub fn resolve_existing_backup_dll_path(
    backups_dir: &Path,
    game_id: &str,
    game_root: &Path,
    target_path: &Path,
    kind: SwappableDllKind,
    allow_legacy_fallback: bool,
) -> Option<PathBuf> {
    let specific = specific_backup_dll_path(backups_dir, game_id, game_root, target_path, kind);
    if specific.is_file() {
        return Some(specific);
    }
    if allow_legacy_fallback {
        let legacy = legacy_backup_dll_path(backups_dir, game_id, kind);
        if legacy.is_file() {
            return Some(legacy);
        }
    }
    None
}

/// Fast O(1) check whether a game currently has any DLSS Swapper original DLL backups.
pub fn has_any_swapped_dll_backup(backups_dir: &Path, game_id: &str) -> bool {
    let swapper_dir = backups_dir.join(game_id).join("swapper");
    let Ok(entries) = std::fs::read_dir(swapper_dir) else {
        return false;
    };
    entries.flatten().any(|e| {
        e.path().is_file()
            && e.file_name()
                .to_string_lossy()
                .to_ascii_lowercase()
                .ends_with("_orig.dll")
    })
}

fn convert_entries(
    raw: Vec<RawManifestEntry>,
    kind: SwappableDllKind,
    cache_dir: &Path,
) -> Vec<ManifestDllRecord> {
    let mut seen = HashSet::new();
    let mut out: Vec<ManifestDllRecord> = raw
        .into_iter()
        .filter(|e| {
            e.is_signature_valid
                && !e.is_dev_file
                && !e.version.is_empty()
                && !e.download_url.is_empty()
                && !e.md5_hash.is_empty()
        })
        .filter(|e| seen.insert((e.version.clone(), e.md5_hash.to_ascii_uppercase())))
        .map(|e| {
            let md5_up = e.md5_hash.to_ascii_uppercase();
            let zip_path = cache_zip_path(cache_dir, kind, &e.version, &md5_up);
            ManifestDllRecord {
                kind,
                version: e.version,
                version_number: e.version_number,
                md5_hash: md5_up,
                zip_md5_hash: e.zip_md5_hash.to_ascii_uppercase(),
                download_url: e.download_url,
                file_size: e.file_size,
                zip_file_size: e.zip_file_size,
                signed_datetime: e.signed_datetime,
                is_cached: zip_path.is_file(),
            }
        })
        .collect();
    out.sort_by(|a, b| {
        b.version_number
            .cmp(&a.version_number)
            .then_with(|| b.version.cmp(&a.version))
    });
    out
}

pub fn parse_manifest_json(
    raw: &str,
    cache_dir: &Path,
    updated_at: String,
) -> Result<DlssManifestSummary, AppError> {
    let parsed: RawManifest = serde_json::from_str(raw.trim_start_matches('\u{FEFF}'))?;
    Ok(DlssManifestSummary {
        updated_at,
        dlss: convert_entries(parsed.dlss, SwappableDllKind::Dlss, cache_dir),
        dlss_g: convert_entries(parsed.dlss_g, SwappableDllKind::DlssG, cache_dir),
        dlss_d: convert_entries(parsed.dlss_d, SwappableDllKind::DlssD, cache_dir),
        xess: convert_entries(parsed.xess, SwappableDllKind::Xess, cache_dir),
        fsr_31_dx12: convert_entries(parsed.fsr_31_dx12, SwappableDllKind::Fsr31Dx12, cache_dir),
    })
}

pub fn fetch_or_load_manifest(
    data_dir: &Path,
    force_refresh: bool,
) -> Result<DlssManifestSummary, AppError> {
    let manifest_path = data_dir.join("dlss_manifest.json");
    let cache_dir = data_dir.join("dlss_cache");
    std::fs::create_dir_all(&cache_dir)?;

    let use_cached = if !force_refresh && manifest_path.is_file() {
        std::fs::metadata(&manifest_path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .map(|age| age < Duration::from_secs(60 * 60 * 24))
            .unwrap_or(false)
    } else {
        false
    };

    if use_cached {
        if let Ok(raw) = std::fs::read_to_string(&manifest_path) {
            let ts = std::fs::metadata(&manifest_path)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs().to_string())
                .unwrap_or_default();
            if let Ok(summary) = parse_manifest_json(&raw, &cache_dir, ts) {
                return Ok(summary);
            }
        }
    }

    match get_text_with_retry(DLSS_SWAPPER_MANIFEST_URL, &[], 3) {
        Ok((raw, _)) => {
            std::fs::create_dir_all(data_dir)?;
            std::fs::write(&manifest_path, &raw)?;
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs().to_string())
                .unwrap_or_default();
            parse_manifest_json(&raw, &cache_dir, now)
        }
        Err(net_err) => {
            // Offline fallback: reuse stale cached manifest if available
            if manifest_path.is_file() {
                if let Ok(raw) = std::fs::read_to_string(&manifest_path) {
                    let ts = std::fs::metadata(&manifest_path)
                        .and_then(|m| m.modified())
                        .ok()
                        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                        .map(|d| d.as_secs().to_string())
                        .unwrap_or_default();
                    if let Ok(summary) = parse_manifest_json(&raw, &cache_dir, ts) {
                        return Ok(summary);
                    }
                }
            }
            Err(AppError::Validation(format!(
                "Failed to download DLSS manifest: {net_err}"
            )))
        }
    }
}

pub fn scan_game_swappable_dlls(
    game_root: &Path,
    backups_dir: &Path,
    game_id: &str,
) -> Vec<GameSwappableDll> {
    let mut found = Vec::new();
    let mut first_seen_kinds = HashSet::new();

    for entry in WalkDir::new(game_root)
        .max_depth(9)
        .into_iter()
        .filter_entry(|e| {
            if e.depth() == 0 {
                return true;
            }
            if e.file_type().is_dir() {
                let n = e.file_name().to_string_lossy().to_ascii_lowercase();
                return !matches!(
                    n.as_str(),
                    "dlssg_sm86"
                        | "d3d12_optiscaler"
                        | "dlssoverrides"
                        | "content"
                        | "paks"
                        | "movies"
                        | "saved"
                        | "shaders"
                        | "assets"
                        | "localization"
                        | "sound"
                        | "audio"
                        | "videos"
                        | "_commonredist"
                );
            }
            true
        })
        .flatten()
    {
        if !entry.file_type().is_file() {
            continue;
        }
        let fname = entry.file_name().to_string_lossy().to_ascii_lowercase();
        let kind = match fname.as_str() {
            "nvngx_dlss.dll" => SwappableDllKind::Dlss,
            "nvngx_dlssg.dll" => SwappableDllKind::DlssG,
            "nvngx_dlssd.dll" => SwappableDllKind::DlssD,
            "libxess.dll" => SwappableDllKind::Xess,
            "amd_fidelityfx_dx12.dll" => SwappableDllKind::Fsr31Dx12,
            _ => continue,
        };
        let is_first_of_kind = first_seen_kinds.insert(kind);
        let p = entry.path();
        let current_version = read_dll_version(p);
        let md5_hash = md5_file(p).unwrap_or_default();
        let existing_bak = resolve_existing_backup_dll_path(
            backups_dir,
            game_id,
            game_root,
            p,
            kind,
            is_first_of_kind,
        );
        let has_backup = existing_bak.is_some();
        let original_version = existing_bak.as_deref().and_then(read_dll_version);
        found.push(GameSwappableDll {
            kind,
            filename: kind.filename().to_string(),
            path: p.to_string_lossy().to_string(),
            current_version,
            md5_hash,
            has_backup,
            original_version,
        });
    }

    // Consistent display order: DLSS SR -> DLSS-G -> DLSS-D -> XeSS -> FSR, then path
    found.sort_by(|a, b| {
        let rank = |k: SwappableDllKind| match k {
            SwappableDllKind::Dlss => 0,
            SwappableDllKind::DlssG => 1,
            SwappableDllKind::DlssD => 2,
            SwappableDllKind::Xess => 3,
            SwappableDllKind::Fsr31Dx12 => 4,
        };
        rank(a.kind)
            .cmp(&rank(b.kind))
            .then_with(|| a.path.to_ascii_lowercase().cmp(&b.path.to_ascii_lowercase()))
    });
    found
}

pub fn extract_verified_dll_from_zip(
    zip_path: &Path,
    expected_filename: &str,
    expected_md5: &str,
    out_path: &Path,
) -> Result<(), AppError> {
    let f = File::open(zip_path)?;
    let mut archive = ZipArchive::new(f)?;
    let mut extracted = false;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        if entry.is_dir() {
            continue;
        }
        let entry_name = entry.name().replace('\\', "/");
        let leaf = entry_name.rsplit('/').next().unwrap_or("");
        if leaf.eq_ignore_ascii_case(expected_filename) || leaf.to_ascii_lowercase().ends_with(".dll") {
            if let Some(parent) = out_path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut out = File::create(out_path)?;
            std::io::copy(&mut entry, &mut out)?;
            extracted = true;
            if leaf.eq_ignore_ascii_case(expected_filename) {
                break;
            }
        }
    }

    if !extracted {
        return Err(AppError::Validation(format!(
            "No DLL found inside downloaded archive for {expected_filename}"
        )));
    }

    if expected_md5.trim().len() != 32
        || !expected_md5.trim().chars().all(|c| c.is_ascii_hexdigit())
    {
        let _ = std::fs::remove_file(out_path);
        return Err(AppError::Validation(
            "Missing or invalid expected MD5 checksum for DLL".into(),
        ));
    }
    let actual = md5_file(out_path)?;
    if !actual.eq_ignore_ascii_case(expected_md5.trim()) {
        let _ = std::fs::remove_file(out_path);
        return Err(AppError::Validation(format!(
            "DLL hash mismatch (expected {expected_md5}, got {actual})"
        )));
    }
    Ok(())
}

fn dlss_swap_task_id(kind: SwappableDllKind) -> String {
    let key = match kind {
        SwappableDllKind::Dlss => "dlss",
        SwappableDllKind::DlssG => "dlssG",
        SwappableDllKind::DlssD => "dlssD",
        SwappableDllKind::Xess => "xess",
        SwappableDllKind::Fsr31Dx12 => "fsr31Dx12",
    };
    format!("dlssSwap:{key}")
}

pub fn ensure_cached_dll(
    record: &ManifestDllRecord,
    cache_dir: &Path,
) -> Result<PathBuf, AppError> {
    ensure_cached_dll_with_progress(record, cache_dir, None)
}

pub fn ensure_cached_dll_with_progress(
    record: &ManifestDllRecord,
    cache_dir: &Path,
    mut on_progress: Option<&mut dyn FnMut(DownloadProgressEvent)>,
) -> Result<PathBuf, AppError> {
    if !record.download_url.trim().starts_with("https://") {
        return Err(AppError::Validation(
            "DLL download URL must use https://".into(),
        ));
    }
    let task_id = dlss_swap_task_id(record.kind);
    let label = format!("{} v{}", record.kind.filename(), record.version);
    let zip_path = cache_zip_path(cache_dir, record.kind, &record.version, &record.md5_hash);

    // If a cached ZIP exists, verify its zip MD5 (if known); purge immediately if corrupt!
    if zip_path.is_file() && !record.zip_md5_hash.is_empty() {
        let valid_zip = md5_file(&zip_path)
            .map(|h| h.eq_ignore_ascii_case(&record.zip_md5_hash))
            .unwrap_or(false);
        if !valid_zip {
            let _ = std::fs::remove_file(&zip_path);
        }
    }

    if !zip_path.is_file() {
        if let Some(parent) = zip_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut forward = |ev: DownloadProgressEvent| {
            if let Some(cb) = on_progress.as_deref_mut() {
                cb(ev);
            }
        };
        download_file_with_progress(
            &record.download_url,
            &zip_path,
            &task_id,
            &label,
            Some(record.zip_file_size).filter(|&n| n > 0),
            3,
            Some(&mut forward),
        )?;

        if !record.zip_md5_hash.is_empty() {
            if let Some(cb) = on_progress.as_deref_mut() {
                cb(DownloadProgressEvent {
                    task_id: task_id.clone(),
                    label: label.clone(),
                    stage: "verifying".into(),
                    downloaded_bytes: record.zip_file_size,
                    total_bytes: Some(record.zip_file_size).filter(|&n| n > 0),
                    percent: Some(100.0),
                    speed_bps: 0,
                    attempt: 1,
                    max_attempts: 3,
                    detail: None,
                });
            }
            let actual_zip_md5 = md5_file(&zip_path)?;
            if !actual_zip_md5.eq_ignore_ascii_case(&record.zip_md5_hash) {
                let _ = std::fs::remove_file(&zip_path);
                return Err(AppError::Validation(format!(
                    "Downloaded ZIP checksum mismatch (expected {}, got {actual_zip_md5})",
                    record.zip_md5_hash
                )));
            }
        }
    }

    let extracted_dll = zip_path.with_extension("dll");
    if extracted_dll.is_file() {
        if let Ok(actual) = md5_file(&extracted_dll) {
            if actual.eq_ignore_ascii_case(&record.md5_hash) {
                return Ok(extracted_dll);
            }
        }
        let _ = std::fs::remove_file(&extracted_dll);
    }

    if let Some(cb) = on_progress.as_deref_mut() {
        cb(DownloadProgressEvent {
            task_id: task_id.clone(),
            label: label.clone(),
            stage: "extracting".into(),
            downloaded_bytes: record.zip_file_size,
            total_bytes: Some(record.zip_file_size).filter(|&n| n > 0),
            percent: Some(100.0),
            speed_bps: 0,
            attempt: 1,
            max_attempts: 3,
            detail: None,
        });
    }

    if let Err(err) = extract_verified_dll_from_zip(
        &zip_path,
        record.kind.filename(),
        &record.md5_hash,
        &extracted_dll,
    ) {
        // Purge corrupt cached ZIP so the next attempt re-downloads cleanly
        let _ = std::fs::remove_file(&zip_path);
        let _ = std::fs::remove_file(&extracted_dll);
        return Err(err);
    }
    Ok(extracted_dll)
}

pub fn swap_game_dll(
    game_name: &str,
    game_root: &Path,
    exe_path: &Path,
    game_id: &str,
    target_path: &Path,
    record: &ManifestDllRecord,
    cache_dir: &Path,
    backups_dir: &Path,
) -> Result<(), AppError> {
    swap_game_dll_with_progress(
        game_name,
        game_root,
        exe_path,
        game_id,
        target_path,
        record,
        cache_dir,
        backups_dir,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn swap_game_dll_with_progress(
    game_name: &str,
    game_root: &Path,
    exe_path: &Path,
    game_id: &str,
    target_path: &Path,
    record: &ManifestDllRecord,
    cache_dir: &Path,
    backups_dir: &Path,
    on_progress: Option<&mut dyn FnMut(DownloadProgressEvent)>,
) -> Result<(), AppError> {
    let ac = detect_anticheat_for_game(game_name, game_root, exe_path);
    if ac.is_hard_blocked() {
        return Err(AppError::AntiCheatBlocked(ac.names.join(", ")));
    }
    if is_game_exe_running(exe_path) {
        return Err(AppError::GameRunning(
            exe_path.to_string_lossy().to_string(),
        ));
    }
    if !target_path.is_file() {
        return Err(AppError::NotFound(format!(
            "Target DLL not found: {}",
            target_path.display()
        )));
    }

    let verified_src = ensure_cached_dll_with_progress(record, cache_dir, on_progress)?;
    if resolve_existing_backup_dll_path(
        backups_dir,
        game_id,
        game_root,
        target_path,
        record.kind,
        false,
    )
    .is_none()
    {
        let bak = specific_backup_dll_path(backups_dir, game_id, game_root, target_path, record.kind);
        if let Some(parent) = bak.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(target_path, &bak)?;
    }

    clear_readonly_if_needed(target_path);
    std::fs::copy(&verified_src, target_path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::PermissionDenied {
            AppError::AccessDenied(e.to_string())
        } else {
            AppError::Io(e)
        }
    })?;
    Ok(())
}

pub fn restore_game_dll(
    game_root: &Path,
    exe_path: &Path,
    game_id: &str,
    kind: SwappableDllKind,
    target_path: &Path,
    backups_dir: &Path,
) -> Result<(), AppError> {
    if is_game_exe_running(exe_path) {
        return Err(AppError::GameRunning(
            exe_path.to_string_lossy().to_string(),
        ));
    }
    let bak = resolve_existing_backup_dll_path(
        backups_dir,
        game_id,
        game_root,
        target_path,
        kind,
        true,
    )
    .ok_or_else(|| AppError::NotFound("No original backup found".into()))?;
    clear_readonly_if_needed(target_path);
    std::fs::copy(&bak, target_path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::PermissionDenied {
            AppError::AccessDenied(e.to_string())
        } else {
            AppError::Io(e)
        }
    })?;
    let _ = std::fs::remove_file(&bak);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::tempdir;
    use zip::write::SimpleFileOptions;

    #[test]
    fn parses_manifest_filters_unsigned_and_dev_and_sorts_newest_first() {
        let tmp = tempdir().unwrap();
        let raw = r#"{
          "dlss": [
            {"version":"2.5.1.0","version_number":100,"md5_hash":"aaa","zip_md5_hash":"111","download_url":"https://ex/251.zip","is_signature_valid":true,"is_dev_file":false},
            {"version":"310.9.16.0","version_number":999,"md5_hash":"bbb","zip_md5_hash":"222","download_url":"https://ex/310.zip","is_signature_valid":true,"is_dev_file":false},
            {"version":"999.0.0.0","version_number":9999,"md5_hash":"ccc","zip_md5_hash":"333","download_url":"https://ex/dev.zip","is_signature_valid":true,"is_dev_file":true},
            {"version":"888.0.0.0","version_number":8888,"md5_hash":"ddd","zip_md5_hash":"444","download_url":"https://ex/bad.zip","is_signature_valid":false,"is_dev_file":false}
          ],
          "dlss_g": [],
          "dlss_d": []
        }"#;
        let summary = parse_manifest_json(raw, tmp.path(), "0".into()).unwrap();
        assert_eq!(summary.dlss.len(), 2);
        assert_eq!(summary.dlss[0].version, "310.9.16.0");
        assert_eq!(summary.dlss[1].version, "2.5.1.0");
    }

    #[test]
    fn extracts_verifies_md5_swaps_backs_up_and_restores_cleanly() {
        let tmp = tempdir().unwrap();
        let cache_dir = tmp.path().join("cache");
        let backups_dir = tmp.path().join("backups");
        let game_root = tmp.path().join("RDR2");
        std::fs::create_dir_all(&game_root).unwrap();
        let exe = game_root.join("RDR2.exe");
        std::fs::write(&exe, b"MZ").unwrap();
        let target_dll = game_root.join("nvngx_dlss.dll");
        std::fs::write(&target_dll, b"OLD_DLSS_2_2").unwrap();

        let new_payload = b"NEW_SIGNED_DLSS_310";
        let expected_md5 = hex::encode_upper(Md5::digest(new_payload));

        let record = ManifestDllRecord {
            kind: SwappableDllKind::Dlss,
            version: "310.9.16.0".into(),
            version_number: 999,
            md5_hash: expected_md5.clone(),
            zip_md5_hash: String::new(),
            download_url: "https://unused.local/dlss.zip".into(),
            file_size: new_payload.len() as u64,
            zip_file_size: 100,
            signed_datetime: String::new(),
            is_cached: true,
        };

        // Pre-populate cached zip
        let zip_path = cache_zip_path(&cache_dir, record.kind, &record.version, &record.md5_hash);
        std::fs::create_dir_all(zip_path.parent().unwrap()).unwrap();
        {
            let f = File::create(&zip_path).unwrap();
            let mut w = zip::ZipWriter::new(f);
            w.start_file("nvngx_dlss.dll", SimpleFileOptions::default()).unwrap();
            w.write_all(new_payload).unwrap();
            w.finish().unwrap();
        }

        swap_game_dll(
            "Red Dead Redemption 2",
            &game_root,
            &exe,
            "rdr2",
            &target_dll,
            &record,
            &cache_dir,
            &backups_dir,
        )
        .unwrap();
        assert_eq!(std::fs::read(&target_dll).unwrap(), new_payload);

        // Scan shows backup exists
        let dlls = scan_game_swappable_dlls(&game_root, &backups_dir, "rdr2");
        assert_eq!(dlls.len(), 1);
        assert!(dlls[0].has_backup);
        assert!(has_any_swapped_dll_backup(&backups_dir, "rdr2"));

        // Restore brings back OLD_DLSS_2_2
        restore_game_dll(&game_root, &exe, "rdr2", SwappableDllKind::Dlss, &target_dll, &backups_dir).unwrap();
        assert_eq!(std::fs::read(&target_dll).unwrap(), b"OLD_DLSS_2_2");
        assert!(!has_any_swapped_dll_backup(&backups_dir, "rdr2"));
    }

    #[test]
    fn scans_and_swaps_multiple_copies_of_same_dll_independently_in_ue5_layout() {
        let tmp = tempdir().unwrap();
        let cache_dir = tmp.path().join("cache");
        let backups_dir = tmp.path().join("backups");
        let game_root = tmp.path().join("UE5Game");
        let dir_engine = game_root.join("Engine/Plugins/Nvidia/DLSS/Binaries/ThirdParty/Win64");
        let dir_streamline = game_root.join("MyGame/Plugins/Streamline/Binaries/ThirdParty/Win64");
        std::fs::create_dir_all(&dir_engine).unwrap();
        std::fs::create_dir_all(&dir_streamline).unwrap();
        let exe = game_root.join("MyGame.exe");
        std::fs::write(&exe, b"MZ").unwrap();

        let dll1 = dir_engine.join("nvngx_dlss.dll");
        let dll2 = dir_streamline.join("nvngx_dlss.dll");
        std::fs::write(&dll1, b"ENGINE_DLSS_3_5").unwrap();
        std::fs::write(&dll2, b"STREAMLINE_DLSS_3_7").unwrap();

        let initial = scan_game_swappable_dlls(&game_root, &backups_dir, "ue5");
        assert_eq!(initial.len(), 2, "must detect both nvngx_dlss.dll copies");

        let new_payload = b"SIGNED_DLSS_310_NEW";
        let expected_md5 = hex::encode_upper(Md5::digest(new_payload));
        let record = ManifestDllRecord {
            kind: SwappableDllKind::Dlss,
            version: "310.9.16.0".into(),
            version_number: 999,
            md5_hash: expected_md5.clone(),
            zip_md5_hash: String::new(),
            download_url: "https://unused.local/dlss.zip".into(),
            file_size: new_payload.len() as u64,
            zip_file_size: 100,
            signed_datetime: String::new(),
            is_cached: true,
        };
        let zip_path = cache_zip_path(&cache_dir, record.kind, &record.version, &record.md5_hash);
        std::fs::create_dir_all(zip_path.parent().unwrap()).unwrap();
        {
            let f = File::create(&zip_path).unwrap();
            let mut w = zip::ZipWriter::new(f);
            w.start_file("nvngx_dlss.dll", SimpleFileOptions::default()).unwrap();
            w.write_all(new_payload).unwrap();
            w.finish().unwrap();
        }

        // Swap only dll1 first -> dll2 must NOT falsely report has_backup
        swap_game_dll("UE5Game", &game_root, &exe, "ue5", &dll1, &record, &cache_dir, &backups_dir).unwrap();
        let after_first = scan_game_swappable_dlls(&game_root, &backups_dir, "ue5");
        let s1 = after_first.iter().find(|d| Path::new(&d.path) == dll1).unwrap();
        let s2 = after_first.iter().find(|d| Path::new(&d.path) == dll2).unwrap();
        assert!(s1.has_backup);
        assert!(!s2.has_backup, "second DLL copy must not falsely inherit first copy's backup");

        // Swap dll2 too, then restore both and verify each gets its own distinct original back!
        swap_game_dll("UE5Game", &game_root, &exe, "ue5", &dll2, &record, &cache_dir, &backups_dir).unwrap();
        restore_game_dll(&game_root, &exe, "ue5", SwappableDllKind::Dlss, &dll1, &backups_dir).unwrap();
        restore_game_dll(&game_root, &exe, "ue5", SwappableDllKind::Dlss, &dll2, &backups_dir).unwrap();
        assert_eq!(std::fs::read(&dll1).unwrap(), b"ENGINE_DLSS_3_5");
        assert_eq!(std::fs::read(&dll2).unwrap(), b"STREAMLINE_DLSS_3_7");
    }

    #[test]
    fn blocks_dlss_swap_in_anticheat_game() {
        let tmp = tempdir().unwrap();
        let game_root = tmp.path().join("Apex Legends");
        std::fs::create_dir_all(&game_root).unwrap();
        let exe = game_root.join("r5apex.exe");
        std::fs::write(&exe, b"MZ").unwrap();
        let target_dll = game_root.join("nvngx_dlss.dll");
        std::fs::write(&target_dll, b"OLD").unwrap();

        let rec = ManifestDllRecord {
            kind: SwappableDllKind::Dlss,
            version: "310.9.16.0".into(),
            version_number: 999,
            md5_hash: "ABC".into(),
            zip_md5_hash: String::new(),
            download_url: "https://example.com/a.zip".into(),
            file_size: 1,
            zip_file_size: 1,
            signed_datetime: String::new(),
            is_cached: false,
        };
        let res = swap_game_dll(
            "Apex Legends",
            &game_root,
            &exe,
            "apex",
            &target_dll,
            &rec,
            &tmp.path().join("c"),
            &tmp.path().join("b"),
        );
        assert!(matches!(res, Err(AppError::AntiCheatBlocked(_))));
    }
}
