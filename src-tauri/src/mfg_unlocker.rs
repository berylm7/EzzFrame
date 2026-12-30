use crate::analyzer::detect_anticheat_for_game;
use crate::installer::is_game_exe_running;
use crate::models::{
    AppError, BackupRecord, GameEntry, GraphicsApi, MfgUnlockerGameStatus, MfgUnlockerManifest,
    MfgUnlockerPackageInfo,
};
use crate::packages::{normalize_release_tag, sha256_file};
use serde::Deserialize;
use std::collections::HashMap;
use std::fs::File;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const MFG_UNLOCKER_LATEST_RELEASE_URL: &str =
    "https://api.github.com/repos/dashdogy/MFG-Unlocker/releases/latest";

pub const MFG_UNLOCKER_PROXIES: &[&str] = &[
    "version.dll",
    "winmm.dll",
    "dinput8.dll",
    "winhttp.dll",
    "dxgi.dll",
    "d3d12.dll",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MfgUnlockerReleaseAsset {
    pub tag: String,
    pub asset_name: String,
    pub download_url: String,
    pub sha256sums_url: Option<String>,
}

pub fn parse_mfg_unlocker_release_json(raw: &str) -> Result<MfgUnlockerReleaseAsset, AppError> {
    #[derive(Deserialize)]
    struct Asset {
        name: String,
        browser_download_url: String,
    }
    #[derive(Deserialize)]
    struct Release {
        tag_name: String,
        #[serde(default)]
        assets: Vec<Asset>,
    }

    let parsed: Release = serde_json::from_str(raw)?;
    let tag = normalize_release_tag(&parsed.tag_name);
    if tag.is_empty() {
        return Err(AppError::Validation(
            "Empty MFG Unlocker release tag from GitHub".into(),
        ));
    }
    let asset = parsed
        .assets
        .iter()
        .find(|a| {
            let low = a.name.to_ascii_lowercase();
            low.ends_with(".zip") && low.contains("mfgunlocker")
        })
        .or_else(|| {
            parsed
                .assets
                .iter()
                .find(|a| a.name.to_ascii_lowercase().ends_with(".zip"))
        })
        .ok_or_else(|| {
            AppError::Validation("Latest MFG Unlocker release has no .zip asset".into())
        })?;

    let sha256sums_url = parsed
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case("SHA256SUMS.txt"))
        .map(|a| a.browser_download_url.clone());

    Ok(MfgUnlockerReleaseAsset {
        tag,
        asset_name: asset.name.clone(),
        download_url: asset.browser_download_url.clone(),
        sha256sums_url,
    })
}

/// Parses standard `sha256sum` output (`<64-hex>  <filename>`) into lowercase filename -> UPPERCASE hash.
pub fn parse_sha256sums(raw: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for line in raw.lines() {
        let trimmed = line.trim().trim_start_matches('\u{feff}');
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut parts = trimmed.splitn(2, char::is_whitespace);
        let Some(hash_raw) = parts.next() else {
            continue;
        };
        let Some(name_raw) = parts.next() else {
            continue;
        };
        let hash = hash_raw.trim().to_ascii_uppercase();
        if hash.len() != 64 || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
            continue;
        }
        let clean_name = name_raw
            .trim()
            .trim_start_matches('*')
            .replace('\\', "/");
        if clean_name.is_empty() {
            continue;
        }
        map.insert(clean_name.to_ascii_lowercase(), hash.clone());
        if let Some(leaf) = clean_name.rsplit('/').next() {
            if !leaf.is_empty() {
                map.entry(leaf.to_ascii_lowercase()).or_insert(hash);
            }
        }
    }
    map
}

pub fn fetch_latest_mfg_unlocker_release() -> Result<MfgUnlockerReleaseAsset, AppError> {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(15))
        .build();
    let body = agent
        .get(MFG_UNLOCKER_LATEST_RELEASE_URL)
        .set("User-Agent", "FrameShift/1.3")
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| AppError::Validation(format!("MFG Unlocker GitHub API failed: {e}")))?
        .into_string()
        .map_err(|e| AppError::Validation(format!("Failed reading MFG Unlocker release: {e}")))?;
    parse_mfg_unlocker_release_json(&body)
}

pub fn fetch_sha256sums(url: &str) -> Result<HashMap<String, String>, AppError> {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(15))
        .build();
    let body = agent
        .get(url)
        .set("User-Agent", "FrameShift/1.3")
        .call()
        .map_err(|e| AppError::Validation(format!("Failed downloading SHA256SUMS.txt: {e}")))?
        .into_string()
        .map_err(|e| AppError::Validation(format!("Failed reading SHA256SUMS.txt: {e}")))?;
    Ok(parse_sha256sums(&body))
}

pub fn download_mfg_unlocker_archive(url: &str, dest_path: &Path) -> Result<(), AppError> {
    if !url.trim().starts_with("https://") {
        return Err(AppError::Validation(
            "MFG Unlocker download URL must use https://".into(),
        ));
    }
    if let Some(parent) = dest_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = dest_path.with_extension("part");
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(300))
        .build();
    let resp = agent
        .get(url)
        .set("User-Agent", "FrameShift/1.3")
        .call()
        .map_err(|e| AppError::Validation(format!("MFG Unlocker download failed: {e}")))?;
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

fn safe_rel_entry(raw: &str) -> Result<PathBuf, AppError> {
    let norm = raw.replace('\\', "/");
    if norm.starts_with('/') || norm.contains(':') {
        return Err(AppError::Validation(format!(
            "Unsafe path in MFG Unlocker archive: {raw}"
        )));
    }
    let mut out = PathBuf::new();
    for comp in Path::new(&norm).components() {
        match comp {
            Component::Normal(p) => out.push(p),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(AppError::Validation(format!(
                    "Path traversal detected in MFG Unlocker archive: {raw}"
                )));
            }
        }
    }
    Ok(out)
}

pub fn extract_mfg_unlocker_archive(
    archive_path: &Path,
    storage_root: &Path,
    version: &str,
    expected_hashes: Option<&HashMap<String, String>>,
) -> Result<MfgUnlockerPackageInfo, AppError> {
    // 1. Verify archive SHA-256 if present in SHA256SUMS.txt
    if let Some(hashes) = expected_hashes {
        if let Some(zip_name) = archive_path.file_name().and_then(|s| s.to_str()) {
            if let Some(expected) = hashes.get(&zip_name.to_ascii_lowercase()) {
                let actual = sha256_file(archive_path)?;
                if !actual.eq_ignore_ascii_case(expected) {
                    return Err(AppError::Validation(format!(
                        "MFG Unlocker archive SHA-256 mismatch (expected {expected}, got {actual})"
                    )));
                }
            }
        }
    }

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
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let staging_dir = storage_root.join(format!("{clean_ver}-{ts}"));
    std::fs::create_dir_all(&staging_dir)?;

    let extract_res: Result<(), AppError> = (|| {
        let f = File::open(archive_path)?;
        let mut archive = zip::ZipArchive::new(f)?;
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i)?;
            let rel = safe_rel_entry(entry.name())?;
            if rel.as_os_str().is_empty() {
                continue;
            }
            let out_path = staging_dir.join(rel);
            if entry.is_dir() {
                std::fs::create_dir_all(&out_path)?;
            } else {
                if let Some(parent) = out_path.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                let mut out_file = File::create(&out_path)?;
                std::io::copy(&mut entry, &mut out_file)?;
            }
        }
        Ok(())
    })();

    if let Err(e) = extract_res {
        let _ = std::fs::remove_dir_all(&staging_dir);
        return Err(e);
    }

    // Locate MFGUnlocker.dll (root or nested directory)
    let dll_path = if staging_dir.join("MFGUnlocker.dll").is_file() {
        Some(staging_dir.join("MFGUnlocker.dll"))
    } else {
        walkdir::WalkDir::new(&staging_dir)
            .max_depth(3)
            .into_iter()
            .flatten()
            .find(|e| {
                e.file_type().is_file()
                    && e.file_name()
                        .to_string_lossy()
                        .eq_ignore_ascii_case("MFGUnlocker.dll")
            })
            .map(|e| e.into_path())
    };

    let Some(dll_file) = dll_path else {
        let _ = std::fs::remove_dir_all(&staging_dir);
        return Err(AppError::Validation(
            "Invalid MFG Unlocker archive: missing MFGUnlocker.dll".into(),
        ));
    };

    // 2. Verify extracted MFGUnlocker.dll SHA-256 if present in SHA256SUMS.txt
    let actual_dll_hash = sha256_file(&dll_file)?;
    if let Some(hashes) = expected_hashes {
        if let Some(expected) = hashes.get("mfgunlocker.dll") {
            if !actual_dll_hash.eq_ignore_ascii_case(expected) {
                let _ = std::fs::remove_dir_all(&staging_dir);
                return Err(AppError::Validation(format!(
                    "MFGUnlocker.dll SHA-256 mismatch (expected {expected}, got {actual_dll_hash})"
                )));
            }
        }
    }

    Ok(MfgUnlockerPackageInfo {
        version: version.to_string(),
        dll_path: dll_file.to_string_lossy().to_string(),
        sha256: actual_dll_hash,
        downloaded_at: ts.to_string(),
    })
}

pub fn recommend_mfg_unlocker_proxy(
    exe_dir: &Path,
    graphics_api: GraphicsApi,
    active_proxy: Option<&str>,
) -> String {
    let order: &[&str] = if graphics_api == GraphicsApi::VulkanOnly {
        &["version.dll", "winmm.dll", "dinput8.dll", "winhttp.dll"]
    } else {
        MFG_UNLOCKER_PROXIES
    };

    for &candidate in order {
        if let Some(active) = active_proxy {
            if active.eq_ignore_ascii_case(candidate) {
                return candidate.to_string();
            }
        }
        if !exe_dir.join(candidate).exists() {
            return candidate.to_string();
        }
    }
    order[0].to_string()
}

pub fn install_mfg_unlocker(
    game: &GameEntry,
    pkg: &MfgUnlockerPackageInfo,
    proxy_name: &str,
    backups_dir: &Path,
    existing_manifest: Option<&MfgUnlockerManifest>,
) -> Result<MfgUnlockerManifest, AppError> {
    // Hard Anti-Cheat protection
    let ac = detect_anticheat_for_game(
        &game.name,
        Path::new(&game.root_dir),
        Path::new(&game.exe_path),
    );
    if ac.detected {
        return Err(AppError::AntiCheatBlocked(ac.names.join(", ")));
    }
    if is_game_exe_running(Path::new(&game.exe_path)) {
        return Err(AppError::GameRunning(game.exe_path.clone()));
    }

    let proxy = proxy_name.trim();
    if !MFG_UNLOCKER_PROXIES
        .iter()
        .any(|p| p.eq_ignore_ascii_case(proxy))
    {
        return Err(AppError::Validation(format!(
            "Unsupported MFG Unlocker proxy filename: {proxy}"
        )));
    }

    let src_dll = Path::new(&pkg.dll_path);
    if !src_dll.is_file() {
        return Err(AppError::NotFound(
            "MFGUnlocker.dll missing from cached package".into(),
        ));
    }

    let exe_dir = Path::new(&game.exe_path)
        .parent()
        .ok_or_else(|| AppError::Validation("Invalid game EXE path".into()))?;

    // If previously installed (e.g. under another proxy), uninstall cleanly first
    if let Some(prev) = existing_manifest {
        let _ = uninstall_mfg_unlocker(prev, Path::new(&game.exe_path));
    }

    let game_backup_dir = backups_dir.join(&game.id).join("mfg_unlocker");
    std::fs::create_dir_all(&game_backup_dir)?;

    let mut backups: Vec<BackupRecord> = Vec::new();
    let target = exe_dir.join(proxy);
    if target.is_file() {
        let bak = game_backup_dir.join(format!("{proxy}.bak"));
        if !bak.exists() {
            std::fs::copy(&target, &bak)?;
        }
        backups.push(BackupRecord {
            filename: proxy.to_string(),
            backup_path: bak.to_string_lossy().to_string(),
            target_path: Some(target.to_string_lossy().to_string()),
        });
    }

    if let Err(e) = std::fs::copy(src_dll, &target) {
        if e.kind() == std::io::ErrorKind::PermissionDenied {
            return Err(AppError::AccessDenied(exe_dir.to_string_lossy().to_string()));
        }
        return Err(AppError::Io(e));
    }

    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs().to_string())
        .unwrap_or_default();

    Ok(MfgUnlockerManifest {
        game_id: game.id.clone(),
        version: pkg.version.clone(),
        exe_dir: exe_dir.to_string_lossy().to_string(),
        proxy_name: proxy.to_string(),
        installed_at: ts,
        backups,
    })
}

pub fn uninstall_mfg_unlocker(
    manifest: &MfgUnlockerManifest,
    exe_path: &Path,
) -> Result<(), AppError> {
    if is_game_exe_running(exe_path) {
        return Err(AppError::GameRunning(exe_path.to_string_lossy().to_string()));
    }
    let exe_dir = Path::new(&manifest.exe_dir);
    let installed_dll = exe_dir.join(&manifest.proxy_name);
    if installed_dll.is_file() {
        if let Err(e) = std::fs::remove_file(&installed_dll) {
            if e.kind() == std::io::ErrorKind::PermissionDenied {
                return Err(AppError::AccessDenied(exe_dir.to_string_lossy().to_string()));
            }
            return Err(AppError::Io(e));
        }
    }

    // Remove MFG-Unlocker runtime config/log folder beside the EXE if created
    let runtime_dir = exe_dir.join("MFG-Unlocker");
    if runtime_dir.is_dir() {
        let _ = std::fs::remove_dir_all(&runtime_dir);
    }

    // Restore any original file backed up before installation
    for bak in &manifest.backups {
        let src = Path::new(&bak.backup_path);
        let dst = bak
            .target_path
            .as_deref()
            .map(PathBuf::from)
            .unwrap_or_else(|| exe_dir.join(&bak.filename));
        if src.is_file() {
            std::fs::copy(src, &dst).map_err(|e| {
                if e.kind() == std::io::ErrorKind::PermissionDenied {
                    AppError::AccessDenied(exe_dir.to_string_lossy().to_string())
                } else {
                    AppError::Io(e)
                }
            })?;
            let _ = std::fs::remove_file(src);
        }
    }

    Ok(())
}

pub fn build_mfg_unlocker_status(
    game: &GameEntry,
    graphics_api: GraphicsApi,
    pkg: Option<&MfgUnlockerPackageInfo>,
    manifest: Option<&MfgUnlockerManifest>,
) -> MfgUnlockerGameStatus {
    let exe_dir = Path::new(&game.exe_path)
        .parent()
        .unwrap_or_else(|| Path::new(&game.root_dir));

    let active_manifest = manifest.filter(|m| {
        Path::new(&m.exe_dir)
            .join(&m.proxy_name)
            .is_file()
    });

    let active_proxy = active_manifest.map(|m| m.proxy_name.clone());
    let recommended_proxy =
        recommend_mfg_unlocker_proxy(exe_dir, graphics_api, active_proxy.as_deref());

    let package_ready = pkg
        .map(|p| Path::new(&p.dll_path).is_file())
        .unwrap_or(false);

    MfgUnlockerGameStatus {
        installed: active_manifest.is_some(),
        installed_version: active_manifest.map(|m| m.version.clone()),
        active_proxy,
        recommended_proxy,
        available_proxies: MFG_UNLOCKER_PROXIES
            .iter()
            .map(|s| (*s).to_string())
            .collect(),
        package_version: pkg.map(|p| p.version.clone()),
        package_ready,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{AntiCheatStatus, GameSource};
    use std::io::Write;
    use tempfile::tempdir;
    use zip::write::SimpleFileOptions;

    fn sample_game(root: &Path, exe: &Path, name: &str) -> GameEntry {
        GameEntry {
            id: "test-game".into(),
            name: name.into(),
            source: GameSource::Manual,
            root_dir: root.to_string_lossy().to_string(),
            exe_path: exe.to_string_lossy().to_string(),
            candidate_exes: vec![exe.to_string_lossy().to_string()],
            steam_app_id: None,
            anticheat: AntiCheatStatus::default(),
        }
    }

    #[test]
    fn parses_mfg_unlocker_release_and_sha256sums() {
        let json = r#"{
            "tag_name": "v1.8.2",
            "assets": [
                {"name": "MFGUnlocker-v1.8.2.zip", "browser_download_url": "https://example.com/MFGUnlocker-v1.8.2.zip"},
                {"name": "SHA256SUMS.txt", "browser_download_url": "https://example.com/SHA256SUMS.txt"}
            ]
        }"#;
        let rel = parse_mfg_unlocker_release_json(json).unwrap();
        assert_eq!(rel.tag, "1.8.2");
        assert_eq!(rel.asset_name, "MFGUnlocker-v1.8.2.zip");
        assert_eq!(
            rel.sha256sums_url.as_deref(),
            Some("https://example.com/SHA256SUMS.txt")
        );

        let sums = format!(
            "{}  MFGUnlocker-v1.8.2.zip\n{}  MFGUnlocker.dll\n",
            "a".repeat(64),
            "b".repeat(64)
        );
        let map = parse_sha256sums(&sums);
        assert_eq!(
            map.get("mfgunlocker-v1.8.2.zip").map(String::as_str),
            Some("A".repeat(64).as_str())
        );
        assert_eq!(
            map.get("mfgunlocker.dll").map(String::as_str),
            Some("B".repeat(64).as_str())
        );
    }

    #[test]
    fn extracts_verifies_sha256_and_rejects_mismatch() {
        let tmp = tempdir().unwrap();
        let zip_path = tmp.path().join("MFGUnlocker-v1.8.2.zip");
        {
            let f = File::create(&zip_path).unwrap();
            let mut w = zip::ZipWriter::new(f);
            w.start_file("MFGUnlocker.dll", SimpleFileOptions::default())
                .unwrap();
            w.write_all(b"MZ-fake-mfg-unlocker-dll").unwrap();
            w.finish().unwrap();
        }
        let zip_hash = sha256_file(&zip_path).unwrap();
        let mut good_hashes = HashMap::new();
        good_hashes.insert("mfgunlocker-v1.8.2.zip".into(), zip_hash);

        let storage = tmp.path().join("storage");
        let pkg =
            extract_mfg_unlocker_archive(&zip_path, &storage, "1.8.2", Some(&good_hashes)).unwrap();
        assert_eq!(pkg.version, "1.8.2");
        assert!(Path::new(&pkg.dll_path).is_file());

        let mut bad_hashes = HashMap::new();
        bad_hashes.insert("mfgunlocker.dll".into(), "0".repeat(64));
        let err = extract_mfg_unlocker_archive(&zip_path, &storage, "1.8.2", Some(&bad_hashes));
        assert!(err.is_err());
    }

    #[test]
    fn installs_switches_proxy_and_uninstalls_cleanly_restoring_backup() {
        let tmp = tempdir().unwrap();
        let game_dir = tmp.path().join("PhantomBladeZero");
        std::fs::create_dir_all(&game_dir).unwrap();
        let exe = game_dir.join("PBZero.exe");
        std::fs::write(&exe, b"MZ").unwrap();

        // Pre-existing original file at winmm.dll to verify backup/restore
        let orig_winmm = game_dir.join("winmm.dll");
        std::fs::write(&orig_winmm, b"ORIGINAL-WINMM").unwrap();

        let pkg_dll = tmp.path().join("MFGUnlocker.dll");
        std::fs::write(&pkg_dll, b"MFG-UNLOCKER-BINARY").unwrap();
        let pkg = MfgUnlockerPackageInfo {
            version: "1.8.2".into(),
            dll_path: pkg_dll.to_string_lossy().to_string(),
            sha256: sha256_file(&pkg_dll).unwrap(),
            downloaded_at: "0".into(),
        };

        let game = sample_game(&game_dir, &exe, "Phantom Blade Zero");
        let backups = tmp.path().join("backups");

        // Recommended skips existing winmm.dll and picks version.dll
        assert_eq!(
            recommend_mfg_unlocker_proxy(&game_dir, GraphicsApi::D3d12, None),
            "version.dll"
        );

        // Install on version.dll
        let m1 = install_mfg_unlocker(&game, &pkg, "version.dll", &backups, None).unwrap();
        assert_eq!(std::fs::read(game_dir.join("version.dll")).unwrap(), b"MFG-UNLOCKER-BINARY");

        // Switch to winmm.dll -> version.dll removed, original winmm.dll backed up
        let m2 = install_mfg_unlocker(&game, &pkg, "winmm.dll", &backups, Some(&m1)).unwrap();
        assert!(!game_dir.join("version.dll").exists());
        assert_eq!(std::fs::read(&orig_winmm).unwrap(), b"MFG-UNLOCKER-BINARY");

        // Simulate runtime folder creation
        std::fs::create_dir_all(game_dir.join("MFG-Unlocker")).unwrap();
        std::fs::write(game_dir.join("MFG-Unlocker").join("RTXMFG.log"), b"ok").unwrap();

        // Uninstall restores original winmm.dll and removes MFG-Unlocker folder
        uninstall_mfg_unlocker(&m2, &exe).unwrap();
        assert_eq!(std::fs::read(&orig_winmm).unwrap(), b"ORIGINAL-WINMM");
        assert!(!game_dir.join("MFG-Unlocker").exists());
    }

    #[test]
    fn blocks_install_on_anticheat_game() {
        let tmp = tempdir().unwrap();
        let game_dir = tmp.path().join("OnlineGame");
        std::fs::create_dir_all(game_dir.join("EasyAntiCheat")).unwrap();
        let exe = game_dir.join("Game.exe");
        std::fs::write(&exe, b"MZ").unwrap();

        let pkg_dll = tmp.path().join("MFGUnlocker.dll");
        std::fs::write(&pkg_dll, b"MFG").unwrap();
        let pkg = MfgUnlockerPackageInfo {
            version: "1.8.2".into(),
            dll_path: pkg_dll.to_string_lossy().to_string(),
            sha256: sha256_file(&pkg_dll).unwrap(),
            downloaded_at: "0".into(),
        };

        let game = sample_game(&game_dir, &exe, "Online Game");
        let res = install_mfg_unlocker(&game, &pkg, "version.dll", &tmp.path().join("bak"), None);
        assert!(matches!(res, Err(AppError::AntiCheatBlocked(_))));
    }
}
