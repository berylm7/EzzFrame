use crate::analyzer::detect_anticheat_for_game;
use crate::installer::is_game_exe_running;
use crate::models::{
    AppError, BackupRecord, DownloadProgressEvent, ResolvedSavePath, SaveFileCatalog,
    SaveFileEntry, SaveFileManifest,
};
use crate::packages::sha256_file;
use crate::scanner::find_steam_install_roots;
use md5::{Digest, Md5};
use std::collections::HashSet;
use std::fs::File;
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use walkdir::WalkDir;
use winreg::enums::HKEY_CURRENT_USER;
use winreg::RegKey;
use zip::write::SimpleFileOptions;

pub const SAVE_CATALOG_URL: &str =
    "https://raw.githubusercontent.com/berylm7/SaveFile/main/manifest.json";

/// Maximum total size (in bytes) when auto-backing up or exporting a save folder (250 MB).
const MAX_BACKUP_TOTAL_BYTES: u64 = 250 * 1024 * 1024;
const MAX_BACKUP_FILES: usize = 4000;

/// Base offset for standard Steam individual 64-bit SteamIDs (0x0110000100000000).
const STEAM_ID64_BASE: u64 = 76_561_197_960_265_728;

/// Executable / script extensions rejected inside save archives for safety.
const FORBIDDEN_SAVE_EXTENSIONS: &[&str] = &[
    "exe", "dll", "bat", "cmd", "ps1", "vbs", "js", "msi", "scr", "com", "pif", "hta",
];

#[derive(Debug, Clone, Default)]
pub struct SaveInstallOptions {
    pub clean_before_extract: bool,
    pub expected_files: Vec<String>,
    pub rebind_steam_id: Option<String>,
}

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
        let (body, _) = crate::http::get_text_with_retry(SAVE_CATALOG_URL, &[], 2)
            .map_err(|e| AppError::Validation(format!("Failed fetching save catalog: {e}")))?;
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

fn find_all_steam_userdata_dirs(steam_app_id: Option<&str>) -> Vec<PathBuf> {
    let roots = find_steam_install_roots();
    let app_id = steam_app_id
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()));

    let mut ranked: Vec<(bool, SystemTime, PathBuf)> = Vec::new();
    let mut seen = HashSet::new();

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
            // Steam userdata account folders are numeric SteamID3 (skip "0" / anonymous)
            if name == "0" || name.is_empty() || !name.bytes().all(|b| b.is_ascii_digit()) {
                continue;
            }
            let key = normalize_dir_key(&path);
            if !seen.insert(key) {
                continue;
            }
            let modified = entry
                .metadata()
                .and_then(|m| m.modified())
                .unwrap_or(UNIX_EPOCH);

            let (has_app, sort_time) = if let Some(aid) = app_id {
                let app_dir = path.join(aid);
                if app_dir.is_dir() {
                    let app_mod = std::fs::metadata(&app_dir)
                        .and_then(|m| m.modified())
                        .unwrap_or(modified);
                    (true, app_mod)
                } else {
                    (false, modified)
                }
            } else {
                (false, modified)
            };

            ranked.push((has_app, sort_time, path));
        }
    }

    ranked.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    ranked.into_iter().map(|(_, _, p)| p).collect()
}

fn find_active_steam_userdata_dir(steam_app_id: Option<&str>) -> Option<PathBuf> {
    find_all_steam_userdata_dirs(steam_app_id).into_iter().next()
}

fn resolve_wildcard_segments(parent: &Path) -> Vec<PathBuf> {
    let entries = match std::fs::read_dir(parent) {
        Ok(e) => e,
        Err(_) => return Vec::new(),
    };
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

    // Prefer numeric user-ID folders (common for SteamID64 / EOS IDs), then most recently modified
    subdirs.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    subdirs.into_iter().map(|(_, _, p)| p).collect()
}

/// Resolves a catalog `save_path` template (with safe Windows / Steam placeholders and optional `*`)
/// into a concrete local directory path plus all discovered candidate directories.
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
            candidate_dirs: Vec::new(),
        });
    }

    let norm = trimmed.replace('/', "\\");
    let parts: Vec<&str> = norm.split('\\').filter(|s| !s.is_empty()).collect();
    if parts.is_empty() {
        return Ok(ResolvedSavePath {
            resolved_dir: None,
            exists: false,
            candidate_dirs: Vec::new(),
        });
    }

    let first_upper = parts[0].to_ascii_uppercase();
    let bases: Vec<PathBuf> = match first_upper.as_str() {
        "%LOCALAPPDATA%" => std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .into_iter()
            .collect(),
        "%APPDATA%" => std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .into_iter()
            .collect(),
        "%USERPROFILE%" => std::env::var_os("USERPROFILE")
            .map(PathBuf::from)
            .into_iter()
            .collect(),
        "%DOCUMENTS%" => get_documents_dir().into_iter().collect(),
        "%SAVED_GAMES%" => std::env::var_os("USERPROFILE")
            .map(PathBuf::from)
            .map(|h| h.join("Saved Games"))
            .into_iter()
            .collect(),
        "%PUBLIC_DOCUMENTS%" => vec![PathBuf::from(r"C:\Users\Public\Documents")],
        "%PROGRAMDATA%" => std::env::var_os("PROGRAMDATA")
            .map(PathBuf::from)
            .or_else(|| Some(PathBuf::from(r"C:\ProgramData")))
            .into_iter()
            .collect(),
        "%STEAM_USERDATA%" => find_all_steam_userdata_dirs(steam_app_id),
        "%STEAM_REMOTE%" => {
            let app_id = steam_app_id
                .map(str::trim)
                .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()));
            match app_id {
                Some(id) => find_all_steam_userdata_dirs(Some(id))
                    .into_iter()
                    .map(|ud| ud.join(id).join("remote"))
                    .collect(),
                None => Vec::new(),
            }
        }
        "%GAME_DIR%" => detected_game_root
            .map(Path::to_path_buf)
            .into_iter()
            .collect(),
        _ => {
            return Err(AppError::Validation(format!(
                "Unsupported save path root token: {}",
                parts[0]
            )));
        }
    };

    if bases.is_empty() {
        return Ok(ResolvedSavePath {
            resolved_dir: None,
            exists: false,
            candidate_dirs: Vec::new(),
        });
    }

    let mut current_paths = bases;

    for seg in &parts[1..] {
        if *seg == ".." || *seg == "." || seg.contains(':') {
            return Err(AppError::Validation(format!(
                "Unsafe path segment in save path template: {seg}"
            )));
        }
        if *seg == "*" {
            let mut next_paths = Vec::new();
            for cur in current_paths {
                next_paths.extend(resolve_wildcard_segments(&cur));
            }
            if next_paths.is_empty() {
                return Ok(ResolvedSavePath {
                    resolved_dir: None,
                    exists: false,
                    candidate_dirs: Vec::new(),
                });
            }
            current_paths = next_paths;
        } else {
            for cur in &mut current_paths {
                cur.push(seg);
            }
        }
    }

    let mut valid_existing: Vec<PathBuf> = Vec::new();
    let mut valid_missing: Vec<PathBuf> = Vec::new();
    let mut seen = HashSet::new();

    for p in current_paths {
        validate_save_target_dir(&p)?;
        let key = normalize_dir_key(&p);
        if !seen.insert(key) {
            continue;
        }
        if p.is_dir() {
            valid_existing.push(p);
        } else {
            valid_missing.push(p);
        }
    }

    let mut ordered = valid_existing;
    ordered.extend(valid_missing);

    let Some(primary) = ordered.first().cloned() else {
        return Ok(ResolvedSavePath {
            resolved_dir: None,
            exists: false,
            candidate_dirs: Vec::new(),
        });
    };

    let exists = primary.is_dir();
    let candidate_dirs: Vec<String> = ordered
        .into_iter()
        .map(|p| p.to_string_lossy().to_string())
        .collect();

    Ok(ResolvedSavePath {
        resolved_dir: Some(primary.to_string_lossy().to_string()),
        exists,
        candidate_dirs,
    })
}

fn now_epoch_string() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs().to_string())
        .unwrap_or_else(|_| "0".into())
}

fn is_valid_steam_id64(val: u64) -> bool {
    (val >> 32) == 0x0110_0001 && (val & 0xFFFF_FFFF) > 0
}

#[derive(Debug, Clone, Copy)]
struct Bnd4Entry {
    offset: usize,
    size: usize,
}

fn parse_bnd4_entries(data: &[u8]) -> Option<Vec<Bnd4Entry>> {
    if data.len() < 0x40 || &data[0..4] != b"BND4" {
        return None;
    }
    let file_count = u32::from_le_bytes(data[0x0C..0x10].try_into().ok()?) as usize;
    let entry_header_size = u64::from_le_bytes(data[0x20..0x28].try_into().ok()?) as usize;
    if file_count == 0 || file_count > 64 || !(24..=64).contains(&entry_header_size) {
        return None;
    }
    let mut entries = Vec::with_capacity(file_count);
    for i in 0..file_count {
        let eh = 0x40usize.checked_add(i.checked_mul(entry_header_size)?)?;
        if eh + 0x18 > data.len() {
            return None;
        }
        let size = u64::from_le_bytes(data[eh + 0x08..eh + 0x10].try_into().ok()?) as usize;
        let offset = u32::from_le_bytes(data[eh + 0x10..eh + 0x14].try_into().ok()?) as usize;
        if size < 16 {
            return None;
        }
        let end = offset.checked_add(size)?;
        if end > data.len() {
            return None;
        }
        entries.push(Bnd4Entry { offset, size });
    }
    Some(entries)
}

fn verify_bnd4_md5s(data: &[u8], entries: &[Bnd4Entry]) -> bool {
    for e in entries {
        let stored = &data[e.offset..e.offset + 16];
        let digest = Md5::digest(&data[e.offset + 16..e.offset + e.size]);
        if stored != digest.as_slice() {
            return false;
        }
    }
    true
}

fn contains_bytes_8(haystack: &[u8], needle: &[u8; 8]) -> bool {
    if haystack.len() < 8 {
        return false;
    }
    haystack.windows(8).any(|w| w == needle)
}

/// Extracts the embedded plaintext SteamID64 from an unencrypted FromSoftware BND4 `.sl2`
/// save (Sekiro `S0000.sl2` at Entry[10]+0x34, or Elden Ring `ER0000.sl2` at Entry[10]+0x14).
/// Returns `None` for AES-encrypted `.sl2` files (such as Dark Souls III / Remastered).
fn extract_fromsoft_sl2_steam_id(data: &[u8], entries: &[Bnd4Entry]) -> Option<u64> {
    let sys_entry = entries.get(10)?;
    // Canonical SteamID64 offsets inside USER_DATA010:
    //   0x34 -> Sekiro (16-byte MD5 + 0x24)
    //   0x14 -> Elden Ring (16-byte MD5 + 0x04)
    let candidate_offsets = [0x34usize, 0x14usize];

    // Pass 1: Look for a standard SteamID64 (0x01100001_XXXXXXXX)
    for &rel_off in &candidate_offsets {
        if rel_off + 8 <= sys_entry.size {
            let abs = sys_entry.offset + rel_off;
            let val = u64::from_le_bytes(data[abs..abs + 8].try_into().ok()?);
            if is_valid_steam_id64(val) {
                return Some(val);
            }
        }
    }

    // Pass 2: Support offline/emulator non-standard numeric IDs ONLY when the exact 8-byte ID
    // also appears inside at least one character slot (Entry 0..10), proving unencrypted layout.
    for &rel_off in &candidate_offsets {
        if rel_off + 8 <= sys_entry.size {
            let abs = sys_entry.offset + rel_off;
            let val = u64::from_le_bytes(data[abs..abs + 8].try_into().ok()?);
            if val > 0 && val < 0x0200_0000_0000_0000 {
                let needle = val.to_le_bytes();
                let confirmed_in_slot = entries.iter().take(10).any(|slot| {
                    contains_bytes_8(&data[slot.offset + 16..slot.offset + slot.size], &needle)
                });
                if confirmed_in_slot {
                    return Some(val);
                }
            }
        }
    }

    None
}

/// Re-signs an unencrypted FromSoftware BND4 `.sl2` buffer in-place to `target_steam_id`
/// and recalculates MD5 checksums for every modified BND4 entry.
/// Returns `Ok(Some(target_steam_id))` if the file was recognized (rebound or already bound),
/// or `Ok(None)` if the file is not an unencrypted FromSoftware `.sl2` (leaving bytes untouched).
pub fn rebind_fromsoft_sl2_bytes(
    data: &mut [u8],
    target_steam_id: u64,
) -> Result<Option<u64>, AppError> {
    if target_steam_id == 0 {
        return Ok(None);
    }
    let Some(entries) = parse_bnd4_entries(data) else {
        return Ok(None);
    };
    if !verify_bnd4_md5s(data, &entries) {
        return Ok(None);
    }
    let Some(old_steam_id) = extract_fromsoft_sl2_steam_id(data, &entries) else {
        return Ok(None);
    };
    if old_steam_id == target_steam_id {
        return Ok(Some(target_steam_id));
    }

    let old_bytes = old_steam_id.to_le_bytes();
    let new_bytes = target_steam_id.to_le_bytes();

    for e in &entries {
        let payload = &mut data[e.offset + 16..e.offset + e.size];
        let mut modified = false;
        let mut i = 0;
        while i + 8 <= payload.len() {
            if payload[i..i + 8] == old_bytes {
                payload[i..i + 8].copy_from_slice(&new_bytes);
                modified = true;
                i += 8;
            } else {
                i += 1;
            }
        }
        if modified {
            let digest = Md5::digest(&data[e.offset + 16..e.offset + e.size]);
            data[e.offset..e.offset + 16].copy_from_slice(digest.as_slice());
        }
    }

    if !verify_bnd4_md5s(data, &entries) {
        return Err(AppError::Validation(
            "Internal checksum verification failed after re-signing FromSoftware save.".into(),
        ));
    }

    Ok(Some(target_steam_id))
}

fn read_existing_sl2_steam_id(target_dir: &Path) -> Option<u64> {
    let entries = std::fs::read_dir(target_dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let is_sl2 = path
            .extension()
            .and_then(|s| s.to_str())
            .map(|s| s.eq_ignore_ascii_case("sl2"))
            .unwrap_or(false);
        if !is_sl2 {
            continue;
        }
        if let Ok(data) = std::fs::read(&path) {
            if let Some(bnd_entries) = parse_bnd4_entries(&data) {
                if verify_bnd4_md5s(&data, &bnd_entries) {
                    if let Some(id) = extract_fromsoft_sl2_steam_id(&data, &bnd_entries) {
                        return Some(id);
                    }
                }
            }
        }
    }
    None
}

fn detect_target_steam_id(
    target_dir: &Path,
    existing_sl2_steam_id: Option<u64>,
    steam_app_id: Option<&str>,
) -> Option<u64> {
    // 1. Ground truth: SteamID embedded in the player's own pre-existing .sl2 in target_dir
    if let Some(id) = existing_sl2_steam_id {
        return Some(id);
    }

    // 2. Folder name of target_dir (e.g., %APPDATA%\Sekiro\76561198012345678)
    if let Some(folder_name) = target_dir.file_name().and_then(|s| s.to_str()) {
        if !folder_name.is_empty() && folder_name.bytes().all(|b| b.is_ascii_digit()) {
            if let Ok(val) = folder_name.parse::<u64>() {
                if is_valid_steam_id64(val) {
                    return Some(val);
                }
                // Accept non-standard numeric folder IDs (e.g. offline emulators) inside known FromSoft dirs
                let parent_low = target_dir
                    .parent()
                    .and_then(|p| p.file_name())
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if val > 0 && (parent_low == "sekiro" || parent_low == "eldenring") {
                    return Some(val);
                }
            }
        }
    }

    // 3. Fallback: active Steam userdata folder (SteamID3 -> SteamID64)
    if let Some(ud) = find_active_steam_userdata_dir(steam_app_id) {
        if let Some(id3_str) = ud.file_name().and_then(|s| s.to_str()) {
            if let Ok(id3) = id3_str.parse::<u64>() {
                if id3 > 0 && id3 <= u32::MAX as u64 {
                    return Some(STEAM_ID64_BASE + id3);
                }
            }
        }
    }

    None
}

fn rebind_fromsoft_sl2_file(path: &Path, target_steam_id: u64) -> Result<Option<u64>, AppError> {
    let mut data = std::fs::read(path)?;
    match rebind_fromsoft_sl2_bytes(&mut data, target_steam_id)? {
        Some(bound_id) => {
            let tmp = path.with_extension("sl2.part");
            std::fs::write(&tmp, &data)?;
            crate::http::replace_file_atomic(&tmp, path)?;
            Ok(Some(bound_id))
        }
        None => Ok(None),
    }
}

fn check_forbidden_save_extension(rel: &Path) -> Result<(), AppError> {
    if let Some(ext) = rel.extension().and_then(|s| s.to_str()) {
        let low = ext.to_ascii_lowercase();
        if FORBIDDEN_SAVE_EXTENSIONS.contains(&low.as_str()) {
            return Err(AppError::Validation(format!(
                "Refusing to install executable or script file inside save archive: {}",
                rel.display()
            )));
        }
    }
    Ok(())
}

fn normalize_rel_for_match(p: &Path) -> String {
    p.to_string_lossy()
        .replace('\\', "/")
        .trim_start_matches("./")
        .trim_matches('/')
        .to_ascii_lowercase()
}

fn strip_first_component(p: &Path) -> Option<PathBuf> {
    let mut comps = p.components();
    let _first = comps.next()?;
    let rest: PathBuf = comps.collect();
    if rest.as_os_str().is_empty() {
        None
    } else {
        Some(rest)
    }
}

fn single_common_top_dir(rel_files: &[PathBuf]) -> Option<String> {
    let mut top: Option<String> = None;
    for p in rel_files {
        let mut comps = p.components();
        let first = match comps.next()? {
            Component::Normal(s) => s.to_string_lossy().to_string(),
            _ => return None,
        };
        // Must have at least one more component after the top dir
        comps.next()?;
        match &top {
            Some(existing) if !existing.eq_ignore_ascii_case(&first) => return None,
            None => top = Some(first),
            _ => {}
        }
    }
    top
}

fn validate_expected_files_and_detect_unwrap(
    rel_files: &[PathBuf],
    expected_files: &[String],
) -> Result<bool, AppError> {
    if rel_files.is_empty() {
        return Err(AppError::Validation(
            "Save archive did not contain any files to install.".into(),
        ));
    }
    if expected_files.is_empty() {
        return Ok(false);
    }

    let wanted: Vec<String> = expected_files
        .iter()
        .map(|s| {
            s.trim()
                .replace('\\', "/")
                .trim_start_matches("./")
                .trim_matches('/')
                .to_ascii_lowercase()
        })
        .filter(|s| !s.is_empty())
        .collect();

    if wanted.is_empty() {
        return Ok(false);
    }

    let root_set: HashSet<String> = rel_files.iter().map(|p| normalize_rel_for_match(p)).collect();
    if wanted.iter().all(|w| root_set.contains(w)) {
        return Ok(false);
    }

    // Check if every entry sits under a single wrapper directory and unwrapping matches all expected files
    if single_common_top_dir(rel_files).is_some() {
        let unwrapped_set: HashSet<String> = rel_files
            .iter()
            .filter_map(|p| strip_first_component(p))
            .map(|p| normalize_rel_for_match(&p))
            .collect();
        if wanted.iter().all(|w| unwrapped_set.contains(w)) {
            return Ok(true);
        }
    }

    let missing: Vec<String> = wanted
        .into_iter()
        .filter(|w| !root_set.contains(w))
        .collect();
    Err(AppError::Validation(format!(
        "Save archive is missing expected file(s): {}",
        missing.join(", ")
    )))
}

fn clean_save_directory_contents(target_dir: &Path) -> Result<(), AppError> {
    if !target_dir.is_dir() {
        return Ok(());
    }
    validate_save_target_dir(target_dir)?;
    for entry in std::fs::read_dir(target_dir)? {
        let entry = entry?;
        let p = entry.path();
        if p.is_dir() {
            std::fs::remove_dir_all(&p)?;
        } else {
            std::fs::remove_file(&p)?;
        }
    }
    Ok(())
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
    crate::http::replace_file_atomic(&tmp_zip, dest_zip_path)?;
    Ok(true)
}

fn download_save_file_with_progress(
    url: &str,
    dest_path: &Path,
    label: &str,
    on_progress: Option<&mut dyn FnMut(DownloadProgressEvent)>,
) -> Result<(), AppError> {
    let trimmed = url.trim();
    if !trimmed.starts_with("https://") {
        return Err(AppError::Validation(
            "Save file download URL must use https://".into(),
        ));
    }
    crate::http::download_file_with_progress(
        trimmed,
        dest_path,
        "saveFile",
        label,
        None,
        3,
        on_progress,
    )
}

fn inspect_save_archive_for_install(
    src_file: &Path,
    archive_type: &str,
    expected_files: &[String],
) -> Result<(String, bool), AppError> {
    let kind = if !archive_type.trim().is_empty() {
        archive_type.trim().to_ascii_lowercase()
    } else {
        src_file
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("file")
            .to_ascii_lowercase()
    };

    let mut rel_files: Vec<PathBuf> = Vec::new();

    match kind.as_str() {
        "zip" => {
            let f = File::open(src_file)?;
            let mut archive = zip::ZipArchive::new(f)?;
            for i in 0..archive.len() {
                let entry = archive.by_index(i)?;
                let rel = safe_rel_path(entry.name())?;
                if rel.as_os_str().is_empty() || entry.is_dir() {
                    continue;
                }
                check_forbidden_save_extension(&rel)?;
                rel_files.push(rel);
            }
        }
        "7z" => {
            let mut f = File::open(src_file)?;
            let len = f.metadata()?.len();
            let password = sevenz_rust::Password::empty();
            let reader = sevenz_rust::SevenZReader::new(&mut f, len, password).map_err(|e| {
                AppError::Validation(format!("Failed inspecting .7z save archive: {e}"))
            })?;
            for entry in &reader.archive().files {
                let rel = safe_rel_path(entry.name())?;
                if rel.as_os_str().is_empty() || entry.is_directory() {
                    continue;
                }
                check_forbidden_save_extension(&rel)?;
                rel_files.push(rel);
            }
        }
        _ => {
            let fname = src_file
                .file_name()
                .and_then(|s| s.to_str())
                .ok_or_else(|| AppError::Validation("Invalid save filename".into()))?;
            let rel = safe_rel_path(fname)?;
            check_forbidden_save_extension(&rel)?;
            rel_files.push(rel);
        }
    }

    let strip_top_dir = validate_expected_files_and_detect_unwrap(&rel_files, expected_files)?;
    Ok((kind, strip_top_dir))
}

fn extract_save_file_to_dir(
    src_file: &Path,
    kind: &str,
    target_dir: &Path,
    strip_top_dir: bool,
) -> Result<Vec<String>, AppError> {
    std::fs::create_dir_all(target_dir)?;

    let mut installed_files: Vec<String> = Vec::new();

    match kind {
        "zip" => {
            let f = File::open(src_file)?;
            let mut archive = zip::ZipArchive::new(f)?;
            for i in 0..archive.len() {
                let mut entry = archive.by_index(i)?;
                let raw_rel = safe_rel_path(entry.name())?;
                if raw_rel.as_os_str().is_empty() {
                    continue;
                }
                let rel = if strip_top_dir {
                    match strip_first_component(&raw_rel) {
                        Some(r) => r,
                        None => continue,
                    }
                } else {
                    raw_rel
                };
                if entry.is_dir() {
                    std::fs::create_dir_all(target_dir.join(&rel))?;
                } else {
                    check_forbidden_save_extension(&rel)?;
                    let target = target_dir.join(&rel);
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
                    let raw_rel = safe_rel_path(entry.name())
                        .map_err(|e| sevenz_rust::Error::other(e.to_string()))?;
                    if raw_rel.as_os_str().is_empty() {
                        return Ok(true);
                    }
                    let rel = if strip_top_dir {
                        match strip_first_component(&raw_rel) {
                            Some(r) => r,
                            None => return Ok(true),
                        }
                    } else {
                        raw_rel
                    };
                    if entry.is_directory() {
                        std::fs::create_dir_all(target_dir.join(&rel))?;
                    } else {
                        check_forbidden_save_extension(&rel)
                            .map_err(|e| sevenz_rust::Error::other(e.to_string()))?;
                        let target = target_dir.join(&rel);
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
            let rel = safe_rel_path(fname)?;
            check_forbidden_save_extension(&rel)?;
            let target = target_dir.join(rel);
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
    install_save_from_file_with_options(
        save_key,
        game_name,
        save_title,
        target_dir,
        src_file,
        archive_type,
        version,
        author,
        steam_app_id,
        matched_game_root,
        matched_game_exe,
        backups_dir,
        &SaveInstallOptions::default(),
    )
}

#[allow(clippy::too_many_arguments)]
pub fn install_save_from_file_with_options(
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
    options: &SaveInstallOptions,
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
        if ac.is_hard_blocked() {
            return Err(AppError::AntiCheatBlocked(ac.names.join(", ")));
        }
    }

    // 1. Inspect and validate archive BEFORE creating backups or touching target_dir
    let (kind, strip_top_dir) =
        inspect_save_archive_for_install(src_file, archive_type, &options.expected_files)?;

    // 2. Capture player's existing SteamID64 from any pre-existing .sl2 before cleaning/overwriting
    let existing_sl2_steam_id = read_existing_sl2_steam_id(target_dir);

    // 3. Always back up existing save folder before modifying anything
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

    // 4. Optional clean-replace: clear stale files after backup is safely on disk
    if options.clean_before_extract {
        clean_save_directory_contents(target_dir)?;
    }

    // 5. Extract validated save files
    let installed_files = extract_save_file_to_dir(src_file, &kind, target_dir, strip_top_dir)?;

    // 6. Auto-rebind unencrypted FromSoftware .sl2 SteamID64 + MD5 checksums unless disabled
    let rebind_mode = options
        .rebind_steam_id
        .as_deref()
        .unwrap_or("auto")
        .trim()
        .to_ascii_lowercase();
    let mut rebound_steam_id: Option<String> = None;

    if rebind_mode != "none" {
        let sl2_targets: Vec<PathBuf> = installed_files
            .iter()
            .map(PathBuf::from)
            .filter(|p| {
                p.extension()
                    .and_then(|s| s.to_str())
                    .map(|s| s.eq_ignore_ascii_case("sl2"))
                    .unwrap_or(false)
            })
            .collect();

        if !sl2_targets.is_empty() {
            if let Some(target_sid) =
                detect_target_steam_id(target_dir, existing_sl2_steam_id, steam_app_id.as_deref())
            {
                for sl2_path in &sl2_targets {
                    if let Some(bound) = rebind_fromsoft_sl2_file(sl2_path, target_sid)? {
                        rebound_steam_id = Some(bound.to_string());
                    }
                }
            }
        }
    }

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
        rebound_steam_id,
    })
}

/// Downloads a catalog save entry to a temporary cache file and verifies its optional SHA-256
/// before any local save files are modified or restored.
pub fn download_and_verify_catalog_save(
    entry: &SaveFileEntry,
    cache_dir: &Path,
) -> Result<(PathBuf, String), AppError> {
    download_and_verify_catalog_save_with_progress(entry, cache_dir, None)
}

pub fn download_and_verify_catalog_save_with_progress(
    entry: &SaveFileEntry,
    cache_dir: &Path,
    on_progress: Option<&mut dyn FnMut(DownloadProgressEvent)>,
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

    let label = if entry.title.trim().is_empty() {
        entry.name.clone()
    } else {
        format!("{} — {}", entry.name, entry.title)
    };
    download_save_file_with_progress(&entry.download_url, &tmp_file, &label, on_progress)?;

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
        if ac.is_hard_blocked() {
            return Err(AppError::AntiCheatBlocked(ac.names.join(", ")));
        }
    }

    let (tmp_file, ext) = download_and_verify_catalog_save(entry, cache_dir)?;

    let options = SaveInstallOptions {
        clean_before_extract: entry.clean_before_extract,
        expected_files: entry.expected_files.clone(),
        rebind_steam_id: entry.rebind_steam_id.clone(),
    };

    let res = install_save_from_file_with_options(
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
        &options,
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
        let raw = "\u{FEFF}{\"schemaVersion\":1,\"updatedAt\":\"2026-12-30\",\"saves\":[{\"id\":\"sh2-100\",\"name\":\"SILENT HILL 2\",\"title\":\"100% All Endings\",\"steamAppId\":\"2124490\",\"author\":\"EzzFrame\",\"version\":\"1.06\",\"tags\":[\"100%\",\"NG+\"],\"downloadUrl\":\"https://example.com/sh2_save.zip\",\"savePath\":\"%LOCALAPPDATA%\\\\SilentHill2\\\\Saved\\\\SaveGames\",\"archiveType\":\"zip\",\"steamCloudWarning\":true}]}";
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

    /// Builds a minimal valid FromSoftware BND4 buffer matching Sekiro's 12-entry layout
    /// (MD5 at [0..16], SteamID64 at Entry[10]+0x34 and inside Entry[0]).
    fn build_mock_sekiro_sl2(steam_id: u64) -> Vec<u8> {
        let file_count: usize = 12;
        let entry_header_size: usize = 32;
        let data_offset: usize = 0x300;
        let slot_size: usize = 0x200; // compact for tests, >= 16 + 0x40
        let total_size = data_offset + file_count * slot_size;
        let mut buf = vec![0u8; total_size];

        buf[0..4].copy_from_slice(b"BND4");
        buf[0x0C..0x10].copy_from_slice(&(file_count as u32).to_le_bytes());
        buf[0x20..0x28].copy_from_slice(&(entry_header_size as u64).to_le_bytes());
        buf[0x28..0x30].copy_from_slice(&(data_offset as u64).to_le_bytes());

        for i in 0..file_count {
            let eh = 0x40 + i * entry_header_size;
            let off = data_offset + i * slot_size;
            buf[eh + 0x08..eh + 0x10].copy_from_slice(&(slot_size as u64).to_le_bytes());
            buf[eh + 0x10..eh + 0x14].copy_from_slice(&(off as u32).to_le_bytes());

            // Put SteamID64 in Entry[0] payload (character slot) and Entry[10] + 0x34 (system data)
            if i == 0 {
                buf[off + 0x40..off + 0x48].copy_from_slice(&steam_id.to_le_bytes());
            } else if i == 10 {
                buf[off + 0x34..off + 0x3C].copy_from_slice(&steam_id.to_le_bytes());
            }

            let digest = Md5::digest(&buf[off + 16..off + slot_size]);
            buf[off..off + 16].copy_from_slice(digest.as_slice());
        }
        buf
    }

    #[test]
    fn rebinds_fromsoft_sekiro_sl2_steam_id_and_updates_md5() {
        let old_id: u64 = 76_561_197_960_267_366;
        let new_id: u64 = 76_561_198_123_456_789;
        let mut sl2 = build_mock_sekiro_sl2(old_id);

        let bound = rebind_fromsoft_sl2_bytes(&mut sl2, new_id).unwrap();
        assert_eq!(bound, Some(new_id));

        let entries = parse_bnd4_entries(&sl2).unwrap();
        assert!(verify_bnd4_md5s(&sl2, &entries));
        assert_eq!(extract_fromsoft_sl2_steam_id(&sl2, &entries), Some(new_id));

        // Verify slot 0 was ALSO updated and old ID is completely gone
        let slot0 = entries[0];
        let slot0_id =
            u64::from_le_bytes(sl2[slot0.offset + 0x40..slot0.offset + 0x48].try_into().unwrap());
        assert_eq!(slot0_id, new_id);
        assert!(!contains_bytes_8(&sl2, &old_id.to_le_bytes()));
    }

    #[test]
    fn skips_encrypted_or_non_plaintext_sl2_without_modifying_bytes() {
        // Construct a BND4 with valid MD5s but random/zero bytes where SteamID would be (like encrypted DS3)
        let mut sl2 = build_mock_sekiro_sl2(0);
        let original = sl2.clone();
        let res = rebind_fromsoft_sl2_bytes(&mut sl2, 76_561_198_123_456_789).unwrap();
        assert_eq!(res, None);
        assert_eq!(sl2, original);
    }

    #[test]
    fn installs_sekiro_sl2_and_auto_rebinds_to_folder_steam_id() {
        let tmp = tempdir().unwrap();
        let player_id: u64 = 76_561_198_999_888_777;
        let donor_id: u64 = 76_561_197_960_267_366;
        let save_dir = tmp.path().join("Sekiro").join(player_id.to_string());
        std::fs::create_dir_all(&save_dir).unwrap();

        let incoming_zip = tmp.path().join("sekiro.zip");
        {
            let f = File::create(&incoming_zip).unwrap();
            let mut w = zip::ZipWriter::new(f);
            let opts = SimpleFileOptions::default();
            w.start_file("S0000.sl2", opts).unwrap();
            w.write_all(&build_mock_sekiro_sl2(donor_id)).unwrap();
            w.finish().unwrap();
        }

        let backups_dir = tmp.path().join("backups");
        let manifest = install_save_from_file_with_options(
            "sekiro-test",
            "Sekiro: Shadows Die Twice",
            "NG+",
            &save_dir,
            &incoming_zip,
            "zip",
            "1.06",
            "Tester",
            Some("814380".into()),
            None,
            None,
            &backups_dir,
            &SaveInstallOptions {
                clean_before_extract: true,
                expected_files: vec!["S0000.sl2".into()],
                rebind_steam_id: None,
            },
        )
        .unwrap();

        assert_eq!(
            manifest.rebound_steam_id.as_deref(),
            Some("76561198999888777")
        );
        let installed_bytes = std::fs::read(save_dir.join("S0000.sl2")).unwrap();
        let entries = parse_bnd4_entries(&installed_bytes).unwrap();
        assert!(verify_bnd4_md5s(&installed_bytes, &entries));
        assert_eq!(
            extract_fromsoft_sl2_steam_id(&installed_bytes, &entries),
            Some(player_id)
        );
    }

    #[test]
    fn rejects_forbidden_executables_and_unwraps_single_wrapper_when_expected_files_match() {
        let tmp = tempdir().unwrap();
        let save_dir = tmp.path().join("User").join("GameSaves");
        std::fs::create_dir_all(&save_dir).unwrap();
        std::fs::write(save_dir.join("stale.dat"), b"STALE").unwrap();

        // 1. Archive with .exe must be rejected before modifying anything
        let bad_zip = tmp.path().join("bad.zip");
        {
            let f = File::create(&bad_zip).unwrap();
            let mut w = zip::ZipWriter::new(f);
            let opts = SimpleFileOptions::default();
            w.start_file("slot0.sav", opts).unwrap();
            w.write_all(b"OK").unwrap();
            w.start_file("helper.exe", opts).unwrap();
            w.write_all(b"MZ").unwrap();
            w.finish().unwrap();
        }
        let backups_dir = tmp.path().join("backups");
        let err = install_save_from_file(
            "bad-test",
            "Bad Game",
            "Bad",
            &save_dir,
            &bad_zip,
            "zip",
            "1.0",
            "X",
            None,
            None,
            None,
            &backups_dir,
        );
        assert!(err.is_err());
        assert!(save_dir.join("stale.dat").is_file());

        // 2. Wrapped archive + expected_files + clean_before_extract unwraps cleanly and removes stale files
        let wrapped_zip = tmp.path().join("wrapped.zip");
        {
            let f = File::create(&wrapped_zip).unwrap();
            let mut w = zip::ZipWriter::new(f);
            let opts = SimpleFileOptions::default();
            w.start_file("outer_folder/slot0.sav", opts).unwrap();
            w.write_all(b"CLEAN_SAVE").unwrap();
            w.finish().unwrap();
        }
        let manifest = install_save_from_file_with_options(
            "clean-test",
            "Clean Game",
            "Clean",
            &save_dir,
            &wrapped_zip,
            "zip",
            "1.0",
            "X",
            None,
            None,
            None,
            &backups_dir,
            &SaveInstallOptions {
                clean_before_extract: true,
                expected_files: vec!["slot0.sav".into()],
                rebind_steam_id: Some("none".into()),
            },
        )
        .unwrap();

        assert_eq!(std::fs::read(save_dir.join("slot0.sav")).unwrap(), b"CLEAN_SAVE");
        assert!(!save_dir.join("stale.dat").exists());
        assert!(!save_dir.join("outer_folder").exists());

        // Restoring brings stale.dat back cleanly!
        restore_save_backup(&manifest, None).unwrap();
        assert_eq!(std::fs::read(save_dir.join("stale.dat")).unwrap(), b"STALE");
        assert!(!save_dir.join("slot0.sav").exists());
    }

    #[test]
    fn returns_all_wildcard_candidate_dirs() {
        let tmp = tempdir().unwrap();
        let game_root = tmp.path().join("MultiAccountGame");
        let saves_parent = game_root.join("Saves");
        let acc1 = saves_parent.join("76561198000000001");
        let acc2 = saves_parent.join("76561198000000002");
        std::fs::create_dir_all(&acc1).unwrap();
        std::fs::create_dir_all(&acc2).unwrap();

        let resolved =
            resolve_save_target_dir(r"%GAME_DIR%\Saves\*", None, Some(&game_root)).unwrap();
        assert!(resolved.exists);
        assert_eq!(resolved.candidate_dirs.len(), 2);
    }
}
