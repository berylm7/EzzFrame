use crate::analyzer::detect_anticheat_for_game;
use crate::arabic_patches::detect_ue_paks_mods_dir;
use crate::installer::is_game_exe_running;
use crate::models::{
    AppError, BackupRecord, GameEntry, GameModStatus, InstalledGameMod, ModCatalogGame,
    ModPrerequisiteStatus,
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
    display_name: &'static str,
    nexus_domain: &'static str,
    kind: ProfileKind,
    steam_app_ids: &'static [&'static str],
    name_tokens: &'static [&'static str],
    exe_names: &'static [&'static str],
}

const CURATED_GAMES: &[CuratedGameDef] = &[
    CuratedGameDef {
        profile_id: "rdr2",
        display_name: "Red Dead Redemption 2",
        nexus_domain: "reddeadredemption2",
        kind: ProfileKind::Rdr2,
        steam_app_ids: &["1174180"],
        name_tokens: &["red dead redemption 2", "rdr2"],
        exe_names: &["rdr2.exe"],
    },
    CuratedGameDef {
        profile_id: "gta5",
        display_name: "Grand Theft Auto V",
        nexus_domain: "gta5",
        kind: ProfileKind::Gta5,
        steam_app_ids: &["271590", "3240220"],
        name_tokens: &["grand theft auto v", "gta v", "gta 5", "gtav"],
        exe_names: &["gta5.exe", "gta5_enhanced.exe"],
    },
    CuratedGameDef {
        profile_id: "cyberpunk2077",
        display_name: "Cyberpunk 2077",
        nexus_domain: "cyberpunk2077",
        kind: ProfileKind::Cyberpunk2077,
        steam_app_ids: &["1091500"],
        name_tokens: &["cyberpunk 2077"],
        exe_names: &["cyberpunk2077.exe"],
    },
    CuratedGameDef {
        profile_id: "witcher3",
        display_name: "The Witcher 3: Wild Hunt",
        nexus_domain: "witcher3",
        kind: ProfileKind::Witcher3,
        steam_app_ids: &["292030"],
        name_tokens: &["witcher 3", "the witcher 3"],
        exe_names: &["witcher3.exe"],
    },
    CuratedGameDef {
        profile_id: "skyrimse",
        display_name: "Skyrim Special Edition",
        nexus_domain: "skyrimspecialedition",
        kind: ProfileKind::BethesdaData,
        steam_app_ids: &["489830"],
        name_tokens: &["skyrim special edition", "skyrim anniversary"],
        exe_names: &["skyrimse.exe"],
    },
    CuratedGameDef {
        profile_id: "fallout4",
        display_name: "Fallout 4",
        nexus_domain: "fallout4",
        kind: ProfileKind::BethesdaData,
        steam_app_ids: &["377160"],
        name_tokens: &["fallout 4"],
        exe_names: &["fallout4.exe"],
    },
    CuratedGameDef {
        profile_id: "starfield",
        display_name: "Starfield",
        nexus_domain: "starfield",
        kind: ProfileKind::BethesdaData,
        steam_app_ids: &["1716740"],
        name_tokens: &["starfield"],
        exe_names: &["starfield.exe"],
    },
    CuratedGameDef {
        profile_id: "re4",
        display_name: "Resident Evil 4 (2023)",
        nexus_domain: "residentevil42023",
        kind: ProfileKind::ReEngine("RE4.zip"),
        steam_app_ids: &["2050650"],
        name_tokens: &["resident evil 4", "biohazard re:4"],
        exe_names: &["re4.exe"],
    },
    CuratedGameDef {
        profile_id: "re2",
        display_name: "Resident Evil 2",
        nexus_domain: "residentevil22019",
        kind: ProfileKind::ReEngine("RE2.zip"),
        steam_app_ids: &["883710"],
        name_tokens: &["resident evil 2", "biohazard re:2"],
        exe_names: &["re2.exe"],
    },
    CuratedGameDef {
        profile_id: "re3",
        display_name: "Resident Evil 3",
        nexus_domain: "residentevil32020",
        kind: ProfileKind::ReEngine("RE3.zip"),
        steam_app_ids: &["952060"],
        name_tokens: &["resident evil 3", "biohazard re:3"],
        exe_names: &["re3.exe"],
    },
    CuratedGameDef {
        profile_id: "re8",
        display_name: "Resident Evil Village",
        nexus_domain: "residentevilvillage",
        kind: ProfileKind::ReEngine("RE8.zip"),
        steam_app_ids: &["1196590"],
        name_tokens: &["resident evil village"],
        exe_names: &["re8.exe"],
    },
    CuratedGameDef {
        profile_id: "re7",
        display_name: "Resident Evil 7 Biohazard",
        nexus_domain: "residentevil7",
        kind: ProfileKind::ReEngine("RE7.zip"),
        steam_app_ids: &["418370"],
        name_tokens: &["resident evil 7"],
        exe_names: &["re7.exe"],
    },
    CuratedGameDef {
        profile_id: "dmc5",
        display_name: "Devil May Cry 5",
        nexus_domain: "devilmaycry5",
        kind: ProfileKind::ReEngine("DMC5.zip"),
        steam_app_ids: &["601150"],
        name_tokens: &["devil may cry 5"],
        exe_names: &["devilmaycry5.exe"],
    },
    CuratedGameDef {
        profile_id: "dd2",
        display_name: "Dragon's Dogma 2",
        nexus_domain: "dragonsdogma2",
        kind: ProfileKind::ReEngine("DD2.zip"),
        steam_app_ids: &["2054970"],
        name_tokens: &["dragon's dogma 2", "dragons dogma 2"],
        exe_names: &["dd2.exe"],
    },
    CuratedGameDef {
        profile_id: "mhwilds",
        display_name: "Monster Hunter Wilds",
        nexus_domain: "monsterhunterwilds",
        kind: ProfileKind::ReEngine("MHWILDS.zip"),
        steam_app_ids: &["2246340"],
        name_tokens: &["monster hunter wilds"],
        exe_names: &["monsterhunterwilds.exe"],
    },
    CuratedGameDef {
        profile_id: "mhrise",
        display_name: "Monster Hunter Rise",
        nexus_domain: "monsterhunterrise",
        kind: ProfileKind::ReEngine("MHRISE.zip"),
        steam_app_ids: &["1446780"],
        name_tokens: &["monster hunter rise"],
        exe_names: &["monsterhunterrise.exe"],
    },
    CuratedGameDef {
        profile_id: "hogwartslegacy",
        display_name: "Hogwarts Legacy",
        nexus_domain: "hogwartslegacy",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["990080"],
        name_tokens: &["hogwarts legacy"],
        exe_names: &["hogwartslegacy.exe"],
    },
    CuratedGameDef {
        profile_id: "wukong",
        display_name: "Black Myth: Wukong",
        nexus_domain: "blackmythwukong",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["2358720"],
        name_tokens: &["black myth: wukong", "black myth wukong"],
        exe_names: &["b1-win64-shipping.exe"],
    },
    CuratedGameDef {
        profile_id: "silenthill2",
        display_name: "SILENT HILL 2",
        nexus_domain: "silenthill2",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["2124490"],
        name_tokens: &["silent hill 2"],
        exe_names: &["shproto-win64-shipping.exe"],
    },
    CuratedGameDef {
        profile_id: "expedition33",
        display_name: "Clair Obscur: Expedition 33",
        nexus_domain: "clairobscurexpedition33",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["1903340"],
        name_tokens: &["expedition 33", "clair obscur"],
        exe_names: &["sandfall-win64-shipping.exe"],
    },
    CuratedGameDef {
        profile_id: "oblivionremastered",
        display_name: "The Elder Scrolls IV: Oblivion Remastered",
        nexus_domain: "oblivionremastered",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["2623190"],
        name_tokens: &["oblivion remastered"],
        exe_names: &["oblivionremastered-win64-shipping.exe"],
    },
    CuratedGameDef {
        profile_id: "liesofp",
        display_name: "Lies of P",
        nexus_domain: "liesofp",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["1627720"],
        name_tokens: &["lies of p"],
        exe_names: &["lop-win64-shipping.exe"],
    },
    CuratedGameDef {
        profile_id: "stalker2",
        display_name: "S.T.A.L.K.E.R. 2: Heart of Chornobyl",
        nexus_domain: "stalker2heartofchornobyl",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["1643320"],
        name_tokens: &["s.t.a.l.k.e.r. 2", "stalker 2"],
        exe_names: &["stalker2-win64-shipping.exe"],
    },
    CuratedGameDef {
        profile_id: "ff7remake",
        display_name: "FINAL FANTASY VII REMAKE",
        nexus_domain: "finalfantasy7remake",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["1462040"],
        name_tokens: &["final fantasy vii remake"],
        exe_names: &["ff7remake_.exe"],
    },
    CuratedGameDef {
        profile_id: "ff7rebirth",
        display_name: "FINAL FANTASY VII REBIRTH",
        nexus_domain: "finalfantasy7rebirth",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["2909400"],
        name_tokens: &["final fantasy vii rebirth"],
        exe_names: &["ff7rebirth_.exe"],
    },
    CuratedGameDef {
        profile_id: "stellarblade",
        display_name: "Stellar Blade",
        nexus_domain: "stellarblade",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["3489700"],
        name_tokens: &["stellar blade"],
        exe_names: &["sb-win64-shipping.exe"],
    },
    CuratedGameDef {
        profile_id: "palworld",
        display_name: "Palworld",
        nexus_domain: "palworld",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["1623730"],
        name_tokens: &["palworld"],
        exe_names: &["palworld-win64-shipping.exe"],
    },
    CuratedGameDef {
        profile_id: "daysgone",
        display_name: "Days Gone",
        nexus_domain: "daysgone",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["1259420"],
        name_tokens: &["days gone"],
        exe_names: &["daysgone.exe"],
    },
    CuratedGameDef {
        profile_id: "arkhamknight",
        display_name: "Batman: Arkham Knight",
        nexus_domain: "batmanarkhamknight",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["208650"],
        name_tokens: &["arkham knight"],
        exe_names: &["batmanak.exe"],
    },
    CuratedGameDef {
        profile_id: "kcd2",
        display_name: "Kingdom Come: Deliverance II",
        nexus_domain: "kingdomcomedeliverance2",
        kind: ProfileKind::ModsSubdir,
        steam_app_ids: &["1771300"],
        name_tokens: &["kingdom come: deliverance ii", "kingdom come deliverance 2"],
        exe_names: &["kingdomcome.exe"],
    },
    CuratedGameDef {
        profile_id: "kcd1",
        display_name: "Kingdom Come: Deliverance",
        nexus_domain: "kingdomcomedeliverance",
        kind: ProfileKind::ModsSubdir,
        steam_app_ids: &["379430"],
        name_tokens: &["kingdom come: deliverance"],
        exe_names: &[],
    },
    CuratedGameDef {
        profile_id: "stardewvalley",
        display_name: "Stardew Valley",
        nexus_domain: "stardewvalley",
        kind: ProfileKind::ModsSubdir,
        steam_app_ids: &["413150"],
        name_tokens: &["stardew valley"],
        exe_names: &["stardew valley.exe"],
    },
    CuratedGameDef {
        profile_id: "hollowknight",
        display_name: "Hollow Knight",
        nexus_domain: "hollowknight",
        kind: ProfileKind::UnityBepInEx,
        steam_app_ids: &["367520"],
        name_tokens: &["hollow knight"],
        exe_names: &["hollow_knight.exe"],
    },
    CuratedGameDef {
        profile_id: "subnautica",
        display_name: "Subnautica",
        nexus_domain: "subnautica",
        kind: ProfileKind::UnityBepInEx,
        steam_app_ids: &["264710"],
        name_tokens: &["subnautica"],
        exe_names: &["subnautica.exe"],
    },
    CuratedGameDef {
        profile_id: "eldenring",
        display_name: "ELDEN RING",
        nexus_domain: "eldenring",
        kind: ProfileKind::Generic,
        steam_app_ids: &["1245620"],
        name_tokens: &["elden ring"],
        exe_names: &["eldenring.exe"],
    },
    CuratedGameDef {
        profile_id: "sekiro",
        display_name: "Sekiro: Shadows Die Twice",
        nexus_domain: "sekiro",
        kind: ProfileKind::Generic,
        steam_app_ids: &["814380"],
        name_tokens: &["sekiro"],
        exe_names: &["sekiro.exe"],
    },
    CuratedGameDef {
        profile_id: "godofwar",
        display_name: "God of War",
        nexus_domain: "godofwar",
        kind: ProfileKind::Generic,
        steam_app_ids: &["1593500"],
        name_tokens: &["god of war"],
        exe_names: &["gow.exe"],
    },
    CuratedGameDef {
        profile_id: "gowragnarok",
        display_name: "God of War Ragnarök",
        nexus_domain: "godofwarragnarok",
        kind: ProfileKind::Generic,
        steam_app_ids: &["2322010"],
        name_tokens: &["god of war ragnarok", "god of war ragnarök"],
        exe_names: &["gowr.exe"],
    },
    CuratedGameDef {
        profile_id: "spidermanremastered",
        display_name: "Marvel's Spider-Man Remastered",
        nexus_domain: "marvelsspidermanremastered",
        kind: ProfileKind::Generic,
        steam_app_ids: &["1817070"],
        name_tokens: &["spider-man remastered"],
        exe_names: &["spider-man.exe"],
    },
    CuratedGameDef {
        profile_id: "spidermanmiles",
        display_name: "Marvel's Spider-Man: Miles Morales",
        nexus_domain: "spidermanmilesmorales",
        kind: ProfileKind::Generic,
        steam_app_ids: &["1817190"],
        name_tokens: &["miles morales"],
        exe_names: &["milesmorales.exe"],
    },
    CuratedGameDef {
        profile_id: "spiderman2",
        display_name: "Marvel's Spider-Man 2",
        nexus_domain: "marvelsspiderman2",
        kind: ProfileKind::Generic,
        steam_app_ids: &["2651280"],
        name_tokens: &["spider-man 2"],
        exe_names: &["spider-man2.exe"],
    },
    CuratedGameDef {
        profile_id: "tlou1",
        display_name: "The Last of Us Part I",
        nexus_domain: "thelastofuspart1",
        kind: ProfileKind::Generic,
        steam_app_ids: &["1888930"],
        name_tokens: &["last of us part i", "last of us part 1"],
        exe_names: &["tlou-i.exe"],
    },
    CuratedGameDef {
        profile_id: "tlou2",
        display_name: "The Last of Us Part II Remastered",
        nexus_domain: "thelastofuspart2",
        kind: ProfileKind::Generic,
        steam_app_ids: &["2531310"],
        name_tokens: &["last of us part ii", "last of us part 2"],
        exe_names: &["tlou-ii.exe"],
    },
    CuratedGameDef {
        profile_id: "ghostoftsushima",
        display_name: "Ghost of Tsushima",
        nexus_domain: "ghostoftsushima",
        kind: ProfileKind::Generic,
        steam_app_ids: &["2215430"],
        name_tokens: &["ghost of tsushima"],
        exe_names: &["ghostoftsushima.exe"],
    },
    CuratedGameDef {
        profile_id: "bg3",
        display_name: "Baldur's Gate 3",
        nexus_domain: "baldursgate3",
        kind: ProfileKind::Generic,
        steam_app_ids: &["1086940"],
        name_tokens: &["baldur's gate 3", "baldurs gate 3"],
        exe_names: &["bg3.exe", "bg3_dx11.exe"],
    },
    CuratedGameDef {
        profile_id: "control",
        display_name: "Control",
        nexus_domain: "control",
        kind: ProfileKind::Generic,
        steam_app_ids: &["870780"],
        name_tokens: &["control"],
        exe_names: &["control_dx12.exe", "control_dx11.exe"],
    },
    CuratedGameDef {
        profile_id: "alanwake2",
        display_name: "Alan Wake 2",
        nexus_domain: "alanwake2",
        kind: ProfileKind::Generic,
        steam_app_ids: &[],
        name_tokens: &["alan wake 2", "alan wake ii"],
        exe_names: &["alanwake2.exe"],
    },
    CuratedGameDef {
        profile_id: "horizonzerodawn",
        display_name: "Horizon Zero Dawn",
        nexus_domain: "horizonzerodawn",
        kind: ProfileKind::Generic,
        steam_app_ids: &["1151640", "2561580"],
        name_tokens: &["horizon zero dawn"],
        exe_names: &["horizonzerodawn.exe"],
    },
    CuratedGameDef {
        profile_id: "horizonforbiddenwest",
        display_name: "Horizon Forbidden West",
        nexus_domain: "horizonforbiddenwest",
        kind: ProfileKind::Generic,
        steam_app_ids: &["2420110"],
        name_tokens: &["horizon forbidden west"],
        exe_names: &["horizonforbiddenwest.exe"],
    },
    CuratedGameDef {
        profile_id: "dyinglight2",
        display_name: "Dying Light 2 Stay Human",
        nexus_domain: "dyinglight2",
        kind: ProfileKind::Generic,
        steam_app_ids: &["534380"],
        name_tokens: &["dying light 2"],
        exe_names: &["dyinglightgame_x64_rwdi.exe"],
    },
    CuratedGameDef {
        profile_id: "nomanssky",
        display_name: "No Man's Sky",
        nexus_domain: "nomanssky",
        kind: ProfileKind::Generic,
        steam_app_ids: &["275850"],
        name_tokens: &["no man's sky", "no mans sky"],
        exe_names: &["nms.exe"],
    },
    CuratedGameDef {
        profile_id: "falloutnv",
        display_name: "Fallout: New Vegas",
        nexus_domain: "newvegas",
        kind: ProfileKind::BethesdaData,
        steam_app_ids: &["22380"],
        name_tokens: &["fallout: new vegas", "fallout new vegas"],
        exe_names: &["falloutnv.exe"],
    },
    CuratedGameDef {
        profile_id: "fallout76",
        display_name: "Fallout 76",
        nexus_domain: "fallout76",
        kind: ProfileKind::BethesdaData,
        steam_app_ids: &["1151340"],
        name_tokens: &["fallout 76"],
        exe_names: &["fallout76.exe"],
    },
    CuratedGameDef {
        profile_id: "silenthillf",
        display_name: "SILENT HILL f",
        nexus_domain: "silenthillf",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["2947440"],
        name_tokens: &["silent hill f"],
        exe_names: &["shf-win64-shipping.exe"],
    },
    CuratedGameDef {
        profile_id: "mgsdelta",
        display_name: "METAL GEAR SOLID Δ: SNAKE EATER",
        nexus_domain: "metalgearsoliddeltasnakeeater",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["2417610"],
        name_tokens: &["metal gear solid delta", "snake eater"],
        exe_names: &["mgsdelta-win64-shipping.exe"],
    },
    CuratedGameDef {
        profile_id: "atomicheart",
        display_name: "Atomic Heart",
        nexus_domain: "atomicheart",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["668580"],
        name_tokens: &["atomic heart"],
        exe_names: &["atomicheart-win64-shipping.exe"],
    },
    CuratedGameDef {
        profile_id: "readyornot",
        display_name: "Ready or Not",
        nexus_domain: "readyornot",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["1144200"],
        name_tokens: &["ready or not"],
        exe_names: &["readyornotsteam-win64-shipping.exe"],
    },
    CuratedGameDef {
        profile_id: "satisfactory",
        display_name: "Satisfactory",
        nexus_domain: "satisfactory",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["526870"],
        name_tokens: &["satisfactory"],
        exe_names: &["factorygamesteam-win64-shipping.exe"],
    },
    CuratedGameDef {
        profile_id: "manorlords",
        display_name: "Manor Lords",
        nexus_domain: "manorlords",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["1363080"],
        name_tokens: &["manor lords"],
        exe_names: &["manorlords-win64-shipping.exe"],
    },
    CuratedGameDef {
        profile_id: "robocop",
        display_name: "RoboCop: Rogue City",
        nexus_domain: "robocoproguecity",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["1681430"],
        name_tokens: &["robocop: rogue city", "robocop rogue city"],
        exe_names: &["robocop-win64-shipping.exe"],
    },
    CuratedGameDef {
        profile_id: "stray",
        display_name: "Stray",
        nexus_domain: "stray",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["1332010"],
        name_tokens: &["stray"],
        exe_names: &["stray-win64-shipping.exe"],
    },
    CuratedGameDef {
        profile_id: "stateofdecay2",
        display_name: "State of Decay 2",
        nexus_domain: "stateofdecay2",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["495420"],
        name_tokens: &["state of decay 2"],
        exe_names: &["stateofdecay2-win64-shipping.exe"],
    },
    CuratedGameDef {
        profile_id: "inzoi",
        display_name: "inZOI",
        nexus_domain: "inzoi",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["2456740"],
        name_tokens: &["inzoi"],
        exe_names: &["inzoi-win64-shipping.exe"],
    },
    CuratedGameDef {
        profile_id: "coralisland",
        display_name: "Coral Island",
        nexus_domain: "coralisland",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["1158160"],
        name_tokens: &["coral island"],
        exe_names: &["projectcoral-win64-shipping.exe"],
    },
    CuratedGameDef {
        profile_id: "silksong",
        display_name: "Hollow Knight: Silksong",
        nexus_domain: "hollowknightsilksong",
        kind: ProfileKind::UnityBepInEx,
        steam_app_ids: &["1030300"],
        name_tokens: &["hollow knight: silksong", "silksong"],
        exe_names: &["hollow knight silksong.exe"],
    },
    CuratedGameDef {
        profile_id: "valheim",
        display_name: "Valheim",
        nexus_domain: "valheim",
        kind: ProfileKind::UnityBepInEx,
        steam_app_ids: &["892970"],
        name_tokens: &["valheim"],
        exe_names: &["valheim.exe"],
    },
    CuratedGameDef {
        profile_id: "sonsoftheforest",
        display_name: "Sons Of The Forest",
        nexus_domain: "sonsoftheforest",
        kind: ProfileKind::UnityBepInEx,
        steam_app_ids: &["1326470"],
        name_tokens: &["sons of the forest"],
        exe_names: &["sonsoftheforest.exe"],
    },
    CuratedGameDef {
        profile_id: "vrising",
        display_name: "V Rising",
        nexus_domain: "vrising",
        kind: ProfileKind::UnityBepInEx,
        steam_app_ids: &["1604030"],
        name_tokens: &["v rising"],
        exe_names: &["vrising.exe"],
    },
    CuratedGameDef {
        profile_id: "davethediver",
        display_name: "DAVE THE DIVER",
        nexus_domain: "davethediver",
        kind: ProfileKind::UnityBepInEx,
        steam_app_ids: &["1868140"],
        name_tokens: &["dave the diver"],
        exe_names: &["davethediver.exe"],
    },
    CuratedGameDef {
        profile_id: "bannerlord",
        display_name: "Mount & Blade II: Bannerlord",
        nexus_domain: "mountandblade2bannerlord",
        kind: ProfileKind::ModsSubdir,
        steam_app_ids: &["261550"],
        name_tokens: &["mount & blade ii: bannerlord", "bannerlord"],
        exe_names: &["bannerlord.exe", "taleworlds.mountandblade.launcher.exe"],
    },
    CuratedGameDef {
        profile_id: "rimworld",
        display_name: "RimWorld",
        nexus_domain: "rimworld",
        kind: ProfileKind::ModsSubdir,
        steam_app_ids: &["294100"],
        name_tokens: &["rimworld"],
        exe_names: &["rimworldwin64.exe"],
    },
    CuratedGameDef {
        profile_id: "sims4",
        display_name: "The Sims 4",
        nexus_domain: "thesims4",
        kind: ProfileKind::ModsSubdir,
        steam_app_ids: &["1222670"],
        name_tokens: &["the sims 4", "sims 4"],
        exe_names: &["ts4_x64.exe"],
    },
    CuratedGameDef {
        profile_id: "terraria",
        display_name: "Terraria",
        nexus_domain: "terraria",
        kind: ProfileKind::ModsSubdir,
        steam_app_ids: &["105600"],
        name_tokens: &["terraria"],
        exe_names: &["terraria.exe"],
    },
    CuratedGameDef {
        profile_id: "factorio",
        display_name: "Factorio",
        nexus_domain: "factorio",
        kind: ProfileKind::ModsSubdir,
        steam_app_ids: &["427520"],
        name_tokens: &["factorio"],
        exe_names: &["factorio.exe"],
    },
    CuratedGameDef {
        profile_id: "darksouls3",
        display_name: "DARK SOULS III",
        nexus_domain: "darksouls3",
        kind: ProfileKind::Generic,
        steam_app_ids: &["374320"],
        name_tokens: &["dark souls iii", "dark souls 3"],
        exe_names: &["darksoulsiii.exe"],
    },
    CuratedGameDef {
        profile_id: "darksoulsremastered",
        display_name: "DARK SOULS: REMASTERED",
        nexus_domain: "darksoulsremastered",
        kind: ProfileKind::Generic,
        steam_app_ids: &["570940"],
        name_tokens: &["dark souls: remastered", "dark souls remastered"],
        exe_names: &["darksoulsremastered.exe"],
    },
    CuratedGameDef {
        profile_id: "armoredcore6",
        display_name: "ARMORED CORE VI",
        nexus_domain: "armoredcore6firesofrubicon",
        kind: ProfileKind::Generic,
        steam_app_ids: &["1888160"],
        name_tokens: &["armored core vi", "armored core 6"],
        exe_names: &["armoredcore6.exe"],
    },
    CuratedGameDef {
        profile_id: "nierautomata",
        display_name: "NieR:Automata",
        nexus_domain: "nierautomata",
        kind: ProfileKind::Generic,
        steam_app_ids: &["524220"],
        name_tokens: &["nier:automata", "nier automata"],
        exe_names: &["nierautomata.exe"],
    },
    CuratedGameDef {
        profile_id: "nioh2",
        display_name: "Nioh 2: Complete Edition",
        nexus_domain: "nioh2",
        kind: ProfileKind::Generic,
        steam_app_ids: &["1325200"],
        name_tokens: &["nioh 2"],
        exe_names: &["nioh2.exe"],
    },
    CuratedGameDef {
        profile_id: "nioh1",
        display_name: "Nioh: Complete Edition",
        nexus_domain: "nioh",
        kind: ProfileKind::Generic,
        steam_app_ids: &["485510"],
        name_tokens: &["nioh"],
        exe_names: &["nioh.exe"],
    },
    CuratedGameDef {
        profile_id: "persona5royal",
        display_name: "Persona 5 Royal",
        nexus_domain: "persona5royal",
        kind: ProfileKind::Generic,
        steam_app_ids: &["1687950"],
        name_tokens: &["persona 5 royal"],
        exe_names: &["p5r.exe"],
    },
    CuratedGameDef {
        profile_id: "persona3reload",
        display_name: "Persona 3 Reload",
        nexus_domain: "persona3reload",
        kind: ProfileKind::Generic,
        steam_app_ids: &["2161700"],
        name_tokens: &["persona 3 reload"],
        exe_names: &["p3r.exe"],
    },
    CuratedGameDef {
        profile_id: "rdr1",
        display_name: "Red Dead Redemption",
        nexus_domain: "reddeadredemption",
        kind: ProfileKind::Generic,
        steam_app_ids: &["2668510"],
        name_tokens: &["red dead redemption"],
        exe_names: &["rdr.exe"],
    },
    CuratedGameDef {
        profile_id: "gta4",
        display_name: "Grand Theft Auto IV",
        nexus_domain: "gta4",
        kind: ProfileKind::Generic,
        steam_app_ids: &["12210"],
        name_tokens: &["grand theft auto iv", "gta iv", "gta 4"],
        exe_names: &["gtaiv.exe"],
    },
    CuratedGameDef {
        profile_id: "gtasa",
        display_name: "GTA: San Andreas",
        nexus_domain: "gtasanandreas",
        kind: ProfileKind::Generic,
        steam_app_ids: &["1547000"],
        name_tokens: &["san andreas"],
        exe_names: &["sanandreas.exe"],
    },
    CuratedGameDef {
        profile_id: "mafia1de",
        display_name: "Mafia: Definitive Edition",
        nexus_domain: "mafiadefinitiveedition",
        kind: ProfileKind::Generic,
        steam_app_ids: &["1030840"],
        name_tokens: &["mafia: definitive edition", "mafia definitive edition"],
        exe_names: &["mafiadefinitiveedition.exe"],
    },
    CuratedGameDef {
        profile_id: "mafia2de",
        display_name: "Mafia II: Definitive Edition",
        nexus_domain: "mafia2definitiveedition",
        kind: ProfileKind::Generic,
        steam_app_ids: &["1030830"],
        name_tokens: &["mafia ii: definitive edition", "mafia 2"],
        exe_names: &["mafia ii definitive edition.exe"],
    },
    CuratedGameDef {
        profile_id: "mafia3de",
        display_name: "Mafia III: Definitive Edition",
        nexus_domain: "mafia3",
        kind: ProfileKind::Generic,
        steam_app_ids: &["360430"],
        name_tokens: &["mafia iii", "mafia 3"],
        exe_names: &["mafia3definitiveedition.exe"],
    },
    CuratedGameDef {
        profile_id: "masseffectle",
        display_name: "Mass Effect Legendary Edition",
        nexus_domain: "masseffectlegendaryedition",
        kind: ProfileKind::Generic,
        steam_app_ids: &["1328670"],
        name_tokens: &["mass effect legendary edition"],
        exe_names: &["masseffectlauncher.exe"],
    },
    CuratedGameDef {
        profile_id: "metroexodus",
        display_name: "Metro Exodus",
        nexus_domain: "metroexodus",
        kind: ProfileKind::Generic,
        steam_app_ids: &["1449560"],
        name_tokens: &["metro exodus"],
        exe_names: &["metroexodus.exe"],
    },
    CuratedGameDef {
        profile_id: "deadspace",
        display_name: "Dead Space",
        nexus_domain: "deadspaceremake",
        kind: ProfileKind::Generic,
        steam_app_ids: &["1693980"],
        name_tokens: &["dead space"],
        exe_names: &["dead space.exe"],
    },
    CuratedGameDef {
        profile_id: "doometernal",
        display_name: "DOOM Eternal",
        nexus_domain: "doometernal",
        kind: ProfileKind::Generic,
        steam_app_ids: &["782330"],
        name_tokens: &["doom eternal"],
        exe_names: &["doometernalx64vk.exe"],
    },
    CuratedGameDef {
        profile_id: "dishonored2",
        display_name: "Dishonored 2",
        nexus_domain: "dishonored2",
        kind: ProfileKind::Generic,
        steam_app_ids: &["403640"],
        name_tokens: &["dishonored 2"],
        exe_names: &["dishonored2.exe"],
    },
    CuratedGameDef {
        profile_id: "arkhamorigins",
        display_name: "Batman: Arkham Origins",
        nexus_domain: "batmanarkhamorigins",
        kind: ProfileKind::Generic,
        steam_app_ids: &["209000"],
        name_tokens: &["arkham origins"],
        exe_names: &["batmanorigins.exe"],
    },
    CuratedGameDef {
        profile_id: "arkhamcity",
        display_name: "Batman: Arkham City",
        nexus_domain: "batmanarkhamcity",
        kind: ProfileKind::Generic,
        steam_app_ids: &["200260"],
        name_tokens: &["arkham city"],
        exe_names: &["batmanac.exe"],
    },
    CuratedGameDef {
        profile_id: "borderlands2",
        display_name: "Borderlands 2",
        nexus_domain: "borderlands2",
        kind: ProfileKind::Generic,
        steam_app_ids: &["49520"],
        name_tokens: &["borderlands 2"],
        exe_names: &["borderlands2.exe"],
    },
    CuratedGameDef {
        profile_id: "borderlands3",
        display_name: "Borderlands 3",
        nexus_domain: "borderlands3",
        kind: ProfileKind::Generic,
        steam_app_ids: &["397540"],
        name_tokens: &["borderlands 3"],
        exe_names: &["borderlands3.exe"],
    },
    CuratedGameDef {
        profile_id: "cuphead",
        display_name: "Cuphead",
        nexus_domain: "cuphead",
        kind: ProfileKind::Generic,
        steam_app_ids: &["268910"],
        name_tokens: &["cuphead"],
        exe_names: &["cuphead.exe"],
    },
    CuratedGameDef {
        profile_id: "spacemarine2",
        display_name: "Warhammer 40,000: Space Marine 2",
        nexus_domain: "warhammer40000spacemarine2",
        kind: ProfileKind::Generic,
        steam_app_ids: &["2183900"],
        name_tokens: &["space marine 2"],
        exe_names: &["warhammer 40000 space marine 2 - retail.exe"],
    },
    CuratedGameDef {
        profile_id: "divinityos2",
        display_name: "Divinity: Original Sin 2",
        nexus_domain: "divinityoriginalsin2",
        kind: ProfileKind::Generic,
        steam_app_ids: &["435150"],
        name_tokens: &["divinity: original sin 2", "divinity original sin 2"],
        exe_names: &["eocapp.exe"],
    },
    CuratedGameDef {
        profile_id: "yakuza0",
        display_name: "Yakuza 0",
        nexus_domain: "yakuza0",
        kind: ProfileKind::Generic,
        steam_app_ids: &["638970"],
        name_tokens: &["yakuza 0"],
        exe_names: &["yakuza0.exe"],
    },
    CuratedGameDef {
        profile_id: "mgsv",
        display_name: "Metal Gear Solid V: The Phantom Pain",
        nexus_domain: "metalgearsolidvtpp",
        kind: ProfileKind::Generic,
        steam_app_ids: &["287700"],
        name_tokens: &["metal gear solid v", "phantom pain"],
        exe_names: &["mgsvtpp.exe"],
    },
    CuratedGameDef {
        profile_id: "cities2",
        display_name: "Cities: Skylines II",
        nexus_domain: "citiesskylines2",
        kind: ProfileKind::UnityBepInEx,
        steam_app_ids: &["949230"],
        name_tokens: &["cities: skylines ii", "cities skylines 2"],
        exe_names: &["cities2.exe"],
    },
    CuratedGameDef {
        profile_id: "citiesskylines",
        display_name: "Cities: Skylines",
        nexus_domain: "citiesskylines",
        kind: ProfileKind::UnityBepInEx,
        steam_app_ids: &["255710"],
        name_tokens: &["cities: skylines", "cities skylines"],
        exe_names: &["cities.exe"],
    },
    CuratedGameDef {
        profile_id: "raft",
        display_name: "Raft",
        nexus_domain: "raft",
        kind: ProfileKind::UnityBepInEx,
        steam_app_ids: &["648800"],
        name_tokens: &["raft"],
        exe_names: &["raft.exe"],
    },
    CuratedGameDef {
        profile_id: "dredge",
        display_name: "DREDGE",
        nexus_domain: "dredge",
        kind: ProfileKind::UnityBepInEx,
        steam_app_ids: &["1562430"],
        name_tokens: &["dredge"],
        exe_names: &["dredge.exe"],
    },
    CuratedGameDef {
        profile_id: "thelongdark",
        display_name: "The Long Dark",
        nexus_domain: "thelongdark",
        kind: ProfileKind::UnityBepInEx,
        steam_app_ids: &["305620"],
        name_tokens: &["the long dark"],
        exe_names: &["tld.exe"],
    },
    CuratedGameDef {
        profile_id: "slaythespire",
        display_name: "Slay the Spire",
        nexus_domain: "slaythespire",
        kind: ProfileKind::UnityBepInEx,
        steam_app_ids: &["646570"],
        name_tokens: &["slay the spire"],
        exe_names: &["slaythespire.exe"],
    },
    CuratedGameDef {
        profile_id: "sifu",
        display_name: "Sifu",
        nexus_domain: "sifu",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["2138710"],
        name_tokens: &["sifu"],
        exe_names: &["sifu-win64-shipping.exe"],
    },
    CuratedGameDef {
        profile_id: "deeprockgalactic",
        display_name: "Deep Rock Galactic",
        nexus_domain: "deeprockgalactic",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["548430"],
        name_tokens: &["deep rock galactic"],
        exe_names: &["fsd-win64-shipping.exe"],
    },
    CuratedGameDef {
        profile_id: "pacificdrive",
        display_name: "Pacific Drive",
        nexus_domain: "pacificdrive",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["1458140"],
        name_tokens: &["pacific drive"],
        exe_names: &["pendriverpro-win64-shipping.exe"],
    },
    CuratedGameDef {
        profile_id: "conanexiles",
        display_name: "Conan Exiles",
        nexus_domain: "conanexiles",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["440900"],
        name_tokens: &["conan exiles"],
        exe_names: &["conansandbox.exe"],
    },
    CuratedGameDef {
        profile_id: "scarletnexus",
        display_name: "SCARLET NEXUS",
        nexus_domain: "scarletnexus",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["775500"],
        name_tokens: &["scarlet nexus"],
        exe_names: &["scarletnexus-win64-shipping.exe"],
    },
    CuratedGameDef {
        profile_id: "splitfiction",
        display_name: "Split Fiction",
        nexus_domain: "splitfiction",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["2001120"],
        name_tokens: &["split fiction"],
        exe_names: &["splitfiction.exe"],
    },
    CuratedGameDef {
        profile_id: "acecombat7",
        display_name: "ACE COMBAT 7: SKIES UNKNOWN",
        nexus_domain: "acecombat7skiesunknown",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["502500"],
        name_tokens: &["ace combat 7"],
        exe_names: &["ace7game.exe"],
    },
    CuratedGameDef {
        profile_id: "7daystodie",
        display_name: "7 Days to Die",
        nexus_domain: "7daystodie",
        kind: ProfileKind::ModsSubdir,
        steam_app_ids: &["251570"],
        name_tokens: &["7 days to die"],
        exe_names: &["7daystodie.exe"],
    },
    CuratedGameDef {
        profile_id: "ck3",
        display_name: "Crusader Kings III",
        nexus_domain: "crusaderkings3",
        kind: ProfileKind::ModsSubdir,
        steam_app_ids: &["1158310"],
        name_tokens: &["crusader kings iii", "crusader kings 3"],
        exe_names: &["ck3.exe"],
    },
    CuratedGameDef {
        profile_id: "hoi4",
        display_name: "Hearts of Iron IV",
        nexus_domain: "heartsofiron4",
        kind: ProfileKind::ModsSubdir,
        steam_app_ids: &["394360"],
        name_tokens: &["hearts of iron iv", "hearts of iron 4"],
        exe_names: &["hoi4.exe"],
    },
    CuratedGameDef {
        profile_id: "stellaris",
        display_name: "Stellaris",
        nexus_domain: "stellaris",
        kind: ProfileKind::ModsSubdir,
        steam_app_ids: &["281990"],
        name_tokens: &["stellaris"],
        exe_names: &["stellaris.exe"],
    },
    CuratedGameDef {
        profile_id: "victoria3",
        display_name: "Victoria 3",
        nexus_domain: "victoria3",
        kind: ProfileKind::ModsSubdir,
        steam_app_ids: &["529340"],
        name_tokens: &["victoria 3"],
        exe_names: &["victoria3.exe"],
    },
    CuratedGameDef {
        profile_id: "xcom2",
        display_name: "XCOM 2",
        nexus_domain: "xcom2",
        kind: ProfileKind::ModsSubdir,
        steam_app_ids: &["268500"],
        name_tokens: &["xcom 2"],
        exe_names: &["xcom2.exe"],
    },
    CuratedGameDef {
        profile_id: "enshrouded",
        display_name: "Enshrouded",
        nexus_domain: "enshrouded",
        kind: ProfileKind::Generic,
        steam_app_ids: &["1203620"],
        name_tokens: &["enshrouded"],
        exe_names: &["enshrouded.exe"],
    },
    CuratedGameDef {
        profile_id: "hades",
        display_name: "Hades",
        nexus_domain: "hades",
        kind: ProfileKind::Generic,
        steam_app_ids: &["1145360"],
        name_tokens: &["hades"],
        exe_names: &["hades.exe"],
    },
    CuratedGameDef {
        profile_id: "hades2",
        display_name: "Hades II",
        nexus_domain: "hades2",
        kind: ProfileKind::Generic,
        steam_app_ids: &["1145350"],
        name_tokens: &["hades ii", "hades 2"],
        exe_names: &["hades2.exe"],
    },
    CuratedGameDef {
        profile_id: "hitmanwoa",
        display_name: "HITMAN World of Assassination",
        nexus_domain: "hitman3",
        kind: ProfileKind::Generic,
        steam_app_ids: &["1659040"],
        name_tokens: &["hitman world of assassination", "hitman 3"],
        exe_names: &["hitman3.exe"],
    },
    CuratedGameDef {
        profile_id: "unchartedlot",
        display_name: "UNCHARTED: Legacy of Thieves",
        nexus_domain: "unchartedlegacyofthievescollection",
        kind: ProfileKind::Generic,
        steam_app_ids: &["1659420"],
        name_tokens: &["uncharted: legacy of thieves", "legacy of thieves"],
        exe_names: &["u4.exe", "tll.exe"],
    },
    CuratedGameDef {
        profile_id: "yakuza7",
        display_name: "Yakuza: Like a Dragon",
        nexus_domain: "yakuzalikeadragon",
        kind: ProfileKind::Generic,
        steam_app_ids: &["1235140"],
        name_tokens: &["yakuza: like a dragon", "yakuza like a dragon"],
        exe_names: &["yakuzalikeadragon.exe"],
    },
    CuratedGameDef {
        profile_id: "infinitewealth",
        display_name: "Like a Dragon: Infinite Wealth",
        nexus_domain: "likeadragoninfinitewealth",
        kind: ProfileKind::Generic,
        steam_app_ids: &["2072450"],
        name_tokens: &["like a dragon: infinite wealth", "infinite wealth"],
        exe_names: &["likeadragon8.exe"],
    },
    CuratedGameDef {
        profile_id: "judgment",
        display_name: "Judgment",
        nexus_domain: "judgment",
        kind: ProfileKind::Generic,
        steam_app_ids: &["2058180"],
        name_tokens: &["judgment"],
        exe_names: &["judgment.exe"],
    },
    CuratedGameDef {
        profile_id: "lostjudgment",
        display_name: "Lost Judgment",
        nexus_domain: "lostjudgment",
        kind: ProfileKind::Generic,
        steam_app_ids: &["2058190"],
        name_tokens: &["lost judgment"],
        exe_names: &["lostjudgment.exe"],
    },
    CuratedGameDef {
        profile_id: "yakuzakiwami",
        display_name: "Yakuza Kiwami",
        nexus_domain: "yakuzakiwami",
        kind: ProfileKind::Generic,
        steam_app_ids: &["3717330"],
        name_tokens: &["yakuza kiwami"],
        exe_names: &["yakuzakiwami.exe"],
    },
    CuratedGameDef {
        profile_id: "yakuzakiwami2",
        display_name: "Yakuza Kiwami 2",
        nexus_domain: "yakuzakiwami2",
        kind: ProfileKind::Generic,
        steam_app_ids: &["3717340"],
        name_tokens: &["yakuza kiwami 2"],
        exe_names: &["yakuzakiwami2.exe"],
    },
    CuratedGameDef {
        profile_id: "nierreplicant",
        display_name: "NieR Replicant",
        nexus_domain: "nierreplicant",
        kind: ProfileKind::Generic,
        steam_app_ids: &["1113560"],
        name_tokens: &["nier replicant"],
        exe_names: &["nier replicant ver.1.22474487139.exe"],
    },
    CuratedGameDef {
        profile_id: "watchdogs",
        display_name: "Watch Dogs",
        nexus_domain: "watchdogs",
        kind: ProfileKind::Generic,
        steam_app_ids: &["243470"],
        name_tokens: &["watch dogs"],
        exe_names: &["watch_dogs.exe"],
    },
    CuratedGameDef {
        profile_id: "sleepingdogs",
        display_name: "Sleeping Dogs: Definitive Edition",
        nexus_domain: "sleepingdogsdefinitiveedition",
        kind: ProfileKind::Generic,
        steam_app_ids: &["307690"],
        name_tokens: &["sleeping dogs"],
        exe_names: &["sdhdship.exe"],
    },
    CuratedGameDef {
        profile_id: "maxpayne3",
        display_name: "Max Payne 3",
        nexus_domain: "maxpayne3",
        kind: ProfileKind::Generic,
        steam_app_ids: &["204100"],
        name_tokens: &["max payne 3"],
        exe_names: &["maxpayne3.exe"],
    },
    CuratedGameDef {
        profile_id: "shadowofmordor",
        display_name: "Middle-earth: Shadow of Mordor",
        nexus_domain: "middleearthshadowofmordor",
        kind: ProfileKind::Generic,
        steam_app_ids: &["241930"],
        name_tokens: &["shadow of mordor"],
        exe_names: &["shadowofmordor.exe"],
    },
    CuratedGameDef {
        profile_id: "farcry3",
        display_name: "Far Cry 3",
        nexus_domain: "farcry3",
        kind: ProfileKind::Generic,
        steam_app_ids: &["220240"],
        name_tokens: &["far cry 3"],
        exe_names: &["farcry3.exe", "farcry3_d3d11.exe"],
    },
    CuratedGameDef {
        profile_id: "farcry4",
        display_name: "Far Cry 4",
        nexus_domain: "farcry4",
        kind: ProfileKind::Generic,
        steam_app_ids: &["298110"],
        name_tokens: &["far cry 4"],
        exe_names: &["farcry4.exe"],
    },
    CuratedGameDef {
        profile_id: "farcry2",
        display_name: "Far Cry 2",
        nexus_domain: "farcry2",
        kind: ProfileKind::Generic,
        steam_app_ids: &["19900"],
        name_tokens: &["far cry 2"],
        exe_names: &["farcry2.exe"],
    },
    CuratedGameDef {
        profile_id: "dishonored1",
        display_name: "Dishonored",
        nexus_domain: "dishonored",
        kind: ProfileKind::Generic,
        steam_app_ids: &["205100"],
        name_tokens: &["dishonored"],
        exe_names: &["dishonored.exe"],
    },
    CuratedGameDef {
        profile_id: "prey",
        display_name: "Prey",
        nexus_domain: "prey2017",
        kind: ProfileKind::Generic,
        steam_app_ids: &["480490"],
        name_tokens: &["prey"],
        exe_names: &["prey.exe"],
    },
    CuratedGameDef {
        profile_id: "arkhamasylum",
        display_name: "Batman: Arkham Asylum",
        nexus_domain: "batmanarkhamasylum",
        kind: ProfileKind::Generic,
        steam_app_ids: &["35140"],
        name_tokens: &["arkham asylum"],
        exe_names: &["shippingpc-bmgame.exe"],
    },
    CuratedGameDef {
        profile_id: "bioshockinfinite",
        display_name: "BioShock Infinite",
        nexus_domain: "bioshockinfinite",
        kind: ProfileKind::Generic,
        steam_app_ids: &["8870"],
        name_tokens: &["bioshock infinite"],
        exe_names: &["bioshockinfinite.exe"],
    },
    CuratedGameDef {
        profile_id: "halomcc",
        display_name: "Halo: The Master Chief Collection",
        nexus_domain: "halothemasterchiefcollection",
        kind: ProfileKind::Generic,
        steam_app_ids: &["976730"],
        name_tokens: &["master chief collection", "halo: mcc"],
        exe_names: &["mcc-win64-shipping.exe"],
    },
    CuratedGameDef {
        profile_id: "re4_2005",
        display_name: "Resident Evil 4 (2005)",
        nexus_domain: "residentevil4",
        kind: ProfileKind::Generic,
        steam_app_ids: &["254700"],
        name_tokens: &["resident evil 4 (2005)", "bio4"],
        exe_names: &["bio4.exe"],
    },
    CuratedGameDef {
        profile_id: "re5",
        display_name: "Resident Evil 5",
        nexus_domain: "residentevil5goldedition",
        kind: ProfileKind::Generic,
        steam_app_ids: &["21690"],
        name_tokens: &["resident evil 5"],
        exe_names: &["re5dx9.exe"],
    },
    CuratedGameDef {
        profile_id: "re6",
        display_name: "Resident Evil 6",
        nexus_domain: "residentevil6",
        kind: ProfileKind::Generic,
        steam_app_ids: &["221040"],
        name_tokens: &["resident evil 6"],
        exe_names: &["bh6.exe"],
    },
    CuratedGameDef {
        profile_id: "witcher2",
        display_name: "The Witcher 2: Enhanced Edition",
        nexus_domain: "witcher2",
        kind: ProfileKind::Generic,
        steam_app_ids: &["20920"],
        name_tokens: &["witcher 2", "the witcher 2"],
        exe_names: &["witcher2.exe"],
    },
    CuratedGameDef {
        profile_id: "witcher1",
        display_name: "The Witcher: Enhanced Edition",
        nexus_domain: "witcher",
        kind: ProfileKind::Generic,
        steam_app_ids: &["20900"],
        name_tokens: &["the witcher: enhanced edition", "witcher enhanced"],
        exe_names: &["witcher.exe"],
    },
    CuratedGameDef {
        profile_id: "deadcells",
        display_name: "Dead Cells",
        nexus_domain: "deadcells",
        kind: ProfileKind::Generic,
        steam_app_ids: &["588650"],
        name_tokens: &["dead cells"],
        exe_names: &["deadcells.exe"],
    },
    CuratedGameDef {
        profile_id: "starwarsoutlaws",
        display_name: "Star Wars Outlaws",
        nexus_domain: "starwarsoutlaws",
        kind: ProfileKind::Generic,
        steam_app_ids: &["2842040"],
        name_tokens: &["star wars outlaws"],
        exe_names: &["outlaws.exe"],
    },
    CuratedGameDef {
        profile_id: "sniperelite5",
        display_name: "Sniper Elite 5",
        nexus_domain: "sniperelite5",
        kind: ProfileKind::Generic,
        steam_app_ids: &["1029690"],
        name_tokens: &["sniper elite 5"],
        exe_names: &["sniper5_dx12.exe", "sniper5_vulkan.exe"],
    },
    CuratedGameDef {
        profile_id: "corekeeper",
        display_name: "Core Keeper",
        nexus_domain: "corekeeper",
        kind: ProfileKind::UnityBepInEx,
        steam_app_ids: &["1621690"],
        name_tokens: &["core keeper"],
        exe_names: &["corekeeper.exe"],
    },
    CuratedGameDef {
        profile_id: "dysonsphereprogram",
        display_name: "Dyson Sphere Program",
        nexus_domain: "dysonsphereprogram",
        kind: ProfileKind::UnityBepInEx,
        steam_app_ids: &["1366540"],
        name_tokens: &["dyson sphere program"],
        exe_names: &["dspgame.exe"],
    },
    CuratedGameDef {
        profile_id: "oxygennotincluded",
        display_name: "Oxygen Not Included",
        nexus_domain: "oxygennotincluded",
        kind: ProfileKind::UnityBepInEx,
        steam_app_ids: &["457140"],
        name_tokens: &["oxygen not included"],
        exe_names: &["oxygennotincluded.exe"],
    },
    CuratedGameDef {
        profile_id: "greenhell",
        display_name: "Green Hell",
        nexus_domain: "greenhell",
        kind: ProfileKind::UnityBepInEx,
        steam_app_ids: &["815370"],
        name_tokens: &["green hell"],
        exe_names: &["gh.exe"],
    },
    CuratedGameDef {
        profile_id: "graveyardkeeper",
        display_name: "Graveyard Keeper",
        nexus_domain: "graveyardkeeper",
        kind: ProfileKind::UnityBepInEx,
        steam_app_ids: &["599140"],
        name_tokens: &["graveyard keeper"],
        exe_names: &["graveyard keeper.exe"],
    },
    CuratedGameDef {
        profile_id: "carmechanicsim2021",
        display_name: "Car Mechanic Simulator 2021",
        nexus_domain: "carmechanicsimulator2021",
        kind: ProfileKind::UnityBepInEx,
        steam_app_ids: &["1190000"],
        name_tokens: &["car mechanic simulator 2021"],
        exe_names: &["car mechanic simulator 2021.exe"],
    },
    CuratedGameDef {
        profile_id: "houseflipper2",
        display_name: "House Flipper 2",
        nexus_domain: "houseflipper2",
        kind: ProfileKind::UnityBepInEx,
        steam_app_ids: &["1190970"],
        name_tokens: &["house flipper 2"],
        exe_names: &["houseflipper2.exe"],
    },
    CuratedGameDef {
        profile_id: "supermarketsimulator",
        display_name: "Supermarket Simulator",
        nexus_domain: "supermarketsimulator",
        kind: ProfileKind::UnityBepInEx,
        steam_app_ids: &["2670630"],
        name_tokens: &["supermarket simulator"],
        exe_names: &["supermarket simulator.exe"],
    },
    CuratedGameDef {
        profile_id: "schedule1",
        display_name: "Schedule I",
        nexus_domain: "schedule1",
        kind: ProfileKind::UnityBepInEx,
        steam_app_ids: &["3164500"],
        name_tokens: &["schedule i", "schedule 1"],
        exe_names: &["schedule i.exe"],
    },
    CuratedGameDef {
        profile_id: "mytimeatsandrock",
        display_name: "My Time at Sandrock",
        nexus_domain: "mytimeatsandrock",
        kind: ProfileKind::UnityBepInEx,
        steam_app_ids: &["1084600"],
        name_tokens: &["my time at sandrock"],
        exe_names: &["sandrock.exe"],
    },
    CuratedGameDef {
        profile_id: "frostpunk2",
        display_name: "Frostpunk 2",
        nexus_domain: "frostpunk2",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["1601580"],
        name_tokens: &["frostpunk 2"],
        exe_names: &["frostpunk2-win64-shipping.exe"],
    },
    CuratedGameDef {
        profile_id: "icarus",
        display_name: "Icarus",
        nexus_domain: "icarus",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["1149460"],
        name_tokens: &["icarus"],
        exe_names: &["icarus-win64-shipping.exe"],
    },
    CuratedGameDef {
        profile_id: "octopathtraveler",
        display_name: "OCTOPATH TRAVELER",
        nexus_domain: "octopathtraveler",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["921570"],
        name_tokens: &["octopath traveler"],
        exe_names: &["octopath_traveler-win64-shipping.exe"],
    },
    CuratedGameDef {
        profile_id: "likeadragonishin",
        display_name: "Like a Dragon: Ishin!",
        nexus_domain: "likeadragonishin",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["1805480"],
        name_tokens: &["like a dragon: ishin", "like a dragon ishin"],
        exe_names: &["likeadragonishin-win64-shipping.exe"],
    },
    CuratedGameDef {
        profile_id: "mafiatheoldcountry",
        display_name: "Mafia: The Old Country",
        nexus_domain: "mafiatheoldcountry",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["1941540"],
        name_tokens: &["mafia: the old country", "the old country"],
        exe_names: &["mafiatheoldcountry.exe"],
    },
    CuratedGameDef {
        profile_id: "borderlands4",
        display_name: "Borderlands 4",
        nexus_domain: "borderlands4",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["1285190"],
        name_tokens: &["borderlands 4"],
        exe_names: &["borderlands4.exe"],
    },
    CuratedGameDef {
        profile_id: "goatsimulator3",
        display_name: "Goat Simulator 3",
        nexus_domain: "goatsimulator3",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["850190"],
        name_tokens: &["goat simulator 3"],
        exe_names: &["goat2-win64-shipping.exe"],
    },
    CuratedGameDef {
        profile_id: "civ5",
        display_name: "Sid Meier's Civilization V",
        nexus_domain: "civilisationv",
        kind: ProfileKind::ModsSubdir,
        steam_app_ids: &["8930"],
        name_tokens: &["civilization v", "civilization 5"],
        exe_names: &["civilizationv.exe"],
    },
    CuratedGameDef {
        profile_id: "civ7",
        display_name: "Sid Meier's Civilization VII",
        nexus_domain: "civilizationvii",
        kind: ProfileKind::ModsSubdir,
        steam_app_ids: &["1295660"],
        name_tokens: &["civilization vii", "civilization 7"],
        exe_names: &["civ7_win64_dx12_finalrelease.exe"],
    },
    CuratedGameDef {
        profile_id: "aoe2de",
        display_name: "Age of Empires II: Definitive Edition",
        nexus_domain: "ageofempires2definitiveedition",
        kind: ProfileKind::ModsSubdir,
        steam_app_ids: &["813780"],
        name_tokens: &["age of empires ii", "age of empires 2"],
        exe_names: &["aoe2de_s.exe"],
    },
    CuratedGameDef {
        profile_id: "evilwithin2",
        display_name: "The Evil Within 2",
        nexus_domain: "theevilwithin2",
        kind: ProfileKind::Generic,
        steam_app_ids: &["601430"],
        name_tokens: &["the evil within 2", "evil within 2"],
        exe_names: &["tew2.exe"],
    },
    CuratedGameDef {
        profile_id: "evilwithin1",
        display_name: "The Evil Within",
        nexus_domain: "theevilwithin",
        kind: ProfileKind::Generic,
        steam_app_ids: &["268050"],
        name_tokens: &["the evil within", "evil within"],
        exe_names: &["evilwithin.exe"],
    },
    CuratedGameDef {
        profile_id: "dishonoreddoto",
        display_name: "Dishonored: Death of the Outsider",
        nexus_domain: "dishonoreddeathoftheoutsider",
        kind: ProfileKind::Generic,
        steam_app_ids: &["614570"],
        name_tokens: &["death of the outsider"],
        exe_names: &["dishonored_do.exe"],
    },
    CuratedGameDef {
        profile_id: "deusexhr",
        display_name: "Deus Ex: Human Revolution",
        nexus_domain: "deusex",
        kind: ProfileKind::Generic,
        steam_app_ids: &["238010"],
        name_tokens: &["deus ex: human revolution", "human revolution"],
        exe_names: &["dxhrdc.exe"],
    },
    CuratedGameDef {
        profile_id: "bioshock1remastered",
        display_name: "BioShock Remastered",
        nexus_domain: "bioshock",
        kind: ProfileKind::Generic,
        steam_app_ids: &["409710"],
        name_tokens: &["bioshock remastered"],
        exe_names: &["bioshockhd.exe"],
    },
    CuratedGameDef {
        profile_id: "bioshock2remastered",
        display_name: "BioShock 2 Remastered",
        nexus_domain: "bioshock2",
        kind: ProfileKind::Generic,
        steam_app_ids: &["409720"],
        name_tokens: &["bioshock 2 remastered"],
        exe_names: &["bioshock2hd.exe"],
    },
    CuratedGameDef {
        profile_id: "wolfenstein2",
        display_name: "Wolfenstein II: The New Colossus",
        nexus_domain: "wolfenstein2thenewcolossus",
        kind: ProfileKind::Generic,
        steam_app_ids: &["612880"],
        name_tokens: &["wolfenstein ii", "the new colossus"],
        exe_names: &["newcolossus_x64vk.exe"],
    },
    CuratedGameDef {
        profile_id: "wolfensteinneworder",
        display_name: "Wolfenstein: The New Order",
        nexus_domain: "wolfensteintheneworder",
        kind: ProfileKind::Generic,
        steam_app_ids: &["201810"],
        name_tokens: &["the new order"],
        exe_names: &["wolfneworder_x64.exe"],
    },
    CuratedGameDef {
        profile_id: "wolfensteinoldblood",
        display_name: "Wolfenstein: The Old Blood",
        nexus_domain: "wolfensteintheoldblood",
        kind: ProfileKind::Generic,
        steam_app_ids: &["350080"],
        name_tokens: &["the old blood"],
        exe_names: &["wolfoldblood_x64.exe"],
    },
    CuratedGameDef {
        profile_id: "haloinfinite",
        display_name: "Halo Infinite",
        nexus_domain: "haloinfinite",
        kind: ProfileKind::Generic,
        steam_app_ids: &["1240440"],
        name_tokens: &["halo infinite"],
        exe_names: &["haloinfinite.exe"],
    },
    CuratedGameDef {
        profile_id: "grimdawn",
        display_name: "Grim Dawn",
        nexus_domain: "grimdawn",
        kind: ProfileKind::Generic,
        steam_app_ids: &["219990"],
        name_tokens: &["grim dawn"],
        exe_names: &["grim dawn.exe"],
    },
    CuratedGameDef {
        profile_id: "divinityosee",
        display_name: "Divinity: Original Sin EE",
        nexus_domain: "divinityoriginalsin",
        kind: ProfileKind::Generic,
        steam_app_ids: &["373420"],
        name_tokens: &["divinity: original sin ee", "divinity original sin ee"],
        exe_names: &[],
    },
    CuratedGameDef {
        profile_id: "totalwarthreekingdoms",
        display_name: "Total War: THREE KINGDOMS",
        nexus_domain: "totalwarthreekingdoms",
        kind: ProfileKind::Generic,
        steam_app_ids: &["779340"],
        name_tokens: &["total war: three kingdoms", "total war three kingdoms"],
        exe_names: &["three_kingdoms.exe"],
    },
    CuratedGameDef {
        profile_id: "totalwarshogun2",
        display_name: "Total War: SHOGUN 2",
        nexus_domain: "shogun2",
        kind: ProfileKind::Generic,
        steam_app_ids: &["201270"],
        name_tokens: &["total war: shogun 2", "shogun 2"],
        exe_names: &["shogun2.exe"],
    },
    CuratedGameDef {
        profile_id: "planetzoo",
        display_name: "Planet Zoo",
        nexus_domain: "planetzoo",
        kind: ProfileKind::Generic,
        steam_app_ids: &["703080"],
        name_tokens: &["planet zoo"],
        exe_names: &["planetzoo.exe"],
    },
    CuratedGameDef {
        profile_id: "jwe2",
        display_name: "Jurassic World Evolution 2",
        nexus_domain: "jurassicworldevolution2",
        kind: ProfileKind::Generic,
        steam_app_ids: &["1244460"],
        name_tokens: &["jurassic world evolution 2"],
        exe_names: &["jwe2.exe"],
    },
    CuratedGameDef {
        profile_id: "frostpunk",
        display_name: "Frostpunk",
        nexus_domain: "frostpunk",
        kind: ProfileKind::Generic,
        steam_app_ids: &["323190"],
        name_tokens: &["frostpunk"],
        exe_names: &["frostpunk.exe"],
    },
    CuratedGameDef {
        profile_id: "rehd",
        display_name: "Resident Evil HD Remaster",
        nexus_domain: "residentevilbiohazardhdremaster",
        kind: ProfileKind::Generic,
        steam_app_ids: &["304240"],
        name_tokens: &["resident evil hd remaster"],
        exe_names: &["bhd.exe"],
    },
    CuratedGameDef {
        profile_id: "re0",
        display_name: "Resident Evil 0",
        nexus_domain: "residentevil0biohazard0hdremaster",
        kind: ProfileKind::Generic,
        steam_app_ids: &["339340"],
        name_tokens: &["resident evil 0"],
        exe_names: &["re0hd.exe"],
    },
    CuratedGameDef {
        profile_id: "rerevelations",
        display_name: "Resident Evil Revelations",
        nexus_domain: "residentevilrevelations",
        kind: ProfileKind::Generic,
        steam_app_ids: &["222480"],
        name_tokens: &["resident evil revelations"],
        exe_names: &["rerev.exe"],
    },
    CuratedGameDef {
        profile_id: "yakuza6",
        display_name: "Yakuza 6: The Song of Life",
        nexus_domain: "yakuza6",
        kind: ProfileKind::Generic,
        steam_app_ids: &["1388590"],
        name_tokens: &["yakuza 6"],
        exe_names: &["yakuza6.exe"],
    },
    CuratedGameDef {
        profile_id: "yakuza3",
        display_name: "Yakuza 3 Remastered",
        nexus_domain: "yakuza3remastered",
        kind: ProfileKind::Generic,
        steam_app_ids: &["1088710"],
        name_tokens: &["yakuza 3"],
        exe_names: &["yakuza3.exe"],
    },
    CuratedGameDef {
        profile_id: "yakuza4",
        display_name: "Yakuza 4 Remastered",
        nexus_domain: "yakuza4remastered",
        kind: ProfileKind::Generic,
        steam_app_ids: &["1105500"],
        name_tokens: &["yakuza 4"],
        exe_names: &["yakuza4.exe"],
    },
    CuratedGameDef {
        profile_id: "yakuza5",
        display_name: "Yakuza 5 Remastered",
        nexus_domain: "yakuza5remastered",
        kind: ProfileKind::Generic,
        steam_app_ids: &["1105510"],
        name_tokens: &["yakuza 5"],
        exe_names: &["yakuza5.exe"],
    },
    CuratedGameDef {
        profile_id: "likeadragongaiden",
        display_name: "Like a Dragon Gaiden",
        nexus_domain: "likeadragongaiden",
        kind: ProfileKind::Generic,
        steam_app_ids: &["2375550"],
        name_tokens: &["like a dragon gaiden"],
        exe_names: &["likeadragongaiden.exe"],
    },
    CuratedGameDef {
        profile_id: "gtavc",
        display_name: "GTA: Vice City",
        nexus_domain: "gtavicecity",
        kind: ProfileKind::Generic,
        steam_app_ids: &["1546990"],
        name_tokens: &["vice city"],
        exe_names: &["vicecity.exe"],
    },
    CuratedGameDef {
        profile_id: "sniperelite4",
        display_name: "Sniper Elite 4",
        nexus_domain: "sniperelite4",
        kind: ProfileKind::Generic,
        steam_app_ids: &["312660"],
        name_tokens: &["sniper elite 4"],
        exe_names: &["sniperelite4_dx12.exe", "sniperelite4_dx11.exe"],
    },
    CuratedGameDef {
        profile_id: "borderlandsgoty",
        display_name: "Borderlands GOTY Enhanced",
        nexus_domain: "borderlands",
        kind: ProfileKind::Generic,
        steam_app_ids: &["729040"],
        name_tokens: &["borderlands goty"],
        exe_names: &["borderlandsgoty.exe"],
    },
    CuratedGameDef {
        profile_id: "borderlandstps",
        display_name: "Borderlands: The Pre-Sequel",
        nexus_domain: "borderlandsthepresequel",
        kind: ProfileKind::Generic,
        steam_app_ids: &["261640"],
        name_tokens: &["borderlands: the pre-sequel", "the pre-sequel"],
        exe_names: &["borderlandspresequel.exe"],
    },
    CuratedGameDef {
        profile_id: "ittakestwo",
        display_name: "It Takes Two",
        nexus_domain: "ittakestwo",
        kind: ProfileKind::Generic,
        steam_app_ids: &["1426210"],
        name_tokens: &["it takes two"],
        exe_names: &["ittakestwo.exe"],
    },
    CuratedGameDef {
        profile_id: "oriwillowisps",
        display_name: "Ori and the Will of the Wisps",
        nexus_domain: "oriandthewillofthewisps",
        kind: ProfileKind::Generic,
        steam_app_ids: &["1057090"],
        name_tokens: &["ori and the will of the wisps", "will of the wisps"],
        exe_names: &["oriwotw.exe"],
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

struct ProfileKindMeta {
    engine_label: &'static str,
    supported_extensions: &'static [&'static str],
    default_destination_hint: &'static str,
    online_warning_ar: Option<&'static str>,
    online_warning_en: Option<&'static str>,
    guide_note_ar: &'static str,
    guide_note_en: &'static str,
}

fn profile_kind_meta(kind: ProfileKind) -> ProfileKindMeta {
    match kind {
        ProfileKind::Rdr2 => ProfileKindMeta {
            engine_label: "RAGE / RDR2",
            supported_extensions: &[".zip", ".7z", ".rar", ".asi"],
            default_destination_hint: "Game Root / lml/",
            online_warning_ar: Some("تنبيه مهم: استخدم المودات في طور القصة فقط، وأزلها قبل الدخول إلى Red Dead Online لتجنب حظر الحساب."),
            online_warning_en: Some("Important: Use mods in Story Mode only, and remove them before launching Red Dead Online."),
            guide_note_ar: "بعد تثبيت الأدوات الأساسية بالأسفل، اسحب أي مود (.zip أو .7z أو .asi) هنا. يوجّه FrameShift ملفات .asi إلى جذر اللعبة ومودات LML إلى مجلد lml تلقائياً.",
            guide_note_en: "Once the prerequisites below are ready, drop any mod (.zip, .7z, or .asi) here. FrameShift automatically routes .asi plugins to the game root and LML packages into lml/.",
        },
        ProfileKind::Gta5 => ProfileKindMeta {
            engine_label: "RAGE / GTA V",
            supported_extensions: &[".zip", ".7z", ".rar", ".asi", ".cs"],
            default_destination_hint: "Game Root / scripts/",
            online_warning_ar: Some("تنبيه مهم: المودات لطور القصة فقط. لا تدخل GTA Online قبل إزالة جميع المودات."),
            online_warning_en: Some("Important: Story Mode only. Remove all mods before entering GTA Online."),
            guide_note_ar: "اسحب ملفات مودات السكربتات (.asi أو scripts/.cs) هنا. ملاحظة: حزم OpenIV (.oiv) التي تعدل ملفات .rpf غير مدعومة تلقائياً لحماية ملفات اللعبة.",
            guide_note_en: "Drop .asi or scripts/ mods here. Note: OpenIV (.oiv) packages that patch .rpf archives are safely skipped to protect your game files.",
        },
        ProfileKind::Cyberpunk2077 => ProfileKindMeta {
            engine_label: "REDengine 4",
            supported_extensions: &[".zip", ".7z", ".rar", ".archive", ".xl", ".reds"],
            default_destination_hint: "archive/pc/mod • r6/ • red4ext/",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "ثبّت الأدوات الأساسية بضغطة زر بالأسفل (RED4ext و CET وغيرها)، ثم اسحب أي مود من Nexus Mods هنا ليضعه FrameShift في مساره الصحيح تلقائياً.",
            guide_note_en: "Install the core frameworks below with 1 click (RED4ext, CET, etc.), then drop any Nexus Mods archive here and FrameShift places every folder automatically.",
        },
        ProfileKind::Witcher3 => ProfileKindMeta {
            engine_label: "REDengine 3",
            supported_extensions: &[".zip", ".7z", ".rar"],
            default_destination_hint: "mods/ • dlc/",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "اسحب أرشيف المود من Nexus Mods هنا وسيضعه FrameShift تلقائياً داخل مجلد mods/ أو dlc/ مع إمكانية الحذف بضغطة زر.",
            guide_note_en: "Drop any Nexus Mods archive here and FrameShift automatically places mod* folders into mods/ and dlc* folders into dlc/ with 1-click removal.",
        },
        ProfileKind::BethesdaData => ProfileKindMeta {
            engine_label: "Creation Engine",
            supported_extensions: &[".zip", ".7z", ".rar", ".esp", ".esm", ".esl", ".ba2", ".bsa"],
            default_destination_hint: "Data/",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "اسحب أرشيف المود هنا ليتم وضعه تلقائياً داخل مجلد Data/ مع نسخ احتياطي لأي ملفات أصلية.",
            guide_note_en: "Drop any mod archive here to install cleanly into Data/ with automatic backups of overwritten files.",
        },
        ProfileKind::ReEngine(_) => ProfileKindMeta {
            engine_label: "RE Engine",
            supported_extensions: &[".zip", ".7z", ".rar", ".lua"],
            default_destination_hint: "reframework/autorun • natives/",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "ثبّت REFramework بضغطة زر بالأسفل، ثم اسحب أي مود (.lua أو أرشيف reframework/natives) هنا لتثبيته تلقائياً.",
            guide_note_en: "Install REFramework with 1 click below, then drop any .lua script or reframework/natives archive here.",
        },
        ProfileKind::UnrealEngine => ProfileKindMeta {
            engine_label: "Unreal Engine",
            supported_extensions: &[".zip", ".7z", ".rar", ".pak"],
            default_destination_hint: r"Content\Paks\~mods",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "ألعاب Unreal Engine لا تحتاج أدوات إضافية لأغلب المودات. حمّل المود من Nexus Mods واسحبه هنا ليضعه FrameShift تلقائياً داخل مجلد ~mods.",
            guide_note_en: "Most Unreal Engine mods need no extra tools. Download the mod from Nexus Mods and drop it here — FrameShift places .pak/.ucas/.utoc files directly into ~mods.",
        },
        ProfileKind::UnityBepInEx => ProfileKindMeta {
            engine_label: "Unity / BepInEx",
            supported_extensions: &[".zip", ".7z", ".rar", ".dll"],
            default_destination_hint: "BepInEx/plugins/",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "ثبّت BepInEx 5 بضغطة زر بالأسفل ثم اسحب أي مود هنا لتثبيته تلقائياً داخل BepInEx/plugins.",
            guide_note_en: "Install BepInEx 5 with 1 click below, then drop any mod archive or plugin .dll here to place it in BepInEx/plugins.",
        },
        ProfileKind::ModsSubdir => ProfileKindMeta {
            engine_label: "Mods Folder",
            supported_extensions: &[".zip", ".7z", ".rar"],
            default_destination_hint: "Mods/",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "اسحب أرشيف المود من Nexus Mods هنا ليتم تثبيته بشكل منظم داخل مجلد Mods/ مع إمكانية إزالته بضغطة زر.",
            guide_note_en: "Drop any Nexus Mods archive here to install cleanly into Mods/ with 1-click removal.",
        },
        ProfileKind::Generic => ProfileKindMeta {
            engine_label: "Standard PC",
            supported_extensions: &[".zip", ".7z", ".rar"],
            default_destination_hint: "Game Root",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "حمّل المود من Nexus Mods واسحبه هنا. يحتفظ FrameShift بنسخة احتياطية من أي ملف يتم استبداله لتتمكن من إزالة المود بأمان في أي وقت.",
            guide_note_en: "Download the mod from Nexus Mods and drop it here. FrameShift backs up any overwritten game files so you can uninstall cleanly anytime.",
        },
    }
}

pub fn build_mod_catalog_games() -> Vec<ModCatalogGame> {
    CURATED_GAMES
        .iter()
        .map(|def| {
            let meta = profile_kind_meta(def.kind);
            let prerequisites = prereqs_for_profile(def.kind)
                .into_iter()
                .map(|p| ModPrerequisiteStatus {
                    id: p.id.to_string(),
                    name: p.name.to_string(),
                    description_ar: p.description_ar.to_string(),
                    description_en: p.description_en.to_string(),
                    installed: false,
                    managed_by_frameshift: false,
                    auto_installable: matches!(p.spec, PrereqDownloadSpec::GitHubZip { .. }),
                    official_url: p.official_url.to_string(),
                    version: None,
                    drop_hint_ar: p.drop_hint_ar.map(str::to_string),
                    drop_hint_en: p.drop_hint_en.map(str::to_string),
                })
                .collect();

            ModCatalogGame {
                profile_id: def.profile_id.to_string(),
                name: def.display_name.to_string(),
                engine_label: meta.engine_label.to_string(),
                nexus_url: format!("https://www.nexusmods.com/{}/mods/", def.nexus_domain),
                steam_app_id: def.steam_app_ids.first().map(|s| (*s).to_string()),
                install_destination_hint: meta.default_destination_hint.to_string(),
                online_warning_ar: meta.online_warning_ar.map(str::to_string),
                online_warning_en: meta.online_warning_en.map(str::to_string),
                guide_note_ar: meta.guide_note_ar.to_string(),
                guide_note_en: meta.guide_note_en.to_string(),
                prerequisites,
            }
        })
        .collect()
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

    let meta = profile_kind_meta(profile.kind);
    let install_destination_hint = if profile.kind == ProfileKind::UnrealEngine {
        detect_ue_paks_mods_dir(root)
            .and_then(|p| p.strip_prefix(root).ok().map(|r| r.to_string_lossy().to_string()))
            .unwrap_or_else(|| meta.default_destination_hint.to_string())
    } else {
        meta.default_destination_hint.to_string()
    };

    GameModStatus {
        profile_id: profile.profile_id,
        engine_label: meta.engine_label.into(),
        nexus_url: profile.nexus_url,
        nexus_direct_match: profile.nexus_direct_match,
        supported_extensions: meta
            .supported_extensions
            .iter()
            .map(|s| (*s).to_string())
            .collect(),
        install_destination_hint,
        online_warning_ar: meta.online_warning_ar.map(str::to_string),
        online_warning_en: meta.online_warning_en.map(str::to_string),
        guide_note_ar: meta.guide_note_ar.into(),
        guide_note_en: meta.guide_note_en.into(),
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

    #[test]
    fn builds_full_mod_catalog_with_valid_metadata() {
        let catalog = build_mod_catalog_games();
        assert_eq!(catalog.len(), CURATED_GAMES.len());
        assert!(catalog.len() >= 200);
        let mut seen = HashSet::new();
        for g in &catalog {
            assert!(seen.insert(g.profile_id.clone()), "Duplicate profile_id: {}", g.profile_id);
            assert!(!g.name.trim().is_empty());
            assert!(g.nexus_url.starts_with("https://www.nexusmods.com/"));
            assert!(!g.engine_label.is_empty());
        }
        let rdr2 = catalog.iter().find(|g| g.profile_id == "rdr2").unwrap();
        assert_eq!(rdr2.name, "Red Dead Redemption 2");
        assert_eq!(rdr2.prerequisites.len(), 3);
        let cp = catalog.iter().find(|g| g.profile_id == "cyberpunk2077").unwrap();
        assert_eq!(cp.prerequisites.len(), 5);
    }
}
