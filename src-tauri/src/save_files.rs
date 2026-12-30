use crate::analyzer::detect_anticheat_for_game;
use crate::installer::is_game_exe_running;
use crate::models::{
    AppError, BackupRecord, ResolvedSavePath, SaveFileCatalog, SaveFileEntry, SaveFileManifest,
};
use crate::packages::sha256_file;
use crate::scanner::find_steam_install_roots;
use std::fs::File;
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use walkdir::WalkDir;
use winreg::enums::HKEY_CURRENT_USER;
use winreg::RegKey;
use zip::write::SimpleFileOptions;

pub const SAVE_CATALOG_URL: &str =
    "https://raw.githubusercontent.com/berylm7/SaveFile/main/manifest.json";

/// Maximum total size (in bytes) when auto-backing up or exporting a save folder (250 MB).
const MAX_BACKUP_TOTAL_BYTES: u64 = 250 * 1024 * 1024;
const MAX_BACKUP_FILES: usize = 4000;

fn safe_rel_path(raw: &str) -> Result<PathBuf, AppError> {
    let norm = raw.replace('\\', "/");
    if norm.starts_with('/') || norm.contains(':') {
        return Err(AppError::Validation(format!(
            "Unsafe path in save archive: {raw}"
        )));
    }
    let mut out = PathBuf::new();
    for comp in Path::new(&norm).components() {
        match comp {
            Component::Normal(p) => out.push(p),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(AppError::Validation(format!(
                    "Path traversal detected in save archive: {raw}"
                )));
            }
        }
    }
    Ok(out)
}

/// Normalizes a directory path string for case-insensitive comparison on Windows.
pub fn normalize_dir_key(path: &Path) -> String {
    let s = path.to_string_lossy().trim().replace('/', "\\");
    let trimmed = s.trim_end_matches('\\');
    trimmed.to_ascii_lowercase()
}

pub fn validate_save_target_dir(target: &Path) -> Result<(), AppError> {
    let raw = target.to_string_lossy();
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.starts_with(r"\\") {
        return Err(AppError::Validation("Invalid save target directory.".into()));
    }
    // Reject path traversal segments
    for comp in target.components() {
        if matches!(comp, Component::ParentDir) {
            return Err(AppError::Validation(
                "Path traversal is not allowed in save directory.".into(),
            ));
        }
    }
    // Must not be a bare drive root like C:\ or D:\
    let normal_count = target
        .components()
        .filter(|c| matches!(c, Component::Normal(_)))
        .count();
    if normal_count < 2 {
        return Err(AppError::Validation(format!(
            "Refusing to write saves to a root or top-level directory: {}",
            target.display()
        )));
    }
    let low = trimmed.replace('/', "\\").to_ascii_lowercase();
    let forbidden_prefixes = [
        r"c:\windows",
        r"c:\program files\windows",
        r"c:\programdata\microsoft\windows defender",
        r"c:\system volume information",
    ];
    for prefix in forbidden_prefixes {
        if low == prefix || low.starts_with(&format!("{prefix}\\")) {
            return Err(AppError::Validation(format!(
                "Refusing to write save files into protected system path: {}",
                target.display()
            )));
        }
    }
    Ok(())
}

pub fn parse_save_catalog_json(raw: &str) -> Result<SaveFileCatalog, AppError> {
    let clean = raw.trim_start_matches('\u{FEFF}');
    let catalog: SaveFileCatalog = serde_json::from_str(clean)?;
    Ok(catalog)
}

pub fn fetch_or_load_save_catalog(
    data_dir: &Path,
    force_refresh: bool,
) -> Result<SaveFileCatalog, AppError> {
    let cache_file = data_dir.join("cache").join("save_catalog.json");

    let fetch_live = || -> Result<SaveFileCatalog, AppError> {
        let agent = ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(12))
            .build();
        let body = agent
            .get(SAVE_CATALOG_URL)
            .set("User-Agent", "FrameShift/1.3")
            .call()
            .map_err(|e| AppError::Validation(format!("Failed fetching save catalog: {e}")))?
            .into_string()
            .map_err(|e| AppError::Validation(format!("Failed reading save catalog: {e}")))?;
        let parsed = parse_save_catalog_json(&body)?;
        if let Some(p) = cache_file.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        let _ = std::fs::write(&cache_file, body.trim_start_matches('\u{FEFF}'));
        Ok(parsed)
    };

    if force_refresh {
        return fetch_live().or_else(|e| {
            if let Ok(cached) = std::fs::read_to_string(&cache_file) {
                parse_save_catalog_json(&cached)
            } else {
                Err(e)
            }
        });
    }

    if let Ok(live) = fetch_live() {
        return Ok(live);
    }
    if let Ok(cached) = std::fs::read_to_string(&cache_file) {
        if let Ok(parsed) = parse_save_catalog_json(&cached) {
            return Ok(parsed);
        }
    }
    Ok(SaveFileCatalog::default())
}

fn get_documents_dir() -> Option<PathBuf> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok(key) =
        hkcu.open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders")
    {
        if let Ok(val) = key.get_value::<String, _>("Personal") {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                if let Some(rest) = trimmed
                    .strip_prefix("%USERPROFILE%")
                    .or_else(|| trimmed.strip_prefix("%userprofile%"))
                {
                    if let Some(home) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
                        let rel = rest.trim_start_matches(['\\', '/']);
                        return Some(home.join(rel));
                    }
                } else {
                    return Some(PathBuf::from(trimmed));
                }
            }
        }
    }
    std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .map(|h| h.join("Documents"))
}

fn find_active_steam_userdata_dir(steam_app_id: Option<&str>) -> Option<PathBuf> {
    let roots = find_steam_install_roots();
    let mut best_with_app: Option<(SystemTime, PathBuf)> = None;
    let mut best_any: Option<(SystemTime, PathBuf)> = None;

    for root in roots {
        let userdata = root.join("userdata");
        let entries = match std::fs::read_dir(&userdata) {
            Ok(e) => e,
            Err(_) => continue,
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            // Steam userdata account folders are numeric SteamID3 (skip "0" / anonymous if real ones exist)
            if name == "0" || !name.bytes().all(|b| b.is_ascii_digit()) {
                continue;
            }
            let modified = entry
                .metadata()
                .and_then(|m| m.modified())
                .unwrap_or(UNIX_EPOCH);

            if let Some(app_id) = steam_app_id.map(str::trim).filter(|s| !s.is_empty()) {
                let app_dir = path.join(app_id);
                if app_dir.is_dir() {
                    let app_mod = std::fs::metadata(&app_dir)
                        .and_then(|m| m.modified())
                        .unwrap_or(modified);
                    if best_with_app
                        .as_ref()
                        .map(|(t, _)| app_mod > *t)
                        .unwrap_or(true)
                    {
                        best_with_app = Some((app_mod, path.clone()));
                    }
                }
            }

            if best_any
                .as_ref()
                .map(|(t, _)| modified > *t)
                .unwrap_or(true)
            {
                best_any = Some((modified, path));
            }
        }
    }

    best_with_app.or(best_any).map(|(_, p)| p)
}

fn resolve_wildcard_segment(parent: &Path) -> Option<PathBuf> {
    let entries = std::fs::read_dir(parent).ok()?;
    let mut subdirs: Vec<(bool, SystemTime, PathBuf)> = entries
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if !p.is_dir() {
                return None;
            }
            let name = e.file_name().to_string_lossy().to_string();
            let is_numeric = !name.is_empty() && name.bytes().all(|b| b.is_ascii_digit());
            let modified = e
                .metadata()
                .and_then(|m| m.modified())
                .unwrap_or(UNIX_EPOCH);
            Some((is_numeric, modified, p))
        })
        .collect();

    if subdirs.is_empty() {
        return None;
    }
    if subdirs.len() == 1 {
        return Some(subdirs.remove(0).2);
    }
    // Prefer numeric user-ID folders (common for SteamID64 / EOS IDs), then most recently modified
    subdirs.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    Some(subdirs.remove(0).2)
}

/// Resolves a catalog `save_path` template (with safe Windows / Steam placeholders and optional `*`)
/// into a concrete local directory path.
pub fn resolve_save_target_dir(
    template: &str,
    steam_app_id: Option<&str>,
    detected_game_root: Option<&Path>,
) -> Result<ResolvedSavePath, AppError> {
    let trimmed = template.trim();
    if trimmed.is_empty() {
        return Ok(ResolvedSavePath {
            resolved_dir: None,
            exists: false,
        });
    }

    let norm = trimmed.replace('/', "\\");
    let parts: Vec<&str> = norm.split('\\').filter(|s| !s.is_empty()).collect();
    if parts.is_empty() {
        return Ok(ResolvedSavePath {
            resolved_dir: None,
            exists: false,
        });
    }

    let first_upper = parts[0].to_ascii_uppercase();
    let base: Option<PathBuf> = match first_upper.as_str() {
        "%LOCALAPPDATA%" => std::env::var_os("LOCALAPPDATA").map(PathBuf::from),
        "%APPDATA%" => std::env::var_os("APPDATA").map(PathBuf::from),
        "%USERPROFILE%" => std::env::var_os("USERPROFILE").map(PathBuf::from),
        "%DOCUMENTS%" => get_documents_dir(),
        "%SAVED_GAMES%" => std::env::var_os("USERPROFILE")
            .map(PathBuf::from)
            .map(|h| h.join("Saved Games")),
        "%PUBLIC_DOCUMENTS%" => Some(PathBuf::from(r"C:\Users\Public\Documents")),
        "%PROGRAMDATA%" => std::env::var_os("PROGRAMDATA")
            .map(PathBuf::from)
            .or_else(|| Some(PathBuf::from(r"C:\ProgramData"))),
        "%STEAM_USERDATA%" => find_active_steam_userdata_dir(steam_app_id),
        "%STEAM_REMOTE%" => {
            let app_id = steam_app_id
                .map(str::trim)
                .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()));
            match (find_active_steam_userdata_dir(app_id), app_id) {
                (Some(ud), Some(id)) => Some(ud.join(id).join("remote")),
                _ => None,
            }
        }
        "%GAME_DIR%" => detected_game_root.map(Path::to_path_buf),
        _ => {
            return Err(AppError::Validation(format!(
                "Unsupported save path root token: {}",
                parts[0]
            )));
        }
    };

    let Some(mut cur) = base else {
        return Ok(ResolvedSavePath {
            resolved_dir: None,
            exists: false,
        });
    };

    for seg in &parts[1..] {
        if *seg == ".." || *seg == "." || seg.contains(':') {
            return Err(AppError::Validation(format!(
                "Unsafe path segment in save path template: {seg}"
            )));
        }
        if *seg == "*" {
            match resolve_wildcard_segment(&cur) {
                Some(matched) => cur = matched,
                None => {
                    return Ok(ResolvedSavePath {
                        resolved_dir: None,
                        exists: false,
                    });
                }
            }
        } else {
            cur.push(seg);
        }
    }

    validate_save_target_dir(&cur)?;
    let exists = cur.is_dir();
    Ok(ResolvedSavePath {
        resolved_dir: Some(cur.to_string_lossy().to_string()),
        exists,
    })
}

fn now_epoch_string() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs().to_string())
        .unwrap_or_else(|_| "0".into())
}

/// Zips all files inside `source_dir` into `dest_zip_path`.
/// Returns `Ok(true)` if at least one file was archived, or `Ok(false)` if `source_dir` had no files.
pub fn backup_save_directory_to_zip(
    source_dir: &Path,
    dest_zip_path: &Path,
) -> Result<bool, AppError> {
    if !source_dir.is_dir() {
        return Ok(false);
    }

    let mut files_to_zip: Vec<(PathBuf, String)> = Vec::new();
    let mut total_bytes: u64 = 0;

    for entry in WalkDir::new(source_dir)
        .max_depth(6)
        .into_iter()
        .flatten()
    {
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        if let Ok(meta) = entry.metadata() {
            total_bytes = total_bytes.saturating_add(meta.len());
            if total_bytes > MAX_BACKUP_TOTAL_BYTES {
                return Err(AppError::Validation(
                    "Save folder exceeds 250 MB safety limit — please select the specific save subfolder."
                        .into(),
                ));
            }
        }
        if files_to_zip.len() >= MAX_BACKUP_FILES {
            return Err(AppError::Validation(
                "Save folder contains too many files — please select the specific save subfolder."
                    .into(),
            ));
        }
        if let Ok(rel) = path.strip_prefix(source_dir) {
            let rel_str = rel.to_string_lossy().replace('\\', "/");
            if !rel_str.is_empty() {
                files_to_zip.push((path.to_path_buf(), rel_str));
            }
        }
    }

    if files_to_zip.is_empty() {
        return Ok(false);
    }

    if let Some(parent) = dest_zip_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp_zip = dest_zip_path.with_extension("zip.part");
    let file = File::create(&tmp_zip)?;
    let mut writer = zip::ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

    for (abs_path, rel_name) in &files_to_zip {
        writer.start_file(rel_name, opts)?;
        let mut src = File::open(abs_path)?;
        std::io::copy(&mut src, &mut writer)?;
    }
    writer.finish()?.flush()?;

    if dest_zip_path.exists() {
        let _ = std::fs::remove_file(dest_zip_path);
    }
    std::fs::rename(&tmp_zip, dest_zip_path)?;
    Ok(true)
}

fn download_save_file(url: &str, dest_path: &Path) -> Result<(), AppError> {
    let trimmed = url.trim();
    if !trimmed.starts_with("https://") {
        return Err(AppError::Validation(
            "Save file download URL must use https://".into(),
        ));
    }
    if let Some(p) = dest_path.parent() {
        std::fs::create_dir_all(p)?;
    }
    let tmp = dest_path.with_extension("part");
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(300))
        .build();
    let resp = agent
        .get(trimmed)
        .set("User-Agent", "FrameShift/1.3")
        .call()
        .map_err(|e| AppError::Validation(format!("Save file download failed: {e}")))?;
    let mut reader = resp.into_reader();
    let mut out = File::create(&tmp)?;
    let res = std::io::copy(&mut reader, &mut out);
    drop(out);
    if let Err(e) = res {
        let _ = std::fs::remove_file(&tmp);
        return Err(AppError::Io(e));
    }
    if dest_path.exists() {
        let _ = std::fs::remove_file(dest_path);
    }
    std::fs::rename(&tmp, dest_path)?;
    Ok(())
}

fn extract_save_file_to_dir(
    src_file: &Path,
    archive_type: &str,
    target_dir: &Path,
) -> Result<Vec<String>, AppError> {
    std::fs::create_dir_all(target_dir)?;

    let kind = if !archive_type.trim().is_empty() {
        archive_type.trim().to_ascii_lowercase()
    } else {
        src_file
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("file")
            .to_ascii_lowercase()
    };

    let mut installed_files: Vec<String> = Vec::new();

    match kind.as_str() {
        "zip" => {
            let f = File::open(src_file)?;
            let mut archive = zip::ZipArchive::new(f)?;
            // Pre-validate every entry for zip-slip before writing anything
            for i in 0..archive.len() {
                let entry = archive.by_index(i)?;
                let _ = safe_rel_path(entry.name())?;
            }
            for i in 0..archive.len() {
                let mut entry = archive.by_index(i)?;
                let rel = safe_rel_path(entry.name())?;
                if rel.as_os_str().is_empty() {
                    continue;
                }
                let target = target_dir.join(&rel);
                if entry.is_dir() {
                    std::fs::create_dir_all(&target)?;
                } else {
                    if let Some(parent) = target.parent() {
                        std::fs::create_dir_all(parent)?;
                    }
                    let mut out = File::create(&target)?;
                    std::io::copy(&mut entry, &mut out)?;
                    installed_files.push(target.to_string_lossy().to_string());
                }
            }
        }
        "7z" => {
            sevenz_rust::decompress_file_with_extract_fn(
                src_file,
                target_dir,
                |entry, reader, _dest| {
                    let rel = safe_rel_path(entry.name())
                        .map_err(|e| sevenz_rust::Error::other(e.to_string()))?;
                    if rel.as_os_str().is_empty() {
                        return Ok(true);
                    }
                    let target = target_dir.join(&rel);
                    if entry.is_directory() {
                        std::fs::create_dir_all(&target)?;
                    } else {
                        if let Some(parent) = target.parent() {
                            std::fs::create_dir_all(parent)?;
                        }
                        let mut out = File::create(&target)?;
                        std::io::copy(reader, &mut out)?;
                        installed_files.push(target.to_string_lossy().to_string());
                    }
                    Ok(true)
                },
            )
            .map_err(|e| AppError::Validation(format!("Failed extracting .7z save archive: {e}")))?;
        }
        _ => {
            let fname = src_file
                .file_name()
                .and_then(|s| s.to_str())
                .ok_or_else(|| AppError::Validation("Invalid save filename".into()))?;
            let target = target_dir.join(fname);
            std::fs::copy(src_file, &target)?;
            installed_files.push(target.to_string_lossy().to_string());
        }
    }

    if installed_files.is_empty() {
        return Err(AppError::Validation(
            "Save archive did not contain any files to install.".into(),
        ));
    }

    Ok(installed_files)
}

#[allow(clippy::too_many_arguments)]
pub fn install_save_from_file(
    save_key: &str,
    game_name: &str,
    save_title: &str,
    target_dir: &Path,
    src_file: &Path,
    archive_type: &str,
    version: &str,
    author: &str,
    steam_app_id: Option<String>,
    matched_game_root: Option<&Path>,
    matched_game_exe: Option<&Path>,
    backups_dir: &Path,
) -> Result<SaveFileManifest, AppError> {
    validate_save_target_dir(target_dir)?;

    if let Some(exe) = matched_game_exe {
        if is_game_exe_running(exe) {
            return Err(AppError::GameRunning(exe.to_string_lossy().to_string()));
        }
    }
    if let Some(root) = matched_game_root {
        let exe_ref = matched_game_exe.unwrap_or(root);
        let ac = detect_anticheat_for_game(game_name, root, exe_ref);
        if ac.detected {
            return Err(AppError::AntiCheatBlocked(ac.names.join(", ")));
        }
    }

    let safe_key: String = save_key
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let ts = now_epoch_string();
    let backup_zip = backups_dir
        .join("saves")
        .join(&safe_key)
        .join(format!("backup_{ts}.zip"));

    let created_backup = backup_save_directory_to_zip(target_dir, &backup_zip)?;
    let backup_zip_path = if created_backup {
        Some(backup_zip.to_string_lossy().to_string())
    } else {
        None
    };

    let installed_files = extract_save_file_to_dir(src_file, archive_type, target_dir)?;

    Ok(SaveFileManifest {
        save_key: save_key.to_string(),
        game_name: game_name.to_string(),
        save_title: save_title.to_string(),
        target_dir: target_dir.to_string_lossy().to_string(),
        version: version.to_string(),
        author: author.to_string(),
        installed_at: ts,
        installed_files,
        backup_zip_path,
        backups: Vec::<BackupRecord>::new(),
        steam_app_id,
    })
}

/// Downloads a catalog save entry to a temporary cache file and verifies its optional SHA-256
/// before any local save files are modified or restored.
pub fn download_and_verify_catalog_save(
    entry: &SaveFileEntry,
    cache_dir: &Path,
) -> Result<(PathBuf, String), AppError> {
    let ext = if !entry.archive_type.trim().is_empty() {
        entry.archive_type.trim().to_ascii_lowercase()
    } else if entry.download_url.to_ascii_lowercase().ends_with(".7z") {
        "7z".into()
    } else if entry.download_url.to_ascii_lowercase().ends_with(".zip") {
        "zip".into()
    } else {
        "file".into()
    };

    let clean_id: String = entry
        .id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let dl_name = if ext == "file" {
        entry
            .download_url
            .rsplit('/')
            .next()
            .filter(|s| !s.is_empty() && !s.contains('?'))
            .map(|s| s.to_string())
            .unwrap_or_else(|| {
                format!(
                    "{}.sav",
                    if clean_id.is_empty() {
                        "save"
                    } else {
                        &clean_id
                    }
                )
            })
    } else {
        format!(
            "{}.{ext}",
            if clean_id.is_empty() {
                "save"
            } else {
                &clean_id
            }
        )
    };
    let safe_dl_name = safe_rel_path(&dl_name)?;
    let tmp_file = cache_dir.join("save_dl").join(&safe_dl_name);

    download_save_file(&entry.download_url, &tmp_file)?;

    if let Some(ref expected) = entry.sha256 {
        let trimmed_exp = expected.trim();
        if !trimmed_exp.is_empty() {
            let actual = sha256_file(&tmp_file)?;
            if !actual.eq_ignore_ascii_case(trimmed_exp) {
                let _ = std::fs::remove_file(&tmp_file);
                return Err(AppError::Validation(
                    "SHA-256 verification failed for save file archive.".into(),
                ));
            }
        }
    }

    Ok((tmp_file, ext))
}

pub fn install_save_from_catalog(
    entry: &SaveFileEntry,
    target_dir: &Path,
    matched_game_root: Option<&Path>,
    matched_game_exe: Option<&Path>,
    backups_dir: &Path,
    cache_dir: &Path,
) -> Result<SaveFileManifest, AppError> {
    validate_save_target_dir(target_dir)?;

    if let Some(exe) = matched_game_exe {
        if is_game_exe_running(exe) {
            return Err(AppError::GameRunning(exe.to_string_lossy().to_string()));
        }
    }
    if let Some(root) = matched_game_root {
        let exe_ref = matched_game_exe.unwrap_or(root);
        let ac = detect_anticheat_for_game(&entry.name, root, exe_ref);
        if ac.detected {
            return Err(AppError::AntiCheatBlocked(ac.names.join(", ")));
        }
    }

    let (tmp_file, ext) = download_and_verify_catalog_save(entry, cache_dir)?;

    let res = install_save_from_file(
        &entry.id,
        &entry.name,
        &entry.title,
        target_dir,
        &tmp_file,
        &ext,
        &entry.version,
        &entry.author,
        entry.steam_app_id.clone(),
        matched_game_root,
        matched_game_exe,
        backups_dir,
    );
    let _ = std::fs::remove_file(&tmp_file);
    res
}

pub fn restore_save_backup(
    manifest: &SaveFileManifest,
    matched_game_exe: Option<&Path>,
) -> Result<(), AppError> {
    if let Some(exe) = matched_game_exe {
        if is_game_exe_running(exe) {
            return Err(AppError::GameRunning(exe.to_string_lossy().to_string()));
        }
    }
    let target_dir = Path::new(&manifest.target_dir);
    validate_save_target_dir(target_dir)?;

    let map_perm = |e: std::io::Error, path: &str| {
        if e.kind() == std::io::ErrorKind::PermissionDenied {
            AppError::AccessDenied(path.to_string())
        } else {
            AppError::Io(e)
        }
    };

    // 1. Remove installed save files
    for f in &manifest.installed_files {
        let p = Path::new(f);
        if p.is_file() {
            std::fs::remove_file(p).map_err(|e| map_perm(e, f))?;
            // Clean up empty intermediate folders inside target_dir (never target_dir itself)
            let mut cur_parent = p.parent();
            while let Some(par) = cur_parent {
                if par == target_dir || !par.starts_with(target_dir) {
                    break;
                }
                if std::fs::remove_dir(par).is_err() {
                    break;
                }
                cur_parent = par.parent();
            }
        }
    }

    // 2. Restore original backup zip if one was captured before install
    if let Some(ref bak_zip_str) = manifest.backup_zip_path {
        let bak_zip = Path::new(bak_zip_str);
        if bak_zip.is_file() {
            std::fs::create_dir_all(target_dir)
                .map_err(|e| map_perm(e, &manifest.target_dir))?;
            let f = File::open(bak_zip)?;
            let mut archive = zip::ZipArchive::new(f)?;
            for i in 0..archive.len() {
                let entry = archive.by_index(i)?;
                let _ = safe_rel_path(entry.name())?;
            }
            for i in 0..archive.len() {
                let mut entry = archive.by_index(i)?;
                let rel = safe_rel_path(entry.name())?;
                if rel.as_os_str().is_empty() {
                    continue;
                }
                let dst = target_dir.join(&rel);
                if entry.is_dir() {
                    std::fs::create_dir_all(&dst)?;
                } else {
                    if let Some(parent) = dst.parent() {
                        std::fs::create_dir_all(parent)?;
                    }
                    let mut out = File::create(&dst)?;
                    std::io::copy(&mut entry, &mut out)?;
                }
            }
            // Only remove backup archive AFTER restore succeeds
            let _ = std::fs::remove_file(bak_zip);
        }
    }

    Ok(())
}

pub fn export_save_folder_to_zip(source_dir: &Path, dest_zip: &Path) -> Result<usize, AppError> {
    if !source_dir.is_dir() {
        return Err(AppError::NotFound(format!(
            "Save folder not found: {}",
            source_dir.display()
        )));
    }
    let created = backup_save_directory_to_zip(source_dir, dest_zip)?;
    if !created {
        return Err(AppError::Validation(
            "Selected save folder does not contain any files to export.".into(),
        ));
    }
    let f = File::open(dest_zip)?;
    let archive = zip::ZipArchive::new(f)?;
    Ok(archive.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn parses_save_catalog_with_utf8_bom() {
        let raw = "\u{FEFF}{\"schemaVersion\":1,\"updatedAt\":\"2026-12-30\",\"saves\":[{\"id\":\"sh2-100\",\"name\":\"SILENT HILL 2\",\"title\":\"100% All Endings\",\"steamAppId\":\"2124490\",\"author\":\"FrameShift\",\"version\":\"1.06\",\"tags\":[\"100%\",\"NG+\"],\"downloadUrl\":\"https://example.com/sh2_save.zip\",\"savePath\":\"%LOCALAPPDATA%\\\\SilentHill2\\\\Saved\\\\SaveGames\",\"archiveType\":\"zip\",\"steamCloudWarning\":true}]}";
        let cat = parse_save_catalog_json(raw).unwrap();
        assert_eq!(cat.saves.len(), 1);
        assert_eq!(cat.saves[0].id, "sh2-100");
        assert_eq!(cat.saves[0].tags, vec!["100%", "NG+"]);
        assert!(cat.saves[0].steam_cloud_warning);
    }

    #[test]
    fn rejects_unsafe_and_traversal_save_paths() {
        assert!(validate_save_target_dir(Path::new(r"C:\")).is_err());
        assert!(validate_save_target_dir(Path::new(r"C:\Windows\System32")).is_err());
        assert!(resolve_save_target_dir(r"%LOCALAPPDATA%\..\..\Windows", None, None).is_err());
        assert!(resolve_save_target_dir(r"C:\Arbitrary\Path", None, None).is_err());
    }

    #[test]
    fn resolves_game_dir_and_wildcard_user_subdir() {
        let tmp = tempdir().unwrap();
        let game_root = tmp.path().join("MyGame");
        let saves_parent = game_root.join("Saved").join("SaveGames");
        let user_slot = saves_parent.join("76561198012345678");
        std::fs::create_dir_all(&user_slot).unwrap();

        let resolved =
            resolve_save_target_dir(r"%GAME_DIR%\Saved\SaveGames\*", None, Some(&game_root))
                .unwrap();
        assert!(resolved.exists);
        assert_eq!(
            resolved.resolved_dir.as_deref(),
            Some(user_slot.to_string_lossy().as_ref())
        );
    }

    #[test]
    fn backs_up_installs_restores_and_exports_save_cleanly() {
        let tmp = tempdir().unwrap();
        let save_dir = tmp.path().join("User").join("GameSaves");
        std::fs::create_dir_all(&save_dir).unwrap();

        // Player's existing original saves
        std::fs::write(save_dir.join("slot0.sav"), b"ORIGINAL_PLAYER_PROGRESS").unwrap();
        std::fs::create_dir_all(save_dir.join("meta")).unwrap();
        std::fs::write(save_dir.join("meta").join("index.dat"), b"ORIG_META").unwrap();

        // Build incoming save archive zip
        let incoming_zip = tmp.path().join("100_percent.zip");
        {
            let f = File::create(&incoming_zip).unwrap();
            let mut w = zip::ZipWriter::new(f);
            let opts = SimpleFileOptions::default();
            w.start_file("slot0.sav", opts).unwrap();
            w.write_all(b"NEW_100_PERCENT_SAVE").unwrap();
            w.start_file("bonus/extra.sav", opts).unwrap();
            w.write_all(b"BONUS_SLOT").unwrap();
            w.finish().unwrap();
        }

        let backups_dir = tmp.path().join("backups");
        let manifest = install_save_from_file(
            "test-game-100",
            "Test Game",
            "100% Complete",
            &save_dir,
            &incoming_zip,
            "zip",
            "1.0",
            "Tester",
            None,
            None,
            None,
            &backups_dir,
        )
        .unwrap();

        // Verify new save files are installed and backup zip exists
        assert_eq!(
            std::fs::read(save_dir.join("slot0.sav")).unwrap(),
            b"NEW_100_PERCENT_SAVE"
        );
        assert_eq!(
            std::fs::read(save_dir.join("bonus").join("extra.sav")).unwrap(),
            b"BONUS_SLOT"
        );
        assert!(manifest.backup_zip_path.is_some());
        assert!(Path::new(manifest.backup_zip_path.as_ref().unwrap()).is_file());

        // Export current save folder to zip
        let export_zip = tmp.path().join("exported.zip");
        let count = export_save_folder_to_zip(&save_dir, &export_zip).unwrap();
        assert!(count >= 3);
        assert!(export_zip.is_file());

        // Restore original player save
        restore_save_backup(&manifest, None).unwrap();
        assert_eq!(
            std::fs::read(save_dir.join("slot0.sav")).unwrap(),
            b"ORIGINAL_PLAYER_PROGRESS"
        );
        assert_eq!(
            std::fs::read(save_dir.join("meta").join("index.dat")).unwrap(),
            b"ORIG_META"
        );
        assert!(!save_dir.join("bonus").join("extra.sav").exists());
        assert!(!Path::new(manifest.backup_zip_path.as_ref().unwrap()).exists());
    }

    #[test]
    fn switching_between_chapters_preserves_original_player_save() {
        let tmp = tempdir().unwrap();
        let save_dir = tmp.path().join("User").join("MultiChapterGame");
        std::fs::create_dir_all(&save_dir).unwrap();
        std::fs::write(save_dir.join("slot0.sav"), b"TRUE_ORIGINAL_SAVE").unwrap();

        let make_zip = |name: &str, content: &[u8], extra: &str| {
            let p = tmp.path().join(name);
            let f = File::create(&p).unwrap();
            let mut w = zip::ZipWriter::new(f);
            let opts = SimpleFileOptions::default();
            w.start_file("slot0.sav", opts).unwrap();
            w.write_all(content).unwrap();
            w.start_file(extra, opts).unwrap();
            w.write_all(b"CHAPTER_EXTRA").unwrap();
            w.finish().unwrap();
            p
        };

        let ch1_zip = make_zip("ch1.zip", b"CHAPTER_1_SAVE", "ch1_marker.sav");
        let ch2_zip = make_zip("ch2.zip", b"CHAPTER_2_SAVE", "ch2_marker.sav");
        let backups_dir = tmp.path().join("backups");

        // 1. Install Chapter 1 (backs up TRUE_ORIGINAL_SAVE)
        let m1 = install_save_from_file(
            "game-ch1",
            "Multi Game",
            "Chapter 1",
            &save_dir,
            &ch1_zip,
            "zip",
            "1.0",
            "Author",
            None,
            None,
            None,
            &backups_dir,
        )
        .unwrap();
        assert_eq!(std::fs::read(save_dir.join("slot0.sav")).unwrap(), b"CHAPTER_1_SAVE");

        // 2. Switch to Chapter 2 on the same normalized target_dir
        assert_eq!(
            normalize_dir_key(&save_dir),
            normalize_dir_key(Path::new(&format!("{}\\", m1.target_dir.to_uppercase())))
        );
        restore_save_backup(&m1, None).unwrap();
        let m2 = install_save_from_file(
            "game-ch2",
            "Multi Game",
            "Chapter 2",
            &save_dir,
            &ch2_zip,
            "zip",
            "1.0",
            "Author",
            None,
            None,
            None,
            &backups_dir,
        )
        .unwrap();
        assert_eq!(std::fs::read(save_dir.join("slot0.sav")).unwrap(), b"CHAPTER_2_SAVE");
        assert!(!save_dir.join("ch1_marker.sav").exists());

        // 3. Restore original save -> must recover TRUE_ORIGINAL_SAVE (not Chapter 1!)
        restore_save_backup(&m2, None).unwrap();
        assert_eq!(
            std::fs::read(save_dir.join("slot0.sav")).unwrap(),
            b"TRUE_ORIGINAL_SAVE"
        );
        assert!(!save_dir.join("ch2_marker.sav").exists());
    }
}
