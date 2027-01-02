use crate::analyzer::detect_anticheat_for_game;
use crate::models::{AppError, GameEntry, GameSource};
use base64::Engine;
use pelite::pe64::{Pe, PeFile};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use winreg::RegKey;

pub fn normalize_path_key(path: &Path) -> String {
    let s = path.to_string_lossy().replace('/', "\\");
    let stripped = s.strip_prefix(r"\\?\").unwrap_or(&s);
    stripped.trim_end_matches('\\').to_lowercase()
}

fn normalize_windows_path(raw: &str) -> PathBuf {
    let replaced = raw.trim().replace('/', "\\");
    let trimmed = replaced.trim_end_matches('\\');
    if trimmed.len() == 2 && trimmed.ends_with(':') {
        PathBuf::from(format!("{trimmed}\\"))
    } else {
        PathBuf::from(trimmed)
    }
}

pub fn stable_game_id(root_or_exe: &Path) -> String {
    let mut h = Sha256::new();
    let norm = normalize_path_key(root_or_exe);
    h.update(norm.as_bytes());
    hex::encode(h.finalize())[..16].to_string()
}

fn extract_vdf_kv(line: &str) -> Option<(String, String)> {
    let mut quotes = Vec::new();
    let mut current = String::new();
    let mut in_q = false;
    let mut escape = false;
    for ch in line.chars() {
        if escape {
            current.push(ch);
            escape = false;
            continue;
        }
        if ch == '\\' && in_q {
            escape = true;
            continue;
        }
        if ch == '"' {
            if in_q {
                quotes.push(std::mem::take(&mut current));
                in_q = false;
            } else {
                in_q = true;
            }
        } else if in_q {
            current.push(ch);
        }
    }
    if quotes.len() >= 2 {
        Some((quotes[0].clone(), quotes[1].clone()))
    } else {
        None
    }
}

pub fn parse_steam_library_folders(vdf: &str) -> Vec<PathBuf> {
    let clean = vdf.trim_start_matches('\u{FEFF}');
    let mut libs = Vec::new();
    let mut seen = HashSet::new();
    for line in clean.lines() {
        if let Some((k, v)) = extract_vdf_kv(line) {
            if k.eq_ignore_ascii_case("path") && !v.is_empty() {
                let pb = normalize_windows_path(&v);
                if seen.insert(normalize_path_key(&pb)) {
                    libs.push(pb);
                }
            }
        }
    }
    libs
}

pub fn parse_steam_appmanifest(acf: &str) -> Option<(String, String)> {
    parse_steam_appmanifest_full(acf).map(|(_, n, d)| (n, d))
}

pub fn parse_steam_appmanifest_full(acf: &str) -> Option<(String, String, String)> {
    let clean = acf.trim_start_matches('\u{FEFF}');
    let mut appid: Option<String> = None;
    let mut name: Option<String> = None;
    let mut installdir: Option<String> = None;
    for line in clean.lines() {
        if let Some((k, v)) = extract_vdf_kv(line) {
            if k.eq_ignore_ascii_case("appid") {
                appid = Some(v);
            } else if k.eq_ignore_ascii_case("name") {
                name = Some(v);
            } else if k.eq_ignore_ascii_case("installdir") {
                installdir = Some(v);
            }
        }
    }
    match (appid, name, installdir) {
        (Some(id), Some(n), Some(d)) if !id.is_empty() && !n.is_empty() && !d.is_empty() => {
            Some((id, n, d))
        }
        _ => None,
    }
}

pub fn find_steam_install_roots() -> Vec<PathBuf> {
    let mut steam_roots: Vec<PathBuf> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut push_unique = |raw: &str| {
        if raw.trim().is_empty() {
            return;
        }
        let pb = normalize_windows_path(raw);
        if seen.insert(normalize_path_key(&pb)) {
            steam_roots.push(pb);
        }
    };
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    if let Ok(k) = hklm.open_subkey(r"SOFTWARE\WOW6432Node\Valve\Steam") {
        if let Ok(p) = k.get_value::<String, _>("InstallPath") {
            push_unique(&p);
        }
    }
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok(k) = hkcu.open_subkey(r"Software\Valve\Steam") {
        if let Ok(p) = k.get_value::<String, _>("SteamPath") {
            push_unique(&p);
        }
    }
    steam_roots
}

fn encode_image_data_uri(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    if bytes.len() < 256 || bytes.len() > 2 * 1024 * 1024 {
        return None;
    }
    let mime = match path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("png") => "image/png",
        Some("webp") => "image/webp",
        _ => "image/jpeg",
    };
    let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
    Some(format!("data:{mime};base64,{b64}"))
}

pub fn load_steam_artwork(steam_app_id: &str) -> crate::models::GameArtwork {
    let mut cover_data_uri = None;
    let mut hero_data_uri = None;

    for root in find_steam_install_roots() {
        let cache = root.join("appcache").join("librarycache");
        if !cache.is_dir() {
            continue;
        }
        let sub = cache.join(steam_app_id);

        // Landscape rectangular cover (header)
        if cover_data_uri.is_none() {
            let candidates = [
                sub.join("library_header.jpg"),
                sub.join("header.jpg"),
                cache.join(format!("{steam_app_id}_header.jpg")),
                sub.join("library_600x900.jpg"),
                sub.join("library_capsule.jpg"),
                cache.join(format!("{steam_app_id}_library_600x900.jpg")),
            ];
            for c in candidates {
                if c.is_file() {
                    if let Some(uri) = encode_image_data_uri(&c) {
                        cover_data_uri = Some(uri);
                        break;
                    }
                }
            }
            // Fallback: check hashed subfolder inside appcache/librarycache/<appid>/*/library_header.jpg
            if cover_data_uri.is_none() && sub.is_dir() {
                for entry in WalkDir::new(&sub).max_depth(3).into_iter().flatten() {
                    if !entry.file_type().is_file() {
                        continue;
                    }
                    let n = entry.file_name().to_string_lossy().to_ascii_lowercase();
                    if n == "library_header.jpg" || n == "header.jpg" {
                        if let Some(uri) = encode_image_data_uri(entry.path()) {
                            cover_data_uri = Some(uri);
                            break;
                        }
                    }
                }
            }
        }

        // Wide hero banner
        if hero_data_uri.is_none() {
            let hero_candidates = [
                sub.join("library_hero.jpg"),
                cache.join(format!("{steam_app_id}_library_hero.jpg")),
                sub.join("header.jpg"),
                sub.join("library_header.jpg"),
            ];
            for c in hero_candidates {
                if c.is_file() {
                    if let Some(uri) = encode_image_data_uri(&c) {
                        hero_data_uri = Some(uri);
                        break;
                    }
                }
            }
            if hero_data_uri.is_none() && sub.is_dir() {
                for entry in WalkDir::new(&sub).max_depth(3).into_iter().flatten() {
                    if !entry.file_type().is_file() {
                        continue;
                    }
                    let n = entry.file_name().to_string_lossy().to_ascii_lowercase();
                    if n == "library_hero.jpg" {
                        if let Some(uri) = encode_image_data_uri(entry.path()) {
                            hero_data_uri = Some(uri);
                            break;
                        }
                    }
                }
            }
        }

        if cover_data_uri.is_some() && hero_data_uri.is_some() {
            break;
        }
    }

    crate::models::GameArtwork {
        cover_data_uri,
        hero_data_uri,
    }
}

fn simple_url_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => {
                out.push(*b as char);
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

fn download_small_image(url: &str, dest: &Path) -> bool {
    let agent = crate::http::build_agent(8, 10);
    let Ok(resp) = agent.get(url).call() else {
        return false;
    };
    let mut buf = Vec::new();
    let Ok(n) = resp.into_reader().take(2_500_000).read_to_end(&mut buf) else {
        return false;
    };
    if n < 1024 {
        return false;
    }
    if let Some(p) = dest.parent() {
        let _ = std::fs::create_dir_all(p);
    }
    std::fs::write(dest, &buf).is_ok()
}

fn lookup_steam_app_id_by_name(game_name: &str) -> Option<String> {
    let cleaned: String = game_name
        .replace(['™', '®', '©'], "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if cleaned.len() < 2 {
        return None;
    }
    let url = format!(
        "https://store.steampowered.com/api/storesearch/?term={}&l=english&cc=US",
        simple_url_encode(&cleaned)
    );
    let agent = crate::http::build_agent(6, 8);
    let body = agent
        .get(&url)
        .call()
        .ok()?
        .into_string()
        .ok()?;
    let json: serde_json::Value = serde_json::from_str(&body).ok()?;
    let first = json.get("items")?.as_array()?.first()?;
    let id = first.get("id")?.as_u64()?;
    Some(id.to_string())
}

/// Queries Steam's public `appdetails` endpoint when the legacy unhashed
/// `/apps/{id}/header.jpg` CDN URL returns 404 (common on newer Steam releases
/// that require a 40-hex asset hash segment in the URL).
pub fn fetch_steam_store_artwork_urls(app_id: &str) -> (Option<String>, Option<String>) {
    let trimmed = app_id.trim();
    if trimmed.is_empty() || !trimmed.bytes().all(|b| b.is_ascii_digit()) {
        return (None, None);
    }
    let url = format!("https://store.steampowered.com/api/appdetails?appids={trimmed}");
    let agent = crate::http::build_agent(6, 8);
    let Ok(resp) = agent.get(&url).call() else {
        return (None, None);
    };
    let Ok(body) = resp.into_string() else {
        return (None, None);
    };
    parse_steam_appdetails_artwork(&body, trimmed)
}

pub fn parse_steam_appdetails_artwork(
    raw_json: &str,
    app_id: &str,
) -> (Option<String>, Option<String>) {
    let Ok(root) = serde_json::from_str::<serde_json::Value>(raw_json) else {
        return (None, None);
    };
    let Some(entry) = root.get(app_id.trim()) else {
        return (None, None);
    };
    if !entry
        .get("success")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
    {
        return (None, None);
    }
    let Some(data) = entry.get("data") else {
        return (None, None);
    };
    let clean_https = |key: &str| -> Option<String> {
        data.get(key)
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|u| u.starts_with("https://"))
            .map(str::to_string)
    };
    let header = clean_https("header_image");
    let hero = clean_https("background_raw").or_else(|| clean_https("background"));
    (header, hero)
}

pub fn load_game_artwork(
    game: &GameEntry,
    artwork_cache_dir: &Path,
) -> crate::models::GameArtwork {
    // 1. Instant local Steam cache first
    if let Some(ref app_id) = game.steam_app_id {
        let local = load_steam_artwork(app_id);
        if local.cover_data_uri.is_some() {
            return local;
        }
    }

    // 2. Local EzzFrame disk cache
    let cover_file = artwork_cache_dir.join(format!("{}_cover.jpg", game.id));
    let hero_file = artwork_cache_dir.join(format!("{}_hero.jpg", game.id));
    let miss_file = artwork_cache_dir.join(format!("{}.miss", game.id));

    if cover_file.is_file() {
        return crate::models::GameArtwork {
            cover_data_uri: encode_image_data_uri(&cover_file),
            hero_data_uri: if hero_file.is_file() {
                encode_image_data_uri(&hero_file)
            } else {
                None
            },
        };
    }
    if miss_file.is_file() {
        let still_fresh = std::fs::metadata(&miss_file)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .map(|age| age < std::time::Duration::from_secs(60 * 60 * 24))
            .unwrap_or(false);
        if still_fresh {
            return crate::models::GameArtwork::default();
        }
        let _ = std::fs::remove_file(&miss_file);
    }

    // 3. Fetch official Steam CDN cover & hero banner for Epic / GOG / Xbox / Manual / newer Steam games
    let resolved_id = game
        .steam_app_id
        .clone()
        .or_else(|| lookup_steam_app_id_by_name(&game.name));
    let Some(app_id) = resolved_id else {
        let _ = std::fs::create_dir_all(artwork_cache_dir);
        let _ = std::fs::write(&miss_file, b"");
        return crate::models::GameArtwork::default();
    };

    let cover_url = crate::game_mods::steam_hashed_cover_override(&app_id)
        .map(str::to_string)
        .unwrap_or_else(|| {
            format!(
                "https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/{app_id}/header.jpg"
            )
        });
    let hero_url = format!(
        "https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/{app_id}/library_hero.jpg"
    );

    let mut got_cover = download_small_image(&cover_url, &cover_file);
    let mut got_hero = download_small_image(&hero_url, &hero_file);

    // Fallback for newly released Steam titles using hashed store_item_assets paths
    if !got_cover {
        let (api_cover, api_hero) = fetch_steam_store_artwork_urls(&app_id);
        if let Some(ref fallback_cover) = api_cover {
            got_cover = download_small_image(fallback_cover, &cover_file);
        }
        if !got_hero {
            if let Some(ref fallback_hero) = api_hero {
                got_hero = download_small_image(fallback_hero, &hero_file);
            }
        }
    }

    if !got_cover {
        let _ = std::fs::create_dir_all(artwork_cache_dir);
        let _ = std::fs::write(&miss_file, b"");
    }

    crate::models::GameArtwork {
        cover_data_uri: if got_cover {
            encode_image_data_uri(&cover_file)
        } else {
            None
        },
        hero_data_uri: if got_hero {
            encode_image_data_uri(&hero_file)
        } else {
            None
        },
    }
}

fn is_valid_x64_pe(path: &Path) -> bool {
    let Ok(mut f) = File::open(path) else {
        return false;
    };
    let mut header = [0u8; 512];
    let Ok(n) = f.read(&mut header) else {
        return false;
    };
    if n < 64 || header[0] != b'M' || header[1] != b'Z' {
        return false;
    }
    let pe_off = u32::from_le_bytes([header[0x3c], header[0x3d], header[0x3e], header[0x3f]]) as usize;
    if pe_off + 6 > n {
        // Fallback if PE header is past 512 bytes
        let Ok(data) = std::fs::read(path) else {
            return false;
        };
        if pe_off + 6 > data.len() {
            return false;
        }
        if &data[pe_off..pe_off + 4] != b"PE\0\0" {
            return false;
        }
        let machine = u16::from_le_bytes([data[pe_off + 4], data[pe_off + 5]]);
        return machine == 0x8664;
    }
    if &header[pe_off..pe_off + 4] != b"PE\0\0" {
        return false;
    }
    let machine = u16::from_le_bytes([header[pe_off + 4], header[pe_off + 5]]);
    machine == 0x8664
}

fn quick_pe_imports_graphics(path: &Path) -> bool {
    let Ok(bytes) = std::fs::read(path) else {
        return false;
    };
    let Ok(pe) = PeFile::from_bytes(&bytes) else {
        return false;
    };
    if let Ok(imports) = pe.imports() {
        for desc in imports {
            if let Ok(dll) = desc.dll_name() {
                let low = dll.to_str().unwrap_or("").to_ascii_lowercase();
                if matches!(low.as_str(), "d3d12.dll" | "dxgi.dll" | "vulkan-1.dll" | "d3d11.dll") {
                    return true;
                }
            }
        }
    }
    false
}

fn is_excluded_dir(name: &str) -> bool {
    let low = name.to_ascii_lowercase();
    matches!(
        low.as_str(),
        "_commonredist"
            | "directx"
            | "vcredist"
            | "redist"
            | "redistributables"
            | "installer"
            | "easyanticheat"
            | "battleye"
            | "dlssg_sm86"
            | "crashpad"
            | "extras"
            | "support"
            | "dotnet"
    )
}

fn is_excluded_exe_name(name: &str) -> bool {
    let low = name.to_ascii_lowercase();
    let bad_substrings = [
        "crashreport",
        "crashhandler",
        "crashsender",
        "unins",
        "uninstall",
        "setup",
        "redist",
        "vcredist",
        "vc_redist",
        "dxsetup",
        "ue4prereq",
        "ueprereq",
        "unrealcefsubprocess",
        "cefsubprocess",
        "easyanticheat",
        "beservice",
        "beclient",
        "updater",
        "bootstrapper",
        "unitycrashhandler",
        "bugsplat",
        "ndp4",
        "dotnetfx",
        "activationui",
        "ealink",
        "cleanup",
        "touchup",
        "modmanager",
    ];
    bad_substrings.iter().any(|s| low.contains(s))
}

fn is_soft_launcher_name(name: &str) -> bool {
    let low = name.to_ascii_lowercase();
    low.contains("launcher")
        || low.contains("start_protected_game")
        || low.contains("configtool")
        || low.contains("settings")
        || low.contains("benchmark")
}

pub fn resolve_render_exes(game_root: &Path) -> Vec<PathBuf> {
    if game_root.is_file() {
        return vec![game_root.to_path_buf()];
    }
    let mut candidates: Vec<(i32, u64, PathBuf)> = Vec::new();
    let mut fallback_launchers: Vec<(u64, PathBuf)> = Vec::new();

    for entry in WalkDir::new(game_root)
        .max_depth(5)
        .into_iter()
        .filter_entry(|e| {
            if e.depth() == 0 {
                return true;
            }
            if e.file_type().is_dir() {
                let n = e.file_name().to_string_lossy();
                return !is_excluded_dir(&n);
            }
            true
        })
        .flatten()
    {
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.into_path();
        let ext_ok = path
            .extension()
            .and_then(|s| s.to_str())
            .map(|e| e.eq_ignore_ascii_case("exe"))
            .unwrap_or(false);
        if !ext_ok {
            continue;
        }
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("");
        if is_excluded_exe_name(file_name) {
            continue;
        }
        if !is_valid_x64_pe(&path) {
            continue;
        }

        let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        if is_soft_launcher_name(file_name) {
            fallback_launchers.push((size, path));
            continue;
        }

        let mut score: i32 = 0;
        let path_low = path.to_string_lossy().to_ascii_lowercase();
        let name_low = file_name.to_ascii_lowercase();

        if path_low.contains(r"\binaries\win64\") {
            score += 45;
            if name_low.ends_with("-win64-shipping.exe") {
                score += 25;
            }
        } else if path_low.contains(r"\bin\x64\") || path_low.contains(r"\x64\") {
            score += 20;
        }

        if let Some(dir) = path.parent() {
            let dlss_markers = [
                "nvngx_dlssg.dll",
                "nvngx_dlss.dll",
                "sl.interposer.dll",
                "sl.dlss_g.dll",
                "d3d12core.dll",
            ];
            if dlss_markers.iter().any(|m| dir.join(m).is_file()) {
                score += 40;
            }
        }

        if quick_pe_imports_graphics(&path) {
            score += 30;
        }

        // Larger game binary gets modest tie-break boost
        if size > 20 * 1024 * 1024 {
            score += 10;
        } else if size > 5 * 1024 * 1024 {
            score += 5;
        }

        candidates.push((score, size, path));
    }

    candidates.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    let mut result: Vec<PathBuf> = candidates.into_iter().map(|(_, _, p)| p).collect();

    if result.is_empty() {
        fallback_launchers.sort_by(|a, b| b.0.cmp(&a.0));
        result = fallback_launchers.into_iter().map(|(_, p)| p).collect();
    }
    result
}

fn scan_steam_games() -> Vec<GameEntry> {
    let steam_roots = find_steam_install_roots();

    let mut lib_roots: Vec<PathBuf> = Vec::new();
    let mut seen_libs: HashSet<String> = HashSet::new();
    let mut push_lib = |pb: PathBuf| {
        if seen_libs.insert(normalize_path_key(&pb)) {
            lib_roots.push(pb);
        }
    };

    for root in steam_roots {
        let vdf_path = root.join("steamapps").join("libraryfolders.vdf");
        push_lib(root);
        if let Ok(raw) = std::fs::read_to_string(&vdf_path) {
            for lib in parse_steam_library_folders(&raw) {
                push_lib(lib);
            }
        }
    }

    let mut seen_appids: HashSet<String> = HashSet::new();
    let mut games = Vec::new();
    for lib in lib_roots {
        let steamapps = lib.join("steamapps");
        let Ok(rd) = std::fs::read_dir(&steamapps) else {
            continue;
        };
        for entry in rd.flatten() {
            let fname = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if !fname.starts_with("appmanifest_") || !fname.ends_with(".acf") {
                continue;
            }
            let Ok(raw) = std::fs::read_to_string(entry.path()) else {
                continue;
            };
            let Some((appid, name, installdir)) = parse_steam_appmanifest_full(&raw) else {
                continue;
            };
            if seen_appids.contains(&appid) {
                continue;
            }
            if name.to_ascii_lowercase().contains("steamworks common redistributables") {
                continue;
            }
            let game_root = steamapps.join("common").join(&installdir);
            if !game_root.is_dir() {
                continue;
            }
            let exes = resolve_render_exes(&game_root);
            if let Some(primary) = exes.first() {
                seen_appids.insert(appid.clone());
                let anticheat = detect_anticheat_for_game(&name, &game_root, primary);
                games.push(GameEntry {
                    id: stable_game_id(&game_root),
                    name,
                    source: GameSource::Steam,
                    root_dir: game_root.to_string_lossy().to_string(),
                    exe_path: primary.to_string_lossy().to_string(),
                    candidate_exes: exes.iter().map(|p| p.to_string_lossy().to_string()).collect(),
                    steam_app_id: Some(appid),
                    anticheat,
                });
            }
        }
    }
    games
}

fn scan_epic_games() -> Vec<GameEntry> {
    let mut games = Vec::new();
    let program_data = std::env::var_os("ProgramData")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"));
    let manifests = program_data
        .join("Epic")
        .join("EpicGamesLauncher")
        .join("Data")
        .join("Manifests");
    let Ok(rd) = std::fs::read_dir(&manifests) else {
        return games;
    };
    for entry in rd.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("item") {
            continue;
        }
        let Ok(raw) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) else {
            continue;
        };
        let Some(name) = val.get("DisplayName").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(loc) = val.get("InstallLocation").and_then(|v| v.as_str()) else {
            continue;
        };
        let game_root = PathBuf::from(loc);
        if !game_root.is_dir() {
            continue;
        }
        let exes = resolve_render_exes(&game_root);
        if let Some(primary) = exes.first() {
            let anticheat = detect_anticheat_for_game(name, &game_root, primary);
            games.push(GameEntry {
                id: stable_game_id(&game_root),
                name: name.to_string(),
                source: GameSource::Epic,
                root_dir: game_root.to_string_lossy().to_string(),
                exe_path: primary.to_string_lossy().to_string(),
                candidate_exes: exes.iter().map(|p| p.to_string_lossy().to_string()).collect(),
                steam_app_id: None,
                anticheat,
            });
        }
    }
    games
}

fn scan_gog_games() -> Vec<GameEntry> {
    let mut games = Vec::new();
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let Ok(root_key) = hklm.open_subkey(r"SOFTWARE\WOW6432Node\GOG.com\Games") else {
        return games;
    };
    for sub_name in root_key.enum_keys().flatten() {
        let Ok(sub) = root_key.open_subkey(&sub_name) else {
            continue;
        };
        let Ok(name) = sub.get_value::<String, _>("gameName") else {
            continue;
        };
        let Ok(loc) = sub.get_value::<String, _>("path") else {
            continue;
        };
        let game_root = PathBuf::from(loc);
        if !game_root.is_dir() {
            continue;
        }
        let exes = resolve_render_exes(&game_root);
        if let Some(primary) = exes.first() {
            let anticheat = detect_anticheat_for_game(&name, &game_root, primary);
            games.push(GameEntry {
                id: stable_game_id(&game_root),
                name,
                source: GameSource::Gog,
                root_dir: game_root.to_string_lossy().to_string(),
                exe_path: primary.to_string_lossy().to_string(),
                candidate_exes: exes.iter().map(|p| p.to_string_lossy().to_string()).collect(),
                steam_app_id: None,
                anticheat,
            });
        }
    }
    games
}

fn is_local_fixed_drive(letter: u8) -> bool {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDriveTypeW;
    const DRIVE_FIXED: u32 = 3;
    let root = format!("{}:\\", letter as char);
    let wide: Vec<u16> = std::ffi::OsStr::new(&root)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    unsafe { GetDriveTypeW(wide.as_ptr()) == DRIVE_FIXED }
}

fn scan_xbox_games() -> Vec<GameEntry> {
    let mut games = Vec::new();
    for letter in b'C'..=b'Z' {
        if !is_local_fixed_drive(letter) {
            continue;
        }
        let root = PathBuf::from(format!("{}:\\XboxGames", letter as char));
        let Ok(rd) = std::fs::read_dir(&root) else {
            continue;
        };
        for entry in rd.flatten() {
            let game_root = entry.path();
            if !game_root.is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            let search_dir = if game_root.join("Content").is_dir() {
                game_root.join("Content")
            } else {
                game_root.clone()
            };
            let exes = resolve_render_exes(&search_dir);
            if let Some(primary) = exes.first() {
                let anticheat = detect_anticheat_for_game(&name, &game_root, primary);
                games.push(GameEntry {
                    id: stable_game_id(&game_root),
                    name,
                    source: GameSource::Xbox,
                    root_dir: game_root.to_string_lossy().to_string(),
                    exe_path: primary.to_string_lossy().to_string(),
                    candidate_exes: exes.iter().map(|p| p.to_string_lossy().to_string()).collect(),
                    steam_app_id: None,
                    anticheat,
                });
            }
        }
    }
    games
}

fn scan_custom_folders(custom_dirs: &[PathBuf]) -> Vec<GameEntry> {
    let mut games = Vec::new();
    for dir in custom_dirs {
        let Ok(rd) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in rd.flatten() {
            let game_root = entry.path();
            if !game_root.is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            let exes = resolve_render_exes(&game_root);
            if let Some(primary) = exes.first() {
                let anticheat = detect_anticheat_for_game(&name, &game_root, primary);
                games.push(GameEntry {
                    id: stable_game_id(&game_root),
                    name,
                    source: GameSource::CustomFolder,
                    root_dir: game_root.to_string_lossy().to_string(),
                    exe_path: primary.to_string_lossy().to_string(),
                    candidate_exes: exes.iter().map(|p| p.to_string_lossy().to_string()).collect(),
                    steam_app_id: None,
                    anticheat,
                });
            }
        }
    }
    games
}

pub fn deduplicate_games(entries: Vec<GameEntry>) -> Vec<GameEntry> {
    let mut seen_exes: HashSet<String> = HashSet::new();
    let mut seen_roots: HashSet<String> = HashSet::new();
    let mut seen_appids: HashSet<String> = HashSet::new();
    let mut deduped = Vec::new();
    for g in entries {
        let exe_key = normalize_path_key(Path::new(&g.exe_path));
        let root_key = normalize_path_key(Path::new(&g.root_dir));
        let appid_dup = g
            .steam_app_id
            .as_deref()
            .map(|id| !id.is_empty() && !seen_appids.insert(id.to_string()))
            .unwrap_or(false);
        let exe_dup = !seen_exes.insert(exe_key);
        let root_dup = !seen_roots.insert(root_key);
        if !appid_dup && !exe_dup && !root_dup {
            deduped.push(g);
        }
    }
    deduped.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    deduped
}

pub fn scan_all_games(custom_dirs: &[PathBuf]) -> Vec<GameEntry> {
    let mut all = Vec::new();
    all.extend(scan_steam_games());
    all.extend(scan_epic_games());
    all.extend(scan_gog_games());
    all.extend(scan_xbox_games());
    all.extend(scan_custom_folders(custom_dirs));

    deduplicate_games(all)
}

pub fn create_manual_game_entry(input_path: &Path) -> Result<GameEntry, AppError> {
    if !input_path.exists() {
        return Err(AppError::NotFound(format!(
            "Path does not exist: {}",
            input_path.display()
        )));
    }
    if input_path.is_file() {
        let ext_ok = input_path
            .extension()
            .and_then(|s| s.to_str())
            .map(|e| e.eq_ignore_ascii_case("exe"))
            .unwrap_or(false);
        if !ext_ok {
            return Err(AppError::Validation(
                "Please select a game folder or a .exe file".into(),
            ));
        }
        let parent = input_path
            .parent()
            .ok_or_else(|| AppError::Validation("Invalid EXE path".into()))?;
        let name = input_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Game")
            .to_string();
        let anticheat = detect_anticheat_for_game(&name, parent, input_path);
        return Ok(GameEntry {
            id: stable_game_id(input_path),
            name,
            source: GameSource::Manual,
            root_dir: parent.to_string_lossy().to_string(),
            exe_path: input_path.to_string_lossy().to_string(),
            candidate_exes: vec![input_path.to_string_lossy().to_string()],
            steam_app_id: None,
            anticheat,
        });
    }

    let exes = resolve_render_exes(input_path);
    let primary = exes.first().ok_or_else(|| {
        AppError::NotFound(format!(
            "No 64-bit game executable found in: {}",
            input_path.display()
        ))
    })?;
    let name = input_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("Game")
        .to_string();
    let anticheat = detect_anticheat_for_game(&name, input_path, primary);
    Ok(GameEntry {
        id: stable_game_id(input_path),
        name,
        source: GameSource::Manual,
        root_dir: input_path.to_string_lossy().to_string(),
        exe_path: primary.to_string_lossy().to_string(),
        candidate_exes: exes.iter().map(|p| p.to_string_lossy().to_string()).collect(),
        steam_app_id: None,
        anticheat,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    pub(crate) fn make_minimal_x64_pe() -> Vec<u8> {
        let mut buf = vec![0u8; 512];
        buf[0] = b'M';
        buf[1] = b'Z';
        buf[0x3C..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        buf[0x80..0x84].copy_from_slice(b"PE\0\0");
        buf[0x84..0x86].copy_from_slice(&0x8664u16.to_le_bytes());
        buf[0x98..0x9A].copy_from_slice(&0x020bu16.to_le_bytes());
        buf
    }

    #[test]
    fn parses_steam_vdf_with_bom_and_multiple_libraries() {
        let vdf = "\u{FEFF}\"libraryfolders\"\r\n{\r\n\t\"0\"\r\n\t{\r\n\t\t\"path\"\t\t\"C:\\\\Program Files (x86)\\\\Steam\"\r\n\t}\r\n\t\"1\"\r\n\t{\r\n\t\t\"path\"\t\t\"D:\\\\SteamLibrary\"\r\n\t}\r\n}\r\n";
        let libs = parse_steam_library_folders(vdf);
        assert_eq!(libs.len(), 2);
        assert_eq!(libs[0], PathBuf::from(r"C:\Program Files (x86)\Steam"));
        assert_eq!(libs[1], PathBuf::from(r"D:\SteamLibrary"));
    }

    #[test]
    fn parses_steam_appmanifest_name_and_installdir() {
        let acf = "\"AppState\"\n{\n\t\"appid\"\t\"1091500\"\n\t\"name\"\t\"Cyberpunk 2077\"\n\t\"installdir\"\t\"Cyberpunk 2077\"\n}\n";
        let parsed = parse_steam_appmanifest(acf);
        assert_eq!(
            parsed,
            Some(("Cyberpunk 2077".to_string(), "Cyberpunk 2077".to_string()))
        );
    }

    #[test]
    fn prioritizes_unreal_shipping_exe_over_root_launcher() {
        let tmp = tempdir().unwrap();
        let root = tmp.path().join("MyUnrealGame");
        let win64 = root.join("Game").join("Binaries").join("Win64");
        std::fs::create_dir_all(&win64).unwrap();

        let pe = make_minimal_x64_pe();
        std::fs::write(root.join("GameLauncher.exe"), &pe).unwrap();
        std::fs::write(root.join("CrashReportClient.exe"), &pe).unwrap();
        std::fs::write(win64.join("MyGame-Win64-Shipping.exe"), &pe).unwrap();
        std::fs::write(win64.join("nvngx_dlssg.dll"), b"stub").unwrap();

        let exes = resolve_render_exes(&root);
        assert!(!exes.is_empty());
        assert_eq!(
            exes[0].file_name().and_then(|s| s.to_str()),
            Some("MyGame-Win64-Shipping.exe")
        );
    }

    #[test]
    fn creates_manual_game_entry_with_arabic_and_spaces_in_path() {
        let tmp = tempdir().unwrap();
        let root = tmp.path().join("ألعاب جديدة").join("Cyber Game");
        let bin = root.join("bin").join("x64");
        std::fs::create_dir_all(&bin).unwrap();
        let exe = bin.join("CyberGame.exe");
        std::fs::write(&exe, make_minimal_x64_pe()).unwrap();

        let entry = create_manual_game_entry(&root).unwrap();
        assert_eq!(entry.name, "Cyber Game");
        assert_eq!(PathBuf::from(&entry.exe_path), exe);
    }

    #[test]
    fn deduplicates_steam_paths_with_mixed_slashes_and_casing() {
        let g1 = GameEntry {
            id: stable_game_id(Path::new("c:/program files (x86)/steam/steamapps/common/RDR2")),
            name: "Red Dead Redemption 2".into(),
            source: GameSource::Steam,
            root_dir: r"c:/program files (x86)/steam\steamapps\common\RDR2".into(),
            exe_path: r"c:/program files (x86)/steam\steamapps\common\RDR2\RDR2.exe".into(),
            candidate_exes: vec![],
            steam_app_id: Some("1174180".into()),
            anticheat: crate::models::AntiCheatStatus::default(),
        };
        let g2 = GameEntry {
            id: stable_game_id(Path::new(r"C:\Program Files (x86)\Steam\steamapps\common\RDR2")),
            name: "Red Dead Redemption 2".into(),
            source: GameSource::Steam,
            root_dir: r"C:\Program Files (x86)\Steam\steamapps\common\RDR2".into(),
            exe_path: r"C:\Program Files (x86)\Steam\steamapps\common\RDR2\RDR2.exe".into(),
            candidate_exes: vec![],
            steam_app_id: Some("1174180".into()),
            anticheat: crate::models::AntiCheatStatus::default(),
        };
        assert_eq!(g1.id, g2.id);
        let deduped = deduplicate_games(vec![g1, g2]);
        assert_eq!(deduped.len(), 1);
    }
}
