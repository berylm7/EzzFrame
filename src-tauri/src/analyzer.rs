use crate::ini::parse_ini;
use crate::models::{
    AntiCheatStatus, AntiCheatTier, DlssgGeneration, GameAnalysis, GraphicsApi, PackageInfo,
    ProxyCandidate, ProxyRecommendation, ProxyRole,
};
use crate::packages::sha256_file;
use pelite::pe64::{Pe, PeFile};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use walkdir::WalkDir;

pub const PROXY_ORDER: [&str; 6] = [
    "version.dll",
    "winmm.dll",
    "dbghelp.dll",
    "dinput8.dll",
    "dxgi.dll",
    "d3d12.dll",
];

fn is_render_path_proxy(name: &str) -> bool {
    name.eq_ignore_ascii_case("dxgi.dll") || name.eq_ignore_ascii_case("d3d12.dll")
}

fn contains_subslice(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() || needle.len() > haystack.len() {
        return false;
    }
    haystack.windows(needle.len()).any(|w| w == needle)
}

fn contains_ascii_or_utf16(bytes: &[u8], text: &str) -> bool {
    if contains_subslice(bytes, text.as_bytes()) {
        return true;
    }
    let utf16: Vec<u8> = text
        .encode_utf16()
        .flat_map(|u| u.to_le_bytes())
        .collect();
    contains_subslice(bytes, &utf16)
}

fn infer_foreign_mod_label(exe_dir: &Path, dll_name: &str, bytes: &[u8]) -> Option<String> {
    if exe_dir.join("OptiScaler.ini").is_file()
        || exe_dir.join("nvngx.ini").is_file()
        || contains_ascii_or_utf16(bytes, "OptiScaler")
    {
        return Some("OptiScaler".into());
    }
    if exe_dir.join("ReShade.ini").is_file() || contains_ascii_or_utf16(bytes, "ReShade") {
        return Some("ReShade".into());
    }
    if exe_dir.join("SpecialK.ini").is_file() || contains_ascii_or_utf16(bytes, "Special K") {
        return Some("Special K".into());
    }
    if exe_dir.join("dlssg_to_fsr3_amd_is_better.dll").is_file()
        || contains_ascii_or_utf16(bytes, "dlssg_to_fsr3")
    {
        return Some("dlssg-to-fsr3".into());
    }
    if dll_name.eq_ignore_ascii_case("dinput8.dll") && exe_dir.join("scripts").is_dir() {
        return Some("ASI Loader".into());
    }
    None
}

pub fn classify_existing_dll(
    path: &Path,
    active_hashes: &HashMap<String, String>,
    known_hashes: &HashMap<String, String>,
) -> ProxyRole {
    if !path.is_file() {
        return ProxyRole::Available;
    }
    let fname = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    if let Ok(hash) = sha256_file(path) {
        if let Some(expected) = active_hashes.get(&fname) {
            if expected.eq_ignore_ascii_case(&hash) {
                return ProxyRole::InstalledCurrent;
            }
        }
        if known_hashes.contains_key(&hash) {
            return ProxyRole::LegacyDlssgProxy;
        }
    }

    // High-confidence binary markers (zero false positives against foreign DLLs)
    if let Ok(bytes) = std::fs::read(path) {
        let has_cert_marker = contains_ascii_or_utf16(&bytes, "DLSSG for SM86")
            || contains_ascii_or_utf16(&bytes, "DLSSG Native Project");
        let has_dual_marker = contains_ascii_or_utf16(&bytes, "dlssg_sm86.ini")
            && contains_ascii_or_utf16(&bytes, "sm86_backend.dll");
        if has_cert_marker || has_dual_marker {
            return ProxyRole::LegacyDlssgProxy;
        }
        let label = path
            .parent()
            .and_then(|dir| infer_foreign_mod_label(dir, &fname, &bytes));
        return ProxyRole::ForeignConflict { label };
    }

    ProxyRole::ForeignConflict { label: None }
}

pub fn select_best_proxy(
    imports: &HashSet<String>,
    api: GraphicsApi,
    roles: &HashMap<String, ProxyRole>,
    available: &HashSet<String>,
) -> ProxyRecommendation {
    let vulkan_only = api == GraphicsApi::VulkanOnly;
    let mut skipped_conflicts = Vec::new();
    let mut candidates = Vec::with_capacity(PROXY_ORDER.len());

    for &name in &PROXY_ORDER {
        let role = roles
            .get(name)
            .cloned()
            .unwrap_or(ProxyRole::Available);
        let render_path = is_render_path_proxy(name);
        let excluded_for_vulkan = vulkan_only && render_path;
        let avail_in_pkg = available.contains(name);
        let imported = imports.contains(name);

        if matches!(role, ProxyRole::ForeignConflict { .. }) {
            skipped_conflicts.push(name.to_string());
        }

        candidates.push(ProxyCandidate {
            name: name.to_string(),
            imported,
            render_path,
            excluded_for_vulkan,
            available_in_package: avail_in_pkg,
            role,
        });
    }

    let is_usable = |c: &ProxyCandidate| -> bool {
        c.available_in_package
            && !c.excluded_for_vulkan
            && !matches!(c.role, ProxyRole::ForeignConflict { .. })
    };

    // Step A: Preferred — utility proxy (top 4) that is imported & conflict-free
    if let Some(c) = candidates.iter().find(|c| !c.render_path && is_usable(c) && c.imported) {
        return ProxyRecommendation {
            proxy_name: c.name.clone(),
            reason_code: "imported_utility".into(),
            skipped_conflicts,
            candidates,
        };
    }

    // Step B: Fallback — first conflict-free utility proxy (dynamic load)
    if let Some(c) = candidates.iter().find(|c| !c.render_path && is_usable(c)) {
        return ProxyRecommendation {
            proxy_name: c.name.clone(),
            reason_code: "dynamic_utility_default".into(),
            skipped_conflicts,
            candidates,
        };
    }

    // Step C: Last resort — render-path proxy (dxgi/d3d12), imported preferred
    if let Some(c) = candidates.iter().find(|c| c.render_path && is_usable(c) && c.imported) {
        return ProxyRecommendation {
            proxy_name: c.name.clone(),
            reason_code: "imported_render_path".into(),
            skipped_conflicts,
            candidates,
        };
    }
    if let Some(c) = candidates.iter().find(|c| c.render_path && is_usable(c)) {
        return ProxyRecommendation {
            proxy_name: c.name.clone(),
            reason_code: "fallback_render_path".into(),
            skipped_conflicts,
            candidates,
        };
    }

    ProxyRecommendation {
        proxy_name: String::new(),
        reason_code: "none_available".into(),
        skipped_conflicts,
        candidates,
    }
}

fn collect_pe_imports(path: &Path, out: &mut HashSet<String>) {
    let Ok(bytes) = std::fs::read(path) else {
        return;
    };
    let Ok(pe) = PeFile::from_bytes(&bytes) else {
        return;
    };
    if let Ok(imports) = pe.imports() {
        for desc in imports {
            if let Ok(dll) = desc.dll_name() {
                if let Ok(s) = dll.to_str() {
                    out.insert(s.to_ascii_lowercase());
                }
            }
        }
    }
    // Also inspect delay-load import directory (index 13) if present
    let dd = pe.data_directory();
    if let Some(delay_dir) = dd.get(pelite::image::IMAGE_DIRECTORY_ENTRY_DELAY_IMPORT) {
        if delay_dir.VirtualAddress != 0 && delay_dir.Size >= 32 {
            if let Ok(mut rva) = Ok::<u32, ()>(delay_dir.VirtualAddress) {
                for _ in 0..128 {
                    let Ok(entry_bytes) = pe.derva_slice::<u32>(rva, 8) else {
                        break;
                    };
                    let dll_name_rva = entry_bytes[1];
                    if dll_name_rva == 0 {
                        break;
                    }
                    if let Ok(cstr) = pe.derva_c_str(dll_name_rva) {
                        if let Ok(s) = cstr.to_str() {
                            out.insert(s.to_ascii_lowercase());
                        }
                    }
                    rva = rva.saturating_add(32);
                }
            }
        }
    }
}

fn read_pe_file_version(path: &Path) -> Option<(u16, String)> {
    let bytes = std::fs::read(path).ok()?;
    let pe = PeFile::from_bytes(&bytes).ok()?;
    let resources = pe.resources().ok()?;
    let version_info = resources.version_info().ok()?;
    if let Some(fixed) = version_info.fixed() {
        let major = fixed.dwFileVersion.Major;
        let minor = fixed.dwFileVersion.Minor;
        let patch = fixed.dwFileVersion.Patch;
        let build = fixed.dwFileVersion.Build;
        return Some((major, format!("{major}.{minor}.{patch}.{build}")));
    }
    None
}

pub fn detect_anticheat_for_game(
    game_name: &str,
    game_root: &Path,
    exe_path: &Path,
) -> AntiCheatStatus {
    // Never walk above `game_root` (e.g. `steamapps/common`) when a directory is passed as `exe_path`.
    let exe_dir = if exe_path == game_root || exe_path.is_dir() {
        exe_path
    } else {
        exe_path.parent().unwrap_or(game_root)
    };
    let mut names: Vec<String> = Vec::new();
    let mut tier = AntiCheatTier::None;
    let mut add = |label: &str, entry_tier: AntiCheatTier| {
        if !names.iter().any(|n| n == label) {
            names.push(label.to_string());
        }
        match (tier, entry_tier) {
            (AntiCheatTier::OnlineBlocked, _) | (_, AntiCheatTier::OnlineBlocked) => {
                tier = AntiCheatTier::OnlineBlocked;
            }
            (AntiCheatTier::HybridWarning, _) | (_, AntiCheatTier::HybridWarning) => {
                tier = AntiCheatTier::HybridWarning;
            }
            (AntiCheatTier::None, AntiCheatTier::None) => {}
        }
    };

    // 1. Known online multiplayer / competitive anti-cheat title & executable rulebook
    let name_low = game_name.to_ascii_lowercase();
    let root_low = game_root
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let exe_low = exe_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    let haystacks = [name_low.as_str(), root_low.as_str(), exe_low.as_str()];
    let matches_any = |needles: &[&str]| -> bool {
        needles
            .iter()
            .any(|needle| haystacks.iter().any(|h| h.contains(needle)))
    };

    // 1a. Pure online-only / competitive titles (no legitimate offline story mode — hard blocked)
    let online_only_rules: &[(&[&str], &str)] = &[
        (&["counter-strike", "cs2.exe", "csgo.exe", "cstrike"], "Valve Anti-Cheat (VAC)"),
        (&["dota 2", "dota2.exe", "team fortress 2", "tf_win64.exe"], "Valve Anti-Cheat (VAC)"),
        (&["apex legends", "r5apex"], "EasyAntiCheat"),
        (&["valorant", "league of legends"], "Riot Vanguard"),
        (&["call of duty", "warzone", "modern warfare", "black ops", "cod.exe"], "RICOCHET Anti-Cheat"),
        (&["fortnite"], "EasyAntiCheat / BattlEye"),
        (&["pubg", "tslgame"], "BattlEye / Anti-Cheat"),
        (&["rainbow six", "rainbowsix"], "BattlEye"),
        (&["overwatch"], "Blizzard Anti-Cheat"),
        (&["destiny 2", "destiny2"], "BattlEye"),
        (&["rustclient", "rust.exe"], "EasyAntiCheat"),
        (&["ea sports fc", "fifa ", "fc24", "fc25", "fc26", "battlefield", "bf2042", "madden"], "EA Anti-Cheat"),
        (&["helldivers 2", "helldivers2"], "nProtect GameGuard"),
        (&["the finals", "dead by daylight", "deadbydaylight", "fall guys", "fallguys", "lost ark", "for honor", "the division", "chivalry 2", "hell let loose", "insurgency", "paladins", "war thunder", "hunt: showdown", "huntgame"], "EasyAntiCheat"),
        (&["marvel rivals", "marvelrivals"], "NetEase Anti-Cheat"),
        (&["delta force"], "Anti-Cheat Expert (ACE)"),
        (&["escape from tarkov", "escapefromtarkov", "dayz"], "BattlEye"),
        (&["rocket league", "rocketleague"], "Online Multiplayer Protection"),
        (&["genshin impact", "genshinimpact", "honkai: star rail", "starrail", "zenless zone zero", "wuthering waves", "naraka"], "Kernel Anti-Cheat"),
        (&["black desert", "warframe", "sea of thieves", "albion online", "star citizen"], "Online Anti-Cheat"),
    ];

    for (patterns, ac_label) in online_only_rules {
        if matches_any(patterns) {
            add(ac_label, AntiCheatTier::OnlineBlocked);
        }
    }
    if name_low == "rust"
        || root_low == "rust"
        || name_low == "squad"
        || root_low == "squad"
        || exe_low.contains("squadgame")
        || name_low == "new world"
        || name_low.starts_with("new world:")
        || root_low == "new world"
        || exe_low.contains("newworld")
        || name_low == "smite"
        || name_low == "smite 2"
        || root_low == "smite"
        || root_low == "smite 2"
        || exe_low == "smite.exe"
        || exe_low == "smite2.exe"
    {
        add("EasyAntiCheat", AntiCheatTier::OnlineBlocked);
    }

    // 1b. Hybrid Story + Online titles (allowed for Story/Offline mode with persistent warning)
    let hybrid_rules: &[(&[&str], &str)] = &[
        (&["grand theft auto v", "gta5", "gtav"], "BattlEye"),
        (&["red dead redemption 2", "rdr2"], "Online Anti-Cheat"),
        (&["elden ring", "eldenring"], "EasyAntiCheat"),
        (&["armored core vi", "armoredcore6"], "EasyAntiCheat"),
        (&["space marine 2"], "EasyAntiCheat"),
        (&["sniper elite 5", "sniper elite: resistance"], "EasyAntiCheat"),
        (&["haloinfinite", "halo infinite", "halo: the master chief collection", "mcclauncher"], "EasyAntiCheat"),
        (&["arma 3", "arma3", "arma reforger"], "BattlEye"),
        (&["left 4 dead 2"], "Valve Anti-Cheat (VAC)"),
        (&["mortal kombat 1", "mk12", "mortal kombat 11", "mk11"], "Online Anti-Cheat"),
        (&["tekken 8", "polaris-win64", "street fighter 6", "streetfighter6"], "Online Anti-Cheat"),
        (&["xenoverse 2", "sparking! zero"], "EasyAntiCheat"),
        (&["watch_dogs2", "watch dogs 2", "watch dogs: legion"], "EasyAntiCheat / BattlEye"),
    ];

    for (patterns, ac_label) in hybrid_rules {
        if matches_any(patterns) {
            add(ac_label, AntiCheatTier::HybridWarning);
        }
    }

    // 2. Filesystem anti-cheat binary / directory signatures (strictly inside game_root / exe_dir)
    // Unclassified games with anti-cheat files default to HybridWarning (unless Vanguard / RICOCHET / mhyprot)
    let mut scan_roots = vec![game_root];
    if exe_dir != game_root && exe_dir.starts_with(game_root) {
        scan_roots.push(exe_dir);
    }
    for root in scan_roots {
        for entry in WalkDir::new(root)
            .max_depth(4)
            .into_iter()
            .filter_entry(|e| {
                if e.depth() == 0 {
                    return true;
                }
                if e.file_type().is_dir() {
                    let n = e.file_name().to_string_lossy().to_ascii_lowercase();
                    return !matches!(n.as_str(), "content" | "paks" | "movies" | "saved" | "dlssg_sm86");
                }
                true
            })
            .flatten()
        {
            let fname = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if fname.contains("easyanticheat") || fname == "start_protected_game.exe" {
                add("EasyAntiCheat", AntiCheatTier::HybridWarning);
            } else if fname.contains("battleye")
                || fname.starts_with("beservice")
                || fname.ends_with("_be.exe")
            {
                add("BattlEye", AntiCheatTier::HybridWarning);
            } else if fname.contains("eaanticheat") {
                add("EA Anti-Cheat", AntiCheatTier::HybridWarning);
            } else if fname == "vgk.sys" || fname == "vgc.exe" || fname.contains("vanguard") {
                add("Riot Vanguard", AntiCheatTier::OnlineBlocked);
            } else if fname.contains("anticheatexpert") || fname.contains("ace-guard") || fname.starts_with("sguard") {
                add("Anti-Cheat Expert (ACE)", AntiCheatTier::HybridWarning);
            } else if fname.contains("gameguard") || fname == "gameguard.des" {
                add("nProtect GameGuard", AntiCheatTier::HybridWarning);
            } else if fname == "x3.xem" || fname.contains("xigncode") {
                add("XIGNCODE3", AntiCheatTier::HybridWarning);
            } else if fname.contains("denuvo-anti-cheat") || fname == "denuvo-anti-cheat.sys" {
                add("Denuvo Anti-Cheat", AntiCheatTier::HybridWarning);
            } else if fname.contains("ricochet") || fname == "randgrid.sys" {
                add("RICOCHET Anti-Cheat", AntiCheatTier::OnlineBlocked);
            } else if fname.contains("mhyprot") || fname.contains("hoyokprotect") {
                add("Kernel Anti-Cheat", AntiCheatTier::OnlineBlocked);
            } else if fname.contains("punkbuster") || fname == "pbsvc.exe" {
                add("PunkBuster", AntiCheatTier::HybridWarning);
            } else if fname.contains("blackcipher") || fname.contains("equ8") {
                add("Kernel Anti-Cheat", AntiCheatTier::HybridWarning);
            }
        }
    }

    AntiCheatStatus {
        detected: !names.is_empty(),
        names,
        tier,
    }
}

pub fn detect_anticheat(game_root: &Path, exe_dir: &Path) -> AntiCheatStatus {
    detect_anticheat_for_game("", game_root, exe_dir)
}

pub fn analyze_game(
    game_root: &Path,
    exe_path: &Path,
    active_pkg: Option<&PackageInfo>,
    known_hashes: &HashMap<String, String>,
) -> GameAnalysis {
    let exe_dir = exe_path.parent().unwrap_or(game_root);

    // 1. Collect PE imports from rendering EXE + up to 12 co-located engine DLLs
    let mut imports: HashSet<String> = HashSet::new();
    collect_pe_imports(exe_path, &mut imports);

    if let Ok(rd) = std::fs::read_dir(exe_dir) {
        let mut engine_dlls = Vec::new();
        for entry in rd.flatten() {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if !name.ends_with(".dll") {
                continue;
            }
            if PROXY_ORDER.contains(&name.as_str()) {
                continue;
            }
            let priority = if name.contains("unityplayer")
                || name.contains("sl.interposer")
                || name.contains("engine")
                || name.contains("renderer")
                || name.contains("d3d12")
            {
                0
            } else {
                1
            };
            engine_dlls.push((priority, p));
        }
        engine_dlls.sort_by_key(|(prio, _)| *prio);
        for (_, dll_path) in engine_dlls.into_iter().take(12) {
            collect_pe_imports(&dll_path, &mut imports);
        }
    }

    // 2. Detect Graphics API
    let has_d3d12 = imports.contains("d3d12.dll")
        || imports.contains("dxgi.dll")
        || exe_dir.join("d3d12core.dll").is_file()
        || exe_dir.join("sl.interposer.dll").is_file();
    let has_vulkan = imports.contains("vulkan-1.dll");
    let graphics_api = if has_d3d12 {
        GraphicsApi::D3d12
    } else if has_vulkan {
        GraphicsApi::VulkanOnly
    } else {
        GraphicsApi::Unknown
    };

    // 3. Detect stock DLSS-G / SR / Streamline files (UE5 plugins sit up to depth 8; skip heavy asset folders)
    let mut dlssg_generation = DlssgGeneration::NotFound;
    let mut dlssg_version = None;
    let mut dlssg_path: Option<String> = None;
    let mut has_dlss_sr = false;
    let mut has_streamline = false;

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
        if fname == "nvngx_dlssg.dll" {
            dlssg_path = Some(entry.path().to_string_lossy().to_string());
            if let Some((major, ver_str)) = read_pe_file_version(entry.path()) {
                dlssg_version = Some(ver_str);
                dlssg_generation = if major <= 3 {
                    DlssgGeneration::GenA
                } else if major >= 310 {
                    DlssgGeneration::GenB
                } else {
                    DlssgGeneration::Unknown
                };
            } else {
                dlssg_generation = DlssgGeneration::Unknown;
            }
        } else if fname == "nvngx_dlss.dll" {
            has_dlss_sr = true;
        } else if fname == "sl.interposer.dll" || fname == "sl.dlss_g.dll" {
            has_streamline = true;
        }
    }

    // 4. Classify existing proxy filenames in exe_dir
    let empty_hashes = HashMap::new();
    let active_hashes = active_pkg.map(|p| &p.proxy_hashes).unwrap_or(&empty_hashes);
    let mut roles: HashMap<String, ProxyRole> = HashMap::new();
    let mut installed_proxy: Option<String> = None;
    let mut legacy_proxies: Vec<String> = Vec::new();
    let mut foreign_mods: Vec<String> = Vec::new();

    for &name in &PROXY_ORDER {
        let p = exe_dir.join(name);
        let role = classify_existing_dll(&p, active_hashes, known_hashes);
        match &role {
            ProxyRole::InstalledCurrent => {
                if installed_proxy.is_none() {
                    installed_proxy = Some(name.to_string());
                }
            }
            ProxyRole::LegacyDlssgProxy => {
                legacy_proxies.push(name.to_string());
            }
            ProxyRole::ForeignConflict { label } => {
                if let Some(l) = label {
                    if !foreign_mods.contains(l) {
                        foreign_mods.push(l.clone());
                    }
                }
            }
            ProxyRole::Available => {}
        }
        roles.insert(name.to_string(), role);
    }

    // Check foreign FG mod markers outside the 6 proxy names too
    if exe_dir.join("dlssg_to_fsr3_amd_is_better.dll").is_file()
        && !foreign_mods.iter().any(|m| m == "dlssg-to-fsr3")
    {
        foreign_mods.push("dlssg-to-fsr3".into());
    }
    if exe_dir.join("OptiScaler.ini").is_file()
        && !foreign_mods.iter().any(|m| m == "OptiScaler")
    {
        foreign_mods.push("OptiScaler".into());
    }

    let has_backend_dir = exe_dir
        .join("dlssg_sm86")
        .join("backend")
        .join("sm86_backend.dll")
        .is_file();

    let mut installed = false;
    let mut installed_external = false;
    let mut needs_upgrade = false;

    if installed_proxy.is_some() && has_backend_dir {
        installed = true;
        if let Some(pkg) = active_pkg {
            if let Ok(b_hash) =
                sha256_file(&exe_dir.join("dlssg_sm86").join("backend").join("sm86_backend.dll"))
            {
                if !b_hash.eq_ignore_ascii_case(&pkg.backend_hash) {
                    needs_upgrade = true;
                }
            }
        }
    } else if !legacy_proxies.is_empty() {
        // Legacy or another version of dlssg_for_sm86 installed manually
        installed = true;
        installed_external = true;
        if installed_proxy.is_none() {
            installed_proxy = legacy_proxies.first().cloned();
        }
        needs_upgrade = active_pkg.is_some();
    }

    // 5. Available proxies in active package
    let available: HashSet<String> = if let Some(pkg) = active_pkg {
        pkg.available_proxies.iter().cloned().collect()
    } else {
        PROXY_ORDER.iter().map(|s| s.to_string()).collect()
    };

    let recommendation = select_best_proxy(&imports, graphics_api.clone(), &roles, &available);

    // 6. Read existing dlssg_sm86.ini if present
    let ini_path = exe_dir.join("dlssg_sm86.ini");
    let (current_ini, ini_migration_notices) = if ini_path.is_file() {
        match std::fs::read_to_string(&ini_path) {
            Ok(raw) => {
                let (cfg, notices) = parse_ini(&raw);
                (Some(cfg), notices)
            }
            Err(_) => (None, Vec::new()),
        }
    } else {
        (None, Vec::new())
    };

    // 7. Anti-cheat scan (filesystem + known online multiplayer rulebook)
    let game_name = game_root
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    let anticheat = detect_anticheat_for_game(game_name, game_root, exe_path);

    GameAnalysis {
        exe_path: exe_path.to_string_lossy().to_string(),
        exe_dir: exe_dir.to_string_lossy().to_string(),
        graphics_api,
        dlssg_generation,
        dlssg_version,
        dlssg_path,
        has_dlss_sr,
        has_streamline,
        anticheat,
        foreign_mods,
        installed,
        installed_external,
        installed_proxy,
        installed_package_id: None,
        needs_upgrade,
        legacy_proxies,
        recommendation,
        current_ini,
        ini_migration_notices,
        has_swapped_dlls: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn skips_conflicting_version_dll_and_picks_imported_winmm() {
        let imports = HashSet::from([
            "version.dll".to_string(),
            "winmm.dll".to_string(),
            "d3d12.dll".to_string(),
        ]);
        let roles = HashMap::from([(
            "version.dll".to_string(),
            ProxyRole::ForeignConflict {
                label: Some("OptiScaler".into()),
            },
        )]);
        let avail: HashSet<String> = PROXY_ORDER.iter().map(|s| s.to_string()).collect();

        let rec = select_best_proxy(&imports, GraphicsApi::D3d12, &roles, &avail);
        assert_eq!(rec.proxy_name, "winmm.dll");
        assert!(rec.skipped_conflicts.contains(&"version.dll".to_string()));
    }

    #[test]
    fn falls_back_to_utility_proxy_before_render_path_when_no_utility_imported() {
        let imports = HashSet::from(["d3d12.dll".to_string(), "dxgi.dll".to_string()]);
        let roles = HashMap::new();
        let avail: HashSet<String> = PROXY_ORDER.iter().map(|s| s.to_string()).collect();

        let rec = select_best_proxy(&imports, GraphicsApi::D3d12, &roles, &avail);
        assert_eq!(rec.proxy_name, "version.dll");
    }

    #[test]
    fn vulkan_only_never_selects_dxgi_or_d3d12() {
        let imports = HashSet::from(["vulkan-1.dll".to_string()]);
        let roles = HashMap::from([
            ("version.dll".to_string(), ProxyRole::ForeignConflict { label: None }),
            ("winmm.dll".to_string(), ProxyRole::ForeignConflict { label: None }),
            ("dbghelp.dll".to_string(), ProxyRole::ForeignConflict { label: None }),
            ("dinput8.dll".to_string(), ProxyRole::ForeignConflict { label: None }),
        ]);
        let avail: HashSet<String> = PROXY_ORDER.iter().map(|s| s.to_string()).collect();

        let rec = select_best_proxy(&imports, GraphicsApi::VulkanOnly, &roles, &avail);
        assert!(rec.proxy_name.is_empty());
    }

    #[test]
    fn classifies_legacy_dlssg_proxy_vs_foreign_optiscaler_without_false_positives() {
        let tmp = tempdir().unwrap();
        let legacy = tmp.path().join("winmm.dll");
        std::fs::write(&legacy, b"MZ...dlssg_sm86.ini...sm86_backend.dll...").unwrap();

        let foreign = tmp.path().join("dxgi.dll");
        std::fs::write(&foreign, b"MZ...OptiScaler proxy binary...").unwrap();
        std::fs::write(tmp.path().join("OptiScaler.ini"), b"[OptiScaler]").unwrap();

        let empty_hashes = HashMap::new();
        assert_eq!(
            classify_existing_dll(&legacy, &empty_hashes, &empty_hashes),
            ProxyRole::LegacyDlssgProxy
        );
        assert_eq!(
            classify_existing_dll(&foreign, &empty_hashes, &empty_hashes),
            ProxyRole::ForeignConflict {
                label: Some("OptiScaler".into())
            }
        );
    }

    #[test]
    fn detects_deep_ue5_streamline_dlssg_at_depth_7() {
        let tmp = tempdir().unwrap();
        let root = tmp.path().join("SILENT HILL 2");
        let exe_dir = root.join("SHProto").join("Binaries").join("Win64");
        let sl_dir = root
            .join("SHProto")
            .join("Plugins")
            .join("Streamline")
            .join("Binaries")
            .join("ThirdParty")
            .join("Win64");
        std::fs::create_dir_all(&exe_dir).unwrap();
        std::fs::create_dir_all(&sl_dir).unwrap();
        let exe = exe_dir.join("SHProto-Win64-Shipping.exe");
        std::fs::write(&exe, b"MZ").unwrap();
        let dlssg = sl_dir.join("nvngx_dlssg.dll");
        std::fs::write(&dlssg, b"stub-dlssg").unwrap();
        std::fs::write(sl_dir.join("sl.dlss_g.dll"), b"stub-sl").unwrap();

        let analysis = analyze_game(&root, &exe, None, &HashMap::new());
        assert!(analysis.has_streamline);
        assert_eq!(
            analysis.dlssg_path.as_deref(),
            Some(dlssg.to_string_lossy().as_ref())
        );
    }

    #[test]
    fn detects_apex_cs2_mk1_and_allows_silent_hill_2() {
        let tmp = tempdir().unwrap();
        let cs2 = detect_anticheat_for_game(
            "Counter-Strike 2",
            &tmp.path().join("Counter-Strike Global Offensive"),
            &tmp.path().join("cs2.exe"),
        );
        assert!(cs2.detected);
        assert!(cs2.is_hard_blocked());
        assert!(cs2.names.iter().any(|n| n.contains("VAC")));

        let apex = detect_anticheat_for_game(
            "Apex Legends",
            &tmp.path().join("Apex Legends"),
            &tmp.path().join("r5apex.exe"),
        );
        assert!(apex.detected);
        assert!(apex.is_hard_blocked());

        let mk1 = detect_anticheat_for_game(
            "Mortal Kombat 1",
            &tmp.path().join("Mortal Kombat 1"),
            &tmp.path().join("MK12.exe"),
        );
        assert!(mk1.detected);
        assert!(mk1.is_hybrid_warning());

        let gta = detect_anticheat_for_game(
            "Grand Theft Auto V",
            &tmp.path().join("Grand Theft Auto V"),
            &tmp.path().join("GTA5.exe"),
        );
        assert!(gta.detected);
        assert!(gta.is_hybrid_warning());
        assert!(!gta.is_hard_blocked());

        let elden = detect_anticheat_for_game(
            "ELDEN RING",
            &tmp.path().join("ELDEN RING"),
            &tmp.path().join("eldenring.exe"),
        );
        assert!(elden.detected);
        assert!(elden.is_hybrid_warning());
        assert!(!elden.is_hard_blocked());

        let sh2 = detect_anticheat_for_game(
            "SILENT HILL 2",
            &tmp.path().join("SILENT HILL 2"),
            &tmp.path().join("SHProto-Win64-Shipping.exe"),
        );
        assert!(!sh2.detected);
        assert_eq!(sh2.tier, AntiCheatTier::None);
    }

    #[test]
    fn detects_easy_anti_cheat_and_battleye() {
        let tmp = tempdir().unwrap();
        let eac_dir = tmp.path().join("EasyAntiCheat");
        std::fs::create_dir_all(&eac_dir).unwrap();
        std::fs::write(eac_dir.join("EasyAntiCheat_EOS_Setup.exe"), b"stub").unwrap();

        let ac = detect_anticheat(tmp.path(), tmp.path());
        assert!(ac.detected);
        assert!(ac.names.iter().any(|n| n.contains("EasyAntiCheat")));
    }

    #[test]
    fn does_not_leak_anticheat_from_sibling_game_folder() {
        let tmp = tempdir().unwrap();
        let common = tmp.path().join("steamapps").join("common");
        let sh2_root = common.join("SILENT HILL 2");
        let ea_sibling = common.join("Battlefield 6").join("EAAntiCheat");
        std::fs::create_dir_all(&sh2_root).unwrap();
        std::fs::create_dir_all(&ea_sibling).unwrap();
        std::fs::write(ea_sibling.join("EAAntiCheat.GameServiceLauncher.exe"), b"stub").unwrap();

        let ac = detect_anticheat_for_game("SILENT HILL 2", &sh2_root, &sh2_root);
        assert!(
            !ac.detected,
            "Sibling folder anti-cheat leaked into SILENT HILL 2: {:?}",
            ac.names
        );
    }

    #[test]
    fn does_not_false_positive_squad_or_new_world_substrings() {
        let tmp = tempdir().unwrap();

        let mowas = detect_anticheat_for_game(
            "Men of War: Assault Squad 2",
            &tmp.path().join("Men of War Assault Squad 2"),
            &tmp.path().join("mowas_2.exe"),
        );
        assert!(!mowas.detected, "Assault Squad 2 must not trigger Squad EAC: {:?}", mowas.names);

        let layton = detect_anticheat_for_game(
            "Professor Layton and the New World of Steam",
            &tmp.path().join("Professor Layton and the New World of Steam"),
            &tmp.path().join("LaytonGame.exe"),
        );
        assert!(!layton.detected, "Professor Layton must not trigger New World EAC: {:?}", layton.names);

        let squad = detect_anticheat_for_game(
            "Squad",
            &tmp.path().join("Squad"),
            &tmp.path().join("SquadGame.exe"),
        );
        assert!(squad.detected);

        let nw = detect_anticheat_for_game(
            "New World: Aeternum",
            &tmp.path().join("New World"),
            &tmp.path().join("NewWorld.exe"),
        );
        assert!(nw.detected);
    }
}
