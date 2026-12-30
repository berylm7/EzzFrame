use crate::analyzer::detect_anticheat_for_game;
use crate::models::{AppError, ArabicCatalog, ArabicPatchEntry, ArabicPatchManifest, BackupRecord};
use crate::packages::sha256_file;
use std::fs::File;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;
use walkdir::WalkDir;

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
    })
}

pub fn install_arabic_patch_from_catalog(
    entry: &ArabicPatchEntry,
    game_root: &Path,
    backups_dir: &Path,
    cache_dir: &Path,
) -> Result<ArabicPatchManifest, AppError> {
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

    let dl_name = entry
        .download_url
        .rsplit('/')
        .next()
        .filter(|s| !s.is_empty() && !s.contains('?'))
        .map(|s| s.to_string())
        .unwrap_or_else(|| format!("{}.{ext}", entry.id));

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
    for f in &manifest.installed_files {
        let p = Path::new(f);
        if p.is_file() {
            if let Err(e) = std::fs::remove_file(p) {
                if e.kind() == std::io::ErrorKind::PermissionDenied {
                    return Err(AppError::AccessDenied(f.clone()));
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
                    let _ = std::fs::create_dir_all(parent);
                }
                let _ = std::fs::copy(src, dst);
                let _ = std::fs::remove_file(src);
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
}
