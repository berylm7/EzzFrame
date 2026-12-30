use crate::analyzer::detect_anticheat_for_game;
use crate::arabic_patches::detect_ue_paks_mods_dir;
use crate::installer::is_game_exe_running;
use crate::models::{
    AppError, BackupRecord, GameEntry, GameModStatus, InstalledGameMod, ModPrerequisiteStatus,
};
use crate::packages::normalize_release_tag;
use serde::Deserialize;
use std::collections::HashSet;
use std::fs::File;
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use walkdir::WalkDir;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileKind {
    Rdr2,
    Gta5,
    Cyberpunk2077,
    Witcher3,
    BethesdaData,
    ReEngine(&'static str),
    UnrealEngine,
    UnityBepInEx,
    ModsSubdir,
    Generic,
}

#[derive(Debug, Clone, Copy)]
struct CuratedGameDef {
    profile_id: &'static str,
    nexus_domain: &'static str,
    kind: ProfileKind,
    steam_app_ids: &'static [&'static str],
    name_tokens: &'static [&'static str],
    exe_names: &'static [&'static str],
}

const CURATED_GAMES: &[CuratedGameDef] = &[
    CuratedGameDef {
        profile_id: "rdr2",
        nexus_domain: "reddeadredemption2",
        kind: ProfileKind::Rdr2,
        steam_app_ids: &["1174180"],
        name_tokens: &["red dead redemption 2", "rdr2"],
        exe_names: &["rdr2.exe"],
    },
    CuratedGameDef {
        profile_id: "gta5",
        nexus_domain: "gta5",
        kind: ProfileKind::Gta5,
        steam_app_ids: &["271590", "3240220"],
        name_tokens: &["grand theft auto v", "gta v", "gta 5", "gtav"],
        exe_names: &["gta5.exe", "gta5_enhanced.exe"],
    },
    CuratedGameDef {
        profile_id: "cyberpunk2077",
        nexus_domain: "cyberpunk2077",
        kind: ProfileKind::Cyberpunk2077,
        steam_app_ids: &["1091500"],
        name_tokens: &["cyberpunk 2077"],
        exe_names: &["cyberpunk2077.exe"],
    },
    CuratedGameDef {
        profile_id: "witcher3",
        nexus_domain: "witcher3",
        kind: ProfileKind::Witcher3,
        steam_app_ids: &["292030"],
        name_tokens: &["witcher 3", "the witcher 3"],
        exe_names: &["witcher3.exe"],
    },
    CuratedGameDef {
        profile_id: "skyrimse",
        nexus_domain: "skyrimspecialedition",
        kind: ProfileKind::BethesdaData,
        steam_app_ids: &["489830"],
        name_tokens: &["skyrim special edition", "skyrim anniversary"],
        exe_names: &["skyrimse.exe"],
    },
    CuratedGameDef {
        profile_id: "fallout4",
        nexus_domain: "fallout4",
        kind: ProfileKind::BethesdaData,
        steam_app_ids: &["377160"],
        name_tokens: &["fallout 4"],
        exe_names: &["fallout4.exe"],
    },
    CuratedGameDef {
        profile_id: "starfield",
        nexus_domain: "starfield",
        kind: ProfileKind::BethesdaData,
        steam_app_ids: &["1716740"],
        name_tokens: &["starfield"],
        exe_names: &["starfield.exe"],
    },
    CuratedGameDef {
        profile_id: "re4",
        nexus_domain: "residentevil42023",
        kind: ProfileKind::ReEngine("RE4.zip"),
        steam_app_ids: &["2050650"],
        name_tokens: &["resident evil 4", "biohazard re:4"],
        exe_names: &["re4.exe"],
    },
    CuratedGameDef {
        profile_id: "re2",
        nexus_domain: "residentevil22019",
        kind: ProfileKind::ReEngine("RE2.zip"),
        steam_app_ids: &["883710"],
        name_tokens: &["resident evil 2", "biohazard re:2"],
        exe_names: &["re2.exe"],
    },
    CuratedGameDef {
        profile_id: "re3",
        nexus_domain: "residentevil32020",
        kind: ProfileKind::ReEngine("RE3.zip"),
        steam_app_ids: &["952060"],
        name_tokens: &["resident evil 3", "biohazard re:3"],
        exe_names: &["re3.exe"],
    },
    CuratedGameDef {
        profile_id: "re8",
        nexus_domain: "residentevilvillage",
        kind: ProfileKind::ReEngine("RE8.zip"),
        steam_app_ids: &["1196590"],
        name_tokens: &["resident evil village"],
        exe_names: &["re8.exe"],
    },
    CuratedGameDef {
        profile_id: "re7",
        nexus_domain: "residentevil7",
        kind: ProfileKind::ReEngine("RE7.zip"),
        steam_app_ids: &["418370"],
        name_tokens: &["resident evil 7"],
        exe_names: &["re7.exe"],
    },
    CuratedGameDef {
        profile_id: "dmc5",
        nexus_domain: "devilmaycry5",
        kind: ProfileKind::ReEngine("DMC5.zip"),
        steam_app_ids: &["601150"],
        name_tokens: &["devil may cry 5"],
        exe_names: &["devilmaycry5.exe"],
    },
    CuratedGameDef {
        profile_id: "dd2",
        nexus_domain: "dragonsdogma2",
        kind: ProfileKind::ReEngine("DD2.zip"),
        steam_app_ids: &["2054970"],
        name_tokens: &["dragon's dogma 2", "dragons dogma 2"],
        exe_names: &["dd2.exe"],
    },
    CuratedGameDef {
        profile_id: "mhwilds",
        nexus_domain: "monsterhunterwilds",
        kind: ProfileKind::ReEngine("MHWILDS.zip"),
        steam_app_ids: &["2246340"],
        name_tokens: &["monster hunter wilds"],
        exe_names: &["monsterhunterwilds.exe"],
    },
    CuratedGameDef {
        profile_id: "mhrise",
        nexus_domain: "monsterhunterrise",
        kind: ProfileKind::ReEngine("MHRISE.zip"),
        steam_app_ids: &["1446780"],
        name_tokens: &["monster hunter rise"],
        exe_names: &["monsterhunterrise.exe"],
    },
    CuratedGameDef {
        profile_id: "hogwartslegacy",
        nexus_domain: "hogwartslegacy",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["990080"],
        name_tokens: &["hogwarts legacy"],
        exe_names: &["hogwartslegacy.exe"],
    },
    CuratedGameDef {
        profile_id: "wukong",
        nexus_domain: "blackmythwukong",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["2358720"],
        name_tokens: &["black myth: wukong", "black myth wukong"],
        exe_names: &["b1-win64-shipping.exe"],
    },
    CuratedGameDef {
        profile_id: "silenthill2",
        nexus_domain: "silenthill2",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["2124490"],
        name_tokens: &["silent hill 2"],
        exe_names: &["shproto-win64-shipping.exe"],
    },
    CuratedGameDef {
        profile_id: "expedition33",
        nexus_domain: "clairobscurexpedition33",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["1903340"],
        name_tokens: &["expedition 33", "clair obscur"],
        exe_names: &["sandfall-win64-shipping.exe"],
    },
    CuratedGameDef {
        profile_id: "oblivionremastered",
        nexus_domain: "oblivionremastered",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["2623190"],
        name_tokens: &["oblivion remastered"],
        exe_names: &["oblivionremastered-win64-shipping.exe"],
    },
    CuratedGameDef {
        profile_id: "liesofp",
        nexus_domain: "liesofp",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["1627720"],
        name_tokens: &["lies of p"],
        exe_names: &["lop-win64-shipping.exe"],
    },
    CuratedGameDef {
        profile_id: "stalker2",
        nexus_domain: "stalker2heartofchornobyl",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["1643320"],
        name_tokens: &["s.t.a.l.k.e.r. 2", "stalker 2"],
        exe_names: &["stalker2-win64-shipping.exe"],
    },
    CuratedGameDef {
        profile_id: "ff7remake",
        nexus_domain: "finalfantasy7remake",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["1462040"],
        name_tokens: &["final fantasy vii remake"],
        exe_names: &["ff7remake_.exe"],
    },
    CuratedGameDef {
        profile_id: "ff7rebirth",
        nexus_domain: "finalfantasy7rebirth",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["2909400"],
        name_tokens: &["final fantasy vii rebirth"],
        exe_names: &["ff7rebirth_.exe"],
    },
    CuratedGameDef {
        profile_id: "stellarblade",
        nexus_domain: "stellarblade",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["3489700"],
        name_tokens: &["stellar blade"],
        exe_names: &["sb-win64-shipping.exe"],
    },
    CuratedGameDef {
        profile_id: "palworld",
        nexus_domain: "palworld",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["1623730"],
        name_tokens: &["palworld"],
        exe_names: &["palworld-win64-shipping.exe"],
    },
    CuratedGameDef {
        profile_id: "daysgone",
        nexus_domain: "daysgone",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["1259420"],
        name_tokens: &["days gone"],
        exe_names: &["daysgone.exe"],
    },
    CuratedGameDef {
        profile_id: "arkhamknight",
        nexus_domain: "batmanarkhamknight",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["208650"],
        name_tokens: &["arkham knight"],
        exe_names: &["batmanak.exe"],
    },
    CuratedGameDef {
        profile_id: "kcd2",
        nexus_domain: "kingdomcomedeliverance2",
        kind: ProfileKind::ModsSubdir,
        steam_app_ids: &["1771300"],
        name_tokens: &["kingdom come: deliverance ii", "kingdom come deliverance 2"],
        exe_names: &["kingdomcome.exe"],
    },
    CuratedGameDef {
        profile_id: "kcd1",
        nexus_domain: "kingdomcomedeliverance",
        kind: ProfileKind::ModsSubdir,
        steam_app_ids: &["379430"],
        name_tokens: &["kingdom come: deliverance"],
        exe_names: &[],
    },
    CuratedGameDef {
        profile_id: "stardewvalley",
        nexus_domain: "stardewvalley",
        kind: ProfileKind::ModsSubdir,
        steam_app_ids: &["413150"],
        name_tokens: &["stardew valley"],
        exe_names: &["stardew valley.exe"],
    },
    CuratedGameDef {
        profile_id: "hollowknight",
        nexus_domain: "hollowknight",
        kind: ProfileKind::UnityBepInEx,
        steam_app_ids: &["367520"],
        name_tokens: &["hollow knight"],
        exe_names: &["hollow_knight.exe"],
    },
    CuratedGameDef {
        profile_id: "subnautica",
        nexus_domain: "subnautica",
        kind: ProfileKind::UnityBepInEx,
        steam_app_ids: &["264710"],
        name_tokens: &["subnautica"],
        exe_names: &["subnautica.exe"],
    },
    CuratedGameDef {
        profile_id: "eldenring",
        nexus_domain: "eldenring",
        kind: ProfileKind::Generic,
        steam_app_ids: &["1245620"],
        name_tokens: &["elden ring"],
        exe_names: &["eldenring.exe"],
    },
    CuratedGameDef {
        profile_id: "sekiro",
        nexus_domain: "sekiro",
        kind: ProfileKind::Generic,
        steam_app_ids: &["814380"],
        name_tokens: &["sekiro"],
        exe_names: &["sekiro.exe"],
    },
    CuratedGameDef {
        profile_id: "godofwar",
        nexus_domain: "godofwar",
        kind: ProfileKind::Generic,
        steam_app_ids: &["1593500"],
        name_tokens: &["god of war"],
        exe_names: &["gow.exe"],
    },
    CuratedGameDef {
        profile_id: "gowragnarok",
        nexus_domain: "godofwarragnarok",
        kind: ProfileKind::Generic,
        steam_app_ids: &["2322010"],
        name_tokens: &["god of war ragnarok", "god of war ragnarök"],
        exe_names: &["gowr.exe"],
    },
    CuratedGameDef {
        profile_id: "spidermanremastered",
        nexus_domain: "marvelsspidermanremastered",
        kind: ProfileKind::Generic,
        steam_app_ids: &["1817070"],
        name_tokens: &["spider-man remastered"],
        exe_names: &["spider-man.exe"],
    },
    CuratedGameDef {
        profile_id: "spidermanmiles",
        nexus_domain: "spidermanmilesmorales",
        kind: ProfileKind::Generic,
        steam_app_ids: &["1817190"],
        name_tokens: &["miles morales"],
        exe_names: &["milesmorales.exe"],
    },
    CuratedGameDef {
        profile_id: "spiderman2",
        nexus_domain: "marvelsspiderman2",
        kind: ProfileKind::Generic,
        steam_app_ids: &["2651280"],
        name_tokens: &["spider-man 2"],
        exe_names: &["spider-man2.exe"],
    },
    CuratedGameDef {
        profile_id: "tlou1",
        nexus_domain: "thelastofuspart1",
        kind: ProfileKind::Generic,
        steam_app_ids: &["1888930"],
        name_tokens: &["last of us part i", "last of us part 1"],
        exe_names: &["tlou-i.exe"],
    },
    CuratedGameDef {
        profile_id: "tlou2",
        nexus_domain: "thelastofuspart2",
        kind: ProfileKind::Generic,
        steam_app_ids: &["2531310"],
        name_tokens: &["last of us part ii", "last of us part 2"],
        exe_names: &["tlou-ii.exe"],
    },
    CuratedGameDef {
        profile_id: "ghostoftsushima",
        nexus_domain: "ghostoftsushima",
        kind: ProfileKind::Generic,
        steam_app_ids: &["2215430"],
        name_tokens: &["ghost of tsushima"],
        exe_names: &["ghostoftsushima.exe"],
    },
    CuratedGameDef {
        profile_id: "bg3",
        nexus_domain: "baldursgate3",
        kind: ProfileKind::Generic,
        steam_app_ids: &["1086940"],
        name_tokens: &["baldur's gate 3", "baldurs gate 3"],
        exe_names: &["bg3.exe", "bg3_dx11.exe"],
    },
    CuratedGameDef {
        profile_id: "control",
        nexus_domain: "control",
        kind: ProfileKind::Generic,
        steam_app_ids: &["870780"],
        name_tokens: &["control"],
        exe_names: &["control_dx12.exe", "control_dx11.exe"],
    },
    CuratedGameDef {
        profile_id: "alanwake2",
        nexus_domain: "alanwake2",
        kind: ProfileKind::Generic,
        steam_app_ids: &[],
        name_tokens: &["alan wake 2", "alan wake ii"],
        exe_names: &["alanwake2.exe"],
    },
    CuratedGameDef {
        profile_id: "horizonzerodawn",
        nexus_domain: "horizonzerodawn",
        kind: ProfileKind::Generic,
        steam_app_ids: &["1151640", "2561580"],
        name_tokens: &["horizon zero dawn"],
        exe_names: &["horizonzerodawn.exe"],
    },
    CuratedGameDef {
        profile_id: "horizonforbiddenwest",
        nexus_domain: "horizonforbiddenwest",
        kind: ProfileKind::Generic,
        steam_app_ids: &["2420110"],
        name_tokens: &["horizon forbidden west"],
        exe_names: &["horizonforbiddenwest.exe"],
    },
    CuratedGameDef {
        profile_id: "dyinglight2",
        nexus_domain: "dyinglight2",
        kind: ProfileKind::Generic,
        steam_app_ids: &["534380"],
        name_tokens: &["dying light 2"],
        exe_names: &["dyinglightgame_x64_rwdi.exe"],
    },
    CuratedGameDef {
        profile_id: "nomanssky",
        nexus_domain: "nomanssky",
        kind: ProfileKind::Generic,
        steam_app_ids: &["275850"],
        name_tokens: &["no man's sky", "no mans sky"],
        exe_names: &["nms.exe"],
    },
];

#[derive(Debug, Clone)]
pub struct ResolvedProfile {
    pub profile_id: String,
    pub kind: ProfileKind,
    pub nexus_url: String,
    pub nexus_direct_match: bool,
}

fn percent_encode_query(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push_str("%20"),
            _ => {
                out.push_str(&format!("%{:02X}", b));
            }
        }
    }
    out
}

fn detect_unity_game(game_root: &Path) -> bool {
    if game_root.join("UnityPlayer.dll").is_file() {
        return true;
    }
    if let Ok(rd) = std::fs::read_dir(game_root) {
        for entry in rd.flatten() {
            if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
                if name.ends_with("_data") && entry.path().join("Managed").is_dir() {
                    return true;
                }
            }
        }
    }
    false
}

fn detect_re_engine_game(game_root: &Path) -> bool {
    game_root.join("re_chunk_000.pak").is_file()
}

pub fn resolve_game_mod_profile(game: &GameEntry) -> ResolvedProfile {
    let root = Path::new(&game.root_dir);
    let exe_name = Path::new(&game.exe_path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let name_low = game.name.to_ascii_lowercase();

    // 1. Exact Steam App ID match
    if let Some(ref sid) = game.steam_app_id {
        let trimmed = sid.trim();
        if let Some(def) = CURATED_GAMES
            .iter()
            .find(|d| d.steam_app_ids.contains(&trimmed))
        {
            return ResolvedProfile {
                profile_id: def.profile_id.to_string(),
                kind: def.kind,
                nexus_url: format!("https://www.nexusmods.com/{}/mods/", def.nexus_domain),
                nexus_direct_match: true,
            };
        }
    }

    // 2. Exact executable filename match
    if !exe_name.is_empty() {
        if let Some(def) = CURATED_GAMES
            .iter()
            .find(|d| d.exe_names.iter().any(|e| *e == exe_name))
        {
            return ResolvedProfile {
                profile_id: def.profile_id.to_string(),
                kind: def.kind,
                nexus_url: format!("https://www.nexusmods.com/{}/mods/", def.nexus_domain),
                nexus_direct_match: true,
            };
        }
    }

    // 3. Name token match (longer tokens checked first via curated order; exact word/substring)
    // Sort by longest matching token to avoid "god of war" beating "god of war ragnarok"
    let mut best_name_match: Option<(usize, &CuratedGameDef)> = None;
    for def in CURATED_GAMES {
        for tok in def.name_tokens {
            if name_low.contains(tok) {
                let score = tok.len();
                if best_name_match.map(|(s, _)| score > s).unwrap_or(true) {
                    best_name_match = Some((score, def));
                }
            }
        }
    }
    if let Some((_, def)) = best_name_match {
        return ResolvedProfile {
            profile_id: def.profile_id.to_string(),
            kind: def.kind,
            nexus_url: format!("https://www.nexusmods.com/{}/mods/", def.nexus_domain),
            nexus_direct_match: true,
        };
    }

    // 4. Engine auto-detection for any other game in the user's library
    let fallback_nexus = format!(
        "https://www.nexusmods.com/games?keyword={}",
        percent_encode_query(game.name.trim())
    );
    if detect_ue_paks_mods_dir(root).is_some() {
        return ResolvedProfile {
            profile_id: "unreal-auto".into(),
            kind: ProfileKind::UnrealEngine,
            nexus_url: fallback_nexus,
            nexus_direct_match: false,
        };
    }
    if detect_re_engine_game(root) {
        return ResolvedProfile {
            profile_id: "re-engine-auto".into(),
            kind: ProfileKind::ReEngine("REFramework.zip"),
            nexus_url: fallback_nexus,
            nexus_direct_match: false,
        };
    }
    if detect_unity_game(root) {
        return ResolvedProfile {
            profile_id: "unity-auto".into(),
            kind: ProfileKind::UnityBepInEx,
            nexus_url: fallback_nexus,
            nexus_direct_match: false,
        };
    }

    ResolvedProfile {
        profile_id: "generic".into(),
        kind: ProfileKind::Generic,
        nexus_url: fallback_nexus,
        nexus_direct_match: false,
    }
}

#[derive(Debug, Clone)]
enum PrereqDownloadSpec {
    GitHubZip {
        repo: &'static str,
        asset_match: AssetMatcher,
        extract_only_file: Option<&'static str>,
        create_subdirs: &'static [&'static str],
    },
    ManualDrop,
}

#[derive(Debug, Clone, Copy)]
enum AssetMatcher {
    ExactOrFallback(&'static str, &'static str),
    PrefixAndNotContains(&'static str, &'static str),
    ContainsAndEndsWith(&'static str, &'static str),
}

impl AssetMatcher {
    fn matches(&self, asset_name: &str) -> bool {
        let low = asset_name.to_ascii_lowercase();
        if !low.ends_with(".zip") {
            return false;
        }
        match *self {
            AssetMatcher::ExactOrFallback(exact, fallback) => {
                low == exact.to_ascii_lowercase() || low == fallback.to_ascii_lowercase()
            }
            AssetMatcher::PrefixAndNotContains(prefix, excluded) => {
                low.starts_with(&prefix.to_ascii_lowercase())
                    && (excluded.is_empty() || !low.contains(&excluded.to_ascii_lowercase()))
            }
            AssetMatcher::ContainsAndEndsWith(sub, suffix) => {
                low.contains(&sub.to_ascii_lowercase()) && low.ends_with(&suffix.to_ascii_lowercase())
            }
        }
    }
}

#[derive(Debug, Clone)]
struct PrereqDef {
    id: &'static str,
    name: &'static str,
    description_ar: &'static str,
    description_en: &'static str,
    official_url: &'static str,
    drop_hint_ar: Option<&'static str>,
    drop_hint_en: Option<&'static str>,
    spec: PrereqDownloadSpec,
    detect_fn: fn(&Path) -> bool,
}

fn has_file_ci(dir: &Path, name: &str) -> bool {
    if dir.join(name).is_file() {
        return true;
    }
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            if e.file_type().map(|t| t.is_file()).unwrap_or(false)
                && e.file_name().to_string_lossy().eq_ignore_ascii_case(name)
            {
                return true;
            }
        }
    }
    false
}

fn detect_rdr2_asi_loader(root: &Path) -> bool {
    has_file_ci(root, "dinput8.dll") || has_file_ci(root, "version.dll")
}
fn detect_rdr2_scripthook(root: &Path) -> bool {
    has_file_ci(root, "ScriptHookRDR2.dll")
}
fn detect_rdr2_lml(root: &Path) -> bool {
    has_file_ci(root, "vfs.asi") && root.join("lml").is_dir()
}
fn detect_gtav_scripthook(root: &Path) -> bool {
    has_file_ci(root, "ScriptHookV.dll")
}
fn detect_gtav_shvdn(root: &Path) -> bool {
    has_file_ci(root, "ScriptHookVDotNet.asi")
}
fn detect_cp_red4ext(root: &Path) -> bool {
    root.join("red4ext").join("RED4ext.dll").is_file()
}
fn detect_cp_cet(root: &Path) -> bool {
    root.join("bin")
        .join("x64")
        .join("plugins")
        .join("cyber_engine_tweaks.asi")
        .is_file()
}
fn detect_cp_redscript(root: &Path) -> bool {
    root.join("engine").join("tools").join("scc.exe").is_file()
}
fn detect_cp_archivexl(root: &Path) -> bool {
    root.join("red4ext")
        .join("plugins")
        .join("ArchiveXL")
        .join("ArchiveXL.dll")
        .is_file()
}
fn detect_cp_tweakxl(root: &Path) -> bool {
    root.join("red4ext")
        .join("plugins")
        .join("TweakXL")
        .join("TweakXL.dll")
        .is_file()
}
fn detect_reframework(root: &Path) -> bool {
    has_file_ci(root, "dinput8.dll") && root.join("reframework").is_dir()
}
fn detect_bepinex5(root: &Path) -> bool {
    root.join("BepInEx").join("core").join("BepInEx.dll").is_file()
}

fn prereqs_for_profile(kind: ProfileKind) -> Vec<PrereqDef> {
    match kind {
        ProfileKind::Rdr2 => vec![
            PrereqDef {
                id: "ultimate-asi-loader",
                name: "Ultimate ASI Loader",
                description_ar: "مشغّل ملفات .asi الأساسي — مفتوح المصدر ويُثبّت بضغطة زر",
                description_en: "Core .asi plugin loader — open-source, 1-click install from GitHub",
                official_url: "https://github.com/ThirteenAG/Ultimate-ASI-Loader/releases",
                drop_hint_ar: None,
                drop_hint_en: None,
                spec: PrereqDownloadSpec::GitHubZip {
                    repo: "ThirteenAG/Ultimate-ASI-Loader",
                    asset_match: AssetMatcher::ExactOrFallback(
                        "Ultimate-ASI-Loader-NoPDB_x64.zip",
                        "Ultimate-ASI-Loader_x64.zip",
                    ),
                    extract_only_file: Some("dinput8.dll"),
                    create_subdirs: &[],
                },
                detect_fn: detect_rdr2_asi_loader,
            },
            PrereqDef {
                id: "scripthook-rdr2",
                name: "Script Hook RDR2",
                description_ar: "مطلوب لتشغيل أغلب مودات السكربتات (.asi) في Red Dead Redemption 2",
                description_en: "Required by most .asi script mods in Red Dead Redemption 2",
                official_url: "https://www.dev-c.com/rdr2/scripthookrdr2/",
                drop_hint_ar: Some("حمّل ملف الـ ZIP من الموقع الرسمي ثم اسحبه هنا وسيثبته FrameShift تلقائياً"),
                drop_hint_en: Some("Download the ZIP from the official site and drop it here — FrameShift installs it cleanly"),
                spec: PrereqDownloadSpec::ManualDrop,
                detect_fn: detect_rdr2_scripthook,
            },
            PrereqDef {
                id: "lml-rdr2",
                name: "Lenny's Mod Loader (LML)",
                description_ar: "مطلوب لمودات الملابس، الشخصيات، والأسلحة التي توضع داخل مجلد lml",
                description_en: "Required for model, texture, and asset mods installed into lml/",
                official_url: "https://www.rdr2mods.com/downloads/rdr2/tools/76-lennys-mod-loader-rdr/",
                drop_hint_ar: Some("حمّل ملف LML المضغوط من الموقع الرسمي واسحبه هنا — سيستخرج FrameShift ملفات ModLoader تلقائياً"),
                drop_hint_en: Some("Download the official LML ZIP and drop it here — FrameShift extracts ModLoader automatically"),
                spec: PrereqDownloadSpec::ManualDrop,
                detect_fn: detect_rdr2_lml,
            },
        ],
        ProfileKind::Gta5 => vec![
            PrereqDef {
                id: "scripthook-v",
                name: "Script Hook V",
                description_ar: "المشغّل الأساسي لمودات GTA V في طور القصة",
                description_en: "Core script loader for GTA V Story Mode mods",
                official_url: "https://www.dev-c.com/gtav/scripthookv/",
                drop_hint_ar: Some("حمّل ملف الـ ZIP الرسمي ثم اسحبه هنا وسيثبته FrameShift تلقائياً"),
                drop_hint_en: Some("Download the official ZIP and drop it here — FrameShift installs it cleanly"),
                spec: PrereqDownloadSpec::ManualDrop,
                detect_fn: detect_gtav_scripthook,
            },
            PrereqDef {
                id: "scripthookv-dotnet",
                name: "ScriptHookVDotNet",
                description_ar: "مشغّل مودات مجلد scripts (.cs / .dll) — مفتوح المصدر ويُثبّت بضغطة زر",
                description_en: "Runs scripts/ (.cs / .dll) mods — open-source, 1-click install from GitHub",
                official_url: "https://github.com/scripthookvdotnet/scripthookvdotnet/releases",
                drop_hint_ar: None,
                drop_hint_en: None,
                spec: PrereqDownloadSpec::GitHubZip {
                    repo: "scripthookvdotnet/scripthookvdotnet",
                    asset_match: AssetMatcher::ExactOrFallback(
                        "ScriptHookVDotNet.zip",
                        "ScriptHookVDotNet.zip",
                    ),
                    extract_only_file: None,
                    create_subdirs: &["scripts"],
                },
                detect_fn: detect_gtav_shvdn,
            },
        ],
        ProfileKind::Cyberpunk2077 => vec![
            PrereqDef {
                id: "red4ext",
                name: "RED4ext",
                description_ar: "الأساس اللازم لأغلب إضافات ومودات Cyberpunk 2077",
                description_en: "Core native plugin extender required by most Cyberpunk 2077 mods",
                official_url: "https://github.com/WopsS/RED4ext/releases",
                drop_hint_ar: None,
                drop_hint_en: None,
                spec: PrereqDownloadSpec::GitHubZip {
                    repo: "WopsS/RED4ext",
                    asset_match: AssetMatcher::PrefixAndNotContains("red4ext-", "symbols"),
                    extract_only_file: None,
                    create_subdirs: &["archive/pc/mod"],
                },
                detect_fn: detect_cp_red4ext,
            },
            PrereqDef {
                id: "cet",
                name: "Cyber Engine Tweaks (CET)",
                description_ar: "محرك السكربتات والقائمة داخل اللعبة لمودات Cyberpunk 2077",
                description_en: "Scripting engine and in-game overlay for Cyberpunk 2077 mods",
                official_url: "https://github.com/maximegmd/CyberEngineTweaks/releases",
                drop_hint_ar: None,
                drop_hint_en: None,
                spec: PrereqDownloadSpec::GitHubZip {
                    repo: "maximegmd/CyberEngineTweaks",
                    asset_match: AssetMatcher::PrefixAndNotContains("cet_", "pdb"),
                    extract_only_file: None,
                    create_subdirs: &[],
                },
                detect_fn: detect_cp_cet,
            },
            PrereqDef {
                id: "redscript",
                name: "redscript",
                description_ar: "مترجم سكربتات اللعبة المطلوب لعدد كبير من المودات",
                description_en: "Script compiler required by many gameplay and UI mods",
                official_url: "https://github.com/jac3km4/redscript/releases",
                drop_hint_ar: None,
                drop_hint_en: None,
                spec: PrereqDownloadSpec::GitHubZip {
                    repo: "jac3km4/redscript",
                    asset_match: AssetMatcher::ContainsAndEndsWith("windows", ".zip"),
                    extract_only_file: None,
                    create_subdirs: &["r6/scripts"],
                },
                detect_fn: detect_cp_redscript,
            },
            PrereqDef {
                id: "archivexl",
                name: "ArchiveXL",
                description_ar: "مطلوب لمودات الملابس والعناصر الجديدة بدون استبدال ملفات اللعبة",
                description_en: "Allows mods to add new clothing and assets without overwriting stock items",
                official_url: "https://github.com/psiberx/cp2077-archive-xl/releases",
                drop_hint_ar: None,
                drop_hint_en: None,
                spec: PrereqDownloadSpec::GitHubZip {
                    repo: "psiberx/cp2077-archive-xl",
                    asset_match: AssetMatcher::PrefixAndNotContains("ArchiveXL-", "pdb"),
                    extract_only_file: None,
                    create_subdirs: &["archive/pc/mod"],
                },
                detect_fn: detect_cp_archivexl,
            },
            PrereqDef {
                id: "tweakxl",
                name: "TweakXL",
                description_ar: "مطلوب لمودات تعديل الإحصائيات والعتاد والقوائم",
                description_en: "Required by mods that extend or tweak game items and stats",
                official_url: "https://github.com/psiberx/cp2077-tweak-xl/releases",
                drop_hint_ar: None,
                drop_hint_en: None,
                spec: PrereqDownloadSpec::GitHubZip {
                    repo: "psiberx/cp2077-tweak-xl",
                    asset_match: AssetMatcher::PrefixAndNotContains("TweakXL-", "pdb"),
                    extract_only_file: None,
                    create_subdirs: &[],
                },
                detect_fn: detect_cp_tweakxl,
            },
        ],
        ProfileKind::ReEngine(asset_name) => vec![PrereqDef {
            id: "reframework",
            name: "REFramework",
            description_ar: "المشغّل الرسمي المفتوح المصدر لمودات محرك RE Engine (.lua و natives)",
            description_en: "Official open-source mod loader for RE Engine games (.lua & natives)",
            official_url: "https://github.com/praydog/REFramework/releases",
            drop_hint_ar: None,
            drop_hint_en: None,
            spec: PrereqDownloadSpec::GitHubZip {
                repo: "praydog/REFramework",
                asset_match: AssetMatcher::ExactOrFallback(asset_name, "REFramework.zip"),
                extract_only_file: Some("dinput8.dll"),
                create_subdirs: &["reframework/autorun"],
            },
            detect_fn: detect_reframework,
        }],
        ProfileKind::UnityBepInEx => vec![PrereqDef {
            id: "bepinex5",
            name: "BepInEx 5 (x64)",
            description_ar: "مشغّل مودات ألعاب Unity القياسي — مفتوح المصدر ويُثبّت بضغطة زر",
            description_en: "Standard Unity plugin loader — open-source, 1-click install from GitHub",
            official_url: "https://github.com/BepInEx/BepInEx/releases",
            drop_hint_ar: None,
            drop_hint_en: None,
            spec: PrereqDownloadSpec::GitHubZip {
                repo: "BepInEx/BepInEx",
                asset_match: AssetMatcher::PrefixAndNotContains("BepInEx_win_x64_", ""),
                extract_only_file: None,
                create_subdirs: &["BepInEx/plugins"],
            },
            detect_fn: detect_bepinex5,
        }],
        _ => Vec::new(),
    }
}

pub fn build_game_mod_status(
    game: &GameEntry,
    installed_mods: &[InstalledGameMod],
) -> GameModStatus {
    let profile = resolve_game_mod_profile(game);
    let root = Path::new(&game.root_dir);

    let prereq_defs = prereqs_for_profile(profile.kind);
    let prerequisites: Vec<ModPrerequisiteStatus> = prereq_defs
        .into_iter()
        .map(|def| {
            let managed = installed_mods
                .iter()
                .find(|m| m.prerequisite_id.as_deref() == Some(def.id));
            let installed = (def.detect_fn)(root) || managed.is_some();
            ModPrerequisiteStatus {
                id: def.id.to_string(),
                name: def.name.to_string(),
                description_ar: def.description_ar.to_string(),
                description_en: def.description_en.to_string(),
                installed,
                managed_by_frameshift: managed.is_some(),
                auto_installable: matches!(def.spec, PrereqDownloadSpec::GitHubZip { .. }),
                official_url: def.official_url.to_string(),
                version: managed.and_then(|m| m.version.clone()),
                drop_hint_ar: def.drop_hint_ar.map(str::to_string),
                drop_hint_en: def.drop_hint_en.map(str::to_string),
            }
        })
        .collect();

    let (
        engine_label,
        supported_extensions,
        install_destination_hint,
        online_warning_ar,
        online_warning_en,
        guide_note_ar,
        guide_note_en,
    ) = match profile.kind {
        ProfileKind::Rdr2 => (
            "RAGE / RDR2",
            vec![".zip", ".7z", ".rar", ".asi"],
            "Game Root / lml/",
            Some("تنبيه مهم: استخدم المودات في طور القصة فقط، وأزلها قبل الدخول إلى Red Dead Online لتجنب حظر الحساب."),
            Some("Important: Use mods in Story Mode only, and remove them before launching Red Dead Online."),
            "بعد تثبيت الأدوات الأساسية بالأسفل، اسحب أي مود (.zip أو .7z أو .asi) هنا. يوجّه FrameShift ملفات .asi إلى جذر اللعبة ومودات LML إلى مجلد lml تلقائياً.",
            "Once the prerequisites below are ready, drop any mod (.zip, .7z, or .asi) here. FrameShift automatically routes .asi plugins to the game root and LML packages into lml/.",
        ),
        ProfileKind::Gta5 => (
            "RAGE / GTA V",
            vec![".zip", ".7z", ".rar", ".asi", ".cs"],
            "Game Root / scripts/",
            Some("تنبيه مهم: المودات لطور القصة فقط. لا تدخل GTA Online قبل إزالة جميع المودات."),
            Some("Important: Story Mode only. Remove all mods before entering GTA Online."),
            "اسحب ملفات مودات السكربتات (.asi أو scripts/.cs) هنا. ملاحظة: حزم OpenIV (.oiv) التي تعدل ملفات .rpf غير مدعومة تلقائياً لحماية ملفات اللعبة.",
            "Drop .asi or scripts/ mods here. Note: OpenIV (.oiv) packages that patch .rpf archives are safely skipped to protect your game files.",
        ),
        ProfileKind::Cyberpunk2077 => (
            "REDengine 4",
            vec![".zip", ".7z", ".rar", ".archive", ".xl", ".reds"],
            "archive/pc/mod • r6/ • red4ext/",
            None,
            None,
            "ثبّت الأدوات الأساسية بضغطة زر بالأسفل (RED4ext و CET وغيرها)، ثم اسحب أي مود من Nexus Mods هنا ليضعه FrameShift في مساره الصحيح تلقائياً.",
            "Install the core frameworks below with 1 click (RED4ext, CET, etc.), then drop any Nexus Mods archive here and FrameShift places every folder automatically.",
        ),
        ProfileKind::Witcher3 => (
            "REDengine 3",
            vec![".zip", ".7z", ".rar"],
            "mods/ • dlc/",
            None,
            None,
            "اسحب أرشيف المود من Nexus Mods هنا وسيضعه FrameShift تلقائياً داخل مجلد mods/ أو dlc/ مع إمكانية الحذف بضغطة زر.",
            "Drop any Nexus Mods archive here and FrameShift automatically places mod* folders into mods/ and dlc* folders into dlc/ with 1-click removal.",
        ),
        ProfileKind::BethesdaData => (
            "Creation Engine",
            vec![".zip", ".7z", ".rar", ".esp", ".esm", ".esl", ".ba2", ".bsa"],
            "Data/",
            None,
            None,
            "اسحب أرشيف المود هنا ليتم وضعه تلقائياً داخل مجلد Data/ مع نسخ احتياطي لأي ملفات أصلية.",
            "Drop any mod archive here to install cleanly into Data/ with automatic backups of overwritten files.",
        ),
        ProfileKind::ReEngine(_) => (
            "RE Engine",
            vec![".zip", ".7z", ".rar", ".lua"],
            "reframework/autorun • natives/",
            None,
            None,
            "ثبّت REFramework بضغطة زر بالأسفل، ثم اسحب أي مود (.lua أو أرشيف reframework/natives) هنا لتثبيته تلقائياً.",
            "Install REFramework with 1 click below, then drop any .lua script or reframework/natives archive here.",
        ),
        ProfileKind::UnrealEngine => {
            let ue_hint = detect_ue_paks_mods_dir(root)
                .and_then(|p| p.strip_prefix(root).ok().map(|r| r.to_string_lossy().to_string()))
                .unwrap_or_else(|| r"Content\Paks\~mods".into());
            return GameModStatus {
                profile_id: profile.profile_id,
                engine_label: "Unreal Engine".into(),
                nexus_url: profile.nexus_url,
                nexus_direct_match: profile.nexus_direct_match,
                supported_extensions: vec![".zip".into(), ".7z".into(), ".rar".into(), ".pak".into()],
                install_destination_hint: ue_hint,
                online_warning_ar: None,
                online_warning_en: None,
                guide_note_ar: "ألعاب Unreal Engine لا تحتاج أدوات إضافية لأغلب المودات. حمّل المود من Nexus Mods واسحبه هنا ليضعه FrameShift تلقائياً داخل مجلد ~mods.".into(),
                guide_note_en: "Most Unreal Engine mods need no extra tools. Download the mod from Nexus Mods and drop it here — FrameShift places .pak/.ucas/.utoc files directly into ~mods.".into(),
                prerequisites,
                installed_mods: installed_mods.to_vec(),
            };
        }
        ProfileKind::UnityBepInEx => (
            "Unity / BepInEx",
            vec![".zip", ".7z", ".rar", ".dll"],
            "BepInEx/plugins/",
            None,
            None,
            "ثبّت BepInEx 5 بضغطة زر بالأسفل ثم اسحب أي مود هنا لتثبيته تلقائياً داخل BepInEx/plugins.",
            "Install BepInEx 5 with 1 click below, then drop any mod archive or plugin .dll here to place it in BepInEx/plugins.",
        ),
        ProfileKind::ModsSubdir => (
            "Mods Folder",
            vec![".zip", ".7z", ".rar"],
            "Mods/",
            None,
            None,
            "اسحب أرشيف المود من Nexus Mods هنا ليتم تثبيته بشكل منظم داخل مجلد Mods/ مع إمكانية إزالته بضغطة زر.",
            "Drop any Nexus Mods archive here to install cleanly into Mods/ with 1-click removal.",
        ),
        ProfileKind::Generic => (
            "Standard PC",
            vec![".zip", ".7z", ".rar"],
            "Game Root",
            None,
            None,
            "حمّل المود من Nexus Mods واسحبه هنا. يحتفظ FrameShift بنسخة احتياطية من أي ملف يتم استبداله لتتمكن من إزالة المود بأمان في أي وقت.",
            "Download the mod from Nexus Mods and drop it here. FrameShift backs up any overwritten game files so you can uninstall cleanly anytime.",
        ),
    };

    GameModStatus {
        profile_id: profile.profile_id,
        engine_label: engine_label.into(),
        nexus_url: profile.nexus_url,
        nexus_direct_match: profile.nexus_direct_match,
        supported_extensions: supported_extensions.into_iter().map(str::to_string).collect(),
        install_destination_hint: install_destination_hint.into(),
        online_warning_ar: online_warning_ar.map(str::to_string),
        online_warning_en: online_warning_en.map(str::to_string),
        guide_note_ar: guide_note_ar.into(),
        guide_note_en: guide_note_en.into(),
        prerequisites,
        installed_mods: installed_mods.to_vec(),
    }
}

fn safe_rel_path(raw: &str) -> Result<PathBuf, AppError> {
    let norm = raw.replace('\\', "/");
    if norm.starts_with('/') || norm.contains(':') {
        return Err(AppError::Validation(format!(
            "Unsafe path in mod archive: {raw}"
        )));
    }
    let mut out = PathBuf::new();
    for comp in Path::new(&norm).components() {
        match comp {
            Component::Normal(p) => out.push(p),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(AppError::Validation(format!(
                    "Path traversal detected in mod archive: {raw}"
                )));
            }
        }
    }
    Ok(out)
}

fn slugify(input: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in input.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "mod".into()
    } else {
        trimmed.chars().take(48).collect()
    }
}

fn clean_display_name(file_path: &Path) -> String {
    let stem = file_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Mod")
        .trim();
    // Strip common Nexus Mods trailing "-1234-1-0-1700000000" numeric suffixes for clean display
    let parts: Vec<&str> = stem.split('-').collect();
    if parts.len() >= 3 && parts[parts.len() - 1].chars().all(|c| c.is_ascii_digit()) {
        let mut cut = parts.len();
        while cut > 1
            && parts[cut - 1]
                .chars()
                .all(|c| c.is_ascii_digit() || c == '.' || c == '_')
        {
            cut -= 1;
        }
        let cleaned = parts[..cut].join(" ").replace('_', " ");
        let trimmed = cleaned.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    stem.replace('_', " ")
}

fn now_ts_string() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs().to_string())
        .unwrap_or_else(|_| "0".into())
}

fn is_dangerous_script_or_installer(path: &Path) -> bool {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    matches!(
        ext.as_str(),
        "exe" | "msi" | "bat" | "cmd" | "ps1" | "vbs" | "vbe" | "js" | "jse" | "wsf" | "scr" | "com"
    )
}

fn is_junk_entry(rel: &Path) -> bool {
    for comp in rel.components() {
        let s = comp.as_os_str().to_string_lossy();
        if s.eq_ignore_ascii_case("__MACOSX") || s.eq_ignore_ascii_case(".DS_Store") {
            return true;
        }
    }
    false
}

fn extract_rar_to_staging(src_file: &Path, staging_dir: &Path) -> Result<(), AppError> {
    let seven_zip_candidates = [
        PathBuf::from(r"C:\Program Files\7-Zip\7z.exe"),
        PathBuf::from(r"C:\Program Files (x86)\7-Zip\7z.exe"),
    ];
    for sz in &seven_zip_candidates {
        if sz.is_file() {
            let mut cmd = Command::new(sz);
            cmd.arg("x")
                .arg("-y")
                .arg(format!("-o{}", staging_dir.display()))
                .arg(src_file);
            #[cfg(windows)]
            cmd.creation_flags(CREATE_NO_WINDOW);
            if let Ok(status) = cmd.status() {
                if status.success() {
                    return Ok(());
                }
            }
        }
    }

    // Fallback to Windows 11 built-in bsdtar (supports RAR via libarchive)
    let mut cmd = Command::new("tar.exe");
    cmd.arg("-xf").arg(src_file).arg("-C").arg(staging_dir);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    match cmd.output() {
        Ok(out) if out.status.success() => Ok(()),
        _ => Err(AppError::Validation(
            "Could not extract .rar archive on this PC. Please install 7-Zip or extract/re-zip the mod as .zip or .7z.".into(),
        )),
    }
}

fn stage_source_file(src_file: &Path, staging_dir: &Path) -> Result<(), AppError> {
    std::fs::create_dir_all(staging_dir)?;
    let ext = src_file
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    match ext.as_str() {
        "oiv" => {
            return Err(AppError::Validation(
                "OpenIV (.oiv) packages patch game .rpf archives directly and cannot be safely installed by file copy. Please use OpenIV for .oiv mods.".into(),
            ));
        }
        "exe" | "msi" | "bat" | "cmd" | "ps1" | "vbs" | "scr" => {
            return Err(AppError::Validation(
                "Executable installers and scripts (.exe/.bat/.ps1) are blocked for your safety. Please drop a mod archive (.zip/.7z/.rar) or mod file (.pak/.asi/.lua).".into(),
            ));
        }
        "zip" => {
            let f = File::open(src_file)?;
            let mut archive = zip::ZipArchive::new(f)?;
            for i in 0..archive.len() {
                let entry = archive.by_index(i)?;
                let _ = safe_rel_path(entry.name())?;
            }
            for i in 0..archive.len() {
                let mut entry = archive.by_index(i)?;
                let rel = safe_rel_path(entry.name())?;
                if rel.as_os_str().is_empty() || is_junk_entry(&rel) {
                    continue;
                }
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
        }
        "7z" => {
            sevenz_rust::decompress_file_with_extract_fn(
                src_file,
                staging_dir,
                |entry, reader, _dest| {
                    let rel = safe_rel_path(entry.name())
                        .map_err(|e| sevenz_rust::Error::other(e.to_string()))?;
                    if rel.as_os_str().is_empty() || is_junk_entry(&rel) {
                        return Ok(true);
                    }
                    let target = staging_dir.join(&rel);
                    if entry.is_directory() {
                        std::fs::create_dir_all(&target)?;
                    } else {
                        if let Some(parent) = target.parent() {
                            std::fs::create_dir_all(parent)?;
                        }
                        let mut out = File::create(&target)?;
                        std::io::copy(reader, &mut out)?;
                    }
                    Ok(true)
                },
            )
            .map_err(|e| AppError::Validation(format!("Failed extracting .7z mod archive: {e}")))?;
        }
        "rar" => {
            extract_rar_to_staging(src_file, staging_dir)?;
            // Security pass: reject any symlinks or hidden escapes from external extractors
            for entry in WalkDir::new(staging_dir).follow_links(false).into_iter().flatten() {
                if entry.path_is_symlink() {
                    return Err(AppError::Validation(
                        "Symlinks inside mod archives are blocked for security.".into(),
                    ));
                }
            }
        }
        "pak" | "ucas" | "utoc" | "asi" | "lua" | "archive" | "xl" | "reds" | "esp" | "esm"
        | "esl" | "bsa" | "ba2" | "cs" | "vb" | "dll" | "ini" | "cfg" | "xml" => {
            let fname = src_file
                .file_name()
                .ok_or_else(|| AppError::Validation("Invalid mod filename".into()))?;
            std::fs::copy(src_file, staging_dir.join(fname))?;
        }
        _ => {
            return Err(AppError::Validation(format!(
                "Unsupported file type '.{ext}'. Please choose a .zip, .7z, .rar archive or a supported mod file (.pak, .asi, .lua, .archive, .esp, .dll)."
            )));
        }
    }

    Ok(())
}

fn collect_staged_files(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for entry in WalkDir::new(root).follow_links(false).into_iter().flatten() {
        if entry.file_type().is_file() {
            if let Ok(rel) = entry.path().strip_prefix(root) {
                if !is_junk_entry(rel) {
                    files.push(rel.to_path_buf());
                }
            }
        }
    }
    files.sort();
    files
}

fn is_preserved_top_dir(dir_name: &str, kind: ProfileKind) -> bool {
    let low = dir_name.to_ascii_lowercase();
    let global_reserved = [
        "lml",
        "archive",
        "bin",
        "r6",
        "red4ext",
        "engine",
        "mods",
        "dlc",
        "data",
        "bepinex",
        "reframework",
        "natives",
        "content",
        "scripts",
        "plugins",
        "stream",
        "replace",
        "meshes",
        "textures",
        "interface",
        "sound",
        "music",
        "strings",
        "modloader",
    ];
    if global_reserved.contains(&low.as_str()) {
        return true;
    }
    if matches!(kind, ProfileKind::Witcher3) && (low.starts_with("mod") || low.starts_with("dlc")) {
        return true;
    }
    false
}

/// Unwrap single-folder outer wrappers (common on Nexus Mods, e.g. `MyMod_v1.2/...`)
/// unless the folder itself is a meaningful target folder or an LML mod folder (`install.xml`).
fn unwrap_staging_root(staging_dir: &Path, kind: ProfileKind) -> PathBuf {
    let mut current = staging_dir.to_path_buf();
    for _ in 0..3 {
        let entries: Vec<_> = match std::fs::read_dir(&current) {
            Ok(rd) => rd
                .flatten()
                .filter(|e| {
                    let n = e.file_name().to_string_lossy().to_string();
                    !n.eq_ignore_ascii_case("__MACOSX") && !n.eq_ignore_ascii_case(".DS_Store")
                })
                .collect(),
            Err(_) => break,
        };
        if entries.len() != 1 {
            break;
        }
        let only = &entries[0];
        if !only.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            break;
        }
        let folder_name = only.file_name().to_string_lossy().to_string();
        if is_preserved_top_dir(&folder_name, kind) {
            break;
        }
        // For RDR2 LML: if the single folder directly contains install.xml or stream/,
        // keep that folder name when routing into lml/<folder_name>!
        if matches!(kind, ProfileKind::Rdr2)
            && (only.path().join("install.xml").is_file() || only.path().join("stream").is_dir())
        {
            break;
        }
        current = only.path();
    }
    current
}

#[derive(Debug)]
struct PlannedCopy {
    src: PathBuf,
    dest: PathBuf,
}

#[derive(Debug)]
struct RoutePlan {
    copies: Vec<PlannedCopy>,
    route_label: String,
    target_dir: PathBuf,
    detected_prereq_id: Option<String>,
    override_name: Option<String>,
}

fn first_component_lower(rel: &Path) -> Option<String> {
    rel.components().next().map(|c| {
        c.as_os_str()
            .to_string_lossy()
            .to_ascii_lowercase()
    })
}

fn has_ext(rel: &Path, ext: &str) -> bool {
    rel.extension()
        .and_then(|s| s.to_str())
        .map(|e| e.eq_ignore_ascii_case(ext))
        .unwrap_or(false)
}

fn plan_mod_routing(
    effective_root: &Path,
    game_root: &Path,
    kind: ProfileKind,
    mod_slug: &str,
    allow_executables: bool,
) -> Result<RoutePlan, AppError> {
    let all_files = collect_staged_files(effective_root);
    if all_files.is_empty() {
        return Err(AppError::Validation(
            "The selected mod archive is empty.".into(),
        ));
    }

    if all_files.iter().any(|f| has_ext(f, "oiv")) {
        return Err(AppError::Validation(
            "This archive contains an OpenIV (.oiv) package which patches .rpf files. Please install .oiv mods with OpenIV.".into(),
        ));
    }

    let safe_files: Vec<PathBuf> = if allow_executables {
        all_files
    } else {
        all_files
            .into_iter()
            .filter(|f| !is_dangerous_script_or_installer(f))
            .collect()
    };

    if safe_files.is_empty() {
        return Err(AppError::Validation(
            "This archive only contains executable installers (.exe/.bat) and no installable mod files. FrameShift blocks external mod installers for your safety.".into(),
        ));
    }

    let top_dirs: HashSet<String> = safe_files
        .iter()
        .filter(|p| p.components().count() > 1)
        .filter_map(|p| first_component_lower(p))
        .collect();

    // Helper to map all safe_files directly relative to a destination directory
    let map_all_to = |dest_base: PathBuf, label: &str| -> RoutePlan {
        let copies = safe_files
            .iter()
            .map(|rel| PlannedCopy {
                src: effective_root.join(rel),
                dest: dest_base.join(rel),
            })
            .collect();
        RoutePlan {
            copies,
            route_label: label.to_string(),
            target_dir: dest_base,
            detected_prereq_id: None,
            override_name: None,
        }
    };

    match kind {
        ProfileKind::Rdr2 => {
            // Special drop-to-install recognition #1: Script Hook RDR2 official zip (`bin/ScriptHookRDR2.dll`)
            if safe_files.iter().any(|f| {
                f.file_name()
                    .and_then(|s| s.to_str())
                    .map(|n| n.eq_ignore_ascii_case("ScriptHookRDR2.dll"))
                    .unwrap_or(false)
            }) {
                let mut copies = Vec::new();
                for rel in &safe_files {
                    let stripped = rel
                        .strip_prefix("bin")
                        .or_else(|_| rel.strip_prefix("Bin"))
                        .unwrap_or(rel);
                    // Only copy files from bin/ if bin/ exists (skip top-level readme.txt outside bin)
                    if top_dirs.contains("bin")
                        && !first_component_lower(rel)
                            .map(|c| c == "bin")
                            .unwrap_or(false)
                    {
                        continue;
                    }
                    copies.push(PlannedCopy {
                        src: effective_root.join(rel),
                        dest: game_root.join(stripped),
                    });
                }
                return Ok(RoutePlan {
                    copies,
                    route_label: "Script Hook RDR2".into(),
                    target_dir: game_root.to_path_buf(),
                    detected_prereq_id: Some("scripthook-rdr2".into()),
                    override_name: Some("Script Hook RDR2".into()),
                });
            }

            // Special drop-to-install recognition #2: Lenny's Mod Loader zip (`ModLoader/vfs.asi`)
            if safe_files.iter().any(|f| {
                f.file_name()
                    .and_then(|s| s.to_str())
                    .map(|n| n.eq_ignore_ascii_case("vfs.asi"))
                    .unwrap_or(false)
            }) {
                let has_modloader_dir = top_dirs.contains("modloader");
                let mut copies = Vec::new();
                for rel in &safe_files {
                    if has_modloader_dir {
                        if first_component_lower(rel).as_deref() != Some("modloader") {
                            continue;
                        }
                        let mut comps = rel.components();
                        comps.next();
                        let stripped = comps.as_path();
                        if !stripped.as_os_str().is_empty() {
                            copies.push(PlannedCopy {
                                src: effective_root.join(rel),
                                dest: game_root.join(stripped),
                            });
                        }
                    } else {
                        copies.push(PlannedCopy {
                            src: effective_root.join(rel),
                            dest: game_root.join(rel),
                        });
                    }
                }
                return Ok(RoutePlan {
                    copies,
                    route_label: "Lenny's Mod Loader (LML)".into(),
                    target_dir: game_root.to_path_buf(),
                    detected_prereq_id: Some("lml-rdr2".into()),
                    override_name: Some("Lenny's Mod Loader (LML)".into()),
                });
            }

            // Already structured with top-level `lml/` folder
            if top_dirs.contains("lml") {
                return Ok(map_all_to(game_root.to_path_buf(), "RDR2 (lml/)"));
            }

            // LML mod package (contains install.xml or stream/ or replace/)
            let has_install_xml = safe_files.iter().any(|f| {
                f.file_name()
                    .and_then(|s| s.to_str())
                    .map(|n| n.eq_ignore_ascii_case("install.xml"))
                    .unwrap_or(false)
            });
            let has_lml_folders = safe_files.iter().any(|f| {
                f.components().any(|c| {
                    let s = c.as_os_str().to_string_lossy();
                    s.eq_ignore_ascii_case("stream") || s.eq_ignore_ascii_case("replace")
                })
            });
            if has_install_xml || has_lml_folders {
                // Check if all files are already inside a single named mod subfolder
                let single_top_folder = if top_dirs.len() == 1
                    && safe_files.iter().all(|f| f.components().count() > 1)
                {
                    let top = top_dirs.iter().next().unwrap();
                    top != "stream" && top != "replace"
                } else {
                    false
                };
                if single_top_folder {
                    let dest = game_root.join("lml");
                    return Ok(map_all_to(dest, "LML (lml/)"));
                } else {
                    let dest = game_root.join("lml").join(mod_slug);
                    return Ok(map_all_to(dest, &format!("LML (lml/{mod_slug}/)")));
                }
            }

            // .asi script mod
            if safe_files.iter().any(|f| has_ext(f, "asi")) {
                return Ok(map_all_to(game_root.to_path_buf(), "ASI Plugin (Game Root)"));
            }

            Ok(map_all_to(game_root.to_path_buf(), "Game Root"))
        }

        ProfileKind::Gta5 => {
            if safe_files.iter().any(|f| {
                f.file_name()
                    .and_then(|s| s.to_str())
                    .map(|n| n.eq_ignore_ascii_case("ScriptHookV.dll"))
                    .unwrap_or(false)
            }) {
                let mut copies = Vec::new();
                for rel in &safe_files {
                    if top_dirs.contains("bin")
                        && first_component_lower(rel).as_deref() != Some("bin")
                    {
                        continue;
                    }
                    let stripped = rel
                        .strip_prefix("bin")
                        .or_else(|_| rel.strip_prefix("Bin"))
                        .unwrap_or(rel);
                    copies.push(PlannedCopy {
                        src: effective_root.join(rel),
                        dest: game_root.join(stripped),
                    });
                }
                return Ok(RoutePlan {
                    copies,
                    route_label: "Script Hook V".into(),
                    target_dir: game_root.to_path_buf(),
                    detected_prereq_id: Some("scripthook-v".into()),
                    override_name: Some("Script Hook V".into()),
                });
            }

            if top_dirs.contains("scripts") {
                return Ok(map_all_to(game_root.to_path_buf(), "GTA V (scripts/)"));
            }

            let has_asi = safe_files.iter().any(|f| has_ext(f, "asi"));
            let has_script = safe_files
                .iter()
                .any(|f| has_ext(f, "cs") || has_ext(f, "vb") || has_ext(f, "dll"));
            if !has_asi && has_script {
                return Ok(map_all_to(game_root.join("scripts"), "GTA V (scripts/)"));
            }

            Ok(map_all_to(game_root.to_path_buf(), "ASI Plugin (Game Root)"))
        }

        ProfileKind::Cyberpunk2077 => {
            if top_dirs.contains("archive")
                || top_dirs.contains("bin")
                || top_dirs.contains("r6")
                || top_dirs.contains("red4ext")
                || top_dirs.contains("mods")
                || top_dirs.contains("engine")
            {
                return Ok(map_all_to(game_root.to_path_buf(), "Cyberpunk Root"));
            }
            if safe_files
                .iter()
                .any(|f| has_ext(f, "archive") || has_ext(f, "xl"))
            {
                return Ok(map_all_to(
                    game_root.join("archive").join("pc").join("mod"),
                    "Archive Mod (archive/pc/mod/)",
                ));
            }
            if safe_files.iter().any(|f| has_ext(f, "reds")) {
                return Ok(map_all_to(
                    game_root.join("r6").join("scripts").join(mod_slug),
                    "Redscript (r6/scripts/)",
                ));
            }
            Ok(map_all_to(game_root.to_path_buf(), "Cyberpunk Root"))
        }

        ProfileKind::Witcher3 => {
            if top_dirs.contains("mods") || top_dirs.contains("dlc") || top_dirs.contains("bin") {
                return Ok(map_all_to(game_root.to_path_buf(), "Witcher 3 Root"));
            }
            let has_mod_folder = top_dirs.iter().any(|d| d.starts_with("mod"));
            let has_dlc_folder = top_dirs.iter().any(|d| d.starts_with("dlc"));
            if has_mod_folder && !has_dlc_folder {
                return Ok(map_all_to(game_root.join("mods"), "Witcher 3 (mods/)"));
            }
            if has_dlc_folder && !has_mod_folder {
                return Ok(map_all_to(game_root.join("dlc"), "Witcher 3 (dlc/)"));
            }
            Ok(map_all_to(
                game_root.join("mods").join(format!("mod{mod_slug}")),
                "Witcher 3 (mods/)",
            ))
        }

        ProfileKind::BethesdaData => {
            if top_dirs.contains("data") {
                return Ok(map_all_to(game_root.to_path_buf(), "Game Root (Data/)"));
            }
            let bethesda_exts = ["esp", "esm", "esl", "bsa", "ba2"];
            let bethesda_dirs = [
                "meshes",
                "textures",
                "interface",
                "scripts",
                "sound",
                "music",
                "strings",
                "skse",
                "f4se",
                "sfse",
            ];
            let goes_to_data = safe_files
                .iter()
                .any(|f| bethesda_exts.iter().any(|e| has_ext(f, e)))
                || bethesda_dirs.iter().any(|d| top_dirs.contains(*d));
            if goes_to_data {
                return Ok(map_all_to(game_root.join("Data"), "Data/"));
            }
            Ok(map_all_to(game_root.to_path_buf(), "Game Root"))
        }

        ProfileKind::ReEngine(_) => {
            if top_dirs.contains("reframework") || top_dirs.contains("natives") {
                return Ok(map_all_to(game_root.to_path_buf(), "RE Engine Root"));
            }
            if safe_files.iter().any(|f| has_ext(f, "lua")) {
                return Ok(map_all_to(
                    game_root.join("reframework").join("autorun"),
                    "REFramework (autorun/)",
                ));
            }
            Ok(map_all_to(game_root.to_path_buf(), "RE Engine Root"))
        }

        ProfileKind::UnrealEngine => {
            let has_pak = safe_files
                .iter()
                .any(|f| has_ext(f, "pak") || has_ext(f, "ucas") || has_ext(f, "utoc"));
            if top_dirs.contains("content") {
                // Find the game subdir that owns `Content/Paks`
                if let Some(mods_dir) = detect_ue_paks_mods_dir(game_root) {
                    if let Some(content_parent) = mods_dir
                        .parent()
                        .and_then(|p| p.parent())
                        .and_then(|p| p.parent())
                    {
                        return Ok(map_all_to(content_parent.to_path_buf(), "Unreal (Content/)"));
                    }
                }
                return Ok(map_all_to(game_root.to_path_buf(), "Unreal Root"));
            }
            if has_pak {
                let target = detect_ue_paks_mods_dir(game_root)
                    .unwrap_or_else(|| game_root.to_path_buf());
                return Ok(map_all_to(target, "Unreal (~mods)"));
            }
            Ok(map_all_to(game_root.to_path_buf(), "Game Root"))
        }

        ProfileKind::UnityBepInEx => {
            if top_dirs.contains("bepinex") {
                return Ok(map_all_to(game_root.to_path_buf(), "BepInEx Root"));
            }
            let has_plugin_dll = safe_files.iter().any(|f| {
                has_ext(f, "dll")
                    && !f
                        .file_name()
                        .and_then(|s| s.to_str())
                        .map(|n| {
                            n.eq_ignore_ascii_case("winhttp.dll")
                                || n.eq_ignore_ascii_case("dinput8.dll")
                                || n.eq_ignore_ascii_case("version.dll")
                        })
                        .unwrap_or(false)
            });
            if has_plugin_dll {
                return Ok(map_all_to(
                    game_root.join("BepInEx").join("plugins").join(mod_slug),
                    "BepInEx (plugins/)",
                ));
            }
            Ok(map_all_to(game_root.to_path_buf(), "Game Root"))
        }

        ProfileKind::ModsSubdir => {
            if top_dirs.contains("mods") {
                return Ok(map_all_to(game_root.to_path_buf(), "Mods/"));
            }
            Ok(map_all_to(
                game_root.join("Mods").join(mod_slug),
                &format!("Mods/{mod_slug}/"),
            ))
        }

        ProfileKind::Generic => Ok(map_all_to(game_root.to_path_buf(), "Game Root")),
    }
}

fn check_proxy_conflict(
    copies: &[PlannedCopy],
    exe_dir: &Path,
    active_frameshift_proxies: &[String],
) -> Result<(), AppError> {
    if active_frameshift_proxies.is_empty() {
        return Ok(());
    }
    let exe_dir_norm = exe_dir.to_string_lossy().to_ascii_lowercase();
    for c in copies {
        let parent_norm = c
            .dest
            .parent()
            .map(|p| p.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        if parent_norm != exe_dir_norm {
            continue;
        }
        let fname = c
            .dest
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("");
        if active_frameshift_proxies
            .iter()
            .any(|p| p.eq_ignore_ascii_case(fname))
        {
            return Err(AppError::Validation(format!(
                "File conflict: '{fname}' is currently used by FrameShift (Frame Gen / OptiScaler / MFG) in this game. Please switch FrameShift to a different proxy DLL (e.g. version.dll or winmm.dll) first, then install this mod."
            )));
        }
    }
    Ok(())
}

fn execute_copy_plan(
    copies: &[PlannedCopy],
    backup_root: &Path,
) -> Result<(Vec<String>, Vec<BackupRecord>), AppError> {
    std::fs::create_dir_all(backup_root)?;
    let mut installed_files = Vec::with_capacity(copies.len());
    let mut backups = Vec::new();

    for (idx, item) in copies.iter().enumerate() {
        if let Some(parent) = item.dest.parent() {
            std::fs::create_dir_all(parent).map_err(|e| {
                if e.kind() == std::io::ErrorKind::PermissionDenied {
                    AppError::AccessDenied(parent.to_string_lossy().to_string())
                } else {
                    AppError::Io(e)
                }
            })?;
        }

        if item.dest.is_file() {
            let fname = item
                .dest
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("file");
            let safe_name: String = fname
                .chars()
                .map(|c| {
                    if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' {
                        c
                    } else {
                        '_'
                    }
                })
                .collect();
            let bak_path = backup_root.join(format!("{idx:04}_{safe_name}.bak"));
            std::fs::copy(&item.dest, &bak_path)?;
            backups.push(BackupRecord {
                filename: fname.to_string(),
                backup_path: bak_path.to_string_lossy().to_string(),
                target_path: Some(item.dest.to_string_lossy().to_string()),
            });
        }

        std::fs::copy(&item.src, &item.dest).map_err(|e| {
            if e.kind() == std::io::ErrorKind::PermissionDenied {
                AppError::AccessDenied(item.dest.to_string_lossy().to_string())
            } else {
                AppError::Io(e)
            }
        })?;
        installed_files.push(item.dest.to_string_lossy().to_string());
    }

    Ok((installed_files, backups))
}

pub fn install_local_mod_for_game(
    game: &GameEntry,
    src_file: &Path,
    data_dir: &Path,
    active_frameshift_proxies: &[String],
) -> Result<InstalledGameMod, AppError> {
    let game_root = Path::new(&game.root_dir);
    let exe_path = Path::new(&game.exe_path);
    if !game_root.is_dir() {
        return Err(AppError::NotFound(format!(
            "Game folder not found: {}",
            game_root.display()
        )));
    }
    if !src_file.is_file() {
        return Err(AppError::NotFound(format!(
            "Mod file not found: {}",
            src_file.display()
        )));
    }

    let ac = detect_anticheat_for_game(&game.name, game_root, exe_path);
    if ac.detected {
        return Err(AppError::AntiCheatBlocked(ac.names.join(", ")));
    }
    if is_game_exe_running(exe_path) {
        return Err(AppError::GameRunning(game.exe_path.clone()));
    }

    let profile = resolve_game_mod_profile(game);
    let display_name = clean_display_name(src_file);
    let mod_slug = slugify(&display_name);
    let ts = now_ts_string();
    let mod_id = format!("{mod_slug}-{ts}");

    let staging_dir = data_dir.join("tmp").join(format!("mod_stage_{mod_id}"));
    let stage_res = stage_source_file(src_file, &staging_dir);
    if let Err(e) = stage_res {
        let _ = std::fs::remove_dir_all(&staging_dir);
        return Err(e);
    }

    let effective_root = unwrap_staging_root(&staging_dir, profile.kind);
    let plan = match plan_mod_routing(&effective_root, game_root, profile.kind, &mod_slug, false) {
        Ok(p) => p,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&staging_dir);
            return Err(e);
        }
    };

    let exe_dir = exe_path.parent().unwrap_or(game_root);
    if let Err(e) = check_proxy_conflict(&plan.copies, exe_dir, active_frameshift_proxies) {
        let _ = std::fs::remove_dir_all(&staging_dir);
        return Err(e);
    }

    let safe_game_id = slugify(&game.id);
    let backup_root = data_dir
        .join("backups")
        .join("game_mods")
        .join(&safe_game_id)
        .join(&mod_id);

    let copy_res = execute_copy_plan(&plan.copies, &backup_root);
    let _ = std::fs::remove_dir_all(&staging_dir);
    let (installed_files, backups) = copy_res?;

    let source_filename = src_file
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("mod")
        .to_string();

    Ok(InstalledGameMod {
        mod_id,
        game_id: game.id.clone(),
        name: plan.override_name.unwrap_or(display_name),
        source_filename,
        route_label: plan.route_label,
        target_dir: plan.target_dir.to_string_lossy().to_string(),
        installed_at: ts,
        is_prerequisite: plan.detected_prereq_id.is_some(),
        prerequisite_id: plan.detected_prereq_id,
        version: None,
        installed_files,
        backups,
    })
}

fn fetch_github_release_asset(
    repo: &str,
    matcher: AssetMatcher,
) -> Result<(String, String, String), AppError> {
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

    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(20))
        .build();
    let body = agent
        .get(&url)
        .set("User-Agent", "FrameShift/1.4")
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| AppError::Validation(format!("GitHub API request failed for {repo}: {e}")))?
        .into_string()
        .map_err(|e| AppError::Validation(format!("Failed reading GitHub release for {repo}: {e}")))?;

    let release: Release = serde_json::from_str(&body)?;
    let version = normalize_release_tag(&release.tag_name);
    let asset = release
        .assets
        .iter()
        .find(|a| matcher.matches(&a.name))
        .ok_or_else(|| {
            AppError::Validation(format!(
                "No matching release ZIP found in {repo} ({})",
                release.tag_name
            ))
        })?;

    Ok((
        version,
        asset.name.clone(),
        asset.browser_download_url.clone(),
    ))
}

fn download_https_file(url: &str, dest: &Path) -> Result<(), AppError> {
    if !url.trim().starts_with("https://") {
        return Err(AppError::Validation(
            "Download URL must use https://".into(),
        ));
    }
    if let Some(p) = dest.parent() {
        std::fs::create_dir_all(p)?;
    }
    let tmp = dest.with_extension("part");
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(180))
        .build();
    let resp = agent
        .get(url)
        .set("User-Agent", "FrameShift/1.4")
        .call()
        .map_err(|e| AppError::Validation(format!("Download failed: {e}")))?;
    let mut reader = resp.into_reader();
    let mut out = File::create(&tmp)?;
    let res = std::io::copy(&mut reader, &mut out);
    drop(out);
    if let Err(e) = res {
        let _ = std::fs::remove_file(&tmp);
        return Err(AppError::Io(e));
    }
    if dest.exists() {
        let _ = std::fs::remove_file(dest);
    }
    std::fs::rename(&tmp, dest)?;
    Ok(())
}

pub fn install_prerequisite_for_game(
    game: &GameEntry,
    prerequisite_id: &str,
    data_dir: &Path,
    active_frameshift_proxies: &[String],
) -> Result<InstalledGameMod, AppError> {
    let game_root = Path::new(&game.root_dir);
    let exe_path = Path::new(&game.exe_path);
    if !game_root.is_dir() {
        return Err(AppError::NotFound(format!(
            "Game folder not found: {}",
            game_root.display()
        )));
    }
    let ac = detect_anticheat_for_game(&game.name, game_root, exe_path);
    if ac.detected {
        return Err(AppError::AntiCheatBlocked(ac.names.join(", ")));
    }
    if is_game_exe_running(exe_path) {
        return Err(AppError::GameRunning(game.exe_path.clone()));
    }

    let profile = resolve_game_mod_profile(game);
    let def = prereqs_for_profile(profile.kind)
        .into_iter()
        .find(|d| d.id == prerequisite_id)
        .ok_or_else(|| {
            AppError::NotFound(format!(
                "Prerequisite '{prerequisite_id}' is not defined for this game"
            ))
        })?;

    let (repo, asset_match, extract_only_file, create_subdirs) = match def.spec {
        PrereqDownloadSpec::GitHubZip {
            repo,
            asset_match,
            extract_only_file,
            create_subdirs,
        } => (repo, asset_match, extract_only_file, create_subdirs),
        PrereqDownloadSpec::ManualDrop => {
            return Err(AppError::Validation(format!(
                "{} must be downloaded from its official site and dropped into FrameShift.",
                def.name
            )));
        }
    };

    let (version, asset_name, download_url) = fetch_github_release_asset(repo, asset_match)?;
    let cache_zip = data_dir
        .join("cache")
        .join("mod_prereqs")
        .join(def.id)
        .join(format!("{version}_{asset_name}"));
    if !cache_zip.is_file() {
        download_https_file(&download_url, &cache_zip)?;
    }

    let ts = now_ts_string();
    let mod_id = format!("prereq-{}-{ts}", def.id);
    let staging_dir = data_dir.join("tmp").join(format!("prereq_stage_{mod_id}"));
    if let Err(e) = stage_source_file(&cache_zip, &staging_dir) {
        let _ = std::fs::remove_dir_all(&staging_dir);
        return Err(e);
    }

    let staged_files = collect_staged_files(&staging_dir);
    let mut copies = Vec::new();
    if let Some(only_fname) = extract_only_file {
        let matched = staged_files.iter().find(|f| {
            f.file_name()
                .and_then(|s| s.to_str())
                .map(|n| n.eq_ignore_ascii_case(only_fname))
                .unwrap_or(false)
        });
        match matched {
            Some(rel) => {
                copies.push(PlannedCopy {
                    src: staging_dir.join(rel),
                    dest: game_root.join(only_fname),
                });
            }
            None => {
                let _ = std::fs::remove_dir_all(&staging_dir);
                return Err(AppError::Validation(format!(
                    "Expected file '{only_fname}' was not found inside {asset_name}"
                )));
            }
        }
    } else {
        for rel in &staged_files {
            copies.push(PlannedCopy {
                src: staging_dir.join(rel),
                dest: game_root.join(rel),
            });
        }
    }

    let exe_dir = exe_path.parent().unwrap_or(game_root);
    if let Err(e) = check_proxy_conflict(&copies, exe_dir, active_frameshift_proxies) {
        let _ = std::fs::remove_dir_all(&staging_dir);
        return Err(e);
    }

    let safe_game_id = slugify(&game.id);
    let backup_root = data_dir
        .join("backups")
        .join("game_mods")
        .join(&safe_game_id)
        .join(&mod_id);

    let copy_res = execute_copy_plan(&copies, &backup_root);
    let _ = std::fs::remove_dir_all(&staging_dir);
    let (installed_files, backups) = copy_res?;

    for subdir in create_subdirs {
        let _ = std::fs::create_dir_all(game_root.join(subdir));
    }

    Ok(InstalledGameMod {
        mod_id,
        game_id: game.id.clone(),
        name: def.name.to_string(),
        source_filename: asset_name,
        route_label: "Core Framework".into(),
        target_dir: game_root.to_string_lossy().to_string(),
        installed_at: ts,
        is_prerequisite: true,
        prerequisite_id: Some(def.id.to_string()),
        version: Some(version),
        installed_files,
        backups,
    })
}

pub fn uninstall_game_mod_entry(
    entry: &InstalledGameMod,
    game_root: &Path,
    exe_path: &Path,
    other_mods: &[InstalledGameMod],
) -> Result<(), AppError> {
    if is_game_exe_running(exe_path) {
        return Err(AppError::GameRunning(exe_path.to_string_lossy().to_string()));
    }

    let other_files: HashSet<String> = other_mods
        .iter()
        .filter(|m| m.mod_id != entry.mod_id)
        .flat_map(|m| m.installed_files.iter())
        .map(|s| s.to_ascii_lowercase())
        .collect();

    // 1. Remove files added exclusively by this mod
    for file_str in &entry.installed_files {
        if other_files.contains(&file_str.to_ascii_lowercase()) {
            continue;
        }
        let p = Path::new(file_str);
        if p.is_file() {
            if let Err(e) = std::fs::remove_file(p) {
                if e.kind() == std::io::ErrorKind::PermissionDenied {
                    return Err(AppError::AccessDenied(file_str.clone()));
                }
                return Err(AppError::Io(e));
            }
        }
    }

    // 2. Restore any backed-up original files
    for bak in &entry.backups {
        let bak_path = Path::new(&bak.backup_path);
        if !bak_path.is_file() {
            continue;
        }
        if let Some(ref target_str) = bak.target_path {
            let target = Path::new(target_str);
            if let Some(parent) = target.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if let Err(e) = std::fs::copy(bak_path, target) {
                if e.kind() == std::io::ErrorKind::PermissionDenied {
                    return Err(AppError::AccessDenied(target_str.clone()));
                }
                return Err(AppError::Io(e));
            }
            let _ = std::fs::remove_file(bak_path);
        }
    }

    // 3. Prune empty subfolders created by the mod without touching game_root
    let root_norm = game_root.to_string_lossy().to_ascii_lowercase();
    for file_str in &entry.installed_files {
        let mut cur = Path::new(file_str).parent().map(Path::to_path_buf);
        while let Some(dir) = cur {
            let dir_norm = dir.to_string_lossy().to_ascii_lowercase();
            if dir_norm == root_norm || !dir_norm.starts_with(&root_norm) {
                break;
            }
            match std::fs::remove_dir(&dir) {
                Ok(()) => cur = dir.parent().map(Path::to_path_buf),
                Err(_) => break,
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{AntiCheatStatus, GameSource};
    use std::io::Write;
    use tempfile::tempdir;

    fn make_game(name: &str, root: &Path, exe_name: &str, steam_app_id: Option<&str>) -> GameEntry {
        let exe = root.join(exe_name);
        std::fs::create_dir_all(root).unwrap();
        std::fs::write(&exe, b"MZ").unwrap();
        GameEntry {
            id: format!("test-{}", slugify(name)),
            name: name.into(),
            source: GameSource::Steam,
            root_dir: root.to_string_lossy().to_string(),
            exe_path: exe.to_string_lossy().to_string(),
            candidate_exes: vec![exe.to_string_lossy().to_string()],
            steam_app_id: steam_app_id.map(str::to_string),
            anticheat: AntiCheatStatus::default(),
        }
    }

    fn write_zip(path: &Path, entries: &[(&str, &[u8])]) {
        let file = File::create(path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        let opts = zip::write::SimpleFileOptions::default();
        for (name, data) in entries {
            zip.start_file(*name, opts).unwrap();
            zip.write_all(data).unwrap();
        }
        zip.finish().unwrap();
    }

    #[test]
    fn resolves_curated_nexus_links_and_engine_fallbacks() {
        let tmp = tempdir().unwrap();

        let rdr2 = make_game("Red Dead Redemption 2", &tmp.path().join("RDR2"), "RDR2.exe", Some("1174180"));
        let p = resolve_game_mod_profile(&rdr2);
        assert_eq!(p.kind, ProfileKind::Rdr2);
        assert!(p.nexus_direct_match);
        assert_eq!(p.nexus_url, "https://www.nexusmods.com/reddeadredemption2/mods/");

        let gowr = make_game("God of War Ragnarök", &tmp.path().join("GoWR"), "GoWR.exe", None);
        let p_gowr = resolve_game_mod_profile(&gowr);
        assert_eq!(p_gowr.nexus_url, "https://www.nexusmods.com/godofwarragnarok/mods/");

        // Unknown Unreal Engine game auto-detects Unreal profile + Nexus search URL
        let ue_root = tmp.path().join("MyUnrealGame");
        std::fs::create_dir_all(ue_root.join("MyGame/Content/Paks")).unwrap();
        let ue_game = make_game("My Unreal Game", &ue_root, "MyGame.exe", None);
        let p_ue = resolve_game_mod_profile(&ue_game);
        assert_eq!(p_ue.kind, ProfileKind::UnrealEngine);
        assert!(!p_ue.nexus_direct_match);
        assert!(p_ue.nexus_url.contains("My%20Unreal%20Game"));
    }

    #[test]
    fn rdr2_routes_scripthook_lml_asi_and_uninstalls_cleanly() {
        let tmp = tempdir().unwrap();
        let game_root = tmp.path().join("RDR2");
        let data_dir = tmp.path().join("AppData");
        let game = make_game("Red Dead Redemption 2", &game_root, "RDR2.exe", Some("1174180"));

        // 1. Drop Script Hook RDR2 official-layout zip (`bin/ScriptHookRDR2.dll`)
        let sh_zip = tmp.path().join("ScriptHookRDR2_1.0.1491.50.zip");
        write_zip(
            &sh_zip,
            &[
                ("readme.txt", b"readme"),
                ("bin/ScriptHookRDR2.dll", b"SH_DLL"),
                ("bin/dinput8.dll", b"DINPUT8"),
            ],
        );
        let installed_sh = install_local_mod_for_game(&game, &sh_zip, &data_dir, &[]).unwrap();
        assert!(installed_sh.is_prerequisite);
        assert_eq!(installed_sh.prerequisite_id.as_deref(), Some("scripthook-rdr2"));
        assert!(game_root.join("ScriptHookRDR2.dll").is_file());
        assert!(!game_root.join("readme.txt").is_file());

        // 2. Drop Lenny's Mod Loader zip (`ModLoader/vfs.asi` + `ModLoader/lml/...` + `ModManager/ModManager.UI.exe`)
        let lml_zip = tmp.path().join("lml_rdr_beta_11.zip");
        write_zip(
            &lml_zip,
            &[
                ("ModLoader/vfs.asi", b"VFS"),
                ("ModLoader/lml.ini", b"[lml]"),
                ("ModLoader/lml/mods.xml", b"<Mods/>"),
                ("ModManager/ModManager.UI.exe", b"EXE"),
            ],
        );
        let installed_lml = install_local_mod_for_game(&game, &lml_zip, &data_dir, &[]).unwrap();
        assert_eq!(installed_lml.prerequisite_id.as_deref(), Some("lml-rdr2"));
        assert!(game_root.join("vfs.asi").is_file());
        assert!(game_root.join("lml/mods.xml").is_file());
        assert!(!game_root.join("ModManager").exists());

        // 3. Drop an LML mod (Iron Man style with install.xml + stream/)
        let ironman_zip = tmp.path().join("IronManSuit-1234-1-0.zip");
        write_zip(
            &ironman_zip,
            &[
                ("IronManSuit/install.xml", b"<EasyInstall/>"),
                ("IronManSuit/stream/player_zero.ymt", b"DATA"),
            ],
        );
        let installed_mod = install_local_mod_for_game(&game, &ironman_zip, &data_dir, &[]).unwrap();
        assert_eq!(installed_mod.name, "IronManSuit");
        assert!(game_root.join("lml/IronManSuit/install.xml").is_file());
        assert!(game_root.join("lml/IronManSuit/stream/player_zero.ymt").is_file());

        // Prerequisites status should now all show installed!
        let st = build_game_mod_status(&game, &[installed_sh.clone(), installed_lml.clone(), installed_mod.clone()]);
        assert!(st.prerequisites.iter().all(|p| p.installed));

        // 4. Uninstall Iron Man mod cleanly
        uninstall_game_mod_entry(
            &installed_mod,
            &game_root,
            Path::new(&game.exe_path),
            &[installed_sh, installed_lml],
        )
        .unwrap();
        assert!(!game_root.join("lml/IronManSuit/install.xml").exists());
        assert!(game_root.join("lml/mods.xml").is_file());
    }

    #[test]
    fn unreal_routes_pak_to_tilde_mods_and_blocks_oiv_and_exe_and_proxy_conflict() {
        let tmp = tempdir().unwrap();
        let data_dir = tmp.path().join("AppData");

        // Unreal Engine game
        let ue_root = tmp.path().join("Hogwarts");
        std::fs::create_dir_all(ue_root.join("Phoenix/Content/Paks")).unwrap();
        let ue = make_game("Hogwarts Legacy", &ue_root, "HogwartsLegacy.exe", Some("990080"));

        let pak_zip = tmp.path().join("CoolBroom_P.zip");
        write_zip(&pak_zip, &[("CoolBroom/z_CoolBroom_P.pak", b"PAKDATA")]);
        let res = install_local_mod_for_game(&ue, &pak_zip, &data_dir, &[]).unwrap();
        assert!(ue_root.join("Phoenix/Content/Paks/~mods/z_CoolBroom_P.pak").is_file());
        assert_eq!(res.route_label, "Unreal (~mods)");

        // Executable-only archive is blocked
        let exe_zip = tmp.path().join("SketchyInstaller.zip");
        write_zip(&exe_zip, &[("setup.exe", b"MZ")]);
        assert!(install_local_mod_for_game(&ue, &exe_zip, &data_dir, &[]).is_err());

        // GTA V blocks .oiv packages cleanly
        let gta_root = tmp.path().join("GTAV");
        let gta = make_game("Grand Theft Auto V", &gta_root, "GTA5.exe", Some("271590"));
        let oiv_zip = tmp.path().join("CarPack.zip");
        write_zip(&oiv_zip, &[("IronMan.oiv", b"OIV")]);
        assert!(install_local_mod_for_game(&gta, &oiv_zip, &data_dir, &[]).is_err());

        // Proxy DLL conflict with active FrameShift proxy is blocked
        let conflict_zip = tmp.path().join("ProxyMod.zip");
        write_zip(&conflict_zip, &[("version.dll", b"MOD_DLL")]);
        let conflict_err = install_local_mod_for_game(
            &gta,
            &conflict_zip,
            &data_dir,
            &["version.dll".to_string()],
        );
        assert!(conflict_err.is_err());
    }

    #[test]
    fn cyberpunk_routes_loose_archive_and_backs_up_overwritten_files() {
        let tmp = tempdir().unwrap();
        let data_dir = tmp.path().join("AppData");
        let cp_root = tmp.path().join("Cyberpunk");
        let cp = make_game("Cyberpunk 2077", &cp_root, "Cyberpunk2077.exe", Some("1091500"));

        // Pre-existing file to verify backup & restore
        let mod_dir = cp_root.join("archive/pc/mod");
        std::fs::create_dir_all(&mod_dir).unwrap();
        std::fs::write(mod_dir.join("cool.archive"), b"ORIGINAL").unwrap();

        let mod_zip = tmp.path().join("CoolMod.zip");
        write_zip(&mod_zip, &[("cool.archive", b"MODDED")]);

        let installed = install_local_mod_for_game(&cp, &mod_zip, &data_dir, &[]).unwrap();
        assert_eq!(std::fs::read(mod_dir.join("cool.archive")).unwrap(), b"MODDED");
        assert_eq!(installed.backups.len(), 1);

        uninstall_game_mod_entry(&installed, &cp_root, Path::new(&cp.exe_path), &[]).unwrap();
        assert_eq!(std::fs::read(mod_dir.join("cool.archive")).unwrap(), b"ORIGINAL");
    }
}
