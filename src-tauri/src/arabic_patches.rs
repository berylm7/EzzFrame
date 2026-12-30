use crate::analyzer::detect_anticheat_for_game;
use crate::models::{
    AppError, ArabicCatalog, ArabicInstallerLaunchResult, ArabicPatchEntry, ArabicPatchManifest,
    BackupRecord,
};
use crate::packages::sha256_file;
use std::collections::HashMap;
use std::fs::File;
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};
use walkdir::WalkDir;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub const ARABIC_CATALOG_URL: &str =
    "https://raw.githubusercontent.com/berylm7/FrameShift-Arabic/main/manifest.json";

fn safe_rel_path(raw: &str) -> Result<PathBuf, AppError> {
    let norm = raw.replace('\\', "/");
    if norm.starts_with('/') || norm.contains(':') {
        return Err(AppError::Validation(format!(
            "Unsafe path in Arabic patch archive: {raw}"
        )));
    }
    let mut out = PathBuf::new();
    for comp in Path::new(&norm).components() {
        match comp {
            Component::Normal(p) => out.push(p),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(AppError::Validation(format!(
                    "Path traversal detected in Arabic patch archive: {raw}"
                )));
            }
        }
    }
    Ok(out)
}

pub fn parse_arabic_catalog_json(raw: &str) -> Result<ArabicCatalog, AppError> {
    let clean = raw.trim_start_matches('\u{FEFF}');
    let catalog: ArabicCatalog = serde_json::from_str(clean)?;
    Ok(catalog)
}

pub fn fetch_or_load_arabic_catalog(
    data_dir: &Path,
    force_refresh: bool,
) -> Result<ArabicCatalog, AppError> {
    let cache_file = data_dir.join("cache").join("arabic_catalog.json");

    let fetch_live = || -> Result<ArabicCatalog, AppError> {
        let agent = ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(12))
            .build();
        let body = agent
            .get(ARABIC_CATALOG_URL)
            .set("User-Agent", "FrameShift/1.3")
            .call()
            .map_err(|e| AppError::Validation(format!("Failed fetching Arabic catalog: {e}")))?
            .into_string()
            .map_err(|e| AppError::Validation(format!("Failed reading Arabic catalog: {e}")))?;
        let parsed = parse_arabic_catalog_json(&body)?;
        if let Some(p) = cache_file.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        let _ = std::fs::write(&cache_file, body.trim_start_matches('\u{FEFF}'));
        Ok(parsed)
    };

    if force_refresh {
        return fetch_live().or_else(|e| {
            if let Ok(cached) = std::fs::read_to_string(&cache_file) {
                parse_arabic_catalog_json(&cached)
            } else {
                Err(e)
            }
        });
    }

    // Try live first with short timeout; fall back gracefully to local cache or empty catalog offline
    if let Ok(live) = fetch_live() {
        return Ok(live);
    }
    if let Ok(cached) = std::fs::read_to_string(&cache_file) {
        if let Ok(parsed) = parse_arabic_catalog_json(&cached) {
            return Ok(parsed);
        }
    }
    Ok(ArabicCatalog::default())
}

pub fn detect_ue_paks_mods_dir(game_root: &Path) -> Option<PathBuf> {
    for entry in WalkDir::new(game_root)
        .max_depth(4)
        .into_iter()
        .flatten()
    {
        if !entry.file_type().is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy();
        if name.eq_ignore_ascii_case("Paks") {
            if let Some(parent) = entry.path().parent() {
                if parent
                    .file_name()
                    .and_then(|s| s.to_str())
                    .map(|s| s.eq_ignore_ascii_case("Content"))
                    .unwrap_or(false)
                {
                    let parent_grand = parent
                        .parent()
                        .and_then(|p| p.file_name())
                        .and_then(|s| s.to_str())
                        .unwrap_or("");
                    if !parent_grand.eq_ignore_ascii_case("Engine") {
                        return Some(entry.path().join("~mods"));
                    }
                }
            }
        }
    }
    None
}

pub fn resolve_arabic_install_dir(
    game_root: &Path,
    install_subdir: &str,
    is_single_pak: bool,
) -> Result<PathBuf, AppError> {
    let trimmed = install_subdir.trim();
    if trimmed.eq_ignore_ascii_case("auto_ue_mods") || (trimmed.is_empty() && is_single_pak) {
        if let Some(mods_dir) = detect_ue_paks_mods_dir(game_root) {
            return Ok(mods_dir);
        }
        return Ok(game_root.to_path_buf());
    }
    if trimmed.is_empty() {
        return Ok(game_root.to_path_buf());
    }
    let rel = safe_rel_path(trimmed)?;
    Ok(game_root.join(rel))
}

fn download_patch_file(url: &str, dest_path: &Path) -> Result<(), AppError> {
    let trimmed = url.trim();
    if !trimmed.starts_with("https://") {
        return Err(AppError::Validation(
            "Arabic patch download URL must use https://".into(),
        ));
    }
    if let Some(p) = dest_path.parent() {
        std::fs::create_dir_all(p)?;
    }
    let tmp = dest_path.with_extension("part");
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(600))
        .build();
    let resp = agent
        .get(trimmed)
        .set("User-Agent", "FrameShift/1.3")
        .call()
        .map_err(|e| AppError::Validation(format!("Patch download failed: {e}")))?;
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

fn extract_patch_file_to_dir(
    src_file: &Path,
    archive_type: &str,
    install_dir: &Path,
    backup_root: &Path,
) -> Result<(Vec<String>, Vec<BackupRecord>), AppError> {
    std::fs::create_dir_all(install_dir)?;
    std::fs::create_dir_all(backup_root)?;

    let mut installed_files: Vec<String> = Vec::new();
    let mut backups: Vec<BackupRecord> = Vec::new();

    let mut record_backup = |target: &Path, rel_key: &str| -> Result<(), AppError> {
        if target.is_file() {
            let safe_bak_name = rel_key.replace(['/', '\\', ':'], "_");
            let bak_path = backup_root.join(format!("{safe_bak_name}.bak"));
            if !bak_path.exists() {
                std::fs::copy(target, &bak_path)?;
            }
            backups.push(BackupRecord {
                filename: rel_key.to_string(),
                backup_path: bak_path.to_string_lossy().to_string(),
                target_path: Some(target.to_string_lossy().to_string()),
            });
        }
        Ok(())
    };

    let kind = if !archive_type.trim().is_empty() {
        archive_type.trim().to_ascii_lowercase()
    } else {
        src_file
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("zip")
            .to_ascii_lowercase()
    };

    match kind.as_str() {
        "pak" | "ucas" | "utoc" | "file" => {
            let fname = src_file
                .file_name()
                .and_then(|s| s.to_str())
                .ok_or_else(|| AppError::Validation("Invalid patch filename".into()))?;
            let target = install_dir.join(fname);
            record_backup(&target, fname)?;
            if let Err(e) = std::fs::copy(src_file, &target) {
                if e.kind() == std::io::ErrorKind::PermissionDenied {
                    return Err(AppError::AccessDenied(
                        install_dir.to_string_lossy().to_string(),
                    ));
                }
                return Err(AppError::Io(e));
            }
            installed_files.push(target.to_string_lossy().to_string());
        }
        "7z" => {
            sevenz_rust::decompress_file_with_extract_fn(
                src_file,
                install_dir,
                |entry, reader, _dest| {
                    let rel = safe_rel_path(entry.name())
                        .map_err(|e| sevenz_rust::Error::other(e.to_string()))?;
                    let target = install_dir.join(&rel);
                    if entry.is_directory() {
                        std::fs::create_dir_all(&target)?;
                    } else {
                        if let Some(parent) = target.parent() {
                            std::fs::create_dir_all(parent)?;
                        }
                        let rel_str = rel.to_string_lossy().to_string();
                        record_backup(&target, &rel_str)
                            .map_err(|e| sevenz_rust::Error::other(e.to_string()))?;
                        let mut out = File::create(&target)?;
                        std::io::copy(reader, &mut out)?;
                        installed_files.push(target.to_string_lossy().to_string());
                    }
                    Ok(true)
                },
            )
            .map_err(|e| AppError::Validation(format!("Failed extracting .7z patch: {e}")))?;
        }
        _ => {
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
                let target = install_dir.join(&rel);
                if entry.is_dir() {
                    std::fs::create_dir_all(&target)?;
                } else {
                    if let Some(parent) = target.parent() {
                        std::fs::create_dir_all(parent)?;
                    }
                    let rel_str = rel.to_string_lossy().to_string();
                    record_backup(&target, &rel_str)?;
                    let mut out = File::create(&target)?;
                    std::io::copy(&mut entry, &mut out)?;
                    installed_files.push(target.to_string_lossy().to_string());
                }
            }
        }
    }

    Ok((installed_files, backups))
}

pub fn install_arabic_patch_from_file(
    patch_key: &str,
    game_name: &str,
    game_root: &Path,
    src_file: &Path,
    archive_type: &str,
    install_subdir: &str,
    version: &str,
    translator: &str,
    backups_dir: &Path,
) -> Result<ArabicPatchManifest, AppError> {
    if !game_root.is_dir() {
        return Err(AppError::NotFound(format!(
            "Game folder not found: {}",
            game_root.display()
        )));
    }
    let ac = detect_anticheat_for_game(game_name, game_root, game_root);
    if ac.detected {
        return Err(AppError::AntiCheatBlocked(ac.names.join(", ")));
    }

    let is_single_pak = archive_type.eq_ignore_ascii_case("pak")
        || src_file
            .extension()
            .and_then(|s| s.to_str())
            .map(|e| e.eq_ignore_ascii_case("pak"))
            .unwrap_or(false);

    let install_dir = resolve_arabic_install_dir(game_root, install_subdir, is_single_pak)?;
    let safe_key: String = patch_key
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    let backup_root = backups_dir.join("arabic").join(&safe_key);

    let (installed_files, backups) =
        extract_patch_file_to_dir(src_file, archive_type, &install_dir, &backup_root)?;

    Ok(ArabicPatchManifest {
        patch_key: patch_key.to_string(),
        game_name: game_name.to_string(),
        game_root: game_root.to_string_lossy().to_string(),
        install_dir: install_dir.to_string_lossy().to_string(),
        version: version.to_string(),
        translator: translator.to_string(),
        installed_files,
        backups,
        modified_files: Vec::new(),
        steam_app_id: None,
    })
}

pub fn snapshot_game_files(game_root: &Path) -> HashMap<PathBuf, (u64, Option<SystemTime>)> {
    let mut map = HashMap::new();
    for entry in WalkDir::new(game_root)
        .max_depth(8)
        .into_iter()
        .flatten()
    {
        if !entry.file_type().is_file() {
            continue;
        }
        if let Ok(meta) = entry.metadata() {
            map.insert(
                entry.into_path(),
                (meta.len(), meta.modified().ok()),
            );
        }
    }
    map
}

pub fn diff_game_snapshots(
    before: &HashMap<PathBuf, (u64, Option<SystemTime>)>,
    after: &HashMap<PathBuf, (u64, Option<SystemTime>)>,
) -> (Vec<String>, Vec<String>) {
    let mut added = Vec::new();
    let mut modified = Vec::new();
    for (path, after_meta) in after {
        match before.get(path) {
            None => added.push(path.to_string_lossy().to_string()),
            Some(before_meta) if before_meta != after_meta => {
                modified.push(path.to_string_lossy().to_string());
            }
            _ => {}
        }
    }
    added.sort();
    modified.sort();
    (added, modified)
}

pub fn is_installer_archive_type(archive_type: &str) -> bool {
    let kind = archive_type.trim().to_ascii_lowercase();
    kind == "installer" || kind == "exe"
}

fn is_valid_sha256_hex(s: &str) -> bool {
    let t = s.trim();
    t.len() == 64 && t.bytes().all(|b| b.is_ascii_hexdigit())
}

fn parse_version_tuple(name: &str) -> Vec<u32> {
    name.split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .map(|s| s.parse::<u32>().unwrap_or(0))
        .collect()
}

fn find_defender_cli() -> Option<PathBuf> {
    // Prefer newest versioned platform binary on Windows 10/11 (numeric version comparison)
    let platform_root = Path::new(r"C:\ProgramData\Microsoft\Windows Defender\Platform");
    if let Ok(entries) = std::fs::read_dir(platform_root) {
        let mut versions: Vec<(Vec<u32>, PathBuf)> = entries
            .flatten()
            .filter_map(|e| {
                let exe = e.path().join("MpCmdRun.exe");
                if exe.is_file() {
                    let ver = parse_version_tuple(&e.file_name().to_string_lossy());
                    Some((ver, exe))
                } else {
                    None
                }
            })
            .collect();
        versions.sort_by(|a, b| a.0.cmp(&b.0));
        if let Some((_, latest)) = versions.pop() {
            return Some(latest);
        }
    }
    let fallback = PathBuf::from(r"C:\Program Files\Windows Defender\MpCmdRun.exe");
    if fallback.is_file() {
        return Some(fallback);
    }
    None
}

pub fn scan_path_with_defender(target: &Path) -> Result<String, AppError> {
    let mp = find_defender_cli().ok_or_else(|| {
        AppError::Validation(
            "Windows Defender CLI (MpCmdRun.exe) was not found — refusing to launch unverified installer."
                .into(),
        )
    })?;

    let mut cmd = Command::new(&mp);
    cmd.arg("-Scan")
        .arg("-ScanType")
        .arg("3")
        .arg("-File")
        .arg(target)
        .arg("-DisableRemediation");
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let output = cmd.output().map_err(|e| {
        AppError::Validation(format!(
            "Failed executing Windows Defender scan before launch: {e}"
        ))
    })?;

    let code = output.status.code().unwrap_or(-1);
    match code {
        0 => Ok("clean".into()),
        2 => Err(AppError::Validation(
            "Windows Defender detected a security threat in this installer — blocked and deleted."
                .into(),
        )),
        _ => {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let stdout = String::from_utf8_lossy(&output.stdout);
            let detail = if !stderr.trim().is_empty() {
                stderr.trim().to_string()
            } else {
                stdout.trim().to_string()
            };
            Err(AppError::Validation(format!(
                "Windows Defender scan did not pass (exit code {code}) — installer blocked. {detail}"
            )))
        }
    }
}

fn resolve_staged_installer_exe(
    staged_dir: &Path,
    specified_rel: Option<&str>,
) -> Result<PathBuf, AppError> {
    if let Some(raw) = specified_rel {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            let rel = safe_rel_path(trimmed)?;
            let is_exe = rel
                .extension()
                .and_then(|s| s.to_str())
                .map(|e| e.eq_ignore_ascii_case("exe"))
                .unwrap_or(false);
            if !is_exe {
                return Err(AppError::Validation(format!(
                    "installerExe must point to a .exe file: {trimmed}"
                )));
            }
            let full = staged_dir.join(&rel);
            if !full.is_file() {
                return Err(AppError::NotFound(format!(
                    "Configured installer executable not found in archive: {trimmed}"
                )));
            }
            return Ok(full);
        }
    }

    let mut exes: Vec<PathBuf> = WalkDir::new(staged_dir)
        .max_depth(3)
        .into_iter()
        .flatten()
        .filter(|e| e.file_type().is_file())
        .map(|e| e.into_path())
        .filter(|p| {
            p.extension()
                .and_then(|s| s.to_str())
                .map(|e| e.eq_ignore_ascii_case("exe"))
                .unwrap_or(false)
        })
        .collect();

    if exes.len() == 1 {
        Ok(exes.remove(0))
    } else if exes.is_empty() {
        Err(AppError::Validation(
            "No .exe installer found inside the downloaded archive.".into(),
        ))
    } else {
        Err(AppError::Validation(
            "Multiple .exe files found in archive — installerExe must be specified in manifest.json."
                .into(),
        ))
    }
}

fn extract_zip_to_staging(src_zip: &Path, staging_dir: &Path) -> Result<(), AppError> {
    std::fs::create_dir_all(staging_dir)?;
    let f = File::open(src_zip)?;
    let mut archive = zip::ZipArchive::new(f)?;
    for i in 0..archive.len() {
        let entry = archive.by_index(i)?;
        let _ = safe_rel_path(entry.name())?;
    }
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let rel = safe_rel_path(entry.name())?;
        let target = staging_dir.join(&rel);
        if entry.is_dir() {
            std::fs::create_dir_all(&target)?;
        } else {
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut out = File::create(&target)?;
            std::io::copy(&mut entry, &mut out)?;
        }
    }
    Ok(())
}

pub fn run_arabic_installer_from_catalog(
    entry: &ArabicPatchEntry,
    game_root: Option<&Path>,
    cache_dir: &Path,
) -> Result<ArabicInstallerLaunchResult, AppError> {
    if !is_installer_archive_type(&entry.archive_type) {
        return Err(AppError::Validation(
            "This entry is not marked as an external installer.".into(),
        ));
    }

    if let Some(root) = game_root {
        let ac = detect_anticheat_for_game(&entry.name, root, root);
        if ac.detected {
            return Err(AppError::AntiCheatBlocked(ac.names.join(", ")));
        }
    }

    // Security gate 1: mandatory 64-hex SHA-256 hash pinning for external installers
    let expected_sha = entry
        .sha256
        .as_deref()
        .map(str::trim)
        .filter(|s| is_valid_sha256_hex(s))
        .ok_or_else(|| {
            AppError::Validation(
                "External installer blocked: a valid 64-character SHA-256 checksum is mandatory."
                    .into(),
            )
        })?;

    if let Some(ref exe_sha) = entry.installer_exe_sha256 {
        let t = exe_sha.trim();
        if !t.is_empty() && !is_valid_sha256_hex(t) {
            return Err(AppError::Validation(
                "Invalid installerExeSha256 format in manifest.json.".into(),
            ));
        }
    }

    let safe_key: String = entry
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
    let work_dir = cache_dir.join("arabic_installers").join(&safe_key);
    let staged_dir = work_dir.join("staged");
    let _ = std::fs::remove_dir_all(&staged_dir);
    std::fs::create_dir_all(&work_dir)?;

    let dl_name = entry
        .download_url
        .rsplit('/')
        .next()
        .filter(|s| !s.is_empty() && !s.contains('?'))
        .map(|s| s.to_string())
        .unwrap_or_else(|| format!("{safe_key}.zip"));
    let safe_dl_name = safe_rel_path(&dl_name)?;
    let dl_path = work_dir.join(&safe_dl_name);

    download_patch_file(&entry.download_url, &dl_path)?;

    // Security gate 2: verify exact archive/file SHA-256 before extracting
    let actual_archive_sha = sha256_file(&dl_path)?;
    if !actual_archive_sha.eq_ignore_ascii_case(expected_sha) {
        let _ = std::fs::remove_file(&dl_path);
        return Err(AppError::Validation(
            "SHA-256 mismatch for external installer download — file deleted for your safety."
                .into(),
        ));
    }

    // Stage into isolated temp directory (never into game folder)
    let dl_lower = dl_name.to_ascii_lowercase();
    let stage_res = if dl_lower.ends_with(".exe") {
        std::fs::create_dir_all(&staged_dir)
            .map_err(AppError::Io)
            .and_then(|_| {
                let target = staged_dir.join(&safe_dl_name);
                std::fs::copy(&dl_path, &target)?;
                Ok(())
            })
    } else if dl_lower.ends_with(".zip") {
        extract_zip_to_staging(&dl_path, &staged_dir)
    } else {
        Err(AppError::Validation(format!(
            "Unsupported external installer container format: {dl_name}"
        )))
    };
    let _ = std::fs::remove_file(&dl_path);
    if let Err(e) = stage_res {
        let _ = std::fs::remove_dir_all(&staged_dir);
        return Err(e);
    }

    // Resolve the exact .exe to launch
    let exe_path = match resolve_staged_installer_exe(&staged_dir, entry.installer_exe.as_deref()) {
        Ok(p) => p,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&staged_dir);
            return Err(e);
        }
    };

    // Security gate 3: optional pinned SHA-256 of the inner .exe itself
    let actual_exe_sha = match sha256_file(&exe_path) {
        Ok(h) => h,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&staged_dir);
            return Err(e);
        }
    };
    if let Some(ref expected_exe_sha) = entry.installer_exe_sha256 {
        let t = expected_exe_sha.trim();
        if !t.is_empty() && !actual_exe_sha.eq_ignore_ascii_case(t) {
            let _ = std::fs::remove_dir_all(&staged_dir);
            return Err(AppError::Validation(
                "SHA-256 mismatch for extracted installer executable — deleted for your safety."
                    .into(),
            ));
        }
    }

    // Security gate 4: mandatory Windows Defender scan on the entire staged folder before launch
    let defender_status = match scan_path_with_defender(&staged_dir) {
        Ok(status) => status,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&staged_dir);
            return Err(e);
        }
    };

    // Snapshot game folder right before launching external installer so we can track & uninstall added files
    let before_snap = game_root
        .filter(|r| r.is_dir())
        .map(snapshot_game_files);

    // Launch with normal user privileges (no silent admin elevation) and wait until installer closes
    let mut cmd = Command::new(&exe_path);
    if let Some(parent) = exe_path.parent() {
        cmd.current_dir(parent);
    }
    let mut child = cmd.spawn().map_err(|e| {
        AppError::Validation(format!(
            "Failed launching verified Arabic installer: {e}"
        ))
    })?;
    let _ = child.wait();
    // Clean up extracted installer staging directory after installer exits
    let _ = std::fs::remove_dir_all(&staged_dir);

    let manifest = if let (Some(root), Some(before)) = (game_root, before_snap) {
        let after = snapshot_game_files(root);
        let (added_files, modified_files) = diff_game_snapshots(&before, &after);
        if !added_files.is_empty() || !modified_files.is_empty() {
            Some(ArabicPatchManifest {
                patch_key: entry.id.clone(),
                game_name: entry.name.clone(),
                game_root: root.to_string_lossy().to_string(),
                install_dir: root.to_string_lossy().to_string(),
                version: entry.version.clone(),
                translator: entry.translator.clone(),
                installed_files: added_files,
                backups: Vec::new(),
                modified_files,
                steam_app_id: entry.steam_app_id.clone(),
            })
        } else {
            None
        }
    } else {
        None
    };

    Ok(ArabicInstallerLaunchResult {
        patch_key: entry.id.clone(),
        launched_exe: exe_path.to_string_lossy().to_string(),
        archive_sha256: actual_archive_sha,
        exe_sha256: actual_exe_sha,
        defender_status,
        manifest,
    })
}

pub fn install_arabic_patch_from_catalog(
    entry: &ArabicPatchEntry,
    game_root: &Path,
    backups_dir: &Path,
    cache_dir: &Path,
) -> Result<ArabicPatchManifest, AppError> {
    if is_installer_archive_type(&entry.archive_type) {
        return Err(AppError::Validation(
            "This entry uses an external installer (.exe) and cannot be extracted directly into the game folder."
                .into(),
        ));
    }
    let ac = detect_anticheat_for_game(&entry.name, game_root, game_root);
    if ac.detected {
        return Err(AppError::AntiCheatBlocked(ac.names.join(", ")));
    }

    let ext = if !entry.archive_type.trim().is_empty() {
        entry.archive_type.trim().to_ascii_lowercase()
    } else if entry.download_url.to_ascii_lowercase().ends_with(".7z") {
        "7z".into()
    } else if entry.download_url.to_ascii_lowercase().ends_with(".pak") {
        "pak".into()
    } else {
        "zip".into()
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
    let dl_name = format!(
        "{}.{ext}",
        if clean_id.is_empty() { "patch" } else { &clean_id }
    );

    let tmp_file = cache_dir.join("arabic_dl").join(&dl_name);
    download_patch_file(&entry.download_url, &tmp_file)?;

    if let Some(ref expected) = entry.sha256 {
        let trimmed_exp = expected.trim();
        if !trimmed_exp.is_empty() {
            let actual = sha256_file(&tmp_file)?;
            if !actual.eq_ignore_ascii_case(trimmed_exp) {
                let _ = std::fs::remove_file(&tmp_file);
                return Err(AppError::Validation(
                    "SHA-256 verification failed for Arabic patch archive".into(),
                ));
            }
        }
    }

    let res = install_arabic_patch_from_file(
        &entry.id,
        &entry.name,
        game_root,
        &tmp_file,
        &ext,
        &entry.install_subdir,
        &entry.version,
        &entry.translator,
        backups_dir,
    );
    let _ = std::fs::remove_file(&tmp_file);
    res
}

pub fn uninstall_arabic_patch(manifest: &ArabicPatchManifest) -> Result<(), AppError> {
    let map_perm = |e: std::io::Error, path: &str| {
        if e.kind() == std::io::ErrorKind::PermissionDenied {
            AppError::AccessDenied(path.to_string())
        } else {
            AppError::Io(e)
        }
    };
    for f in &manifest.installed_files {
        let p = Path::new(f);
        if p.is_file() {
            std::fs::remove_file(p).map_err(|e| map_perm(e, f))?;
            // Clean up empty ~mods directory if it became empty after removing the localization
            if let Some(parent) = p.parent() {
                if parent
                    .file_name()
                    .and_then(|s| s.to_str())
                    .map(|s| s.eq_ignore_ascii_case("~mods"))
                    .unwrap_or(false)
                {
                    let _ = std::fs::remove_dir(parent);
                }
            }
        }
    }
    for bak in &manifest.backups {
        let src = Path::new(&bak.backup_path);
        if let Some(ref dst_str) = bak.target_path {
            if src.is_file() {
                let dst = Path::new(dst_str);
                if let Some(parent) = dst.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| map_perm(e, dst_str))?;
                }
                // Only remove backup AFTER restore copy succeeds!
                std::fs::copy(src, dst).map_err(|e| map_perm(e, dst_str))?;
                let _ = std::fs::remove_file(src);
            }
        }
    }
    // If an external installer overwrote original game files without a local backup, ask Steam to restore them cleanly
    if !manifest.modified_files.is_empty() && manifest.backups.is_empty() {
        if let Some(ref app_id) = manifest.steam_app_id {
            let trimmed = app_id.trim();
            if !trimmed.is_empty() && trimmed.bytes().all(|b| b.is_ascii_digit()) {
                let uri = format!("steam://validate/{trimmed}");
                let _ = crate::shell_open_target(&uri);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::tempdir;
    use zip::write::SimpleFileOptions;

    #[test]
    fn parses_arabic_catalog_with_utf8_bom() {
        let raw = "\u{FEFF}{\"schemaVersion\":1,\"updatedAt\":\"2026-12-30\",\"games\":[{\"id\":\"sh2\",\"name\":\"SILENT HILL 2\",\"steamAppId\":\"2124490\",\"translator\":\"Team AR\",\"version\":\"1.0\",\"downloadUrl\":\"https://example.com/sh2.zip\",\"installSubdir\":\"auto_ue_mods\",\"archiveType\":\"zip\"}]}";
        let cat = parse_arabic_catalog_json(raw).unwrap();
        assert_eq!(cat.games.len(), 1);
        assert_eq!(cat.games[0].id, "sh2");
        assert_eq!(cat.games[0].steam_app_id.as_deref(), Some("2124490"));
    }

    #[test]
    fn detects_ue_paks_mods_installs_backs_up_and_uninstalls_cleanly() {
        let tmp = tempdir().unwrap();
        let game_root = tmp.path().join("SilentHill2");
        let paks = game_root.join("SHProto").join("Content").join("Paks");
        std::fs::create_dir_all(&paks).unwrap();

        let mods = resolve_arabic_install_dir(&game_root, "auto_ue_mods", false).unwrap();
        assert_eq!(mods, paks.join("~mods"));

        // Plant an existing file inside ~mods to test backup & restore
        std::fs::create_dir_all(&mods).unwrap();
        std::fs::write(mods.join("arabic_p.pak"), b"OLD_MOD").unwrap();

        let zip_path = tmp.path().join("patch.zip");
        {
            let f = File::create(&zip_path).unwrap();
            let mut w = zip::ZipWriter::new(f);
            let opts = SimpleFileOptions::default();
            w.start_file("arabic_p.pak", opts).unwrap();
            w.write_all(b"NEW_ARABIC_PAK").unwrap();
            w.finish().unwrap();
        }

        let backups = tmp.path().join("backups");
        let manifest = install_arabic_patch_from_file(
            "sh2",
            "SILENT HILL 2",
            &game_root,
            &zip_path,
            "zip",
            "auto_ue_mods",
            "1.0",
            "Team AR",
            &backups,
        )
        .unwrap();
        assert_eq!(
            std::fs::read(mods.join("arabic_p.pak")).unwrap(),
            b"NEW_ARABIC_PAK"
        );

        uninstall_arabic_patch(&manifest).unwrap();
        assert_eq!(std::fs::read(mods.join("arabic_p.pak")).unwrap(), b"OLD_MOD");
    }

    #[test]
    fn blocks_arabic_patch_on_anticheat_game() {
        let tmp = tempdir().unwrap();
        let game_root = tmp.path().join("Apex Legends");
        std::fs::create_dir_all(&game_root).unwrap();
        let pak = tmp.path().join("ar.pak");
        std::fs::write(&pak, b"PAK").unwrap();

        let res = install_arabic_patch_from_file(
            "apex",
            "Apex Legends",
            &game_root,
            &pak,
            "pak",
            "",
            "1.0",
            "Team",
            &tmp.path().join("backups"),
        );
        assert!(matches!(res, Err(AppError::AntiCheatBlocked(_))));
    }

    #[test]
    fn installer_entry_requires_sha256_and_blocks_direct_extraction() {
        let tmp = tempdir().unwrap();
        let entry = ArabicPatchEntry {
            id: "sh2-installer".into(),
            name: "SILENT HILL 2".into(),
            steam_app_id: Some("2124490".into()),
            cover_url: None,
            translator: "IBRAHIM ALOBAIDI".into(),
            source_url: Some("https://ta3reebat.com/translations/silent-hill-2/".into()),
            version: "1.0.2".into(),
            notes: "".into(),
            download_url: "https://ta3reebat.net/Tarib_SilentHill2_Installer.zip".into(),
            sha256: None,
            install_subdir: "".into(),
            archive_type: "installer".into(),
            installer_exe: Some("Tarib_Installer.exe".into()),
            installer_exe_sha256: None,
        };

        // Must never extract an installer directly into a game folder
        let direct = install_arabic_patch_from_catalog(
            &entry,
            tmp.path(),
            &tmp.path().join("backups"),
            &tmp.path().join("cache"),
        );
        assert!(matches!(direct, Err(AppError::Validation(_))));

        // Must refuse to download/run without a valid 64-char SHA-256 hash
        let run_res = run_arabic_installer_from_catalog(&entry, None, &tmp.path().join("cache"));
        assert!(matches!(run_res, Err(AppError::Validation(_))));
    }

    #[test]
    fn resolves_staged_installer_exe_safely_and_scans_clean_temp_dir() {
        let tmp = tempdir().unwrap();
        let staged = tmp.path().join("staged");
        std::fs::create_dir_all(&staged).unwrap();
        std::fs::write(staged.join("Tarib_Installer.exe"), b"NOT_A_REAL_EXE_TEST").unwrap();

        let found = resolve_staged_installer_exe(&staged, Some("Tarib_Installer.exe")).unwrap();
        assert_eq!(found, staged.join("Tarib_Installer.exe"));

        // Reject traversal or non-exe targets
        assert!(resolve_staged_installer_exe(&staged, Some("../evil.exe")).is_err());
        assert!(resolve_staged_installer_exe(&staged, Some("script.bat")).is_err());

        // Real Windows Defender scan on clean staged folder
        if find_defender_cli().is_some() {
            assert_eq!(scan_path_with_defender(&staged).unwrap(), "clean");
        }
    }

    #[test]
    fn snapshot_diff_tracks_added_and_modified_files_and_uninstall_removes_added() {
        let tmp = tempdir().unwrap();
        let game_root = tmp.path().join("SILENT HILL 2");
        let paks = game_root.join("SHProto").join("Content").join("Paks");
        std::fs::create_dir_all(&paks).unwrap();
        let orig = paks.join("SHProto-Windows.pak");
        std::fs::write(&orig, b"ORIGINAL_GAME_PAK").unwrap();

        let before = snapshot_game_files(&game_root);

        // Simulate external installer adding a mod pak inside ~mods
        let mods = paks.join("~mods");
        std::fs::create_dir_all(&mods).unwrap();
        let added_pak = mods.join("Tarib_SH2_Arabic_P.pak");
        std::fs::write(&added_pak, b"ARABIC_PAK").unwrap();

        let after = snapshot_game_files(&game_root);
        let (added, modified) = diff_game_snapshots(&before, &after);
        assert_eq!(added.len(), 1);
        assert_eq!(PathBuf::from(&added[0]), added_pak);
        assert!(modified.is_empty());

        let manifest = ArabicPatchManifest {
            patch_key: "silent-hill-2".into(),
            game_name: "SILENT HILL 2".into(),
            game_root: game_root.to_string_lossy().to_string(),
            install_dir: game_root.to_string_lossy().to_string(),
            version: "1.0.2".into(),
            translator: "IBRAHIM ALOBAIDI".into(),
            installed_files: added,
            backups: Vec::new(),
            modified_files: modified,
            steam_app_id: Some("2124490".into()),
        };
        uninstall_arabic_patch(&manifest).unwrap();
        assert!(!added_pak.exists());
        assert!(!mods.exists());
        assert!(orig.exists());
    }
}
