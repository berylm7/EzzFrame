use crate::analyzer::detect_anticheat_for_game;
use crate::arabic_patches::detect_ue_paks_mods_dir;
use crate::installer::is_game_exe_running;
use crate::mod_engines_db::{
    is_single_file_standalone_tool_exe, load_db, shared_tool_dir, ModEngineDb,
};
use crate::models::{
    AppError, BackupRecord, GameEntry, GameModStatus, InstalledGameMod, ModArchiveInspection,
    ModCatalogGame, ModPrerequisiteStatus,
};
use crate::packages::normalize_release_tag;
use serde::Deserialize;
use std::collections::HashSet;
use std::fs::File;
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};
use walkdir::WalkDir;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BethesdaGame {
    SkyrimSe,
    Fallout4,
    Starfield,
    FalloutNv,
    Fallout76,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FromSoftTitle {
    EldenRing,
    DarkSouls3,
    ArmoredCore6,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileKind {
    Rdr2,
    Gta5,
    RockstarAsi { x64: bool },
    Cyberpunk2077,
    Witcher3,
    WitcherClassic(&'static str),
    Bethesda(BethesdaGame),
    ReEngine(&'static str),
    UnrealEngine,
    UnrealEngineOnline,
    UnityBepInEx,
    SekiroModEngine,
    FromSoftModEngine2(FromSoftTitle),
    BaldursGate3,
    DivinityOs2,
    DragonEngineSrmm,
    InsomniacOverstrike,
    AlanWake2,
    ControlNorthlight,
    BorderlandsWillow2,
    Hades1,
    Hades2,
    NiohModEnabler,
    StardewSmapi,
    BannerlordModules,
    Xcom2Mods,
    Sims4Documents,
    GhostOfTsushima,
    NoMansSky,
    DyingLight2,
    NierAutomata,
    TotalWarData,
    CobraOvldata,
    SpaceMarine2,
    HorizonPacked,
    PersonaReloaded,
    DoomEternal,
    ParadoxDocuments(&'static str),
    FactorioAppData,
    Civ5Documents,
    Civ7LocalAppData,
    TerrariaTmod,
    Aoe2DeUserMods,
    SlayTheSpire,
    ArkhamUe3,
    DuniaPatch(&'static str),
    PreyPrecache,
    DivinityOs1Ee,
    CapcomNativePc,
    Re4Classic,
    HitmanSmf,
    FrostyModManager,
    MgsvSnakeBite,
    MassEffectTweaks,
    StarWarsOutlaws,
    EnshroudedShroudForge,
    DarkSoulsRemasteredUxm,
    MafiaToolkit,
    DeusExModHook,
    AsiLoaderX64,
    SleepingDogsModLoader,
    FluffyManaged(&'static str),
    ShadowOfMordorLoader,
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
        kind: ProfileKind::Bethesda(BethesdaGame::SkyrimSe),
        steam_app_ids: &["489830"],
        name_tokens: &["skyrim special edition", "skyrim anniversary"],
        exe_names: &["skyrimse.exe"],
    },
    CuratedGameDef {
        profile_id: "fallout4",
        display_name: "Fallout 4",
        nexus_domain: "fallout4",
        kind: ProfileKind::Bethesda(BethesdaGame::Fallout4),
        steam_app_ids: &["377160"],
        name_tokens: &["fallout 4"],
        exe_names: &["fallout4.exe"],
    },
    CuratedGameDef {
        profile_id: "starfield",
        display_name: "Starfield",
        nexus_domain: "starfield",
        kind: ProfileKind::Bethesda(BethesdaGame::Starfield),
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
        profile_id: "sf6",
        display_name: "Street Fighter 6",
        nexus_domain: "streetfighter6",
        kind: ProfileKind::ReEngine("SF6.zip"),
        steam_app_ids: &["1364780"],
        name_tokens: &["street fighter 6"],
        exe_names: &["streetfighter6.exe"],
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
        profile_id: "thebloodofdawnwalker",
        display_name: "The Blood of Dawnwalker",
        nexus_domain: "thebloodofdawnwalker",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["3751260"],
        name_tokens: &[
            "the blood of dawnwalker",
            "blood of dawnwalker",
            "the blood of dawn walker",
            "blood of dawn walker",
            "dawnwalker",
        ],
        exe_names: &[
            "dawnwalker-win64-shipping.exe",
            "thebloodofdawnwalker-win64-shipping.exe",
            "dawnwalker.exe",
        ],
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
        kind: ProfileKind::ArkhamUe3,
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
        kind: ProfileKind::StardewSmapi,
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
        kind: ProfileKind::FromSoftModEngine2(FromSoftTitle::EldenRing),
        steam_app_ids: &["1245620"],
        name_tokens: &["elden ring"],
        exe_names: &["eldenring.exe"],
    },
    CuratedGameDef {
        profile_id: "sekiro",
        display_name: "Sekiro: Shadows Die Twice",
        nexus_domain: "sekiro",
        kind: ProfileKind::SekiroModEngine,
        steam_app_ids: &["814380"],
        name_tokens: &["sekiro"],
        exe_names: &["sekiro.exe"],
    },
    CuratedGameDef {
        profile_id: "godofwar",
        display_name: "God of War",
        nexus_domain: "godofwar",
        kind: ProfileKind::FluffyManaged("Fluffy Mod Manager / GoW Script Loader"),
        steam_app_ids: &["1593500"],
        name_tokens: &["god of war"],
        exe_names: &["gow.exe"],
    },
    CuratedGameDef {
        profile_id: "gowragnarok",
        display_name: "God of War Ragnarök",
        nexus_domain: "godofwarragnarok",
        kind: ProfileKind::FluffyManaged("Fluffy Mod Manager / GoWR Mod Manager"),
        steam_app_ids: &["2322010"],
        name_tokens: &["god of war ragnarok", "god of war ragnarök"],
        exe_names: &["gowr.exe"],
    },
    CuratedGameDef {
        profile_id: "spidermanremastered",
        display_name: "Marvel's Spider-Man Remastered",
        nexus_domain: "marvelsspidermanremastered",
        kind: ProfileKind::InsomniacOverstrike,
        steam_app_ids: &["1817070"],
        name_tokens: &["spider-man remastered"],
        exe_names: &["spider-man.exe"],
    },
    CuratedGameDef {
        profile_id: "spidermanmiles",
        display_name: "Marvel's Spider-Man: Miles Morales",
        nexus_domain: "spidermanmilesmorales",
        kind: ProfileKind::InsomniacOverstrike,
        steam_app_ids: &["1817190"],
        name_tokens: &["miles morales"],
        exe_names: &["milesmorales.exe"],
    },
    CuratedGameDef {
        profile_id: "spiderman2",
        display_name: "Marvel's Spider-Man 2",
        nexus_domain: "marvelsspiderman2",
        kind: ProfileKind::InsomniacOverstrike,
        steam_app_ids: &["2651280"],
        name_tokens: &["spider-man 2"],
        exe_names: &["spider-man2.exe"],
    },
    CuratedGameDef {
        profile_id: "tlou1",
        display_name: "The Last of Us Part I",
        nexus_domain: "thelastofuspart1",
        kind: ProfileKind::FluffyManaged("ndmodloader / Fluffy Mod Manager"),
        steam_app_ids: &["1888930"],
        name_tokens: &["last of us part i", "last of us part 1"],
        exe_names: &["tlou-i.exe"],
    },
    CuratedGameDef {
        profile_id: "tlou2",
        display_name: "The Last of Us Part II Remastered",
        nexus_domain: "thelastofuspart2",
        kind: ProfileKind::FluffyManaged("ndmodloader / Fluffy Mod Manager"),
        steam_app_ids: &["2531310"],
        name_tokens: &["last of us part ii", "last of us part 2"],
        exe_names: &["tlou-ii.exe"],
    },
    CuratedGameDef {
        profile_id: "ghostoftsushima",
        display_name: "Ghost of Tsushima",
        nexus_domain: "ghostoftsushima",
        kind: ProfileKind::GhostOfTsushima,
        steam_app_ids: &["2215430"],
        name_tokens: &["ghost of tsushima"],
        exe_names: &["ghostoftsushima.exe"],
    },
    CuratedGameDef {
        profile_id: "bg3",
        display_name: "Baldur's Gate 3",
        nexus_domain: "baldursgate3",
        kind: ProfileKind::BaldursGate3,
        steam_app_ids: &["1086940"],
        name_tokens: &["baldur's gate 3", "baldurs gate 3"],
        exe_names: &["bg3.exe", "bg3_dx11.exe"],
    },
    CuratedGameDef {
        profile_id: "control",
        display_name: "Control",
        nexus_domain: "control",
        kind: ProfileKind::ControlNorthlight,
        steam_app_ids: &["870780"],
        name_tokens: &["control"],
        exe_names: &["control_dx12.exe", "control_dx11.exe"],
    },
    CuratedGameDef {
        profile_id: "alanwake2",
        display_name: "Alan Wake 2",
        nexus_domain: "alanwake2",
        kind: ProfileKind::AlanWake2,
        steam_app_ids: &[],
        name_tokens: &["alan wake 2", "alan wake ii"],
        exe_names: &["alanwake2.exe"],
    },
    CuratedGameDef {
        profile_id: "horizonzerodawn",
        display_name: "Horizon Zero Dawn",
        nexus_domain: "horizonzerodawn",
        kind: ProfileKind::HorizonPacked,
        steam_app_ids: &["1151640", "2561580"],
        name_tokens: &["horizon zero dawn"],
        exe_names: &["horizonzerodawn.exe"],
    },
    CuratedGameDef {
        profile_id: "horizonforbiddenwest",
        display_name: "Horizon Forbidden West",
        nexus_domain: "horizonforbiddenwest",
        kind: ProfileKind::HorizonPacked,
        steam_app_ids: &["2420110"],
        name_tokens: &["horizon forbidden west"],
        exe_names: &["horizonforbiddenwest.exe"],
    },
    CuratedGameDef {
        profile_id: "dyinglight2",
        display_name: "Dying Light 2 Stay Human",
        nexus_domain: "dyinglight2",
        kind: ProfileKind::DyingLight2,
        steam_app_ids: &["534380"],
        name_tokens: &["dying light 2"],
        exe_names: &["dyinglightgame_x64_rwdi.exe"],
    },
    CuratedGameDef {
        profile_id: "nomanssky",
        display_name: "No Man's Sky",
        nexus_domain: "nomanssky",
        kind: ProfileKind::NoMansSky,
        steam_app_ids: &["275850"],
        name_tokens: &["no man's sky", "no mans sky"],
        exe_names: &["nms.exe"],
    },
    CuratedGameDef {
        profile_id: "falloutnv",
        display_name: "Fallout: New Vegas",
        nexus_domain: "newvegas",
        kind: ProfileKind::Bethesda(BethesdaGame::FalloutNv),
        steam_app_ids: &["22380"],
        name_tokens: &["fallout: new vegas", "fallout new vegas"],
        exe_names: &["falloutnv.exe"],
    },
    CuratedGameDef {
        profile_id: "fallout76",
        display_name: "Fallout 76",
        nexus_domain: "fallout76",
        kind: ProfileKind::Bethesda(BethesdaGame::Fallout76),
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
        kind: ProfileKind::BannerlordModules,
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
        kind: ProfileKind::Sims4Documents,
        steam_app_ids: &["1222670"],
        name_tokens: &["the sims 4", "sims 4"],
        exe_names: &["ts4_x64.exe"],
    },
    CuratedGameDef {
        profile_id: "terraria",
        display_name: "Terraria",
        nexus_domain: "terraria",
        kind: ProfileKind::TerrariaTmod,
        steam_app_ids: &["105600"],
        name_tokens: &["terraria"],
        exe_names: &["terraria.exe"],
    },
    CuratedGameDef {
        profile_id: "factorio",
        display_name: "Factorio",
        nexus_domain: "factorio",
        kind: ProfileKind::FactorioAppData,
        steam_app_ids: &["427520"],
        name_tokens: &["factorio"],
        exe_names: &["factorio.exe"],
    },
    CuratedGameDef {
        profile_id: "darksouls3",
        display_name: "DARK SOULS III",
        nexus_domain: "darksouls3",
        kind: ProfileKind::FromSoftModEngine2(FromSoftTitle::DarkSouls3),
        steam_app_ids: &["374320"],
        name_tokens: &["dark souls iii", "dark souls 3"],
        exe_names: &["darksoulsiii.exe"],
    },
    CuratedGameDef {
        profile_id: "darksoulsremastered",
        display_name: "DARK SOULS: REMASTERED",
        nexus_domain: "darksoulsremastered",
        kind: ProfileKind::DarkSoulsRemasteredUxm,
        steam_app_ids: &["570940"],
        name_tokens: &["dark souls: remastered", "dark souls remastered"],
        exe_names: &["darksoulsremastered.exe"],
    },
    CuratedGameDef {
        profile_id: "armoredcore6",
        display_name: "ARMORED CORE VI",
        nexus_domain: "armoredcore6firesofrubicon",
        kind: ProfileKind::FromSoftModEngine2(FromSoftTitle::ArmoredCore6),
        steam_app_ids: &["1888160"],
        name_tokens: &["armored core vi", "armored core 6"],
        exe_names: &["armoredcore6.exe"],
    },
    CuratedGameDef {
        profile_id: "nierautomata",
        display_name: "NieR:Automata",
        nexus_domain: "nierautomata",
        kind: ProfileKind::NierAutomata,
        steam_app_ids: &["524220"],
        name_tokens: &["nier:automata", "nier automata"],
        exe_names: &["nierautomata.exe"],
    },
    CuratedGameDef {
        profile_id: "nioh2",
        display_name: "Nioh 2: Complete Edition",
        nexus_domain: "nioh2",
        kind: ProfileKind::NiohModEnabler,
        steam_app_ids: &["1325200"],
        name_tokens: &["nioh 2"],
        exe_names: &["nioh2.exe"],
    },
    CuratedGameDef {
        profile_id: "nioh1",
        display_name: "Nioh: Complete Edition",
        nexus_domain: "nioh",
        kind: ProfileKind::NiohModEnabler,
        steam_app_ids: &["485510"],
        name_tokens: &["nioh"],
        exe_names: &["nioh.exe"],
    },
    CuratedGameDef {
        profile_id: "persona5royal",
        display_name: "Persona 5 Royal",
        nexus_domain: "persona5royal",
        kind: ProfileKind::PersonaReloaded,
        steam_app_ids: &["1687950"],
        name_tokens: &["persona 5 royal"],
        exe_names: &["p5r.exe"],
    },
    CuratedGameDef {
        profile_id: "persona3reload",
        display_name: "Persona 3 Reload",
        nexus_domain: "persona3reload",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["2161700"],
        name_tokens: &["persona 3 reload"],
        exe_names: &["p3r.exe"],
    },
    CuratedGameDef {
        profile_id: "rdr1",
        display_name: "Red Dead Redemption",
        nexus_domain: "reddeadredemption",
        kind: ProfileKind::RockstarAsi { x64: true },
        steam_app_ids: &["2668510"],
        name_tokens: &["red dead redemption"],
        exe_names: &["rdr.exe"],
    },
    CuratedGameDef {
        profile_id: "gta4",
        display_name: "Grand Theft Auto IV",
        nexus_domain: "gta4",
        kind: ProfileKind::RockstarAsi { x64: false },
        steam_app_ids: &["12210"],
        name_tokens: &["grand theft auto iv", "gta iv", "gta 4"],
        exe_names: &["gtaiv.exe"],
    },
    CuratedGameDef {
        profile_id: "gtasa",
        display_name: "GTA: San Andreas",
        nexus_domain: "gtasanandreas",
        kind: ProfileKind::RockstarAsi { x64: false },
        steam_app_ids: &["1547000"],
        name_tokens: &["san andreas"],
        exe_names: &["sanandreas.exe"],
    },
    CuratedGameDef {
        profile_id: "mafia1de",
        display_name: "Mafia: Definitive Edition",
        nexus_domain: "mafiadefinitiveedition",
        kind: ProfileKind::MafiaToolkit,
        steam_app_ids: &["1030840"],
        name_tokens: &["mafia: definitive edition", "mafia definitive edition"],
        exe_names: &["mafiadefinitiveedition.exe"],
    },
    CuratedGameDef {
        profile_id: "mafia2de",
        display_name: "Mafia II: Definitive Edition",
        nexus_domain: "mafia2definitiveedition",
        kind: ProfileKind::MafiaToolkit,
        steam_app_ids: &["1030830"],
        name_tokens: &["mafia ii: definitive edition", "mafia 2"],
        exe_names: &["mafia ii definitive edition.exe"],
    },
    CuratedGameDef {
        profile_id: "mafia3de",
        display_name: "Mafia III: Definitive Edition",
        nexus_domain: "mafia3",
        kind: ProfileKind::MafiaToolkit,
        steam_app_ids: &["360430"],
        name_tokens: &["mafia iii", "mafia 3"],
        exe_names: &["mafia3definitiveedition.exe"],
    },
    CuratedGameDef {
        profile_id: "masseffectle",
        display_name: "Mass Effect Legendary Edition",
        nexus_domain: "masseffectlegendaryedition",
        kind: ProfileKind::MassEffectTweaks,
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
        nexus_domain: "deadspace2023",
        kind: ProfileKind::FrostyModManager,
        steam_app_ids: &["1693980"],
        name_tokens: &["dead space"],
        exe_names: &["dead space.exe"],
    },
    CuratedGameDef {
        profile_id: "doometernal",
        display_name: "DOOM Eternal",
        nexus_domain: "doometernal",
        kind: ProfileKind::DoomEternal,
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
        kind: ProfileKind::ArkhamUe3,
        steam_app_ids: &["209000"],
        name_tokens: &["arkham origins"],
        exe_names: &["batmanorigins.exe"],
    },
    CuratedGameDef {
        profile_id: "arkhamcity",
        display_name: "Batman: Arkham City",
        nexus_domain: "batmanarkhamcity",
        kind: ProfileKind::ArkhamUe3,
        steam_app_ids: &["200260"],
        name_tokens: &["arkham city"],
        exe_names: &["batmanac.exe"],
    },
    CuratedGameDef {
        profile_id: "borderlands2",
        display_name: "Borderlands 2",
        nexus_domain: "borderlands2",
        kind: ProfileKind::BorderlandsWillow2,
        steam_app_ids: &["49520"],
        name_tokens: &["borderlands 2"],
        exe_names: &["borderlands2.exe"],
    },
    CuratedGameDef {
        profile_id: "borderlands3",
        display_name: "Borderlands 3",
        nexus_domain: "borderlands3",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["397540"],
        name_tokens: &["borderlands 3"],
        exe_names: &["borderlands3.exe"],
    },
    CuratedGameDef {
        profile_id: "cuphead",
        display_name: "Cuphead",
        nexus_domain: "cuphead",
        kind: ProfileKind::UnityBepInEx,
        steam_app_ids: &["268910"],
        name_tokens: &["cuphead"],
        exe_names: &["cuphead.exe"],
    },
    CuratedGameDef {
        profile_id: "spacemarine2",
        display_name: "Warhammer 40,000: Space Marine 2",
        nexus_domain: "warhammer40000spacemarine2",
        kind: ProfileKind::SpaceMarine2,
        steam_app_ids: &["2183900"],
        name_tokens: &["space marine 2"],
        exe_names: &["warhammer 40000 space marine 2 - retail.exe"],
    },
    CuratedGameDef {
        profile_id: "divinityos2",
        display_name: "Divinity: Original Sin 2",
        nexus_domain: "divinityoriginalsin2",
        kind: ProfileKind::DivinityOs2,
        steam_app_ids: &["435150"],
        name_tokens: &["divinity: original sin 2", "divinity original sin 2"],
        exe_names: &["eocapp.exe"],
    },
    CuratedGameDef {
        profile_id: "yakuza0",
        display_name: "Yakuza 0",
        nexus_domain: "yakuza0",
        kind: ProfileKind::DragonEngineSrmm,
        steam_app_ids: &["638970"],
        name_tokens: &["yakuza 0"],
        exe_names: &["yakuza0.exe"],
    },
    CuratedGameDef {
        profile_id: "mgsv",
        display_name: "Metal Gear Solid V: The Phantom Pain",
        nexus_domain: "metalgearsolidvtpp",
        kind: ProfileKind::MgsvSnakeBite,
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
        kind: ProfileKind::SlayTheSpire,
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
        kind: ProfileKind::ParadoxDocuments("Crusader Kings III"),
        steam_app_ids: &["1158310"],
        name_tokens: &["crusader kings iii", "crusader kings 3"],
        exe_names: &["ck3.exe"],
    },
    CuratedGameDef {
        profile_id: "hoi4",
        display_name: "Hearts of Iron IV",
        nexus_domain: "heartsofironiv",
        kind: ProfileKind::ParadoxDocuments("Hearts of Iron IV"),
        steam_app_ids: &["394360"],
        name_tokens: &["hearts of iron iv", "hearts of iron 4"],
        exe_names: &["hoi4.exe"],
    },
    CuratedGameDef {
        profile_id: "stellaris",
        display_name: "Stellaris",
        nexus_domain: "stellaris",
        kind: ProfileKind::ParadoxDocuments("Stellaris"),
        steam_app_ids: &["281990"],
        name_tokens: &["stellaris"],
        exe_names: &["stellaris.exe"],
    },
    CuratedGameDef {
        profile_id: "victoria3",
        display_name: "Victoria 3",
        nexus_domain: "victoria3",
        kind: ProfileKind::ParadoxDocuments("Victoria 3"),
        steam_app_ids: &["529340"],
        name_tokens: &["victoria 3"],
        exe_names: &["victoria3.exe"],
    },
    CuratedGameDef {
        profile_id: "xcom2",
        display_name: "XCOM 2",
        nexus_domain: "xcom2",
        kind: ProfileKind::Xcom2Mods,
        steam_app_ids: &["268500"],
        name_tokens: &["xcom 2"],
        exe_names: &["xcom2.exe"],
    },
    CuratedGameDef {
        profile_id: "enshrouded",
        display_name: "Enshrouded",
        nexus_domain: "enshrouded",
        kind: ProfileKind::EnshroudedShroudForge,
        steam_app_ids: &["1203620"],
        name_tokens: &["enshrouded"],
        exe_names: &["enshrouded.exe"],
    },
    CuratedGameDef {
        profile_id: "hades",
        display_name: "Hades",
        nexus_domain: "hades",
        kind: ProfileKind::Hades1,
        steam_app_ids: &["1145360"],
        name_tokens: &["hades"],
        exe_names: &["hades.exe"],
    },
    CuratedGameDef {
        profile_id: "hades2",
        display_name: "Hades II",
        nexus_domain: "hades2",
        kind: ProfileKind::Hades2,
        steam_app_ids: &["1145350"],
        name_tokens: &["hades ii", "hades 2"],
        exe_names: &["hades2.exe"],
    },
    CuratedGameDef {
        profile_id: "hitmanwoa",
        display_name: "HITMAN World of Assassination",
        nexus_domain: "hitman3",
        kind: ProfileKind::HitmanSmf,
        steam_app_ids: &["1659040"],
        name_tokens: &["hitman world of assassination", "hitman 3"],
        exe_names: &["hitman3.exe"],
    },
    CuratedGameDef {
        profile_id: "unchartedlot",
        display_name: "UNCHARTED: Legacy of Thieves",
        nexus_domain: "unchartedlegacyofthievescollection",
        kind: ProfileKind::FluffyManaged("Fluffy Mod Manager"),
        steam_app_ids: &["1659420"],
        name_tokens: &["uncharted: legacy of thieves", "legacy of thieves"],
        exe_names: &["u4.exe", "tll.exe"],
    },
    CuratedGameDef {
        profile_id: "yakuza7",
        display_name: "Yakuza: Like a Dragon",
        nexus_domain: "yakuzalikeadragon",
        kind: ProfileKind::DragonEngineSrmm,
        steam_app_ids: &["1235140"],
        name_tokens: &["yakuza: like a dragon", "yakuza like a dragon"],
        exe_names: &["yakuzalikeadragon.exe"],
    },
    CuratedGameDef {
        profile_id: "infinitewealth",
        display_name: "Like a Dragon: Infinite Wealth",
        nexus_domain: "likeadragoninfinitewealth",
        kind: ProfileKind::DragonEngineSrmm,
        steam_app_ids: &["2072450"],
        name_tokens: &["like a dragon: infinite wealth", "infinite wealth"],
        exe_names: &["likeadragon8.exe"],
    },
    CuratedGameDef {
        profile_id: "judgment",
        display_name: "Judgment",
        nexus_domain: "judgment",
        kind: ProfileKind::DragonEngineSrmm,
        steam_app_ids: &["2058180"],
        name_tokens: &["judgment"],
        exe_names: &["judgment.exe"],
    },
    CuratedGameDef {
        profile_id: "lostjudgment",
        display_name: "Lost Judgment",
        nexus_domain: "lostjudgment",
        kind: ProfileKind::DragonEngineSrmm,
        steam_app_ids: &["2058190"],
        name_tokens: &["lost judgment"],
        exe_names: &["lostjudgment.exe"],
    },
    CuratedGameDef {
        profile_id: "yakuzakiwami",
        display_name: "Yakuza Kiwami",
        nexus_domain: "yakuzakiwami",
        kind: ProfileKind::DragonEngineSrmm,
        steam_app_ids: &["3717330"],
        name_tokens: &["yakuza kiwami"],
        exe_names: &["yakuzakiwami.exe"],
    },
    CuratedGameDef {
        profile_id: "yakuzakiwami2",
        display_name: "Yakuza Kiwami 2",
        nexus_domain: "yakuzakiwami2",
        kind: ProfileKind::DragonEngineSrmm,
        steam_app_ids: &["3717340"],
        name_tokens: &["yakuza kiwami 2"],
        exe_names: &["yakuzakiwami2.exe"],
    },
    CuratedGameDef {
        profile_id: "nierreplicant",
        display_name: "NieR Replicant",
        nexus_domain: "nierreplicant",
        kind: ProfileKind::NierAutomata,
        steam_app_ids: &["1113560"],
        name_tokens: &["nier replicant"],
        exe_names: &["nier replicant ver.1.22474487139.exe"],
    },
    CuratedGameDef {
        profile_id: "watchdogs",
        display_name: "Watch Dogs",
        nexus_domain: "watchdogs",
        kind: ProfileKind::DuniaPatch("data_win64"),
        steam_app_ids: &["243470"],
        name_tokens: &["watch dogs"],
        exe_names: &["watch_dogs.exe"],
    },
    CuratedGameDef {
        profile_id: "sleepingdogs",
        display_name: "Sleeping Dogs: Definitive Edition",
        nexus_domain: "sleepingdogsdefinitiveedition",
        kind: ProfileKind::SleepingDogsModLoader,
        steam_app_ids: &["307690"],
        name_tokens: &["sleeping dogs"],
        exe_names: &["sdhdship.exe"],
    },
    CuratedGameDef {
        profile_id: "maxpayne3",
        display_name: "Max Payne 3",
        nexus_domain: "maxpayne3",
        kind: ProfileKind::RockstarAsi { x64: false },
        steam_app_ids: &["204100"],
        name_tokens: &["max payne 3"],
        exe_names: &["maxpayne3.exe"],
    },
    CuratedGameDef {
        profile_id: "shadowofmordor",
        display_name: "Middle-earth: Shadow of Mordor",
        nexus_domain: "middleearthshadowofmordor",
        kind: ProfileKind::ShadowOfMordorLoader,
        steam_app_ids: &["241930"],
        name_tokens: &["shadow of mordor"],
        exe_names: &["shadowofmordor.exe"],
    },
    CuratedGameDef {
        profile_id: "farcry3",
        display_name: "Far Cry 3",
        nexus_domain: "farcry3",
        kind: ProfileKind::DuniaPatch("data_win32"),
        steam_app_ids: &["220240"],
        name_tokens: &["far cry 3"],
        exe_names: &["farcry3.exe", "farcry3_d3d11.exe"],
    },
    CuratedGameDef {
        profile_id: "farcry4",
        display_name: "Far Cry 4",
        nexus_domain: "farcry4",
        kind: ProfileKind::DuniaPatch("data_win32"),
        steam_app_ids: &["298110"],
        name_tokens: &["far cry 4"],
        exe_names: &["farcry4.exe"],
    },
    CuratedGameDef {
        profile_id: "farcry2",
        display_name: "Far Cry 2",
        nexus_domain: "farcry2",
        kind: ProfileKind::DuniaPatch("Data_Win32"),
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
        kind: ProfileKind::PreyPrecache,
        steam_app_ids: &["480490"],
        name_tokens: &["prey"],
        exe_names: &["prey.exe"],
    },
    CuratedGameDef {
        profile_id: "arkhamasylum",
        display_name: "Batman: Arkham Asylum",
        nexus_domain: "batmanarkhamasylum",
        kind: ProfileKind::ArkhamUe3,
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
        kind: ProfileKind::UnrealEngineOnline,
        steam_app_ids: &["976730"],
        name_tokens: &["master chief collection", "halo: mcc"],
        exe_names: &["mcc-win64-shipping.exe"],
    },
    CuratedGameDef {
        profile_id: "re4_2005",
        display_name: "Resident Evil 4 (2005)",
        nexus_domain: "residentevil4",
        kind: ProfileKind::Re4Classic,
        steam_app_ids: &["254700"],
        name_tokens: &["resident evil 4 (2005)", "bio4"],
        exe_names: &["bio4.exe"],
    },
    CuratedGameDef {
        profile_id: "re5",
        display_name: "Resident Evil 5",
        nexus_domain: "residentevil5goldedition",
        kind: ProfileKind::CapcomNativePc,
        steam_app_ids: &["21690"],
        name_tokens: &["resident evil 5"],
        exe_names: &["re5dx9.exe"],
    },
    CuratedGameDef {
        profile_id: "re6",
        display_name: "Resident Evil 6",
        nexus_domain: "residentevil6",
        kind: ProfileKind::CapcomNativePc,
        steam_app_ids: &["221040"],
        name_tokens: &["resident evil 6"],
        exe_names: &["bh6.exe"],
    },
    CuratedGameDef {
        profile_id: "witcher2",
        display_name: "The Witcher 2: Enhanced Edition",
        nexus_domain: "witcher2",
        kind: ProfileKind::WitcherClassic("CookedPC"),
        steam_app_ids: &["20920"],
        name_tokens: &["witcher 2", "the witcher 2"],
        exe_names: &["witcher2.exe"],
    },
    CuratedGameDef {
        profile_id: "witcher1",
        display_name: "The Witcher: Enhanced Edition",
        nexus_domain: "witcher",
        kind: ProfileKind::WitcherClassic("Data/Override"),
        steam_app_ids: &["20900"],
        name_tokens: &["the witcher: enhanced edition", "witcher enhanced"],
        exe_names: &["witcher.exe"],
    },
    CuratedGameDef {
        profile_id: "deadcells",
        display_name: "Dead Cells",
        nexus_domain: "deadcells",
        kind: ProfileKind::ModsSubdir,
        steam_app_ids: &["588650"],
        name_tokens: &["dead cells"],
        exe_names: &["deadcells.exe"],
    },
    CuratedGameDef {
        profile_id: "starwarsoutlaws",
        display_name: "Star Wars Outlaws",
        nexus_domain: "starwarsoutlaws",
        kind: ProfileKind::StarWarsOutlaws,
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
        kind: ProfileKind::Civ5Documents,
        steam_app_ids: &["8930"],
        name_tokens: &["civilization v", "civilization 5"],
        exe_names: &["civilizationv.exe"],
    },
    CuratedGameDef {
        profile_id: "civ7",
        display_name: "Sid Meier's Civilization VII",
        nexus_domain: "civilizationvii",
        kind: ProfileKind::Civ7LocalAppData,
        steam_app_ids: &["1295660"],
        name_tokens: &["civilization vii", "civilization 7"],
        exe_names: &["civ7_win64_dx12_finalrelease.exe"],
    },
    CuratedGameDef {
        profile_id: "aoe2de",
        display_name: "Age of Empires II: Definitive Edition",
        nexus_domain: "ageofempires2definitiveedition",
        kind: ProfileKind::Aoe2DeUserMods,
        steam_app_ids: &["813780"],
        name_tokens: &["age of empires ii", "age of empires 2"],
        exe_names: &["aoe2de_s.exe"],
    },
    CuratedGameDef {
        profile_id: "evilwithin2",
        display_name: "The Evil Within 2",
        nexus_domain: "theevilwithin2",
        kind: ProfileKind::AsiLoaderX64,
        steam_app_ids: &["601430"],
        name_tokens: &["the evil within 2", "evil within 2"],
        exe_names: &["tew2.exe"],
    },
    CuratedGameDef {
        profile_id: "evilwithin1",
        display_name: "The Evil Within",
        nexus_domain: "theevilwithin",
        kind: ProfileKind::AsiLoaderX64,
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
        kind: ProfileKind::DeusExModHook,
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
        kind: ProfileKind::AsiLoaderX64,
        steam_app_ids: &["612880"],
        name_tokens: &["wolfenstein ii", "the new colossus"],
        exe_names: &["newcolossus_x64vk.exe"],
    },
    CuratedGameDef {
        profile_id: "wolfensteinneworder",
        display_name: "Wolfenstein: The New Order",
        nexus_domain: "wolfensteintheneworder",
        kind: ProfileKind::AsiLoaderX64,
        steam_app_ids: &["201810"],
        name_tokens: &["the new order"],
        exe_names: &["wolfneworder_x64.exe"],
    },
    CuratedGameDef {
        profile_id: "wolfensteinoldblood",
        display_name: "Wolfenstein: The Old Blood",
        nexus_domain: "wolfensteintheoldblood",
        kind: ProfileKind::AsiLoaderX64,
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
        kind: ProfileKind::ModsSubdir,
        steam_app_ids: &["219990"],
        name_tokens: &["grim dawn"],
        exe_names: &["grim dawn.exe"],
    },
    CuratedGameDef {
        profile_id: "divinityosee",
        display_name: "Divinity: Original Sin EE",
        nexus_domain: "divinityoriginalsin",
        kind: ProfileKind::DivinityOs1Ee,
        steam_app_ids: &["373420"],
        name_tokens: &["divinity: original sin ee", "divinity original sin ee"],
        exe_names: &[],
    },
    CuratedGameDef {
        profile_id: "totalwarthreekingdoms",
        display_name: "Total War: THREE KINGDOMS",
        nexus_domain: "totalwarthreekingdoms",
        kind: ProfileKind::TotalWarData,
        steam_app_ids: &["779340"],
        name_tokens: &["total war: three kingdoms", "total war three kingdoms"],
        exe_names: &["three_kingdoms.exe"],
    },
    CuratedGameDef {
        profile_id: "totalwarshogun2",
        display_name: "Total War: SHOGUN 2",
        nexus_domain: "totalwarshogun2",
        kind: ProfileKind::TotalWarData,
        steam_app_ids: &["201270"],
        name_tokens: &["total war: shogun 2", "shogun 2"],
        exe_names: &["shogun2.exe"],
    },
    CuratedGameDef {
        profile_id: "planetzoo",
        display_name: "Planet Zoo",
        nexus_domain: "planetzoo",
        kind: ProfileKind::CobraOvldata,
        steam_app_ids: &["703080"],
        name_tokens: &["planet zoo"],
        exe_names: &["planetzoo.exe"],
    },
    CuratedGameDef {
        profile_id: "jwe2",
        display_name: "Jurassic World Evolution 2",
        nexus_domain: "jurassicworldevolution2",
        kind: ProfileKind::CobraOvldata,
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
        kind: ProfileKind::CapcomNativePc,
        steam_app_ids: &["304240"],
        name_tokens: &["resident evil hd remaster"],
        exe_names: &["bhd.exe"],
    },
    CuratedGameDef {
        profile_id: "re0",
        display_name: "Resident Evil 0",
        nexus_domain: "residentevil0biohazard0hdremaster",
        kind: ProfileKind::CapcomNativePc,
        steam_app_ids: &["339340"],
        name_tokens: &["resident evil 0"],
        exe_names: &["re0hd.exe"],
    },
    CuratedGameDef {
        profile_id: "rerevelations",
        display_name: "Resident Evil Revelations",
        nexus_domain: "residentevilrevelations",
        kind: ProfileKind::CapcomNativePc,
        steam_app_ids: &["222480"],
        name_tokens: &["resident evil revelations"],
        exe_names: &["rerev.exe"],
    },
    CuratedGameDef {
        profile_id: "yakuza6",
        display_name: "Yakuza 6: The Song of Life",
        nexus_domain: "yakuza6",
        kind: ProfileKind::DragonEngineSrmm,
        steam_app_ids: &["1388590"],
        name_tokens: &["yakuza 6"],
        exe_names: &["yakuza6.exe"],
    },
    CuratedGameDef {
        profile_id: "yakuza3",
        display_name: "Yakuza 3 Remastered",
        nexus_domain: "yakuza3remastered",
        kind: ProfileKind::DragonEngineSrmm,
        steam_app_ids: &["1088710"],
        name_tokens: &["yakuza 3"],
        exe_names: &["yakuza3.exe"],
    },
    CuratedGameDef {
        profile_id: "yakuza4",
        display_name: "Yakuza 4 Remastered",
        nexus_domain: "yakuza4remastered",
        kind: ProfileKind::DragonEngineSrmm,
        steam_app_ids: &["1105500"],
        name_tokens: &["yakuza 4"],
        exe_names: &["yakuza4.exe"],
    },
    CuratedGameDef {
        profile_id: "yakuza5",
        display_name: "Yakuza 5 Remastered",
        nexus_domain: "yakuza5remastered",
        kind: ProfileKind::DragonEngineSrmm,
        steam_app_ids: &["1105510"],
        name_tokens: &["yakuza 5"],
        exe_names: &["yakuza5.exe"],
    },
    CuratedGameDef {
        profile_id: "likeadragongaiden",
        display_name: "Like a Dragon Gaiden",
        nexus_domain: "likeadragongaiden",
        kind: ProfileKind::DragonEngineSrmm,
        steam_app_ids: &["2375550"],
        name_tokens: &["like a dragon gaiden"],
        exe_names: &["likeadragongaiden.exe"],
    },
    CuratedGameDef {
        profile_id: "gtavc",
        display_name: "GTA: Vice City",
        nexus_domain: "grandtheftautovicecity",
        kind: ProfileKind::RockstarAsi { x64: false },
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
        nexus_domain: "borderlandspresequel",
        kind: ProfileKind::BorderlandsWillow2,
        steam_app_ids: &["261640"],
        name_tokens: &["borderlands: the pre-sequel", "the pre-sequel"],
        exe_names: &["borderlandspresequel.exe"],
    },
    CuratedGameDef {
        profile_id: "ittakestwo",
        display_name: "It Takes Two",
        nexus_domain: "ittakestwo",
        kind: ProfileKind::UnrealEngine,
        steam_app_ids: &["1426210"],
        name_tokens: &["it takes two"],
        exe_names: &["ittakestwo.exe"],
    },
    CuratedGameDef {
        profile_id: "oriwillowisps",
        display_name: "Ori and the Will of the Wisps",
        nexus_domain: "oriandthewillofthewisps",
        kind: ProfileKind::UnityBepInEx,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InstallTarget {
    GameRoot,
    ExeDir,
    GameSubdir(&'static str),
    ExeSubdir(&'static str),
}

fn resolve_install_target(target: InstallTarget, game_root: &Path, exe_dir: &Path) -> PathBuf {
    match target {
        InstallTarget::GameRoot => game_root.to_path_buf(),
        InstallTarget::ExeDir => exe_dir.to_path_buf(),
        InstallTarget::GameSubdir(sub) => game_root.join(sub),
        InstallTarget::ExeSubdir(sub) => exe_dir.join(sub),
    }
}

#[derive(Debug, Clone)]
enum PrereqDownloadSpec {
    GitHubZip {
        repo: &'static str,
        asset_match: AssetMatcher,
        extract_only_file: Option<&'static str>,
        create_subdirs: &'static [&'static str],
        install_target: InstallTarget,
        unwrap_single_root: bool,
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
        let is_supported = low.ends_with(".zip")
            || low.ends_with(".7z")
            || low.ends_with(".dll")
            || low.ends_with(".exe")
            || low.ends_with(".jar");
        if !is_supported {
            return false;
        }
        match *self {
            AssetMatcher::ExactOrFallback(exact, fallback) => {
                low == exact.to_ascii_lowercase() || low == fallback.to_ascii_lowercase()
            }
            AssetMatcher::PrefixAndNotContains(prefix, excluded) => {
                (low.ends_with(".zip") || low.ends_with(".7z"))
                    && low.starts_with(&prefix.to_ascii_lowercase())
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
    detect_fn: fn(&Path, &Path) -> bool,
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

fn detect_rdr2_asi_loader(root: &Path, exe_dir: &Path) -> bool {
    has_file_ci(root, "dinput8.dll")
        || has_file_ci(root, "version.dll")
        || has_file_ci(exe_dir, "dinput8.dll")
}
fn detect_rdr2_scripthook(root: &Path, _exe_dir: &Path) -> bool {
    has_file_ci(root, "ScriptHookRDR2.dll")
}
fn detect_rdr2_lml(root: &Path, _exe_dir: &Path) -> bool {
    has_file_ci(root, "vfs.asi") && root.join("lml").is_dir()
}
fn detect_gtav_scripthook(root: &Path, _exe_dir: &Path) -> bool {
    has_file_ci(root, "ScriptHookV.dll")
}
fn detect_gtav_shvdn(root: &Path, _exe_dir: &Path) -> bool {
    has_file_ci(root, "ScriptHookVDotNet.asi")
}
fn detect_asi_loader_exe(root: &Path, exe_dir: &Path) -> bool {
    has_file_ci(exe_dir, "dinput8.dll")
        || has_file_ci(exe_dir, "version.dll")
        || has_file_ci(root, "dinput8.dll")
}
fn detect_cp_red4ext(root: &Path, _exe_dir: &Path) -> bool {
    root.join("red4ext").join("RED4ext.dll").is_file()
}
fn detect_cp_cet(root: &Path, _exe_dir: &Path) -> bool {
    root.join("bin")
        .join("x64")
        .join("plugins")
        .join("cyber_engine_tweaks.asi")
        .is_file()
}
fn detect_cp_redscript(root: &Path, _exe_dir: &Path) -> bool {
    root.join("engine").join("tools").join("scc.exe").is_file()
}
fn detect_cp_archivexl(root: &Path, _exe_dir: &Path) -> bool {
    root.join("red4ext")
        .join("plugins")
        .join("ArchiveXL")
        .join("ArchiveXL.dll")
        .is_file()
}
fn detect_cp_tweakxl(root: &Path, _exe_dir: &Path) -> bool {
    root.join("red4ext")
        .join("plugins")
        .join("TweakXL")
        .join("TweakXL.dll")
        .is_file()
}
fn detect_reframework(root: &Path, exe_dir: &Path) -> bool {
    (has_file_ci(root, "dinput8.dll") && root.join("reframework").is_dir())
        || (has_file_ci(exe_dir, "dinput8.dll") && exe_dir.join("reframework").is_dir())
}
fn detect_bepinex5(root: &Path, exe_dir: &Path) -> bool {
    root.join("BepInEx").join("core").join("BepInEx.dll").is_file()
        || exe_dir.join("BepInEx").join("core").join("BepInEx.dll").is_file()
}
fn detect_ue4ss(root: &Path, exe_dir: &Path) -> bool {
    (has_file_ci(exe_dir, "dwmapi.dll") && exe_dir.join("ue4ss").is_dir())
        || (has_file_ci(root, "dwmapi.dll") && root.join("ue4ss").is_dir())
}
fn detect_sekiro_modengine(root: &Path, exe_dir: &Path) -> bool {
    (has_file_ci(exe_dir, "dinput8.dll") && has_file_ci(exe_dir, "modengine.ini"))
        || (has_file_ci(root, "dinput8.dll") && has_file_ci(root, "modengine.ini"))
}
fn detect_modengine2(root: &Path, exe_dir: &Path) -> bool {
    has_file_ci(exe_dir, "modengine2_launcher.exe")
        || has_file_ci(root, "modengine2_launcher.exe")
        || has_file_ci(&root.join("Game"), "modengine2_launcher.exe")
}
fn detect_elden_mod_loader(root: &Path, exe_dir: &Path) -> bool {
    (has_file_ci(exe_dir, "dinput8.dll") && has_file_ci(exe_dir, "mod_loader_config.ini"))
        || (has_file_ci(&root.join("Game"), "dinput8.dll")
            && has_file_ci(&root.join("Game"), "mod_loader_config.ini"))
}
fn detect_skse64(root: &Path, _exe_dir: &Path) -> bool {
    has_file_ci(root, "skse64_loader.exe")
}
fn detect_f4se(root: &Path, _exe_dir: &Path) -> bool {
    has_file_ci(root, "f4se_loader.exe")
}
fn detect_sfse(root: &Path, _exe_dir: &Path) -> bool {
    has_file_ci(root, "sfse_loader.exe")
}
fn detect_xnvse(root: &Path, _exe_dir: &Path) -> bool {
    has_file_ci(root, "nvse_loader.exe")
}
fn detect_bg3se(root: &Path, exe_dir: &Path) -> bool {
    has_file_ci(exe_dir, "DWrite.dll") || has_file_ci(&root.join("bin"), "DWrite.dll")
}
fn detect_dos2se(root: &Path, exe_dir: &Path) -> bool {
    has_file_ci(exe_dir, "dxgi.dll")
        || has_file_ci(&root.join("DefEd").join("bin"), "dxgi.dll")
}
fn detect_srmm(root: &Path, exe_dir: &Path) -> bool {
    has_file_ci(exe_dir, "YakuzaParless.asi")
        || has_file_ci(exe_dir, "ShinRyuModManager.exe")
        || has_file_ci(root, "YakuzaParless.asi")
        || has_file_ci(root, "ShinRyuModManager.exe")
}
fn detect_overstrike(root: &Path, _exe_dir: &Path) -> bool {
    has_file_ci(&root.join("Overstrike"), "Overstrike.exe")
        || has_file_ci(root, "Overstrike.exe")
}
fn detect_aw2_modloader(root: &Path, exe_dir: &Path) -> bool {
    root.join("plugins").join("mod-loader.asi").is_file()
        || exe_dir.join("plugins").join("mod-loader.asi").is_file()
}
fn detect_control_loose_loader(root: &Path, exe_dir: &Path) -> bool {
    root.join("plugins").join("LooseFileLoader.asi").is_file()
        || exe_dir.join("plugins").join("LooseFileLoader.asi").is_file()
        || has_file_ci(root, "LooseFileLoader.asi")
        || has_file_ci(exe_dir, "LooseFileLoader.asi")
}
fn detect_willow2_sdk(root: &Path, _exe_dir: &Path) -> bool {
    root.join("Binaries")
        .join("Win32")
        .join("Plugins")
        .join("unrealsdk.dll")
        .is_file()
}
fn detect_hades1_modimporter(root: &Path, _exe_dir: &Path) -> bool {
    has_file_ci(&root.join("Content"), "modimporter.exe")
        || has_file_ci(root, "modimporter.exe")
}
fn detect_hades2_hell2modding(root: &Path, exe_dir: &Path) -> bool {
    has_file_ci(exe_dir, "d3d12.dll") || has_file_ci(&root.join("Ship"), "d3d12.dll")
}
fn detect_nioh_mod_enabler(root: &Path, exe_dir: &Path) -> bool {
    (has_file_ci(exe_dir, "d3d11.dll") && has_file_ci(exe_dir, "d3dx.ini"))
        || (has_file_ci(root, "d3d11.dll") && has_file_ci(root, "d3dx.ini"))
}
fn detect_smapi(root: &Path, _exe_dir: &Path) -> bool {
    has_file_ci(root, "StardewModdingAPI.exe")
}
fn detect_reloaded2(root: &Path, _exe_dir: &Path) -> bool {
    has_file_ci(&root.join("Reloaded-II"), "Reloaded-II.exe")
        || has_file_ci(root, "Reloaded-II.exe")
}
fn detect_doom_eternal_injector(root: &Path, _exe_dir: &Path) -> bool {
    has_file_ci(root, "EternalModInjector.bat") || has_file_ci(root, "DEternal_loadMods.exe")
}
fn detect_tmodloader(root: &Path, _exe_dir: &Path) -> bool {
    if let Some(parent) = root.parent() {
        if parent.join("tModLoader").is_dir() {
            return true;
        }
    }
    if let Ok(up) = std::env::var("USERPROFILE") {
        if PathBuf::from(up)
            .join("Documents")
            .join("My Games")
            .join("Terraria")
            .join("tModLoader")
            .is_dir()
        {
            return true;
        }
    }
    false
}
fn detect_modthespire(root: &Path, _exe_dir: &Path) -> bool {
    has_file_ci(root, "ModTheSpire.jar")
}
fn detect_re4_tweaks(root: &Path, exe_dir: &Path) -> bool {
    (has_file_ci(exe_dir, "dinput8.dll") && exe_dir.join("re4_tweaks").is_dir())
        || (has_file_ci(&root.join("Bin32"), "dinput8.dll")
            && root.join("Bin32").join("re4_tweaks").is_dir())
}
fn detect_hitman_smf(root: &Path, _exe_dir: &Path) -> bool {
    root.join("Simple Mod Framework").is_dir()
}
fn detect_frosty_mm(root: &Path, _exe_dir: &Path) -> bool {
    has_file_ci(&root.join("FrostyModManager"), "FrostyModManager.exe")
        || has_file_ci(root, "FrostyModManager.exe")
}
fn detect_snakebite(root: &Path, _exe_dir: &Path) -> bool {
    has_file_ci(root, "SnakeBite.exe") || has_file_ci(&root.join("SnakeBite"), "SnakeBite.exe")
}
fn detect_me3tweaks(root: &Path, _exe_dir: &Path) -> bool {
    has_file_ci(root, "ME3TweaksModManager.exe")
        || has_file_ci(&root.join("ME3TweaksModManager"), "ME3TweaksModManager.exe")
}
fn detect_swo_modloader(root: &Path, exe_dir: &Path) -> bool {
    has_file_ci(exe_dir, "version.dll") || has_file_ci(root, "version.dll")
}
fn detect_shroudforge(root: &Path, _exe_dir: &Path) -> bool {
    root.join("ShroudForge").is_dir() || has_file_ci(root, "shroudforge.exe")
}
fn detect_uxm_dsr(root: &Path, _exe_dir: &Path) -> bool {
    root.join("UXM").is_dir() || has_file_ci(root, "UXM Selective Unpack.exe")
}
fn detect_mafiatoolkit(root: &Path, _exe_dir: &Path) -> bool {
    root.join("MafiaToolkit").is_dir() || has_file_ci(root, "MafiaToolkit.exe")
}
fn detect_dxhr_modhook(root: &Path, exe_dir: &Path) -> bool {
    has_file_ci(exe_dir, "dinput8.dll") || has_file_ci(root, "dinput8.dll")
}
fn detect_sleepingdogs_loader(root: &Path, _exe_dir: &Path) -> bool {
    has_file_ci(root, "SDModLoader.exe") || has_file_ci(root, "dinput8.dll")
}
fn detect_fluffy_mm(root: &Path, _exe_dir: &Path) -> bool {
    has_file_ci(root, "Modmanager.exe")
        || has_file_ci(&root.join("FluffyModManager"), "Modmanager.exe")
}
fn detect_som_loader(root: &Path, exe_dir: &Path) -> bool {
    exe_dir.join("plugins").is_dir() || root.join("plugins").is_dir()
}

fn dir_has_file_containing_ci(dir: &Path, needle: &str) -> bool {
    if !dir.is_dir() {
        return false;
    }
    let needle_low = needle.to_ascii_lowercase();
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            if let Some(name) = e.file_name().to_str() {
                if name.to_ascii_lowercase().contains(&needle_low) {
                    return true;
                }
            }
        }
    }
    false
}

fn detect_cp_codeware(root: &Path, _exe_dir: &Path) -> bool {
    root.join("red4ext")
        .join("plugins")
        .join("Codeware")
        .join("Codeware.dll")
        .is_file()
}
fn detect_cp_mod_settings(root: &Path, _exe_dir: &Path) -> bool {
    root.join("red4ext")
        .join("plugins")
        .join("mod_settings")
        .join("mod_settings.dll")
        .is_file()
}
fn detect_cp_input_loader(root: &Path, _exe_dir: &Path) -> bool {
    root.join("red4ext")
        .join("plugins")
        .join("input_loader")
        .join("input_loader.dll")
        .is_file()
}
fn detect_cp_native_settings(root: &Path, _exe_dir: &Path) -> bool {
    root.join("bin")
        .join("x64")
        .join("plugins")
        .join("cyber_engine_tweaks")
        .join("mods")
        .join("nativeSettings")
        .is_dir()
}
fn detect_address_lib_skse(root: &Path, _exe_dir: &Path) -> bool {
    let dir = root.join("Data").join("SKSE").join("Plugins");
    dir_has_file_containing_ci(&dir, "versionlib-")
}
fn detect_skyui_se(root: &Path, _exe_dir: &Path) -> bool {
    has_file_ci(&root.join("Data"), "SkyUI_SE.esp")
}
fn detect_address_lib_f4se(root: &Path, _exe_dir: &Path) -> bool {
    let dir = root.join("Data").join("F4SE").join("Plugins");
    dir_has_file_containing_ci(&dir, "version-")
}
fn detect_mcm_fo4(root: &Path, _exe_dir: &Path) -> bool {
    has_file_ci(&root.join("Data").join("F4SE").join("Plugins"), "mcm.dll")
        || root.join("Data").join("MCM").is_dir()
}
fn detect_address_lib_sfse(root: &Path, _exe_dir: &Path) -> bool {
    let dir = root.join("Data").join("SFSE").join("Plugins");
    dir_has_file_containing_ci(&dir, "versionlib-")
}
fn detect_johnnyguitar_nvse(root: &Path, _exe_dir: &Path) -> bool {
    has_file_ci(
        &root.join("Data").join("NVSE").join("Plugins"),
        "johnnyguitar.dll",
    )
}
fn detect_jip_ln_nvse(root: &Path, _exe_dir: &Path) -> bool {
    has_file_ci(
        &root.join("Data").join("NVSE").join("Plugins"),
        "jip_nvse.dll",
    )
}
fn detect_mcm_fnv(root: &Path, _exe_dir: &Path) -> bool {
    has_file_ci(&root.join("Data"), "The Mod Configuration Menu.esp")
}
fn detect_fo76_quickconfig(root: &Path, _exe_dir: &Path) -> bool {
    has_file_ci(&root.join("QuickConfiguration"), "Fo76ini.exe")
        || has_file_ci(root, "Fo76ini.exe")
}
fn detect_bg3mm(root: &Path, _exe_dir: &Path) -> bool {
    has_file_ci(&root.join("BG3ModManager"), "BG3ModManager.exe")
        || has_file_ci(root, "BG3ModManager.exe")
}
fn detect_bg3_impui(root: &Path, _exe_dir: &Path) -> bool {
    let mods_dir = resolve_bg3_mods_dir(root);
    dir_has_file_containing_ci(&mods_dir, "impui")
        || dir_has_file_containing_ci(&mods_dir, "improvedui")
}
fn detect_bg3_mcm(root: &Path, _exe_dir: &Path) -> bool {
    let mods_dir = resolve_bg3_mods_dir(root);
    dir_has_file_containing_ci(&mods_dir, "bg3mcm")
        || dir_has_file_containing_ci(&mods_dir, "mcm")
}
fn detect_bg3_native_mod_loader(root: &Path, exe_dir: &Path) -> bool {
    exe_dir.join("NativeMods").is_dir() || root.join("bin").join("NativeMods").is_dir()
}
fn detect_lemonui_gtav(root: &Path, _exe_dir: &Path) -> bool {
    has_file_ci(&root.join("scripts"), "LemonUI.SHVDN3.dll")
        || has_file_ci(&root.join("scripts"), "LemonUI.SHVDN2.dll")
}
fn detect_gtav_heapadjuster(root: &Path, _exe_dir: &Path) -> bool {
    has_file_ci(root, "HeapAdjuster.asi")
}
fn detect_gtav_packfile_limit(root: &Path, _exe_dir: &Path) -> bool {
    has_file_ci(root, "PackfileLimitAdjuster.asi")
}
fn detect_rdr2_shdn(root: &Path, _exe_dir: &Path) -> bool {
    has_file_ci(root, "ScriptHookRDR2DotNet.asi")
        || has_file_ci(root, "ScriptHookRDR2DotNet2.asi")
}
fn detect_rdr2_ocu(root: &Path, _exe_dir: &Path) -> bool {
    root.join("lml").join("Online Content Unlocker").is_dir()
        || dir_has_file_containing_ci(&root.join("lml"), "online_content")
        || dir_has_file_containing_ci(&root.join("lml"), "online content unlocker")
}
fn detect_bepinex6_il2cpp(root: &Path, exe_dir: &Path) -> bool {
    root.join("BepInEx").join("core").join("BepInEx.Core.dll").is_file()
        || exe_dir.join("BepInEx").join("core").join("BepInEx.Core.dll").is_file()
}
fn detect_melonloader(root: &Path, exe_dir: &Path) -> bool {
    root.join("MelonLoader").is_dir() || exe_dir.join("MelonLoader").is_dir()
}
fn detect_subnautica_nautilus(root: &Path, _exe_dir: &Path) -> bool {
    root.join("BepInEx")
        .join("plugins")
        .join("Nautilus")
        .join("Nautilus.dll")
        .is_file()
        || has_file_ci(&root.join("BepInEx").join("plugins"), "Nautilus.dll")
}
fn detect_valheim_jotunn(root: &Path, _exe_dir: &Path) -> bool {
    root.join("BepInEx")
        .join("plugins")
        .join("Jotunn")
        .join("Jotunn.dll")
        .is_file()
        || has_file_ci(&root.join("BepInEx").join("plugins"), "Jotunn.dll")
}
fn detect_lumafly(root: &Path, _exe_dir: &Path) -> bool {
    has_file_ci(&root.join("Lumafly"), "Lumafly.exe") || has_file_ci(root, "Lumafly.exe")
}
fn detect_p5r_essentials(root: &Path, _exe_dir: &Path) -> bool {
    root.join("Reloaded-II")
        .join("Mods")
        .join("p5rpc.modloader")
        .is_dir()
}
fn detect_p5r_costume_framework(root: &Path, _exe_dir: &Path) -> bool {
    root.join("Reloaded-II")
        .join("Mods")
        .join("P5R.CostumeFramework")
        .is_dir()
}
fn detect_ndmodloader(root: &Path, exe_dir: &Path) -> bool {
    has_file_ci(root, "ndmodloader.dll") || has_file_ci(exe_dir, "ndmodloader.dll")
}
fn detect_bannerlord_harmony(root: &Path, _exe_dir: &Path) -> bool {
    root.join("Modules").join("Bannerlord.Harmony").is_dir()
}
fn detect_bannerlord_butterlib(root: &Path, _exe_dir: &Path) -> bool {
    root.join("Modules").join("Bannerlord.ButterLib").is_dir()
}
fn detect_bannerlord_uiextenderex(root: &Path, _exe_dir: &Path) -> bool {
    root.join("Modules").join("Bannerlord.UIExtenderEx").is_dir()
}
fn detect_bannerlord_mcm(root: &Path, _exe_dir: &Path) -> bool {
    root.join("Modules")
        .join("Bannerlord.MBOptionScreen")
        .is_dir()
}
fn detect_rimworld_harmony(root: &Path, _exe_dir: &Path) -> bool {
    root.join("Mods").join("HarmonyMod").is_dir() || root.join("Mods").join("Harmony").is_dir()
}
fn detect_rimworld_hugslib(root: &Path, _exe_dir: &Path) -> bool {
    root.join("Mods").join("HugsLib").is_dir()
}
fn detect_witcher3_script_merger(root: &Path, _exe_dir: &Path) -> bool {
    has_file_ci(&root.join("ScriptMerger"), "WitcherScriptMerger.exe")
        || has_file_ci(&root.join("WitcherScriptMerger"), "WitcherScriptMerger.exe")
        || has_file_ci(root, "WitcherScriptMerger.exe")
}
fn detect_sims4_xml_injector(root: &Path, _exe_dir: &Path) -> bool {
    let mods_dir = resolve_sims4_mods_dir(root);
    dir_has_file_containing_ci(&mods_dir, "xmlinjector")
}
fn detect_cobra_acse(root: &Path, _exe_dir: &Path) -> bool {
    let ovl = root.join("win64").join("ovldata");
    ovl.join("ACSE").is_dir() || dir_has_file_containing_ci(&ovl, "acse")
}
fn detect_special_k(root: &Path, exe_dir: &Path) -> bool {
    has_file_ci(exe_dir, "SpecialK64.dll")
        || has_file_ci(exe_dir, "SpecialK.ini")
        || has_file_ci(root, "SpecialK64.dll")
        || has_file_ci(root, "SpecialK.ini")
}
fn detect_prey_chairloader(root: &Path, _exe_dir: &Path) -> bool {
    has_file_ci(&root.join("Chairloader"), "ChairManager.exe")
        || has_file_ci(root, "ChairManager.exe")
}
fn detect_xcom2_aml(root: &Path, _exe_dir: &Path) -> bool {
    has_file_ci(&root.join("AML"), "XCOM2 Launcher.exe")
        || has_file_ci(&root.join("AlternativeModLauncher"), "XCOM2 Launcher.exe")
        || has_file_ci(root, "XCOM2 Launcher.exe")
}
fn detect_irony_mm(root: &Path, _exe_dir: &Path) -> bool {
    has_file_ci(&root.join("IronyModManager"), "IronyModManager.exe")
        || has_file_ci(root, "IronyModManager.exe")
}
fn detect_nms_amumss(root: &Path, _exe_dir: &Path) -> bool {
    has_file_ci(&root.join("AMUMSS"), "BUILDMOD.bat") || has_file_ci(root, "BUILDMOD.bat")
}
fn detect_totalwar_rpfm(root: &Path, _exe_dir: &Path) -> bool {
    has_file_ci(&root.join("RPFM"), "rpfm_ui.exe") || has_file_ci(root, "rpfm_ui.exe")
}
fn detect_bepinex_config_manager(root: &Path, exe_dir: &Path) -> bool {
    root.join("BepInEx")
        .join("plugins")
        .join("ConfigurationManager")
        .join("ConfigurationManager.dll")
        .is_file()
        || has_file_ci(&root.join("BepInEx").join("plugins"), "ConfigurationManager.dll")
        || exe_dir
            .join("BepInEx")
            .join("plugins")
            .join("ConfigurationManager")
            .join("ConfigurationManager.dll")
            .is_file()
}
fn detect_redloader(root: &Path, exe_dir: &Path) -> bool {
    root.join("_Redloader").is_dir() || exe_dir.join("_Redloader").is_dir()
}
fn detect_palworld_palschema(root: &Path, exe_dir: &Path) -> bool {
    exe_dir.join("ue4ss").join("Mods").join("PalSchema").is_dir()
        || root.join("ue4ss").join("Mods").join("PalSchema").is_dir()
}
fn detect_satisfactory_smm(root: &Path, _exe_dir: &Path) -> bool {
    if has_file_ci(&root.join("SMM"), "SatisfactoryModManager.exe")
        || has_file_ci(&root.join("SatisfactoryModManager"), "SatisfactoryModManager.exe")
        || root.join("FactoryGame").join("Mods").join("SML").is_dir()
    {
        return true;
    }
    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        let trimmed = local_app_data.trim();
        if !trimmed.is_empty() {
            let smm_dir = PathBuf::from(trimmed)
                .join("Programs")
                .join("satisfactory-mod-manager");
            if has_file_ci(&smm_dir, "SatisfactoryModManager.exe") {
                return true;
            }
        }
    }
    false
}
fn detect_obse64(root: &Path, exe_dir: &Path) -> bool {
    has_file_ci(exe_dir, "obse64_loader.exe") || has_file_ci(root, "obse64_loader.exe")
}
fn detect_gtav_gameconfig(root: &Path, _exe_dir: &Path) -> bool {
    has_file_ci(&root.join("mods"), "gameconfig.xml")
        || root
            .join("mods")
            .join("update")
            .join("update.rpf")
            .is_file()
}
fn detect_gta4_fusionfix(root: &Path, exe_dir: &Path) -> bool {
    root.join("plugins")
        .join("GTAIV.EFLC.FusionFix.asi")
        .is_file()
        || exe_dir
            .join("plugins")
            .join("GTAIV.EFLC.FusionFix.asi")
            .is_file()
        || has_file_ci(root, "GTAIV.EFLC.FusionFix.asi")
}
fn detect_gtasa_cleo5(root: &Path, exe_dir: &Path) -> bool {
    has_file_ci(root, "CLEO.asi")
        || has_file_ci(exe_dir, "CLEO.asi")
        || root.join("cleo").is_dir()
}
fn detect_gta_modloader(root: &Path, exe_dir: &Path) -> bool {
    has_file_ci(root, "modloader.asi")
        || has_file_ci(exe_dir, "modloader.asi")
        || root.join("modloader").is_dir()
}
fn detect_sts_basemod(root: &Path, _exe_dir: &Path) -> bool {
    has_file_ci(&root.join("mods"), "BaseMod.jar")
}
fn detect_sts_stslib(root: &Path, _exe_dir: &Path) -> bool {
    has_file_ci(&root.join("mods"), "StSLib.jar")
}

fn prereqs_for_profile(kind: ProfileKind, profile_id: &str) -> Vec<PrereqDef> {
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
                    install_target: InstallTarget::GameRoot,
                    unwrap_single_root: false,
                },
                detect_fn: detect_rdr2_asi_loader,
            },
            PrereqDef {
                id: "scripthook-rdr2",
                name: "Script Hook RDR2",
                description_ar: "مطلوب لتشغيل أغلب مودات السكربتات (.asi) في Red Dead Redemption 2",
                description_en: "Required by most .asi script mods in Red Dead Redemption 2",
                official_url: "https://www.dev-c.com/rdr2/scripthookrdr2/",
                drop_hint_ar: Some("حمّل ملف الـ ZIP من الموقع الرسمي ثم اسحبه هنا وسيثبته EzzFrame تلقائياً"),
                drop_hint_en: Some("Download the ZIP from the official site and drop it here — EzzFrame installs it cleanly"),
                spec: PrereqDownloadSpec::ManualDrop,
                detect_fn: detect_rdr2_scripthook,
            },
            PrereqDef {
                id: "lml-rdr2",
                name: "Lenny's Mod Loader (LML)",
                description_ar: "مطلوب لمودات الملابس، الشخصيات، والأسلحة التي توضع داخل مجلد lml",
                description_en: "Required for model, texture, and asset mods installed into lml/",
                official_url: "https://www.rdr2mods.com/downloads/rdr2/tools/76-lennys-mod-loader-rdr/",
                drop_hint_ar: Some("حمّل ملف LML المضغوط من الموقع الرسمي واسحبه هنا — سيستخرج EzzFrame ملفات ModLoader تلقائياً"),
                drop_hint_en: Some("Download the official LML ZIP and drop it here — EzzFrame extracts ModLoader automatically"),
                spec: PrereqDownloadSpec::ManualDrop,
                detect_fn: detect_rdr2_lml,
            },
            PrereqDef {
                id: "scripthook-rdr2-dotnet",
                name: "ScriptHookRDR2.NET (V2)",
                description_ar: "مطلوب لمودات مجلد scripts/ المكتوبة بـ .NET (.dll / .cs) في Red Dead Redemption 2",
                description_en: "Required for .NET scripts/ (.dll / .cs) mods in Red Dead Redemption 2",
                official_url: "https://github.com/Halen84/ScriptHookRDR2DotNet-V2/releases",
                drop_hint_ar: Some("حمّل ScriptHookRDR2DotNet-V2 من GitHub واسحبه هنا ليثبته EzzFrame في مجلد اللعبة"),
                drop_hint_en: Some("Download ScriptHookRDR2DotNet-V2 from GitHub and drop it here — EzzFrame installs it into the game folder"),
                spec: PrereqDownloadSpec::ManualDrop,
                detect_fn: detect_rdr2_shdn,
            },
            PrereqDef {
                id: "rdr2-online-content-unlocker",
                name: "Online Content Unlocker (RDR2)",
                description_ar: "مطلوب لمودات LML التي تضيف ملابس وأسلحة وخيول الأونلاين داخل طور القصة",
                description_en: "Required by LML mods that use Red Dead Online outfits, weapons & horses in Story Mode",
                official_url: "https://www.nexusmods.com/reddeadredemption2/mods/1688",
                drop_hint_ar: Some("حمّل Online Content Unlocker من Nexus Mods واسحبه هنا — مطلوب لأغلب مودات الملابس والأسلحة"),
                drop_hint_en: Some("Download Online Content Unlocker from Nexus Mods and drop it here — required by most outfit & weapon packs"),
                spec: PrereqDownloadSpec::ManualDrop,
                detect_fn: detect_rdr2_ocu,
            },
        ],
        ProfileKind::Gta5 => vec![
            PrereqDef {
                id: "scripthook-v",
                name: "Script Hook V",
                description_ar: "المشغّل الأساسي لمودات GTA V في طور القصة",
                description_en: "Core script loader for GTA V Story Mode mods",
                official_url: "https://www.dev-c.com/gtav/scripthookv/",
                drop_hint_ar: Some("حمّل ملف الـ ZIP الرسمي ثم اسحبه هنا وسيثبته EzzFrame تلقائياً"),
                drop_hint_en: Some("Download the official ZIP and drop it here — EzzFrame installs it cleanly"),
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
                    install_target: InstallTarget::GameRoot,
                    unwrap_single_root: false,
                },
                detect_fn: detect_gtav_shvdn,
            },
            PrereqDef {
                id: "lemonui-gtav",
                name: "LemonUI (SHVDN3)",
                description_ar: "مكتبة قوائم أساسية تعتمد عليها أغلب سكربتات مجلد scripts/ — تُثبّت بضغطة زر من GitHub",
                description_en: "Core menu library required by most ScriptHookVDotNet scripts — 1-click install from GitHub",
                official_url: "https://github.com/LemonUIbyLemon/LemonUI/releases",
                drop_hint_ar: None,
                drop_hint_en: None,
                spec: PrereqDownloadSpec::GitHubZip {
                    repo: "LemonUIbyLemon/LemonUI",
                    asset_match: AssetMatcher::ExactOrFallback("LemonUI.zip", "LemonUI.zip"),
                    extract_only_file: Some("LemonUI.SHVDN3.dll"),
                    create_subdirs: &[],
                    install_target: InstallTarget::GameSubdir("scripts"),
                    unwrap_single_root: false,
                },
                detect_fn: detect_lemonui_gtav,
            },
            PrereqDef {
                id: "gtav-heapadjuster",
                name: "HeapAdjuster (GTA V)",
                description_ar: "يرفع حد الذاكرة لمنع كراش GTA V عند تثبيت سيارات ومودات كثيرة",
                description_en: "Raises GTA V heap memory limit to prevent crashes with heavy mod setups",
                official_url: "https://www.gta5-mods.com/tools/heapadjuster",
                drop_hint_ar: Some("حمّل HeapAdjuster من GTA5-Mods واسحبه هنا — سيثبته EzzFrame تلقائياً بجانب اللعبة"),
                drop_hint_en: Some("Download HeapAdjuster from GTA5-Mods and drop it here — EzzFrame installs the .asi automatically"),
                spec: PrereqDownloadSpec::ManualDrop,
                detect_fn: detect_gtav_heapadjuster,
            },
            PrereqDef {
                id: "gtav-packfile-limit",
                name: "Packfile Limit Adjuster (GTA V)",
                description_ar: "يرفع حد ملفات .rpf لمنع خطأ ERR_FIL_PACK_1 عند إضافة مودات السيارات والخرائط",
                description_en: "Raises the .rpf archive limit to prevent ERR_FIL_PACK_1 crashes with add-on mods",
                official_url: "https://www.gta5-mods.com/tools/packfile-limit-adjuster",
                drop_hint_ar: Some("حمّل Packfile Limit Adjuster من GTA5-Mods واسحبه هنا ليثبته EzzFrame تلقائياً"),
                drop_hint_en: Some("Download Packfile Limit Adjuster from GTA5-Mods and drop it here for automatic installation"),
                spec: PrereqDownloadSpec::ManualDrop,
                detect_fn: detect_gtav_packfile_limit,
            },
            PrereqDef {
                id: "gtav-gameconfig",
                name: "Gameconfig (GTA V)",
                description_ar: "تعديل ملف gameconfig.xml لمنع كراش GTA V عند إضافة عدد كبير من السيارات والمودات (يُطبّق عبر OpenIV داخل mods/update/update.rpf)",
                description_en: "Custom gameconfig.xml to prevent crashes with heavy add-on vehicle/map setups (applied via OpenIV into mods/update/update.rpf)",
                official_url: "https://www.gta5-mods.com/misc/gta-5-gameconfig-300-cars",
                drop_hint_ar: Some("حمّل Gameconfig المناسب لإصدار لعبتك من GTA5-Mods وثبّته عبر OpenIV داخل mods/update/update.rpf"),
                drop_hint_en: Some("Download the Gameconfig matching your GTA V build from GTA5-Mods and install it via OpenIV into mods/update/update.rpf"),
                spec: PrereqDownloadSpec::ManualDrop,
                detect_fn: detect_gtav_gameconfig,
            },
        ],
        ProfileKind::RockstarAsi { x64 } => {
            let mut list = vec![PrereqDef {
                id: if x64 {
                    "ultimate-asi-loader-x64"
                } else {
                    "ultimate-asi-loader-x86"
                },
                name: if x64 {
                    "Ultimate ASI Loader (x64)"
                } else {
                    "Ultimate ASI Loader (x86)"
                },
                description_ar: "مشغّل ملفات .asi الأساسي — مفتوح المصدر ويُثبّت بضغطة زر من GitHub",
                description_en: "Core .asi plugin loader — open-source, 1-click install from GitHub",
                official_url: "https://github.com/ThirteenAG/Ultimate-ASI-Loader/releases",
                drop_hint_ar: None,
                drop_hint_en: None,
                spec: PrereqDownloadSpec::GitHubZip {
                    repo: "ThirteenAG/Ultimate-ASI-Loader",
                    asset_match: if x64 {
                        AssetMatcher::ExactOrFallback(
                            "Ultimate-ASI-Loader-NoPDB_x64.zip",
                            "Ultimate-ASI-Loader_x64.zip",
                        )
                    } else {
                        AssetMatcher::ExactOrFallback(
                            "Ultimate-ASI-Loader-NoPDB.zip",
                            "Ultimate-ASI-Loader.zip",
                        )
                    },
                    extract_only_file: Some("dinput8.dll"),
                    create_subdirs: &["scripts"],
                    install_target: InstallTarget::ExeDir,
                    unwrap_single_root: false,
                },
                detect_fn: detect_asi_loader_exe,
            }];
            if profile_id == "gta4" {
                list.push(PrereqDef {
                    id: "gta4-fusionfix",
                    name: "FusionFix (GTA IV)",
                    description_ar: "الحزمة الأساسية لإصلاح مشاكل الرسوم والظلال والتوافق ومودات مجلد update/ في GTA IV — تُثبّت بضغطة زر",
                    description_en: "Essential visual/bug fix & mod base for GTA IV (update/ + shaders) — 1-click install from GitHub",
                    official_url: "https://github.com/ThirteenAG/GTAIV.EFLC.FusionFix/releases",
                    drop_hint_ar: None,
                    drop_hint_en: None,
                    spec: PrereqDownloadSpec::GitHubZip {
                        repo: "ThirteenAG/GTAIV.EFLC.FusionFix",
                        asset_match: AssetMatcher::ExactOrFallback(
                            "GTAIV.EFLC.FusionFix.zip",
                            "GTAIV.EFLC.FusionFix.zip",
                        ),
                        extract_only_file: None,
                        create_subdirs: &[],
                        install_target: InstallTarget::GameRoot,
                        unwrap_single_root: false,
                    },
                    detect_fn: detect_gta4_fusionfix,
                });
            }
            if profile_id == "gtasa" {
                list.push(PrereqDef {
                    id: "gtasa-cleo5",
                    name: "CLEO 5 (GTA: San Andreas)",
                    description_ar: "المشغّل الأساسي لمودات سكربتات .cs داخل مجلد cleo/ في GTA: San Andreas — يُثبّت بضغطة زر",
                    description_en: "Core .cs script loader (cleo/) for GTA: San Andreas — 1-click install from GitHub",
                    official_url: "https://github.com/cleolibrary/CLEO5/releases",
                    drop_hint_ar: None,
                    drop_hint_en: None,
                    spec: PrereqDownloadSpec::GitHubZip {
                        repo: "cleolibrary/CLEO5",
                        asset_match: AssetMatcher::PrefixAndNotContains("SA.CLEO-v", "+"),
                        extract_only_file: None,
                        create_subdirs: &["cleo"],
                        install_target: InstallTarget::GameRoot,
                        unwrap_single_root: false,
                    },
                    detect_fn: detect_gtasa_cleo5,
                });
            }
            if matches!(profile_id, "gtasa" | "gtavc") {
                list.push(PrereqDef {
                    id: "gta-modloader",
                    name: "ModLoader (GTA Classic)",
                    description_ar: "مشغّل مودات مجلد modloader/ للسيارات والشخصيات والخرائط بدون تعديل الملفات الأصلية — يُثبّت بضغطة زر",
                    description_en: "Non-destructive modloader/ folder plugin for cars, skins & assets — 1-click install from GitHub",
                    official_url: "https://github.com/thelink2012/modloader/releases",
                    drop_hint_ar: None,
                    drop_hint_en: None,
                    spec: PrereqDownloadSpec::GitHubZip {
                        repo: "thelink2012/modloader",
                        asset_match: AssetMatcher::ExactOrFallback("modloader.zip", "modloader.zip"),
                        extract_only_file: None,
                        create_subdirs: &["modloader"],
                        install_target: InstallTarget::GameRoot,
                        unwrap_single_root: false,
                    },
                    detect_fn: detect_gta_modloader,
                });
            }
            list
        }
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
                    install_target: InstallTarget::GameRoot,
                    unwrap_single_root: false,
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
                    install_target: InstallTarget::GameRoot,
                    unwrap_single_root: false,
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
                    install_target: InstallTarget::GameRoot,
                    unwrap_single_root: false,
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
                    install_target: InstallTarget::GameRoot,
                    unwrap_single_root: false,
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
                    install_target: InstallTarget::GameRoot,
                    unwrap_single_root: false,
                },
                detect_fn: detect_cp_tweakxl,
            },
            PrereqDef {
                id: "codeware",
                name: "Codeware",
                description_ar: "مكتبة أساسية يعتمد عليها أغلب مودات السكربتات والملابس — تُثبّت بضغطة زر من GitHub",
                description_en: "Core scripting & UI library required by most Cyberpunk 2077 mods — 1-click install from GitHub",
                official_url: "https://github.com/psiberx/cp2077-codeware/releases",
                drop_hint_ar: None,
                drop_hint_en: None,
                spec: PrereqDownloadSpec::GitHubZip {
                    repo: "psiberx/cp2077-codeware",
                    asset_match: AssetMatcher::PrefixAndNotContains("Codeware-", "pdb"),
                    extract_only_file: None,
                    create_subdirs: &[],
                    install_target: InstallTarget::GameRoot,
                    unwrap_single_root: false,
                },
                detect_fn: detect_cp_codeware,
            },
            PrereqDef {
                id: "cp-mod-settings",
                name: "Mod Settings",
                description_ar: "يضيف قائمة إعدادات داخل اللعبة لمودات redscript — يُثبّت بضغطة زر من GitHub",
                description_en: "In-game settings menu required by redscript mods — 1-click install from GitHub",
                official_url: "https://github.com/jackhumbert/mod_settings/releases",
                drop_hint_ar: None,
                drop_hint_en: None,
                spec: PrereqDownloadSpec::GitHubZip {
                    repo: "jackhumbert/mod_settings",
                    asset_match: AssetMatcher::PrefixAndNotContains("mod_settings_", "pdb"),
                    extract_only_file: None,
                    create_subdirs: &[],
                    install_target: InstallTarget::GameRoot,
                    unwrap_single_root: false,
                },
                detect_fn: detect_cp_mod_settings,
            },
            PrereqDef {
                id: "cp-input-loader",
                name: "Input Loader",
                description_ar: "مطلوب للمودات التي تضيف أزرار تحكم واختصارات جديدة — يُثبّت بضغطة زر من GitHub",
                description_en: "Required by Cyberpunk 2077 mods that register custom keybinds — 1-click install from GitHub",
                official_url: "https://github.com/jackhumbert/cyberpunk2077-input-loader/releases",
                drop_hint_ar: None,
                drop_hint_en: None,
                spec: PrereqDownloadSpec::GitHubZip {
                    repo: "jackhumbert/cyberpunk2077-input-loader",
                    asset_match: AssetMatcher::PrefixAndNotContains("input_loader_", "pdb"),
                    extract_only_file: None,
                    create_subdirs: &[],
                    install_target: InstallTarget::GameRoot,
                    unwrap_single_root: false,
                },
                detect_fn: detect_cp_input_loader,
            },
            PrereqDef {
                id: "cp-native-settings-ui",
                name: "Native Settings UI",
                description_ar: "واجهة إعدادات لمودات CET داخل قائمة اللعبة الأصلية",
                description_en: "In-game settings UI for Cyber Engine Tweaks (CET) mods",
                official_url: "https://www.nexusmods.com/cyberpunk2077/mods/3518",
                drop_hint_ar: Some("حمّل Native Settings UI من Nexus Mods واسحبه هنا ليثبته EzzFrame داخل مجلد CET تلقائياً"),
                drop_hint_en: Some("Download Native Settings UI from Nexus Mods and drop it here — EzzFrame installs it into CET automatically"),
                spec: PrereqDownloadSpec::ManualDrop,
                detect_fn: detect_cp_native_settings,
            },
        ],
        ProfileKind::Bethesda(bg) => match bg {
            BethesdaGame::SkyrimSe => vec![
                PrereqDef {
                    id: "skse64",
                    name: "SKSE64 (Skyrim Script Extender)",
                    description_ar: "مطلوب لأغلب مودات السكربتات والقوائم في Skyrim Special / Anniversary Edition",
                    description_en: "Required by most script and UI mods in Skyrim Special / Anniversary Edition",
                    official_url: "https://skse.silverlock.org/",
                    drop_hint_ar: Some("حمّل ملف الـ 7z المطابق لإصدار لعبتك من الموقع الرسمي واسحبه هنا — سيثبته EzzFrame تلقائياً"),
                    drop_hint_en: Some("Download the 7z matching your Skyrim version from skse.silverlock.org and drop it here"),
                    spec: PrereqDownloadSpec::ManualDrop,
                    detect_fn: detect_skse64,
                },
                PrereqDef {
                    id: "address-library-skse",
                    name: "Address Library for SKSE Plugins",
                    description_ar: "مكتبة أساسية مطلوبة لتشغيل أغلب إضافات SKSE (.dll) عبر تحديثات اللعبة",
                    description_en: "Essential version-independent library required by almost all SKSE .dll plugins",
                    official_url: "https://www.nexusmods.com/skyrimspecialedition/mods/32444",
                    drop_hint_ar: Some("حمّل نسخة All in One المطابقة لإصدار لعبتك (SE/AE) من Nexus Mods واسحبها هنا"),
                    drop_hint_en: Some("Download the All in One archive matching your Skyrim build (SE/AE) from Nexus Mods and drop it here"),
                    spec: PrereqDownloadSpec::ManualDrop,
                    detect_fn: detect_address_lib_skse,
                },
                PrereqDef {
                    id: "skyui-se",
                    name: "SkyUI (MCM)",
                    description_ar: "يضيف قائمة إعدادات المودات (MCM) المطلوبة لأغلب مودات Skyrim SE",
                    description_en: "Adds the Mod Configuration Menu (MCM) required by most Skyrim SE mods",
                    official_url: "https://www.nexusmods.com/skyrimspecialedition/mods/12604",
                    drop_hint_ar: Some("حمّل SkyUI من Nexus Mods واسحبه هنا لتثبيته داخل مجلد Data/ تلقائياً"),
                    drop_hint_en: Some("Download SkyUI from Nexus Mods and drop it here to install cleanly into Data/"),
                    spec: PrereqDownloadSpec::ManualDrop,
                    detect_fn: detect_skyui_se,
                },
            ],
            BethesdaGame::Fallout4 => vec![
                PrereqDef {
                    id: "f4se",
                    name: "F4SE (Fallout 4 Script Extender)",
                    description_ar: "مطلوب لمودات السكربتات والإضافات المتقدمة في Fallout 4",
                    description_en: "Required by script-based and advanced mods in Fallout 4",
                    official_url: "https://f4se.silverlock.org/",
                    drop_hint_ar: Some("حمّل ملف الـ 7z المطابق لإصدار لعبتك من الموقع الرسمي واسحبه هنا — سيثبته EzzFrame تلقائياً"),
                    drop_hint_en: Some("Download the 7z matching your Fallout 4 version from f4se.silverlock.org and drop it here"),
                    spec: PrereqDownloadSpec::ManualDrop,
                    detect_fn: detect_f4se,
                },
                PrereqDef {
                    id: "address-library-f4se",
                    name: "Address Library for F4SE Plugins",
                    description_ar: "مكتبة أساسية مطلوبة لتشغيل أغلب إضافات F4SE (.dll) في Fallout 4",
                    description_en: "Required library for nearly all F4SE .dll plugin mods in Fallout 4",
                    official_url: "https://www.nexusmods.com/fallout4/mods/47327",
                    drop_hint_ar: Some("حمّل Address Library المطابق لإصدار Fallout 4 من Nexus Mods واسحبه هنا"),
                    drop_hint_en: Some("Download Address Library matching your Fallout 4 version from Nexus Mods and drop it here"),
                    spec: PrereqDownloadSpec::ManualDrop,
                    detect_fn: detect_address_lib_f4se,
                },
                PrereqDef {
                    id: "mcm-fo4",
                    name: "Mod Configuration Menu (MCM)",
                    description_ar: "قائمة إعدادات داخل اللعبة تعتمد عليها أغلب مودات Fallout 4",
                    description_en: "Standard in-game settings menu required by most Fallout 4 mods",
                    official_url: "https://www.nexusmods.com/fallout4/mods/21497",
                    drop_hint_ar: Some("حمّل MCM من Nexus Mods واسحبه هنا لتثبيته داخل مجلد Data/ تلقائياً"),
                    drop_hint_en: Some("Download MCM from Nexus Mods and drop it here to install into Data/"),
                    spec: PrereqDownloadSpec::ManualDrop,
                    detect_fn: detect_mcm_fo4,
                },
            ],
            BethesdaGame::Starfield => vec![
                PrereqDef {
                    id: "sfse",
                    name: "SFSE (Starfield Script Extender)",
                    description_ar: "مطلوب لمودات السكربتات والإضافات المتقدمة في Starfield",
                    description_en: "Required by script-based and plugin mods in Starfield",
                    official_url: "https://sfse.silverlock.org/",
                    drop_hint_ar: Some("حمّل ملف الـ 7z المطابق لإصدار لعبتك من الموقع الرسمي واسحبه هنا — سيثبته EzzFrame تلقائياً"),
                    drop_hint_en: Some("Download the 7z matching your Starfield version from sfse.silverlock.org and drop it here"),
                    spec: PrereqDownloadSpec::ManualDrop,
                    detect_fn: detect_sfse,
                },
                PrereqDef {
                    id: "address-library-sfse",
                    name: "Address Library for SFSE Plugins",
                    description_ar: "مكتبة أساسية مطلوبة لتشغيل إضافات SFSE (.dll) عبر تحديثات Starfield",
                    description_en: "Required database for SFSE .dll plugins across Starfield updates",
                    official_url: "https://www.nexusmods.com/starfield/mods/3256",
                    drop_hint_ar: Some("حمّل Address Library for SFSE Plugins من Nexus Mods واسحبه هنا"),
                    drop_hint_en: Some("Download Address Library for SFSE Plugins from Nexus Mods and drop it here"),
                    spec: PrereqDownloadSpec::ManualDrop,
                    detect_fn: detect_address_lib_sfse,
                },
            ],
            BethesdaGame::FalloutNv => vec![
                PrereqDef {
                    id: "xnvse",
                    name: "xNVSE (New Vegas Script Extender)",
                    description_ar: "مشغّل السكربتات الأساسي لـ Fallout: New Vegas — مفتوح المصدر ويُثبّت بضغطة زر",
                    description_en: "Core script extender for Fallout: New Vegas — open-source, 1-click install from GitHub",
                    official_url: "https://github.com/xNVSE/NVSE/releases",
                    drop_hint_ar: None,
                    drop_hint_en: None,
                    spec: PrereqDownloadSpec::GitHubZip {
                        repo: "xNVSE/NVSE",
                        asset_match: AssetMatcher::PrefixAndNotContains("nvse_", "pdb"),
                        extract_only_file: None,
                        create_subdirs: &["Data/NVSE/Plugins"],
                        install_target: InstallTarget::GameRoot,
                        unwrap_single_root: true,
                    },
                    detect_fn: detect_xnvse,
                },
                PrereqDef {
                    id: "johnnyguitar-nvse",
                    name: "JohnnyGuitar NVSE",
                    description_ar: "مكتبة NVSE أساسية تعتمد عليها أغلب مودات New Vegas الحديثة — تُثبّت بضغطة زر من GitHub",
                    description_en: "Core NVSE plugin required by most modern New Vegas mods — 1-click install from GitHub",
                    official_url: "https://github.com/carxt/JohnnyGuitarNVSE/releases",
                    drop_hint_ar: None,
                    drop_hint_en: None,
                    spec: PrereqDownloadSpec::GitHubZip {
                        repo: "carxt/JohnnyGuitarNVSE",
                        asset_match: AssetMatcher::PrefixAndNotContains("JohnnyGuitarNVSE-", "pdb"),
                        extract_only_file: None,
                        create_subdirs: &[],
                        install_target: InstallTarget::GameSubdir("Data"),
                        unwrap_single_root: false,
                    },
                    detect_fn: detect_johnnyguitar_nvse,
                },
                PrereqDef {
                    id: "jip-ln-nvse",
                    name: "JIP LN NVSE Plugin",
                    description_ar: "أهم مكتبة توسعة لـ xNVSE مطلوبة لأغلب مودات Fallout: New Vegas",
                    description_en: "Essential xNVSE plugin extension required by almost all New Vegas mods",
                    official_url: "https://www.nexusmods.com/newvegas/mods/58277",
                    drop_hint_ar: Some("حمّل JIP LN NVSE Plugin من Nexus Mods واسحبه هنا ليثبته EzzFrame داخل Data/NVSE/Plugins/"),
                    drop_hint_en: Some("Download JIP LN NVSE Plugin from Nexus Mods and drop it here — EzzFrame installs it into Data/NVSE/Plugins/"),
                    spec: PrereqDownloadSpec::ManualDrop,
                    detect_fn: detect_jip_ln_nvse,
                },
                PrereqDef {
                    id: "mcm-fnv",
                    name: "The Mod Configuration Menu (MCM)",
                    description_ar: "قائمة إعدادات المودات الأساسية داخل Fallout: New Vegas",
                    description_en: "In-game Mod Configuration Menu required by many New Vegas mods",
                    official_url: "https://www.nexusmods.com/newvegas/mods/42507",
                    drop_hint_ar: Some("حمّل MCM من Nexus Mods واسحبه هنا لتثبيته داخل مجلد Data/ تلقائياً"),
                    drop_hint_en: Some("Download MCM from Nexus Mods and drop it here to install into Data/"),
                    spec: PrereqDownloadSpec::ManualDrop,
                    detect_fn: detect_mcm_fnv,
                },
            ],
            BethesdaGame::Fallout76 => vec![PrereqDef {
                id: "fo76-quickconfig",
                name: "Fallout 76 Quick Configuration",
                description_ar: "يدير ملف Fallout76Custom.ini وترتيب المودات تلقائياً في Fallout 76 — يُثبّت بضغطة زر من GitHub",
                description_en: "Manages Fallout76Custom.ini and mod load order for Fallout 76 — 1-click install from GitHub",
                official_url: "https://github.com/FelisDiligens/Fallout76-QuickConfiguration/releases",
                drop_hint_ar: None,
                drop_hint_en: None,
                spec: PrereqDownloadSpec::GitHubZip {
                    repo: "FelisDiligens/Fallout76-QuickConfiguration",
                    asset_match: AssetMatcher::PrefixAndNotContains("v", "Setup"),
                    extract_only_file: None,
                    create_subdirs: &[],
                    install_target: InstallTarget::GameSubdir("QuickConfiguration"),
                    unwrap_single_root: true,
                },
                detect_fn: detect_fo76_quickconfig,
            }],
        },
        ProfileKind::ReEngine(asset_name) => {
            let is_auto_unknown = asset_name.eq_ignore_ascii_case("REFramework.zip");
            vec![
                PrereqDef {
                    id: "reframework",
                    name: "REFramework",
                    description_ar: if is_auto_unknown {
                        "المشغّل المفتوح المصدر لمودات السكربتات (.lua) والـ Loose File Loader — حمّل ملف لعبتك من GitHub واسحبه هنا"
                    } else {
                        "المشغّل المفتوح المصدر لمودات السكربتات (.lua) والـ Loose File Loader — يُثبّت بضغطة زر من GitHub"
                    },
                    description_en: if is_auto_unknown {
                        "Open-source loader for .lua script mods & Loose File Loader — download your game's ZIP from GitHub and drop it here"
                    } else {
                        "Open-source loader for .lua script mods, plugins & Loose File Loader — 1-click install from GitHub"
                    },
                    official_url: "https://github.com/praydog/REFramework/releases",
                    drop_hint_ar: if is_auto_unknown {
                        Some("اختر ملف ZIP المطابق للعبتك من صفحة REFramework على GitHub واسحبه هنا ليقوم EzzFrame بتثبيت dinput8.dll تلقائياً")
                    } else {
                        None
                    },
                    drop_hint_en: if is_auto_unknown {
                        Some("Download the ZIP matching your specific RE Engine game from REFramework GitHub releases and drop it here")
                    } else {
                        None
                    },
                    spec: if is_auto_unknown {
                        PrereqDownloadSpec::ManualDrop
                    } else {
                        PrereqDownloadSpec::GitHubZip {
                            repo: "praydog/REFramework",
                            asset_match: AssetMatcher::ExactOrFallback(asset_name, asset_name),
                            extract_only_file: Some("dinput8.dll"),
                            create_subdirs: &["reframework/autorun"],
                            install_target: InstallTarget::GameRoot,
                            unwrap_single_root: false,
                        }
                    },
                    detect_fn: detect_reframework,
                },
                PrereqDef {
                    id: "fluffy-mod-manager",
                    name: "Fluffy Mod Manager",
                    description_ar: "مدير المودات الرسمي لمودات الملابس والشخصيات والملفات (modinfo.ini / natives) — يُثبّت مرة واحدة ويعمل مع جميع ألعاب RE Engine",
                    description_en: "Standard mod manager for outfit, skin, character & asset packs (modinfo.ini / natives) — installed once and shared across all RE Engine games",
                    official_url: "https://www.fluffyquack.com/",
                    drop_hint_ar: Some("حمّل Fluffy Mod Manager (.zip) من الموقع الرسمي أو Nexus Mods ثم اسحبه هنا — سيتعرف عليه EzzFrame ويثبّته تلقائياً ويُظهر زر تشغيله"),
                    drop_hint_en: Some("Download Fluffy Mod Manager (.zip) from the official site or Nexus Mods and drop it here — EzzFrame installs it automatically and lets you launch it directly"),
                    spec: PrereqDownloadSpec::ManualDrop,
                    detect_fn: detect_fluffy_mm,
                },
            ]
        }
        ProfileKind::UnrealEngine | ProfileKind::UnrealEngineOnline => {
            let mut list = vec![PrereqDef {
                id: "ue4ss",
                name: "UE4SS (اختياري لمودات السكربتات)",
                description_ar: "مطلوب فقط لمودات Lua و Blueprint — مودات .pak العادية تعمل بدونه. يُثبّت بضغطة زر في مجلد Win64",
                description_en: "Optional: only needed for Lua / Blueprint mods (standard .pak mods need nothing). 1-click install into Win64",
                official_url: "https://github.com/UE4SS-RE/RE-UE4SS/releases",
                drop_hint_ar: None,
                drop_hint_en: None,
                spec: PrereqDownloadSpec::GitHubZip {
                    repo: "UE4SS-RE/RE-UE4SS",
                    asset_match: AssetMatcher::PrefixAndNotContains("UE4SS_v", "zDEV"),
                    extract_only_file: None,
                    create_subdirs: &["ue4ss/Mods"],
                    install_target: InstallTarget::ExeDir,
                    unwrap_single_root: true,
                },
                detect_fn: detect_ue4ss,
            }];
            if profile_id == "persona3reload" {
                list.push(PrereqDef {
                    id: "reloaded-ii",
                    name: "Reloaded-II Mod Loader",
                    description_ar: "مشغّل مودات Persona 3 Reload الرئيسي — أغلب مودات اللعبة تعتمد عليه ويُثبّت بضغطة زر",
                    description_en: "Primary mod loader for Persona 3 Reload — most P3R mods require Reloaded-II (1-click install)",
                    official_url: "https://github.com/Reloaded-Project/Reloaded-II/releases",
                    drop_hint_ar: None,
                    drop_hint_en: None,
                    spec: PrereqDownloadSpec::GitHubZip {
                        repo: "Reloaded-Project/Reloaded-II",
                        asset_match: AssetMatcher::ExactOrFallback("Release.zip", "Release.zip"),
                        extract_only_file: None,
                        create_subdirs: &["Mods"],
                        install_target: InstallTarget::GameSubdir("Reloaded-II"),
                        unwrap_single_root: true,
                    },
                    detect_fn: detect_reloaded2,
                });
            }
            if profile_id == "palworld" {
                list.push(PrereqDef {
                    id: "palworld-palschema",
                    name: "PalSchema (Palworld Framework)",
                    description_ar: "مكتبة أساسية تعمل مع UE4SS ومطلوبة لأغلب مودات البيانات والعناصر في Palworld — تُثبّت بضغطة زر",
                    description_en: "Core UE4SS framework required by modern Palworld data & item mods — 1-click install from GitHub",
                    official_url: "https://github.com/Okaetsu/PalSchema/releases",
                    drop_hint_ar: None,
                    drop_hint_en: None,
                    spec: PrereqDownloadSpec::GitHubZip {
                        repo: "Okaetsu/PalSchema",
                        asset_match: AssetMatcher::PrefixAndNotContains("PalSchema_", "Dev"),
                        extract_only_file: None,
                        create_subdirs: &[],
                        install_target: InstallTarget::ExeSubdir("ue4ss/Mods"),
                        unwrap_single_root: false,
                    },
                    detect_fn: detect_palworld_palschema,
                });
            }
            if profile_id == "satisfactory" {
                list.push(PrereqDef {
                    id: "satisfactory-smm",
                    name: "Satisfactory Mod Manager (SMM / SML)",
                    description_ar: "مدير ومشغّل المودات الرسمي لـ Satisfactory (يثبّت SML ويدير كل مودات ficsit.app)",
                    description_en: "Official Satisfactory Mod Manager & SML installer required by ficsit.app mods",
                    official_url: "https://github.com/satisfactorymodding/SatisfactoryModManager/releases",
                    drop_hint_ar: Some("حمّل وثبّت SatisfactoryModManager-Setup.exe من GitHub لتثبيت SML ومودات Satisfactory"),
                    drop_hint_en: Some("Download and run SatisfactoryModManager-Setup.exe from GitHub to install SML and manage Satisfactory mods"),
                    spec: PrereqDownloadSpec::ManualDrop,
                    detect_fn: detect_satisfactory_smm,
                });
            }
            if profile_id == "oblivionremastered" {
                list.push(PrereqDef {
                    id: "obse64",
                    name: "OBSE64 (Oblivion Remastered Script Extender)",
                    description_ar: "موسّع السكربتات الرسمي لـ Oblivion Remastered — مطلوب لمودات الـ plugins المتقدمة (شغّل عبر obse64_loader.exe)",
                    description_en: "Official Script Extender for Oblivion Remastered — required by native plugin mods (launch via obse64_loader.exe)",
                    official_url: "https://www.nexusmods.com/oblivionremastered/mods/282",
                    drop_hint_ar: Some("حمّل OBSE64 من Nexus Mods واسحب ملفه هنا لتثبيته في مجلد Win64"),
                    drop_hint_en: Some("Download OBSE64 from Nexus Mods and drop the archive here to install into Win64"),
                    spec: PrereqDownloadSpec::ManualDrop,
                    detect_fn: detect_obse64,
                });
            }
            list
        }
        ProfileKind::UnityBepInEx => {
            let mut list = vec![
                PrereqDef {
                    id: "bepinex5",
                    name: "BepInEx 5 (x64 Mono)",
                    description_ar: "مشغّل مودات ألعاب Unity (Mono) القياسي — مفتوح المصدر ويُثبّت بضغطة زر",
                    description_en: "Standard Unity (Mono) plugin loader — open-source, 1-click install from GitHub",
                    official_url: "https://github.com/BepInEx/BepInEx/releases",
                    drop_hint_ar: None,
                    drop_hint_en: None,
                    spec: PrereqDownloadSpec::GitHubZip {
                        repo: "BepInEx/BepInEx",
                        asset_match: AssetMatcher::PrefixAndNotContains("BepInEx_win_x64_", ""),
                        extract_only_file: None,
                        create_subdirs: &["BepInEx/plugins"],
                        install_target: InstallTarget::GameRoot,
                        unwrap_single_root: false,
                    },
                    detect_fn: detect_bepinex5,
                },
                PrereqDef {
                    id: "bepinex6-il2cpp",
                    name: "BepInEx 6 (IL2CPP x64)",
                    description_ar: "لألعاب Unity الحديثة المبنية على IL2CPP (لا يعمل معها BepInEx 5) — يُثبّت بضغطة زر من GitHub",
                    description_en: "For modern IL2CPP Unity games where BepInEx 5 does not work — 1-click install from GitHub",
                    official_url: "https://github.com/BepInEx/BepInEx/releases",
                    drop_hint_ar: None,
                    drop_hint_en: None,
                    spec: PrereqDownloadSpec::GitHubZip {
                        repo: "BepInEx/BepInEx",
                        asset_match: AssetMatcher::PrefixAndNotContains("BepInEx-Unity.IL2CPP-win-x64-", "pdb"),
                        extract_only_file: None,
                        create_subdirs: &["BepInEx/plugins"],
                        install_target: InstallTarget::GameRoot,
                        unwrap_single_root: false,
                    },
                    detect_fn: detect_bepinex6_il2cpp,
                },
                PrereqDef {
                    id: "bepinex-config-manager",
                    name: "BepInEx Configuration Manager",
                    description_ar: "قائمة إعدادات (زر F1 داخل اللعبة) لتعديل خيارات جميع إضافات BepInEx — تُثبّت بضغطة زر من GitHub",
                    description_en: "In-game F1 settings overlay for configuring BepInEx plugins — 1-click install from GitHub",
                    official_url: "https://github.com/BepInEx/BepInEx.ConfigurationManager/releases",
                    drop_hint_ar: None,
                    drop_hint_en: None,
                    spec: PrereqDownloadSpec::GitHubZip {
                        repo: "BepInEx/BepInEx.ConfigurationManager",
                        asset_match: AssetMatcher::PrefixAndNotContains(
                            "BepInEx.ConfigurationManager_BepInEx5_",
                            "IL2CPP",
                        ),
                        extract_only_file: None,
                        create_subdirs: &[],
                        install_target: InstallTarget::GameRoot,
                        unwrap_single_root: false,
                    },
                    detect_fn: detect_bepinex_config_manager,
                },
            ];
            if profile_id == "sonsoftheforest" {
                list.push(PrereqDef {
                    id: "redloader",
                    name: "RedLoader (Sons Of The Forest)",
                    description_ar: "المشغّل الرئيسي الأكثر انتشاراً لمودات Sons Of The Forest — يُثبّت بضغطة زر من GitHub",
                    description_en: "Primary mod loader used by most modern Sons Of The Forest mods — 1-click install from GitHub",
                    official_url: "https://github.com/ToniMacaroni/RedLoader/releases",
                    drop_hint_ar: None,
                    drop_hint_en: None,
                    spec: PrereqDownloadSpec::GitHubZip {
                        repo: "ToniMacaroni/RedLoader",
                        asset_match: AssetMatcher::ExactOrFallback("Redloader.zip", "Redloader.zip"),
                        extract_only_file: None,
                        create_subdirs: &["Mods"],
                        install_target: InstallTarget::GameRoot,
                        unwrap_single_root: false,
                    },
                    detect_fn: detect_redloader,
                });
            }
            if matches!(
                profile_id,
                "thelongdark" | "schedule1" | "houseflipper2" | "supermarketsimulator" | "sonsoftheforest" | "vrising"
            ) {
                list.push(PrereqDef {
                    id: "melonloader",
                    name: "MelonLoader (x64)",
                    description_ar: "مشغّل مودات مجلد Mods/ لألعاب Unity التي تعتمد على MelonLoader — يُثبّت بضغطة زر من GitHub",
                    description_en: "Unity Mods/ loader required by MelonLoader-based mods — 1-click install from GitHub",
                    official_url: "https://github.com/LavaGang/MelonLoader/releases",
                    drop_hint_ar: None,
                    drop_hint_en: None,
                    spec: PrereqDownloadSpec::GitHubZip {
                        repo: "LavaGang/MelonLoader",
                        asset_match: AssetMatcher::ExactOrFallback("MelonLoader.x64.zip", "MelonLoader.x64.zip"),
                        extract_only_file: None,
                        create_subdirs: &["Mods"],
                        install_target: InstallTarget::GameRoot,
                        unwrap_single_root: false,
                    },
                    detect_fn: detect_melonloader,
                });
            }
            if profile_id == "subnautica" {
                list.push(PrereqDef {
                    id: "subnautica-nautilus",
                    name: "Nautilus (Subnautica Library)",
                    description_ar: "المكتبة الأساسية الحديثة المطلوبة لأغلب مودات Subnautica — تُثبّت بضغطة زر من GitHub",
                    description_en: "Core modding library required by nearly all modern Subnautica mods — 1-click install from GitHub",
                    official_url: "https://github.com/SubnauticaModding/Nautilus/releases",
                    drop_hint_ar: None,
                    drop_hint_en: None,
                    spec: PrereqDownloadSpec::GitHubZip {
                        repo: "SubnauticaModding/Nautilus",
                        asset_match: AssetMatcher::PrefixAndNotContains("Nautilus_SN.STABLE_", "pdb"),
                        extract_only_file: None,
                        create_subdirs: &[],
                        install_target: InstallTarget::GameSubdir("BepInEx"),
                        unwrap_single_root: false,
                    },
                    detect_fn: detect_subnautica_nautilus,
                });
            }
            if profile_id == "valheim" {
                list.push(PrereqDef {
                    id: "valheim-jotunn",
                    name: "Jötunn (Valheim Library)",
                    description_ar: "المكتبة الأساسية المطلوبة لأغلب مودات العناصر والبناء في Valheim — تُثبّت بضغطة زر من GitHub",
                    description_en: "Core library required by most Valheim item & building mods — 1-click install from GitHub",
                    official_url: "https://github.com/Valheim-Modding/Jotunn/releases",
                    drop_hint_ar: None,
                    drop_hint_en: None,
                    spec: PrereqDownloadSpec::GitHubZip {
                        repo: "Valheim-Modding/Jotunn",
                        asset_match: AssetMatcher::ExactOrFallback("Jotunn.dll", "Jotunn.dll"),
                        extract_only_file: None,
                        create_subdirs: &[],
                        install_target: InstallTarget::GameSubdir("BepInEx/plugins/Jotunn"),
                        unwrap_single_root: false,
                    },
                    detect_fn: detect_valheim_jotunn,
                });
            }
            if profile_id == "hollowknight" {
                list.push(PrereqDef {
                    id: "hollowknight-lumafly",
                    name: "Lumafly (Hollow Knight Mod Manager)",
                    description_ar: "المثبّت الرسمي لـ Modding API ومودات Hollow Knight — يُثبّت بضغطة زر من GitHub",
                    description_en: "Official Hollow Knight Modding API installer & mod manager — 1-click install from GitHub",
                    official_url: "https://github.com/TheMulhima/Lumafly/releases",
                    drop_hint_ar: None,
                    drop_hint_en: None,
                    spec: PrereqDownloadSpec::GitHubZip {
                        repo: "TheMulhima/Lumafly",
                        asset_match: AssetMatcher::ExactOrFallback("Lumafly-Windows.zip", "Lumafly-Windows.zip"),
                        extract_only_file: None,
                        create_subdirs: &[],
                        install_target: InstallTarget::GameSubdir("Lumafly"),
                        unwrap_single_root: false,
                    },
                    detect_fn: detect_lumafly,
                });
            }
            list
        }
        ProfileKind::SekiroModEngine => vec![PrereqDef {
            id: "sekiro-mod-engine",
            name: "Sekiro Mod Engine",
            description_ar: "المشغّل الأساسي المطلوب لتشغيل جميع مودات الشخصيات والملابس والملفات في Sekiro (dinput8.dll + modengine.ini)",
            description_en: "Required loader for Sekiro skin, model, and asset mods (dinput8.dll + modengine.ini)",
            official_url: "https://www.nexusmods.com/sekiro/mods/6",
            drop_hint_ar: Some("حمّل ملف Sekiro Mod Engine المضغوط من Nexus Mods واسحبه هنا — سيثبته EzzFrame ويجهّز مجلد mods وملف modengine.ini تلقائياً"),
            drop_hint_en: Some("Download Sekiro Mod Engine from Nexus Mods and drop the archive here — EzzFrame installs and configures modengine.ini + mods/ automatically"),
            spec: PrereqDownloadSpec::ManualDrop,
            detect_fn: detect_sekiro_modengine,
        }],
        ProfileKind::FromSoftModEngine2(title) => {
            let mut list = vec![PrereqDef {
                id: "modengine2",
                name: "Mod Engine 2",
                description_ar: "مشغّل مودات FromSoftware الرسمي المفتوح المصدر — يُثبّت بضغطة زر ويجهّز مجلد mod/",
                description_en: "Official open-source FromSoftware mod loader — 1-click install from GitHub into the Game folder",
                official_url: "https://github.com/soulsmods/ModEngine2/releases",
                drop_hint_ar: None,
                drop_hint_en: None,
                spec: PrereqDownloadSpec::GitHubZip {
                    repo: "soulsmods/ModEngine2",
                    asset_match: AssetMatcher::PrefixAndNotContains("ModEngine-", "pdb"),
                    extract_only_file: None,
                    create_subdirs: &["mod"],
                    install_target: InstallTarget::ExeDir,
                    unwrap_single_root: true,
                },
                detect_fn: detect_modengine2,
            }];
            if matches!(title, FromSoftTitle::EldenRing) {
                list.push(PrereqDef {
                    id: "elden-mod-loader",
                    name: "Elden Mod Loader (.dll)",
                    description_ar: "مطلوب لمودات الـ .dll (مثل إزالة حد الفريمات أو الكاميرا) — يُثبّت بضغطة زر من GitHub",
                    description_en: "Loads .dll plugin mods from Game/mods/ (FPS unlock, camera, etc.) — 1-click install from GitHub",
                    official_url: "https://github.com/techiew/EldenRingModLoader/releases",
                    drop_hint_ar: None,
                    drop_hint_en: None,
                    spec: PrereqDownloadSpec::GitHubZip {
                        repo: "techiew/EldenRingModLoader",
                        asset_match: AssetMatcher::ExactOrFallback(
                            "EldenModLoader.zip",
                            "EldenModLoader.zip",
                        ),
                        extract_only_file: None,
                        create_subdirs: &["mods"],
                        install_target: InstallTarget::ExeDir,
                        unwrap_single_root: true,
                    },
                    detect_fn: detect_elden_mod_loader,
                });
            }
            list
        }
        ProfileKind::BaldursGate3 => vec![
            PrereqDef {
                id: "bg3se",
                name: "BG3 Script Extender (Norbyte)",
                description_ar: "مطلوب لأغلب مودات Baldur's Gate 3 المتقدمة — مفتوح المصدر ويُثبّت بضغطة زر في bin/",
                description_en: "Required by most advanced Baldur's Gate 3 mods — open-source, 1-click install into bin/",
                official_url: "https://github.com/Norbyte/bg3se/releases",
                drop_hint_ar: None,
                drop_hint_en: None,
                spec: PrereqDownloadSpec::GitHubZip {
                    repo: "Norbyte/bg3se",
                    asset_match: AssetMatcher::PrefixAndNotContains("BG3SE-Updater-", "pdb"),
                    extract_only_file: None,
                    create_subdirs: &[],
                    install_target: InstallTarget::ExeDir,
                    unwrap_single_root: false,
                },
                detect_fn: detect_bg3se,
            },
            PrereqDef {
                id: "bg3mm",
                name: "BG3 Mod Manager (BG3MM)",
                description_ar: "مدير ترتيب وتفعيل حزم .pak الرسمي لـ Baldur's Gate 3 — يُثبّت بضغطة زر من GitHub",
                description_en: "Primary load-order & .pak manager for Baldur's Gate 3 — 1-click install from GitHub",
                official_url: "https://github.com/LaughingLeader/BG3ModManager/releases",
                drop_hint_ar: None,
                drop_hint_en: None,
                spec: PrereqDownloadSpec::GitHubZip {
                    repo: "LaughingLeader/BG3ModManager",
                    asset_match: AssetMatcher::ExactOrFallback(
                        "BG3ModManager_Latest.zip",
                        "BG3ModManager_Latest.zip",
                    ),
                    extract_only_file: None,
                    create_subdirs: &[],
                    install_target: InstallTarget::GameSubdir("BG3ModManager"),
                    unwrap_single_root: true,
                },
                detect_fn: detect_bg3mm,
            },
            PrereqDef {
                id: "bg3-impui",
                name: "ImpUI (ImprovedUI)",
                description_ar: "مكتبة واجهة أساسية مطلوبة لأغلب مودات الشخصيات والملابس والقوائم في BG3",
                description_en: "Foundational UI library required by most character, race, class & UI mods in BG3",
                official_url: "https://www.nexusmods.com/baldursgate3/mods/366",
                drop_hint_ar: Some("حمّل ImpUI من Nexus Mods واسحبه هنا ليضعه EzzFrame في مجلد Mods تلقائياً"),
                drop_hint_en: Some("Download ImpUI from Nexus Mods and drop it here — EzzFrame routes the .pak into Mods/ automatically"),
                spec: PrereqDownloadSpec::ManualDrop,
                detect_fn: detect_bg3_impui,
            },
            PrereqDef {
                id: "bg3-mcm",
                name: "BG3 Mod Configuration Menu (MCM)",
                description_ar: "قائمة إعدادات داخل اللعبة تعتمد عليها مودات Baldur's Gate 3",
                description_en: "In-game settings menu framework required by many Baldur's Gate 3 mods",
                official_url: "https://www.nexusmods.com/baldursgate3/mods/9162",
                drop_hint_ar: Some("حمّل BG3 MCM من Nexus Mods واسحبه هنا ليضعه EzzFrame في مجلد Mods تلقائياً"),
                drop_hint_en: Some("Download BG3 MCM from Nexus Mods and drop it here — EzzFrame installs the .pak into Mods/"),
                spec: PrereqDownloadSpec::ManualDrop,
                detect_fn: detect_bg3_mcm,
            },
            PrereqDef {
                id: "bg3-native-mod-loader",
                name: "BG3 Native Mod Loader",
                description_ar: "مطلوب لمودات الإضافات الأصلية (.dll داخل bin/NativeMods مثل WASD والكاميرا)",
                description_en: "Required for native .dll plugins in bin/NativeMods/ (WASD, Native Camera Tweaks, etc.)",
                official_url: "https://www.nexusmods.com/baldursgate3/mods/944",
                drop_hint_ar: Some("حمّل Native Mod Loader من Nexus Mods واسحبه هنا لتثبيته في مجلد bin/"),
                drop_hint_en: Some("Download Native Mod Loader from Nexus Mods and drop it here to install into bin/"),
                spec: PrereqDownloadSpec::ManualDrop,
                detect_fn: detect_bg3_native_mod_loader,
            },
        ],
        ProfileKind::DivinityOs2 => vec![PrereqDef {
            id: "dos2se",
            name: "Norbyte's Script Extender (DOS2)",
            description_ar: "مطلوب لمودات السكربتات في Divinity: Original Sin 2 — يُثبّت بضغطة زر من GitHub",
            description_en: "Script Extender for Divinity: Original Sin 2 DE — 1-click install from GitHub",
            official_url: "https://github.com/Norbyte/ositools/releases",
            drop_hint_ar: None,
            drop_hint_en: None,
            spec: PrereqDownloadSpec::GitHubZip {
                repo: "Norbyte/ositools",
                asset_match: AssetMatcher::PrefixAndNotContains("ScriptExtender-Updater-", "pdb"),
                extract_only_file: None,
                create_subdirs: &[],
                install_target: InstallTarget::ExeDir,
                unwrap_single_root: false,
            },
            detect_fn: detect_dos2se,
        }],
        ProfileKind::DragonEngineSrmm => vec![PrereqDef {
            id: "srmm",
            name: "Shin Ryu Mod Manager (SRMM)",
            description_ar: "المشغّل الرسمي المفتوح المصدر لمودات ألعاب Yakuza و Like a Dragon و Judgment — يُثبّت بضغطة زر",
            description_en: "Official open-source mod loader for Yakuza / Like a Dragon / Judgment — 1-click install from GitHub",
            official_url: "https://github.com/SRMM-Studio/ShinRyuModManager/releases",
            drop_hint_ar: None,
            drop_hint_en: None,
            spec: PrereqDownloadSpec::GitHubZip {
                repo: "SRMM-Studio/ShinRyuModManager",
                asset_match: AssetMatcher::PrefixAndNotContains(
                    "ShinRyuModManager-Windows-",
                    "Slim",
                ),
                extract_only_file: None,
                create_subdirs: &["mods"],
                install_target: InstallTarget::ExeDir,
                unwrap_single_root: true,
            },
            detect_fn: detect_srmm,
        }],
        ProfileKind::InsomniacOverstrike => vec![PrereqDef {
            id: "overstrike",
            name: "Overstrike Mod Manager",
            description_ar: "أداة التثبيت الرسمية لمودات .stage و .smpcmod و .suit في ألعاب Spider-Man — تُثبّت بضغطة زر من GitHub",
            description_en: "Official open-source mod installer for Spider-Man .stage / .smpcmod / .suit mods — 1-click install from GitHub",
            official_url: "https://github.com/Tkachov/Overstrike/releases",
            drop_hint_ar: None,
            drop_hint_en: None,
            spec: PrereqDownloadSpec::GitHubZip {
                repo: "Tkachov/Overstrike",
                asset_match: AssetMatcher::PrefixAndNotContains("Overstrike_", "pdb"),
                extract_only_file: None,
                create_subdirs: &["Mods"],
                install_target: InstallTarget::GameSubdir("Overstrike"),
                unwrap_single_root: true,
            },
            detect_fn: detect_overstrike,
        }],
        ProfileKind::AlanWake2 => vec![PrereqDef {
            id: "aw2-mod-loader",
            name: "Alan Wake 2 Loose File Loader",
            description_ar: "المشغّل المفتوح المصدر (praydog) لتشغيل مودات مجلد data/ في Alan Wake 2 — يُثبّت بضغطة زر",
            description_en: "Open-source loose file loader by praydog for Alan Wake 2 data/ mods — 1-click install from GitHub",
            official_url: "https://github.com/praydog/alan-wake-2-mod-loader/releases",
            drop_hint_ar: None,
            drop_hint_en: None,
            spec: PrereqDownloadSpec::GitHubZip {
                repo: "praydog/alan-wake-2-mod-loader",
                asset_match: AssetMatcher::ExactOrFallback("mod-loader.zip", "mod-loader.zip"),
                extract_only_file: None,
                create_subdirs: &["data"],
                install_target: InstallTarget::GameRoot,
                unwrap_single_root: false,
            },
            detect_fn: detect_aw2_modloader,
        }],
        ProfileKind::ControlNorthlight => vec![
            PrereqDef {
                id: "ultimate-asi-loader-x64",
                name: "Ultimate ASI Loader (x64)",
                description_ar: "مشغّل إضافات .asi الأساسي — مفتوح المصدر ويُثبّت بضغطة زر من GitHub",
                description_en: "Core x64 .asi plugin loader — open-source, 1-click install from GitHub",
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
                    create_subdirs: &["plugins", "data_pc"],
                    install_target: InstallTarget::GameRoot,
                    unwrap_single_root: false,
                },
                detect_fn: detect_asi_loader_exe,
            },
            PrereqDef {
                id: "control-loose-loader",
                name: "Control Loose Files Loader",
                description_ar: "مطلوب لتفعيل قراءة ملفات المودات داخل مجلد data_pc/ في Control",
                description_en: "Enables loose file mods inside data_pc/ for Control",
                official_url: "https://www.nexusmods.com/control/mods/11",
                drop_hint_ar: Some("حمّل ملف Loose Files Loader من Nexus Mods واسحبه هنا وسيثبته EzzFrame تلقائياً"),
                drop_hint_en: Some("Download Loose Files Loader from Nexus Mods and drop it here — EzzFrame installs it cleanly"),
                spec: PrereqDownloadSpec::ManualDrop,
                detect_fn: detect_control_loose_loader,
            },
        ],
        ProfileKind::BorderlandsWillow2 => vec![PrereqDef {
            id: "willow2-sdk",
            name: "Willow2 PythonSDK",
            description_ar: "إطار عمل مودات Borderlands 2 و The Pre-Sequel الرسمي — يُثبّت بضغطة زر من GitHub",
            description_en: "Official PythonSDK mod loader for Borderlands 2 & TPS — 1-click install from GitHub",
            official_url: "https://github.com/bl-sdk/willow2-mod-manager/releases",
            drop_hint_ar: None,
            drop_hint_en: None,
            spec: PrereqDownloadSpec::GitHubZip {
                repo: "bl-sdk/willow2-mod-manager",
                asset_match: AssetMatcher::ExactOrFallback("willow2-sdk.zip", "willow2-sdk.zip"),
                extract_only_file: None,
                create_subdirs: &["sdk_mods"],
                install_target: InstallTarget::GameRoot,
                unwrap_single_root: false,
            },
            detect_fn: detect_willow2_sdk,
        }],
        ProfileKind::Hades1 => vec![PrereqDef {
            id: "hades-modimporter",
            name: "Hades Mod Importer",
            description_ar: "أداة تفعيل مودات Hades الرسمية داخل مجلد Content/Mods — تُثبّت بضغطة زر من GitHub",
            description_en: "Official Hades Mod Importer installed into Content/ — 1-click install from GitHub",
            official_url: "https://github.com/SGG-Modding/ModImporter/releases",
            drop_hint_ar: None,
            drop_hint_en: None,
            spec: PrereqDownloadSpec::GitHubZip {
                repo: "SGG-Modding/ModImporter",
                asset_match: AssetMatcher::ExactOrFallback(
                    "modimporter-windows.zip",
                    "modimporter-windows.zip",
                ),
                extract_only_file: None,
                create_subdirs: &["Mods"],
                install_target: InstallTarget::GameSubdir("Content"),
                unwrap_single_root: true,
            },
            detect_fn: detect_hades1_modimporter,
        }],
        ProfileKind::Hades2 => vec![PrereqDef {
            id: "hell2modding",
            name: "Hell2Modding (ReturnOfModding)",
            description_ar: "مشغّل مودات Hades II الرسمي (d3d12.dll في مجلد Ship) — يُثبّت بضغطة زر من GitHub",
            description_en: "Official Hades II mod loader (d3d12.dll in Ship/) — 1-click install from GitHub",
            official_url: "https://github.com/SGG-Modding/Hell2Modding/releases",
            drop_hint_ar: None,
            drop_hint_en: None,
            spec: PrereqDownloadSpec::GitHubZip {
                repo: "SGG-Modding/Hell2Modding",
                asset_match: AssetMatcher::ExactOrFallback("d3d12.dll", "d3d12.dll"),
                extract_only_file: None,
                create_subdirs: &["ReturnOfModding/plugins"],
                install_target: InstallTarget::ExeDir,
                unwrap_single_root: false,
            },
            detect_fn: detect_hades2_hell2modding,
        }],
        ProfileKind::NiohModEnabler => vec![PrereqDef {
            id: "nioh-mod-enabler",
            name: "Nioh Mod Enabler (3DMigoto)",
            description_ar: "المشغّل المطلوب لمودات الشخصيات والملابس في Nioh 1 & 2 (d3d11.dll + d3dx.ini)",
            description_en: "Required 3DMigoto mod loader for Nioh 1 & 2 (d3d11.dll + d3dx.ini)",
            official_url: "https://www.nexusmods.com/nioh2/mods/18",
            drop_hint_ar: Some("حمّل Nioh Mod Enabler من Nexus Mods واسحبه هنا — سيثبته EzzFrame ويجهّز مجلد Mods تلقائياً"),
            drop_hint_en: Some("Download Nioh Mod Enabler from Nexus Mods and drop it here — EzzFrame installs it automatically"),
            spec: PrereqDownloadSpec::ManualDrop,
            detect_fn: detect_nioh_mod_enabler,
        }],
        ProfileKind::StardewSmapi => vec![PrereqDef {
            id: "smapi",
            name: "SMAPI (Stardew Modding API)",
            description_ar: "المشغّل الرسمي المطلوب لـ 99% من مودات Stardew Valley",
            description_en: "Official mod loader required by almost all Stardew Valley mods",
            official_url: "https://github.com/Pathoschild/SMAPI/releases",
            drop_hint_ar: Some("حمّل SMAPI من GitHub وشغّل المثبّت (install on Windows.bat)، ثم اسحب موداتك هنا داخل EzzFrame"),
            drop_hint_en: Some("Download SMAPI from GitHub and run 'install on Windows.bat', then drop all mods directly into EzzFrame"),
            spec: PrereqDownloadSpec::ManualDrop,
            detect_fn: detect_smapi,
        }],
        ProfileKind::PersonaReloaded => vec![
            PrereqDef {
                id: "reloaded-ii",
                name: "Reloaded-II Mod Loader",
                description_ar: "مشغّل مودات Persona 5 Royal الرسمي المفتوح المصدر — يُثبّت بضغطة زر في مجلد Reloaded-II",
                description_en: "Official open-source mod loader for Persona 5 Royal — 1-click install from GitHub",
                official_url: "https://github.com/Reloaded-Project/Reloaded-II/releases",
                drop_hint_ar: None,
                drop_hint_en: None,
                spec: PrereqDownloadSpec::GitHubZip {
                    repo: "Reloaded-Project/Reloaded-II",
                    asset_match: AssetMatcher::ExactOrFallback("Release.zip", "Release.zip"),
                    extract_only_file: None,
                    create_subdirs: &["Mods"],
                    install_target: InstallTarget::GameSubdir("Reloaded-II"),
                    unwrap_single_root: true,
                },
                detect_fn: detect_reloaded2,
            },
            PrereqDef {
                id: "p5r-essentials",
                name: "P5R Mod Loader (Essentials)",
                description_ar: "المكتبة الأساسية داخل Reloaded-II المطلوبة لتشغيل مودات Persona 5 Royal — بضغطة زر",
                description_en: "Core Reloaded-II mod loader library required by Persona 5 Royal mods — 1-click install",
                official_url: "https://github.com/Sewer56/p5rpc.modloader/releases",
                drop_hint_ar: None,
                drop_hint_en: None,
                spec: PrereqDownloadSpec::GitHubZip {
                    repo: "Sewer56/p5rpc.modloader",
                    asset_match: AssetMatcher::PrefixAndNotContains("p5rpc.modloader", "Metadata"),
                    extract_only_file: None,
                    create_subdirs: &[],
                    install_target: InstallTarget::GameSubdir("Reloaded-II/Mods/p5rpc.modloader"),
                    unwrap_single_root: true,
                },
                detect_fn: detect_p5r_essentials,
            },
            PrereqDef {
                id: "p5r-costume-framework",
                name: "P5R Costume Framework",
                description_ar: "إطار عمل الملابس والأزياء الإضافية في Persona 5 Royal — يُثبّت بضغطة زر من GitHub",
                description_en: "Required by custom outfit & costume mods in Persona 5 Royal — 1-click install from GitHub",
                official_url: "https://github.com/RyoTune/P5R.CostumeFramework/releases",
                drop_hint_ar: None,
                drop_hint_en: None,
                spec: PrereqDownloadSpec::GitHubZip {
                    repo: "RyoTune/P5R.CostumeFramework",
                    asset_match: AssetMatcher::PrefixAndNotContains("P5R.CostumeFramework", "Metadata"),
                    extract_only_file: None,
                    create_subdirs: &[],
                    install_target: InstallTarget::GameSubdir("Reloaded-II/Mods/P5R.CostumeFramework"),
                    unwrap_single_root: true,
                },
                detect_fn: detect_p5r_costume_framework,
            },
        ],
        ProfileKind::DoomEternal => vec![PrereqDef {
            id: "eternal-mod-injector",
            name: "EternalModInjector",
            description_ar: "أداة حقن وتفعيل مودات مجلد Mods في DOOM Eternal",
            description_en: "Required mod injector for DOOM Eternal Mods/ archives",
            official_url: "https://www.nexusmods.com/doometernal/mods/1",
            drop_hint_ar: Some("حمّل EternalModInjector من Nexus Mods واسحبه هنا لتجهيز اللعبة، ثم اسحب موداتك داخل مجلد Mods"),
            drop_hint_en: Some("Download EternalModInjector from Nexus Mods and drop it here, then drop your mod zips into EzzFrame"),
            spec: PrereqDownloadSpec::ManualDrop,
            detect_fn: detect_doom_eternal_injector,
        }],
        ProfileKind::TerrariaTmod => vec![PrereqDef {
            id: "tmodloader",
            name: "tModLoader",
            description_ar: "المشغّل الرسمي المجاني لمودات Terraria (.tmod) — ثبّته من Steam أو GitHub",
            description_en: "Official free mod loader for Terraria (.tmod) — install via Steam or GitHub",
            official_url: "https://github.com/tModLoader/tModLoader/releases",
            drop_hint_ar: Some("ثبّت tModLoader (مجاني على Steam) ثم اسحب ملفات .tmod هنا ليضعها EzzFrame تلقائياً في Documents\\My Games\\Terraria\\tModLoader\\Mods"),
            drop_hint_en: Some("Install tModLoader (free on Steam), then drop .tmod files here to install into Documents\\My Games\\Terraria\\tModLoader\\Mods"),
            spec: PrereqDownloadSpec::ManualDrop,
            detect_fn: detect_tmodloader,
        }],
        ProfileKind::SlayTheSpire => vec![
            PrereqDef {
                id: "modthespire",
                name: "ModTheSpire",
                description_ar: "المشغّل الرسمي المفتوح المصدر لمودات Slay the Spire (.jar) — يُثبّت بضغطة زر من GitHub",
                description_en: "Official open-source mod loader for Slay the Spire (.jar) — 1-click install from GitHub",
                official_url: "https://github.com/kiooeht/ModTheSpire/releases",
                drop_hint_ar: None,
                drop_hint_en: None,
                spec: PrereqDownloadSpec::GitHubZip {
                    repo: "kiooeht/ModTheSpire",
                    asset_match: AssetMatcher::ExactOrFallback("ModTheSpire.zip", "ModTheSpire.zip"),
                    extract_only_file: None,
                    create_subdirs: &["mods"],
                    install_target: InstallTarget::GameRoot,
                    unwrap_single_root: false,
                },
                detect_fn: detect_modthespire,
            },
            PrereqDef {
                id: "sts-basemod",
                name: "BaseMod (Slay the Spire)",
                description_ar: "المكتبة الأساسية المطلوبة لتشغيل 99% من مودات Slay the Spire — تُثبّت بضغطة زر داخل mods/",
                description_en: "Core API library required by nearly all Slay the Spire mods — 1-click install into mods/",
                official_url: "https://github.com/daviscook477/BaseMod/releases",
                drop_hint_ar: None,
                drop_hint_en: None,
                spec: PrereqDownloadSpec::GitHubZip {
                    repo: "daviscook477/BaseMod",
                    asset_match: AssetMatcher::ExactOrFallback("BaseMod.jar", "BaseMod.jar"),
                    extract_only_file: None,
                    create_subdirs: &[],
                    install_target: InstallTarget::GameSubdir("mods"),
                    unwrap_single_root: false,
                },
                detect_fn: detect_sts_basemod,
            },
            PrereqDef {
                id: "sts-stslib",
                name: "StSLib (Slay the Spire)",
                description_ar: "مكتبة الكلمات المفتاحية والميكانيكيات المشتركة المطلوبة لأغلب مودات الشخصيات والبطاقات — بضغطة زر",
                description_en: "Shared keywords & mechanics library required by most character & card mods — 1-click install",
                official_url: "https://github.com/kiooeht/StSLib/releases",
                drop_hint_ar: None,
                drop_hint_en: None,
                spec: PrereqDownloadSpec::GitHubZip {
                    repo: "kiooeht/StSLib",
                    asset_match: AssetMatcher::ExactOrFallback("StSLib.jar", "StSLib.jar"),
                    extract_only_file: None,
                    create_subdirs: &[],
                    install_target: InstallTarget::GameSubdir("mods"),
                    unwrap_single_root: false,
                },
                detect_fn: detect_sts_stslib,
            },
        ],
        ProfileKind::Re4Classic => vec![PrereqDef {
            id: "re4-tweaks",
            name: "re4_tweaks",
            description_ar: "إصلاحات وإطار عمل مودات Resident Evil 4 (2005) — يُثبّت بضغطة زر في Bin32/",
            description_en: "Core fixes and mod framework for Resident Evil 4 (2005) — 1-click install into Bin32/",
            official_url: "https://github.com/nipkownix/re4_tweaks/releases",
            drop_hint_ar: None,
            drop_hint_en: None,
            spec: PrereqDownloadSpec::GitHubZip {
                repo: "nipkownix/re4_tweaks",
                asset_match: AssetMatcher::PrefixAndNotContains("re4_tweaks", "pdb"),
                extract_only_file: None,
                create_subdirs: &[],
                install_target: InstallTarget::ExeDir,
                unwrap_single_root: false,
            },
            detect_fn: detect_re4_tweaks,
        }],
        ProfileKind::HitmanSmf => vec![PrereqDef {
            id: "hitman-smf",
            name: "Simple Mod Framework (SMF)",
            description_ar: "إطار عمل مودات HITMAN World of Assassination الرسمي — يُثبّت بضغطة زر من GitHub",
            description_en: "Official Simple Mod Framework for HITMAN World of Assassination — 1-click install from GitHub",
            official_url: "https://github.com/atampy25/simple-mod-framework/releases",
            drop_hint_ar: None,
            drop_hint_en: None,
            spec: PrereqDownloadSpec::GitHubZip {
                repo: "atampy25/simple-mod-framework",
                asset_match: AssetMatcher::ExactOrFallback("Release.zip", "Release.zip"),
                extract_only_file: None,
                create_subdirs: &["Mods"],
                install_target: InstallTarget::GameSubdir("Simple Mod Framework"),
                unwrap_single_root: false,
            },
            detect_fn: detect_hitman_smf,
        }],
        ProfileKind::FrostyModManager => vec![PrereqDef {
            id: "frosty-mm",
            name: "Frosty Mod Manager",
            description_ar: "الأداة الرسمية المفتوحة المصدر لتطبيق مودات .fbmod لمحرك Frostbite (Dead Space) — بضغطة زر",
            description_en: "Official open-source Frostbite .fbmod manager (Dead Space) — 1-click install from GitHub",
            official_url: "https://github.com/CadeEvs/FrostyToolsuite/releases",
            drop_hint_ar: None,
            drop_hint_en: None,
            spec: PrereqDownloadSpec::GitHubZip {
                repo: "CadeEvs/FrostyToolsuite",
                asset_match: AssetMatcher::ExactOrFallback(
                    "FrostyModManager.zip",
                    "FrostyModManager.zip",
                ),
                extract_only_file: None,
                create_subdirs: &["Mods"],
                install_target: InstallTarget::GameSubdir("FrostyModManager"),
                unwrap_single_root: true,
            },
            detect_fn: detect_frosty_mm,
        }],
        ProfileKind::MgsvSnakeBite => vec![PrereqDef {
            id: "snakebite",
            name: "SnakeBite Mod Manager",
            description_ar: "المثبّت الرسمي لمودات .mgsv في Metal Gear Solid V: The Phantom Pain",
            description_en: "Official mod manager for .mgsv mods in Metal Gear Solid V: The Phantom Pain",
            official_url: "https://github.com/topher-au/SnakeBite/releases",
            drop_hint_ar: Some("حمّل وثبّت SnakeBite من GitHub، ثم اسحب ملفات .mgsv هنا ليجمعها EzzFrame داخل SnakeBiteMods/ لتثبيتها بسهولة"),
            drop_hint_en: Some("Download and install SnakeBite from GitHub, then drop .mgsv mods here into SnakeBiteMods/"),
            spec: PrereqDownloadSpec::ManualDrop,
            detect_fn: detect_snakebite,
        }],
        ProfileKind::MassEffectTweaks => vec![PrereqDef {
            id: "me3tweaks",
            name: "ME3Tweaks Mod Manager",
            description_ar: "الأداة الرسمية المفتوحة المصدر لتثبيت وتوافق مودات Mass Effect Legendary Edition",
            description_en: "Official open-source mod manager required by Mass Effect Legendary Edition mods",
            official_url: "https://github.com/ME3Tweaks/ME3TweaksModManager/releases",
            drop_hint_ar: Some("حمّل ME3Tweaks Mod Manager من GitHub لتطبيق حزم المودات بأمان دون إتلاف ملفات اللعبة"),
            drop_hint_en: Some("Download ME3Tweaks Mod Manager from GitHub to safely apply Mass Effect LE mod packages"),
            spec: PrereqDownloadSpec::ManualDrop,
            detect_fn: detect_me3tweaks,
        }],
        ProfileKind::StarWarsOutlaws => vec![PrereqDef {
            id: "swo-modloader",
            name: "Ultimate SWO ModLoader (Snowdrop)",
            description_ar: "المشغّل المفتوح المصدر (version.dll) لتشغيل مودات Star Wars Outlaws — يُثبّت بضغطة زر",
            description_en: "Open-source Snowdrop engine mod loader (version.dll) — 1-click install from GitHub",
            official_url: "https://github.com/patrickmollohan/Ultimate-SWO-ModLoader/releases",
            drop_hint_ar: None,
            drop_hint_en: None,
            spec: PrereqDownloadSpec::GitHubZip {
                repo: "patrickmollohan/Ultimate-SWO-ModLoader",
                asset_match: AssetMatcher::ExactOrFallback("version.dll", "version.dll"),
                extract_only_file: None,
                create_subdirs: &[],
                install_target: InstallTarget::GameRoot,
                unwrap_single_root: false,
            },
            detect_fn: detect_swo_modloader,
        }],
        ProfileKind::EnshroudedShroudForge => vec![PrereqDef {
            id: "shroudforge",
            name: "ShroudForge Mod Loader",
            description_ar: "مشغّل مودات Enshrouded المفتوح المصدر — يُثبّت بضغطة زر في مجلد ShroudForge",
            description_en: "Open-source Enshrouded mod loader — 1-click install from GitHub into ShroudForge/",
            official_url: "https://github.com/bonsaibauer/shroudforge/releases",
            drop_hint_ar: None,
            drop_hint_en: None,
            spec: PrereqDownloadSpec::GitHubZip {
                repo: "bonsaibauer/shroudforge",
                asset_match: AssetMatcher::PrefixAndNotContains("shroudforge-", "sha256"),
                extract_only_file: None,
                create_subdirs: &[],
                install_target: InstallTarget::GameSubdir("ShroudForge"),
                unwrap_single_root: true,
            },
            detect_fn: detect_shroudforge,
        }],
        ProfileKind::DarkSoulsRemasteredUxm => vec![PrereqDef {
            id: "uxm-selective",
            name: "UXM Selective Unpack",
            description_ar: "أداة فك وتفعيل الملفات الحرة لمودات Dark Souls: Remastered — تُثبّت بضغطة زر من GitHub",
            description_en: "Unpacks and patches Dark Souls: Remastered to load loose mod files — 1-click install from GitHub",
            official_url: "https://github.com/Nordgaren/UXM-Selective-Unpack/releases",
            drop_hint_ar: None,
            drop_hint_en: None,
            spec: PrereqDownloadSpec::GitHubZip {
                repo: "Nordgaren/UXM-Selective-Unpack",
                asset_match: AssetMatcher::PrefixAndNotContains("UXM.Selective.Unpack.", ".7z"),
                extract_only_file: None,
                create_subdirs: &[],
                install_target: InstallTarget::GameSubdir("UXM"),
                unwrap_single_root: true,
            },
            detect_fn: detect_uxm_dsr,
        }],
        ProfileKind::MafiaToolkit => vec![PrereqDef {
            id: "mafia-toolkit",
            name: "MafiaToolkit",
            description_ar: "الأداة المفتوحة المصدر لتجهيز وتعديل حزم .sds لمودات سلسلة Mafia — تُثبّت بضغطة زر",
            description_en: "Open-source .sds modding toolkit for Mafia Definitive Editions — 1-click install from GitHub",
            official_url: "https://github.com/Greavesy1899/MafiaToolkit/releases",
            drop_hint_ar: None,
            drop_hint_en: None,
            spec: PrereqDownloadSpec::GitHubZip {
                repo: "Greavesy1899/MafiaToolkit",
                asset_match: AssetMatcher::PrefixAndNotContains("MafiaToolkit-", "pdb"),
                extract_only_file: None,
                create_subdirs: &[],
                install_target: InstallTarget::GameSubdir("MafiaToolkit"),
                unwrap_single_root: true,
            },
            detect_fn: detect_mafiatoolkit,
        }],
        ProfileKind::DeusExModHook => vec![PrereqDef {
            id: "dxhr-modhook",
            name: "DXHRDC-ModHook",
            description_ar: "مشغّل مودات Deus Ex: Human Revolution المفتوح المصدر — يُثبّت بضغطة زر من GitHub",
            description_en: "Open-source mod hook for Deus Ex: Human Revolution DC — 1-click install from GitHub",
            official_url: "https://github.com/gibbed/DXHRDC-ModHook/releases",
            drop_hint_ar: None,
            drop_hint_en: None,
            spec: PrereqDownloadSpec::GitHubZip {
                repo: "gibbed/DXHRDC-ModHook",
                asset_match: AssetMatcher::PrefixAndNotContains("dxhrdc_modhook_", "pdb"),
                extract_only_file: None,
                create_subdirs: &["mods"],
                install_target: InstallTarget::GameRoot,
                unwrap_single_root: true,
            },
            detect_fn: detect_dxhr_modhook,
        }],
        ProfileKind::AsiLoaderX64 => vec![PrereqDef {
            id: "ultimate-asi-loader-x64",
            name: "Ultimate ASI Loader (x64)",
            description_ar: "مشغّل إضافات .asi وتعديلات المحرك (dinput8.dll) — مفتوح المصدر ويُثبّت بضغطة زر من GitHub",
            description_en: "Open-source x64 .asi plugin loader (dinput8.dll) — 1-click install from GitHub",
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
                create_subdirs: &["plugins"],
                install_target: InstallTarget::ExeDir,
                unwrap_single_root: false,
            },
            detect_fn: detect_asi_loader_exe,
        }],
        ProfileKind::SleepingDogsModLoader => vec![PrereqDef {
            id: "sleepingdogs-modloader",
            name: "Sleeping Dogs ModLoader",
            description_ar: "المشغّل المفتوح المصدر لمودات Sleeping Dogs: Definitive Edition — يُثبّت بضغطة زر من GitHub",
            description_en: "Open-source mod loader for Sleeping Dogs: Definitive Edition — 1-click install from GitHub",
            official_url: "https://github.com/UNITY51/SleepingDogs-ModLoader/releases",
            drop_hint_ar: None,
            drop_hint_en: None,
            spec: PrereqDownloadSpec::GitHubZip {
                repo: "UNITY51/SleepingDogs-ModLoader",
                asset_match: AssetMatcher::ExactOrFallback("SDModLoader.exe", "SDModLoader.exe"),
                extract_only_file: None,
                create_subdirs: &[],
                install_target: InstallTarget::GameRoot,
                unwrap_single_root: false,
            },
            detect_fn: detect_sleepingdogs_loader,
        }],
        ProfileKind::CapcomNativePc => vec![PrereqDef {
            id: "fluffy-mod-manager",
            name: "Fluffy Mod Manager (اختياري لحزم Fluffy)",
            description_ar: "مودات nativePC/ العادية تعمل مباشرة بدون أداة. ثبّت Fluffy فقط للمودات المعبّأة بملف modinfo.ini",
            description_en: "Standard nativePC/ mods work directly. Install Fluffy only for modinfo.ini Fluffy packages",
            official_url: "https://www.fluffyquack.com/",
            drop_hint_ar: Some("حمّل Fluffy Mod Manager من الموقع الرسمي واسحبه هنا ليتعرف عليه EzzFrame ويجهّزه لجميع ألعاب Capcom"),
            drop_hint_en: Some("Download Fluffy Mod Manager from the official site and drop it here — EzzFrame configures it for all Capcom games"),
            spec: PrereqDownloadSpec::ManualDrop,
            detect_fn: detect_fluffy_mm,
        }],
        ProfileKind::FluffyManaged(label) => {
            let mut list = vec![PrereqDef {
                id: "fluffy-mod-manager",
                name: label,
                description_ar: "أداة تفعيل المودات (الملابس والشخصيات) لألعاب PlayStation على PC بدون إتلاف الملفات الأصلية",
                description_en: "Mod manager / loader used by PlayStation PC ports to apply outfit & asset mods safely",
                official_url: "https://www.fluffyquack.com/",
                drop_hint_ar: Some("حمّل الأداة من الموقع الرسمي (أو رابط Nexus للمود) لتطبيق حزم المودات بضغطة زر"),
                drop_hint_en: Some("Download the loader from the official site (or the game's Nexus page) to apply mod packages"),
                spec: PrereqDownloadSpec::ManualDrop,
                detect_fn: detect_fluffy_mm,
            }];
            if matches!(profile_id, "tlou1" | "tlou2") {
                list.push(PrereqDef {
                    id: "ndmodloader",
                    name: "ndmodloader (TLOU .psarc Loader)",
                    description_ar: "مشغّل ملفات .psarc المطلوب لتشغيل أغلب مودات The Last of Us Part I & II",
                    description_en: "Core .psarc loader required by most The Last of Us Part I & II mods",
                    official_url: "https://www.nexusmods.com/thelastofuspart1/mods/47",
                    drop_hint_ar: Some("حمّل ndmodloader من Nexus Mods واسحبه هنا لتثبيته تلقائياً بجانب اللعبة"),
                    drop_hint_en: Some("Download ndmodloader from Nexus Mods and drop it here — EzzFrame installs it into the game folder"),
                    spec: PrereqDownloadSpec::ManualDrop,
                    detect_fn: detect_ndmodloader,
                });
            }
            list
        }
        ProfileKind::ShadowOfMordorLoader => vec![PrereqDef {
            id: "som-dll-loader",
            name: "SoM DLL Loader",
            description_ar: "مشغّل إضافات .dll وملفات مجلد plugins لمودات Middle-earth: Shadow of Mordor",
            description_en: "DLL proxy loader for Middle-earth: Shadow of Mordor plugins/ mods",
            official_url: "https://www.nexusmods.com/middleearthshadowofmordor/mods/",
            drop_hint_ar: Some("حمّل SoM DLL Loader من Nexus Mods واسحبه هنا ليتعرف عليه EzzFrame تلقائياً"),
            drop_hint_en: Some("Download SoM DLL Loader from Nexus Mods and drop the archive here"),
            spec: PrereqDownloadSpec::ManualDrop,
            detect_fn: detect_som_loader,
        }],
        ProfileKind::BannerlordModules => vec![
            PrereqDef {
                id: "bannerlord-harmony",
                name: "Bannerlord Harmony",
                description_ar: "الأول في الرباعي الأساسي — مطلوب لتشغيل ~90% من مودات Bannerlord (بضغطة زر من GitHub)",
                description_en: "Core #1 dependency required by ~90% of Bannerlord mods — 1-click install from GitHub",
                official_url: "https://github.com/BUTR/Bannerlord.Harmony/releases",
                drop_hint_ar: None,
                drop_hint_en: None,
                spec: PrereqDownloadSpec::GitHubZip {
                    repo: "BUTR/Bannerlord.Harmony",
                    asset_match: AssetMatcher::ExactOrFallback(
                        "Bannerlord.Harmony.7z",
                        "Bannerlord.Harmony.7z",
                    ),
                    extract_only_file: None,
                    create_subdirs: &[],
                    install_target: InstallTarget::GameRoot,
                    unwrap_single_root: false,
                },
                detect_fn: detect_bannerlord_harmony,
            },
            PrereqDef {
                id: "bannerlord-butterlib",
                name: "Bannerlord ButterLib",
                description_ar: "الثاني في الرباعي الأساسي — مكتبة أدوات أساسية لمودات Bannerlord (بضغطة زر من GitHub)",
                description_en: "Core #2 shared library required across Bannerlord mods — 1-click install from GitHub",
                official_url: "https://github.com/BUTR/Bannerlord.ButterLib/releases",
                drop_hint_ar: None,
                drop_hint_en: None,
                spec: PrereqDownloadSpec::GitHubZip {
                    repo: "BUTR/Bannerlord.ButterLib",
                    asset_match: AssetMatcher::ExactOrFallback(
                        "Bannerlord.ButterLib.7z",
                        "Bannerlord.ButterLib.7z",
                    ),
                    extract_only_file: None,
                    create_subdirs: &[],
                    install_target: InstallTarget::GameRoot,
                    unwrap_single_root: false,
                },
                detect_fn: detect_bannerlord_butterlib,
            },
            PrereqDef {
                id: "bannerlord-uiextenderex",
                name: "Bannerlord UIExtenderEx",
                description_ar: "الثالث في الرباعي الأساسي — إطار عمل الواجهة لمودات Bannerlord (بضغطة زر من GitHub)",
                description_en: "Core #3 UI framework required by most Bannerlord mods — 1-click install from GitHub",
                official_url: "https://github.com/BUTR/Bannerlord.UIExtenderEx/releases",
                drop_hint_ar: None,
                drop_hint_en: None,
                spec: PrereqDownloadSpec::GitHubZip {
                    repo: "BUTR/Bannerlord.UIExtenderEx",
                    asset_match: AssetMatcher::ExactOrFallback(
                        "Bannerlord.UIExtenderEx.7z",
                        "Bannerlord.UIExtenderEx.7z",
                    ),
                    extract_only_file: None,
                    create_subdirs: &[],
                    install_target: InstallTarget::GameRoot,
                    unwrap_single_root: false,
                },
                detect_fn: detect_bannerlord_uiextenderex,
            },
            PrereqDef {
                id: "bannerlord-mcm",
                name: "Bannerlord MCM (Mod Configuration Menu)",
                description_ar: "الرابع في الرباعي الأساسي — يضيف قائمة إعدادات لجميع مودات Bannerlord (بضغطة زر)",
                description_en: "Core #4 dependency providing in-game settings for Bannerlord mods — 1-click install",
                official_url: "https://github.com/Aragas/Bannerlord.MBOptionScreen/releases",
                drop_hint_ar: None,
                drop_hint_en: None,
                spec: PrereqDownloadSpec::GitHubZip {
                    repo: "Aragas/Bannerlord.MBOptionScreen",
                    asset_match: AssetMatcher::ExactOrFallback(
                        "Bannerlord.MBOptionScreen.7z",
                        "Bannerlord.MBOptionScreen.7z",
                    ),
                    extract_only_file: None,
                    create_subdirs: &[],
                    install_target: InstallTarget::GameRoot,
                    unwrap_single_root: false,
                },
                detect_fn: detect_bannerlord_mcm,
            },
        ],
        ProfileKind::ModsSubdir if profile_id == "rimworld" => vec![
            PrereqDef {
                id: "rimworld-harmony",
                name: "Harmony (RimWorld)",
                description_ar: "المكتبة الأساسية التي يعتمد عليها أغلب مودات RimWorld — تُثبّت بضغطة زر في Mods/",
                description_en: "Foundational library required by most RimWorld mods — 1-click install into Mods/",
                official_url: "https://github.com/pardeike/HarmonyRimWorld/releases",
                drop_hint_ar: None,
                drop_hint_en: None,
                spec: PrereqDownloadSpec::GitHubZip {
                    repo: "pardeike/HarmonyRimWorld",
                    asset_match: AssetMatcher::ExactOrFallback("HarmonyMod.zip", "HarmonyMod.zip"),
                    extract_only_file: None,
                    create_subdirs: &[],
                    install_target: InstallTarget::GameSubdir("Mods"),
                    unwrap_single_root: false,
                },
                detect_fn: detect_rimworld_harmony,
            },
            PrereqDef {
                id: "rimworld-hugslib",
                name: "HugsLib (RimWorld)",
                description_ar: "مكتبة مساعدة شائعة مطلوبة لمئات مودات RimWorld — تُثبّت بضغطة زر في Mods/",
                description_en: "Common shared library required by hundreds of RimWorld mods — 1-click install into Mods/",
                official_url: "https://github.com/UnlimitedHugs/RimworldHugsLib/releases",
                drop_hint_ar: None,
                drop_hint_en: None,
                spec: PrereqDownloadSpec::GitHubZip {
                    repo: "UnlimitedHugs/RimworldHugsLib",
                    asset_match: AssetMatcher::PrefixAndNotContains("HugsLib_", "pdb"),
                    extract_only_file: None,
                    create_subdirs: &[],
                    install_target: InstallTarget::GameSubdir("Mods"),
                    unwrap_single_root: false,
                },
                detect_fn: detect_rimworld_hugslib,
            },
        ],
        ProfileKind::Witcher3 => vec![PrereqDef {
            id: "witcher3-script-merger",
            name: "Witcher 3 Script Merger",
            description_ar: "ضروري لدمج تعارضات السكربتات عند تثبيت أكثر من مود في The Witcher 3",
            description_en: "Essential tool to resolve script conflicts when running multiple Witcher 3 mods",
            official_url: "https://www.nexusmods.com/witcher3/mods/484",
            drop_hint_ar: Some("حمّل Script Merger من Nexus Mods واسحبه هنا ليتعرف عليه EzzFrame ويُظهر زر تشغيله"),
            drop_hint_en: Some("Download Script Merger from Nexus Mods and drop it here — EzzFrame installs & lets you launch it"),
            spec: PrereqDownloadSpec::ManualDrop,
            detect_fn: detect_witcher3_script_merger,
        }],
        ProfileKind::Sims4Documents => vec![PrereqDef {
            id: "sims4-xml-injector",
            name: "XML Injector (The Sims 4)",
            description_ar: "مكتبة سكربت أساسية مطلوبة لأغلب مودات التفاعلات في The Sims 4",
            description_en: "Foundational script library required by most interaction mods in The Sims 4",
            official_url: "https://scumbumbomods.com/xml-injector",
            drop_hint_ar: Some("حمّل XML Injector من الموقع الرسمي واسحبه هنا ليضعه EzzFrame داخل Documents\\Electronic Arts\\The Sims 4\\Mods"),
            drop_hint_en: Some("Download XML Injector from the official site and drop it here to install into The Sims 4 Mods/"),
            spec: PrereqDownloadSpec::ManualDrop,
            detect_fn: detect_sims4_xml_injector,
        }],
        ProfileKind::CobraOvldata => vec![PrereqDef {
            id: "cobra-acse",
            name: "ACSE (Cobra Script Extender)",
            description_ar: "مطلوب لتشغيل مودات السكربتات والحيوانات الجديدة في Planet Zoo و Jurassic World Evolution 2",
            description_en: "Required script framework for custom species & gameplay mods in Planet Zoo & JWE2",
            official_url: if profile_id == "jwe2" {
                "https://www.nexusmods.com/jurassicworldevolution2/mods/263"
            } else {
                "https://www.nexusmods.com/planetzoo/mods/983"
            },
            drop_hint_ar: Some("حمّل ACSE من Nexus Mods واسحبه هنا ليثبته EzzFrame داخل win64/ovldata/ تلقائياً"),
            drop_hint_en: Some("Download ACSE from Nexus Mods and drop it here — EzzFrame installs it into win64/ovldata/"),
            spec: PrereqDownloadSpec::ManualDrop,
            detect_fn: detect_cobra_acse,
        }],
        ProfileKind::NierAutomata => vec![PrereqDef {
            id: "special-k",
            name: "Special K (FAR / Texture Mod Loader)",
            description_ar: "مطلوب لمودات الخامات عالية الدقة وإصلاحات NieR:Automata و NieR Replicant",
            description_en: "Required for HD texture packs and core fixes in NieR:Automata & NieR Replicant",
            official_url: "https://www.special-k.info/",
            drop_hint_ar: Some("ثبّت Special K من الموقع الرسمي لتفعيل مودات الخامات وملفات SK_Res في اللعبة"),
            drop_hint_en: Some("Install Special K from special-k.info to enable HD texture packs and SK_Res mods"),
            spec: PrereqDownloadSpec::ManualDrop,
            detect_fn: detect_special_k,
        }],
        ProfileKind::PreyPrecache => vec![PrereqDef {
            id: "prey-chairloader",
            name: "Chairloader (Prey Mod Loader)",
            description_ar: "المشغّل والمدير الحديث لمودات ودمج ملفات Prey (2017) — يُثبّت بضغطة زر من GitHub",
            description_en: "Modern mod loader and merger for Prey (2017) — 1-click install from GitHub",
            official_url: "https://github.com/thelivingdiamond/Chairloader/releases",
            drop_hint_ar: None,
            drop_hint_en: None,
            spec: PrereqDownloadSpec::GitHubZip {
                repo: "thelivingdiamond/Chairloader",
                asset_match: AssetMatcher::PrefixAndNotContains("Chairloader-", "pdb"),
                extract_only_file: None,
                create_subdirs: &[],
                install_target: InstallTarget::GameSubdir("Chairloader"),
                unwrap_single_root: true,
            },
            detect_fn: detect_prey_chairloader,
        }],
        ProfileKind::Xcom2Mods => vec![PrereqDef {
            id: "xcom2-aml",
            name: "Alternative Mod Launcher (AML)",
            description_ar: "البديل الموصى به لإدارة وتشغيل مودات XCOM 2 وحل تعارضاتها — يُثبّت بضغطة زر من GitHub",
            description_en: "Community-recommended mod launcher & conflict detector for XCOM 2 — 1-click install from GitHub",
            official_url: "https://github.com/X2CommunityCore/xcom2-launcher/releases",
            drop_hint_ar: None,
            drop_hint_en: None,
            spec: PrereqDownloadSpec::GitHubZip {
                repo: "X2CommunityCore/xcom2-launcher",
                asset_match: AssetMatcher::PrefixAndNotContains("XCOM2_AlternativeModLauncher_", "pdb"),
                extract_only_file: None,
                create_subdirs: &[],
                install_target: InstallTarget::GameSubdir("AML"),
                unwrap_single_root: true,
            },
            detect_fn: detect_xcom2_aml,
        }],
        ProfileKind::ParadoxDocuments(_) => vec![PrereqDef {
            id: "irony-mod-manager",
            name: "Irony Mod Manager",
            description_ar: "مدير ترتيب ودمج تعارضات المودات لألعاب Paradox — يُثبّت بضغطة زر من GitHub",
            description_en: "Load-order & conflict-resolution manager for Paradox games — 1-click install from GitHub",
            official_url: "https://github.com/bcssov/IronyModManager/releases",
            drop_hint_ar: None,
            drop_hint_en: None,
            spec: PrereqDownloadSpec::GitHubZip {
                repo: "bcssov/IronyModManager",
                asset_match: AssetMatcher::ExactOrFallback("win-x64.zip", "win-x64.zip"),
                extract_only_file: None,
                create_subdirs: &[],
                install_target: InstallTarget::GameSubdir("IronyModManager"),
                unwrap_single_root: true,
            },
            detect_fn: detect_irony_mm,
        }],
        ProfileKind::NoMansSky => vec![PrereqDef {
            id: "nms-amumss",
            name: "AMUMSS (NMS Mod Merger & Builder)",
            description_ar: "يدمج مودات No Man's Sky المتعارضة ويعيد بناء سكربتات Lua — يُثبّت بضغطة زر من GitHub",
            description_en: "Merges conflicting No Man's Sky mods & builds Lua scripts — 1-click install from GitHub",
            official_url: "https://github.com/HolterPhylo/AMUMSS/releases",
            drop_hint_ar: None,
            drop_hint_en: None,
            spec: PrereqDownloadSpec::GitHubZip {
                repo: "HolterPhylo/AMUMSS",
                asset_match: AssetMatcher::ContainsAndEndsWith("FULL", ".7z"),
                extract_only_file: None,
                create_subdirs: &[],
                install_target: InstallTarget::GameSubdir("AMUMSS"),
                unwrap_single_root: true,
            },
            detect_fn: detect_nms_amumss,
        }],
        ProfileKind::TotalWarData => vec![PrereqDef {
            id: "totalwar-rpfm",
            name: "RPFM (Total War Pack Manager)",
            description_ar: "أداة إدارة وفحص حزم .pack في ألعاب Total War — تُثبّت بضغطة زر من GitHub",
            description_en: "Packfile manager & modding tool for Total War .pack mods — 1-click install from GitHub",
            official_url: "https://github.com/Frodo45127/rpfm/releases",
            drop_hint_ar: None,
            drop_hint_en: None,
            spec: PrereqDownloadSpec::GitHubZip {
                repo: "Frodo45127/rpfm",
                asset_match: AssetMatcher::ContainsAndEndsWith("windows-msvc", ".zip"),
                extract_only_file: None,
                create_subdirs: &[],
                install_target: InstallTarget::GameSubdir("RPFM"),
                unwrap_single_root: true,
            },
            detect_fn: detect_totalwar_rpfm,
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
            guide_note_ar: "بعد تثبيت الأدوات الأساسية بالأسفل، اسحب أي مود (.zip أو .7z أو .asi) هنا. يوجّه EzzFrame ملفات .asi إلى جذر اللعبة ومودات LML إلى مجلد lml تلقائياً.",
            guide_note_en: "Once the prerequisites below are ready, drop any mod (.zip, .7z, or .asi) here. EzzFrame automatically routes .asi plugins to the game root and LML packages into lml/.",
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
        ProfileKind::RockstarAsi { .. } => ProfileKindMeta {
            engine_label: "RAGE / ASI Loader",
            supported_extensions: &[".zip", ".7z", ".rar", ".asi", ".dll"],
            default_destination_hint: "Game Root / scripts/",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "ثبّت Ultimate ASI Loader بضغطة زر بالأسفل، ثم اسحب أي مود (.asi أو scripts/) هنا لتثبيته في مساره الصحيح تلقائياً.",
            guide_note_en: "Install Ultimate ASI Loader with 1 click below, then drop any .asi or scripts/ mod archive here.",
        },
        ProfileKind::Cyberpunk2077 => ProfileKindMeta {
            engine_label: "REDengine 4",
            supported_extensions: &[".zip", ".7z", ".rar", ".archive", ".xl", ".reds"],
            default_destination_hint: "archive/pc/mod • r6/ • red4ext/",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "ثبّت الأدوات الأساسية بضغطة زر بالأسفل (RED4ext و CET وغيرها)، ثم اسحب أي مود من Nexus Mods هنا ليضعه EzzFrame في مساره الصحيح تلقائياً.",
            guide_note_en: "Install the core frameworks below with 1 click (RED4ext, CET, etc.), then drop any Nexus Mods archive here and EzzFrame places every folder automatically.",
        },
        ProfileKind::Witcher3 => ProfileKindMeta {
            engine_label: "REDengine 3",
            supported_extensions: &[".zip", ".7z", ".rar"],
            default_destination_hint: "mods/ • dlc/",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "اسحب أرشيف المود من Nexus Mods هنا وسيضعه EzzFrame تلقائياً داخل مجلد mods/ أو dlc/ مع إمكانية الحذف بضغطة زر.",
            guide_note_en: "Drop any Nexus Mods archive here and EzzFrame automatically places mod* folders into mods/ and dlc* folders into dlc/ with 1-click removal.",
        },
        ProfileKind::WitcherClassic(dest) => ProfileKindMeta {
            engine_label: "Aurora / REDengine",
            supported_extensions: &[".zip", ".7z", ".rar"],
            default_destination_hint: dest,
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "اسحب أرشيف المود من Nexus Mods هنا وسيضعه EzzFrame تلقائياً في مجلد التعديلات الصحيح مع نسخ احتياطي.",
            guide_note_en: "Drop any Nexus Mods archive here and EzzFrame places it into the game's override folder automatically with backups.",
        },
        ProfileKind::Bethesda(bg) => ProfileKindMeta {
            engine_label: "Creation Engine",
            supported_extensions: &[".zip", ".7z", ".rar", ".esp", ".esm", ".esl", ".ba2", ".bsa"],
            default_destination_hint: "Data/",
            online_warning_ar: if matches!(bg, BethesdaGame::Fallout76) {
                Some("تنبيه: Fallout 76 لعبة أونلاين؛ استخدم مودات الواجهة والتعديلات البصرية فقط وتجنب أي مودات تعدّل أسلوب اللعب.")
            } else {
                None
            },
            online_warning_en: if matches!(bg, BethesdaGame::Fallout76) {
                Some("Note: Fallout 76 is online-only — stick to cosmetic/UI .ba2 mods and avoid gameplay cheats.")
            } else {
                None
            },
            guide_note_ar: "ثبّت الـ Script Extender بالأسفل إذا تطلبه المود، ثم اسحب أي مود هنا ليضعه EzzFrame تلقائياً داخل Data/ مع نسخ احتياطي كامل.",
            guide_note_en: "Install the Script Extender below if required by your mods, then drop any mod archive here to install cleanly into Data/.",
        },
        ProfileKind::ReEngine(_) => ProfileKindMeta {
            engine_label: "RE Engine",
            supported_extensions: &[".zip", ".7z", ".rar", ".lua"],
            default_destination_hint: "reframework/autorun • Fluffy Mods • natives/",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "لمودات السكربتات (.lua) ثبّت REFramework بضغطة زر بالأسفل. ولمودات الملابس والشخصيات (modinfo.ini / natives) حمّل Fluffy Mod Manager واسحبه هنا مرة واحدة — سيتعرف عليه EzzFrame ويوجه موداته تلقائياً.",
            guide_note_en: "Install REFramework with 1 click for .lua script mods. For outfit/character packs (modinfo.ini / natives), download Fluffy Mod Manager once and drop it here — EzzFrame installs and routes its mods automatically.",
        },
        ProfileKind::UnrealEngine => ProfileKindMeta {
            engine_label: "Unreal Engine",
            supported_extensions: &[".zip", ".7z", ".rar", ".pak", ".ucas", ".utoc"],
            default_destination_hint: r"Content\Paks\~mods",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "مودات .pak العادية تعمل مباشرة بدون أي أداة إضافية — اسحبها هنا ليضعها EzzFrame داخل ~mods. وإذا طلب المود UE4SS، ثبّته بضغطة زر بالأسفل.",
            guide_note_en: "Standard .pak mods need no extra tools — drop them here into ~mods. If a mod requires Lua/Blueprint scripting, install UE4SS with 1 click below.",
        },
        ProfileKind::UnrealEngineOnline => ProfileKindMeta {
            engine_label: "Unreal Engine",
            supported_extensions: &[".zip", ".7z", ".rar", ".pak", ".ucas", ".utoc"],
            default_destination_hint: r"Content\Paks\~mods",
            online_warning_ar: Some("تنبيه مهم: شغّل اللعبة بوضع تعطيل Anti-Cheat (أوفلاين) عند استخدام المودات وتجنب اللعب التنافسي الأونلاين."),
            online_warning_en: Some("Important: Launch with Anti-Cheat disabled (offline / custom games only) when using mods."),
            guide_note_ar: "اسحب مودات .pak هنا ليضعها EzzFrame تلقائياً داخل ~mods، أو ثبّت UE4SS بضغطة زر لمودات السكربتات.",
            guide_note_en: "Drop .pak mods here for ~mods routing, or install UE4SS with 1 click below for script mods.",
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
        ProfileKind::SekiroModEngine => ProfileKindMeta {
            engine_label: "FromSoftware / Mod Engine",
            supported_extensions: &[".zip", ".7z", ".rar", ".dcx"],
            default_destination_hint: "mods/ (parts • mtd • chr)",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "ثبّت Sekiro Mod Engine أولاً (حمّله من الرابط بالأسفل واسحبه هنا ليجهّز EzzFrame ملف modengine.ini تلقائياً)، ثم اسحب أي مود (parts / mtd / chr / .dcx) ليُثبّت داخل مجلد mods/.",
            guide_note_en: "Install Sekiro Mod Engine first (download via the link below and drop the zip here so EzzFrame configures modengine.ini + mods/), then drop any Sekiro mod archive or .dcx file.",
        },
        ProfileKind::FromSoftModEngine2(title) => {
            let bat_name = match title {
                FromSoftTitle::EldenRing => "launchmod_eldenring.bat",
                FromSoftTitle::DarkSouls3 => "launchmod_darksouls3.bat",
                FromSoftTitle::ArmoredCore6 => "launchmod_armoredcore6.bat",
            };
            ProfileKindMeta {
                engine_label: "FromSoftware / Mod Engine 2",
                supported_extensions: &[".zip", ".7z", ".rar", ".dcx", ".dll"],
                default_destination_hint: "Game/mod/ (Mod Engine 2)",
                online_warning_ar: Some("تنبيه مهم: شغّل اللعبة دائماً بالوضع الأوفلاين عبر ملف launchmod_*.bat الخاص بـ Mod Engine 2 (بدون Easy Anti-Cheat) لتجنب الحظر."),
                online_warning_en: Some("Important: Always launch offline via Mod Engine 2's launchmod_*.bat (with Anti-Cheat disabled) to avoid online bans."),
                guide_note_ar: match title {
                    FromSoftTitle::EldenRing => "ثبّت Mod Engine 2 بضغطة زر بالأسفل، ثم اسحب أي مود (parts / chr / regulation.bin) ليضعه EzzFrame داخل Game/mod/. لمودات الـ .dll ثبّت Elden Mod Loader أيضاً، وشغّل اللعبة عبر launchmod_eldenring.bat.",
                    FromSoftTitle::DarkSouls3 => "ثبّت Mod Engine 2 بضغطة زر بالأسفل، ثم اسحب أي مود ليضعه EzzFrame داخل Game/mod/، وشغّل اللعبة عبر launchmod_darksouls3.bat.",
                    FromSoftTitle::ArmoredCore6 => "ثبّت Mod Engine 2 بضغطة زر بالأسفل، ثم اسحب أي مود ليضعه EzzFrame داخل Game/mod/، وشغّل اللعبة عبر launchmod_armoredcore6.bat.",
                },
                guide_note_en: match title {
                    FromSoftTitle::EldenRing => "Install Mod Engine 2 with 1 click below, then drop asset mods into Game/mod/ (or install Elden Mod Loader for .dll mods). Launch via launchmod_eldenring.bat.",
                    _ => if bat_name == "launchmod_darksouls3.bat" {
                        "Install Mod Engine 2 with 1 click below, drop mods into Game/mod/, and launch via launchmod_darksouls3.bat."
                    } else {
                        "Install Mod Engine 2 with 1 click below, drop mods into Game/mod/, and launch via launchmod_armoredcore6.bat."
                    },
                },
            }
        }
        ProfileKind::BaldursGate3 => ProfileKindMeta {
            engine_label: "Divinity 4 / BG3",
            supported_extensions: &[".zip", ".7z", ".rar", ".pak"],
            default_destination_hint: r"%LocalAppData%\Larian Studios\BG3\Mods",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "ثبّت BG3 Script Extender بضغطة زر بالأسفل، ثم اسحب ملفات .pak لتُنسخ تلقائياً إلى مجلد Larian Mods، أو مودات Data/Generated لتُثبّت داخل مجلد اللعبة.",
            guide_note_en: "Install BG3 Script Extender with 1 click below, then drop .pak mods (routed to Larian Mods) or loose Data/Generated replacers.",
        },
        ProfileKind::DivinityOs2 => ProfileKindMeta {
            engine_label: "Divinity 3 / DOS2",
            supported_extensions: &[".zip", ".7z", ".rar", ".pak"],
            default_destination_hint: r"Documents\Larian Studios\DOS2 DE\Mods",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "ثبّت Norbyte's Script Extender بضغطة زر بالأسفل، ثم اسحب مودات .pak هنا ليضعها EzzFrame تلقائياً في مجلد Mods الخاص باللعبة.",
            guide_note_en: "Install Norbyte's Script Extender with 1 click below, then drop .pak mod archives here.",
        },
        ProfileKind::DragonEngineSrmm => ProfileKindMeta {
            engine_label: "Dragon Engine / SRMM",
            supported_extensions: &[".zip", ".7z", ".rar"],
            default_destination_hint: "mods/ (Shin Ryu Mod Manager)",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "ثبّت Shin Ryu Mod Manager بضغطة زر بالأسفل، ثم اسحب موداتك هنا ليضعها EzzFrame داخل مجلد mods/، وشغّل ShinRyuModManager.exe مرة لتفعيل القائمة.",
            guide_note_en: "Install Shin Ryu Mod Manager with 1 click below, drop mods here into mods/, then run ShinRyuModManager.exe once to refresh the load order.",
        },
        ProfileKind::InsomniacOverstrike => ProfileKindMeta {
            engine_label: "Insomniac / Overstrike",
            supported_extensions: &[".zip", ".7z", ".rar", ".stage", ".smpcmod", ".suit"],
            default_destination_hint: "Overstrike/Mods/",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "ثبّت Overstrike بضغطة زر بالأسفل، ثم اسحب مودات البدلات والملفات (.stage / .smpcmod / .suit) هنا وشغّل Overstrike.exe لتفعيلها على اللعبة.",
            guide_note_en: "Install Overstrike with 1 click below, drop .stage / .smpcmod / .suit mods here into Overstrike/Mods/, then apply them via Overstrike.exe.",
        },
        ProfileKind::AlanWake2 => ProfileKindMeta {
            engine_label: "Northlight / AW2",
            supported_extensions: &[".zip", ".7z", ".rar", ".asi"],
            default_destination_hint: "data/ • plugins/",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "ثبّت Alan Wake 2 Loose File Loader بضغطة زر بالأسفل، ثم اسحب مودات مجلد data/ أو ملفات .asi هنا لتثبيتها تلقائياً.",
            guide_note_en: "Install Alan Wake 2 Loose File Loader with 1 click below, then drop data/ or .asi mod archives here.",
        },
        ProfileKind::ControlNorthlight => ProfileKindMeta {
            engine_label: "Northlight / Control",
            supported_extensions: &[".zip", ".7z", ".rar", ".asi"],
            default_destination_hint: "data_pc/ • plugins/",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "ثبّت Ultimate ASI Loader بضغطة زر وأضف Control Loose Files Loader بالأسفل، ثم اسحب أي مود (data_pc/ أو .asi) هنا.",
            guide_note_en: "Install Ultimate ASI Loader with 1 click and add Control Loose Files Loader below, then drop data_pc/ or .asi mods here.",
        },
        ProfileKind::BorderlandsWillow2 => ProfileKindMeta {
            engine_label: "UE3 / Willow2 PythonSDK",
            supported_extensions: &[".zip", ".7z", ".rar", ".sdkmod"],
            default_destination_hint: "sdk_mods/",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "ثبّت Willow2 PythonSDK بضغطة زر بالأسفل، ثم اسحب أي مود (.sdkmod أو أرشيف) هنا ليضعه EzzFrame داخل sdk_mods/ وتفعّله من قائمة Mods داخل اللعبة.",
            guide_note_en: "Install Willow2 PythonSDK with 1 click below, then drop .sdkmod or PythonSDK mod archives here into sdk_mods/.",
        },
        ProfileKind::Hades1 => ProfileKindMeta {
            engine_label: "Supergiant / ModImporter",
            supported_extensions: &[".zip", ".7z", ".rar"],
            default_destination_hint: "Content/Mods/",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "ثبّت Hades Mod Importer بضغطة زر بالأسفل، ثم اسحب المودات هنا لتُثبّت داخل Content/Mods/، وشغّل modimporter.exe داخل مجلد Content لتطبيقها.",
            guide_note_en: "Install Hades Mod Importer with 1 click below, drop mods here into Content/Mods/, then run Content/modimporter.exe to apply.",
        },
        ProfileKind::Hades2 => ProfileKindMeta {
            engine_label: "Supergiant / Hell2Modding",
            supported_extensions: &[".zip", ".7z", ".rar"],
            default_destination_hint: "Ship/ReturnOfModding/plugins/",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "ثبّت Hell2Modding بضغطة زر بالأسفل، ثم اسحب مودات Hades II هنا لتُثبّت تلقائياً داخل Ship/ReturnOfModding/plugins/.",
            guide_note_en: "Install Hell2Modding with 1 click below, then drop Hades II mods here to install into Ship/ReturnOfModding/plugins/.",
        },
        ProfileKind::NiohModEnabler => ProfileKindMeta {
            engine_label: "Katana / 3DMigoto",
            supported_extensions: &[".zip", ".7z", ".rar"],
            default_destination_hint: "Mods/",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "حمّل Nioh Mod Enabler من الرابط بالأسفل واسحبه هنا لتثبيته تلقائياً، ثم اسحب أي مود ملابس أو شخصيات ليوضع داخل مجلد Mods/.",
            guide_note_en: "Download Nioh Mod Enabler below and drop it here to install, then drop character/outfit mods into Mods/.",
        },
        ProfileKind::StardewSmapi => ProfileKindMeta {
            engine_label: "Stardew / SMAPI",
            supported_extensions: &[".zip", ".7z", ".rar"],
            default_destination_hint: "Mods/",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "تأكد من تثبيت SMAPI بالأسفل، ثم اسحب أي مود من Nexus Mods هنا ليضعه EzzFrame داخل مجلد Mods/ بشكل منظم.",
            guide_note_en: "Make sure SMAPI is installed below, then drop any Nexus Mods archive here to install cleanly into Mods/.",
        },
        ProfileKind::BannerlordModules => ProfileKindMeta {
            engine_label: "Bannerlord / Modules",
            supported_extensions: &[".zip", ".7z", ".rar"],
            default_destination_hint: "Modules/",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "اسحب أي مود لـ Bannerlord هنا وسيضعه EzzFrame تلقائياً داخل مجلد Modules/ (ثم فعّله من قائمة Mods في لانشر اللعبة).",
            guide_note_en: "Drop any Bannerlord mod here — EzzFrame installs it directly into Modules/ so you can enable it in the game launcher.",
        },
        ProfileKind::Xcom2Mods => ProfileKindMeta {
            engine_label: "XCOM 2 / Mods",
            supported_extensions: &[".zip", ".7z", ".rar"],
            default_destination_hint: "XComGame/Mods/",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "اسحب أرشيف المود هنا ليضعه EzzFrame تلقائياً في مجلد Mods الصحيح داخل XCOM 2 (أو War of the Chosen إذا كان مثبتاً).",
            guide_note_en: "Drop any mod archive here — EzzFrame routes it automatically into XComGame/Mods (or War of the Chosen if installed).",
        },
        ProfileKind::Sims4Documents => ProfileKindMeta {
            engine_label: "The Sims 4 / Documents",
            supported_extensions: &[".zip", ".7z", ".rar", ".package", ".ts4script"],
            default_destination_hint: r"Documents\Electronic Arts\The Sims 4\Mods",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "اسحب ملفات .package أو .ts4script أو أرشيفات المود هنا — يضعها EzzFrame تلقائياً داخل مجلد Documents\\Electronic Arts\\The Sims 4\\Mods.",
            guide_note_en: "Drop .package, .ts4script, or mod archives here — EzzFrame places them directly into Documents\\Electronic Arts\\The Sims 4\\Mods.",
        },
        ProfileKind::GhostOfTsushima => ProfileKindMeta {
            engine_label: "Sucker Punch / PSARC",
            supported_extensions: &[".zip", ".7z", ".rar", ".psarc"],
            default_destination_hint: "cache_pc/psarc/",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "لا تحتاج أداة خارجية لمودات .psarc — اسحب المود هنا وسيضعه EzzFrame تلقائياً داخل cache_pc/psarc/ مع إمكانية الحذف بضغطة زر.",
            guide_note_en: "No extra loader needed for .psarc mods — drop them here and EzzFrame installs them cleanly into cache_pc/psarc/.",
        },
        ProfileKind::NoMansSky => ProfileKindMeta {
            engine_label: "No Man's Sky / Native",
            supported_extensions: &[".zip", ".7z", ".rar", ".pak"],
            default_destination_hint: "GAMEDATA/MODS/",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "اللعبة تدعم المودات مباشرة داخل GAMEDATA/MODS/ بدون أدوات خارجية. اسحب المود هنا (وتأكد من أن DisableAllMods=false في Binaries\\SETTINGS\\GCMODESETTINGS.MXML).",
            guide_note_en: "No Man's Sky loads mods natively from GAMEDATA/MODS/. Drop mods here (ensure DisableAllMods=false in Binaries\\SETTINGS\\GCMODESETTINGS.MXML).",
        },
        ProfileKind::DyingLight2 => ProfileKindMeta {
            engine_label: "C-Engine / PAK",
            supported_extensions: &[".zip", ".7z", ".rar", ".pak"],
            default_destination_hint: "ph/source/",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "مودات Dying Light 2 (.pak مثل data2.pak أو data3.pak) لا تحتاج أداة إضافية — اسحبها هنا ليضعها EzzFrame تلقائياً داخل ph/source/.",
            guide_note_en: "Dying Light 2 .pak mods need no external loader — drop them here to install directly into ph/source/.",
        },
        ProfileKind::NierAutomata => ProfileKindMeta {
            engine_label: "Platinum / Loose Data",
            supported_extensions: &[".zip", ".7z", ".rar"],
            default_destination_hint: "data/",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "تقرأ NieR:Automata مودات الشخصيات والملابس (مجلدات pl / wp / ui وغيرها) مباشرة من مجلد data/ بدون مشغّل خارجي — اسحب المود هنا ليُثبّت تلقائياً.",
            guide_note_en: "NieR:Automata loads loose model/texture mods (pl/, wp/, ui/, etc.) natively from data/ — drop your mod archive here.",
        },
        ProfileKind::TotalWarData => ProfileKindMeta {
            engine_label: "Total War / PACK",
            supported_extensions: &[".zip", ".7z", ".rar", ".pack"],
            default_destination_hint: "data/",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "اسحب ملفات .pack أو أرشيفات المود هنا ليضعها EzzFrame داخل مجلد data/ (ثم فعّلها من Mod Manager في اللانشر).",
            guide_note_en: "Drop .pack files or mod archives here to install into data/, then enable them in the Total War launcher.",
        },
        ProfileKind::CobraOvldata => ProfileKindMeta {
            engine_label: "Cobra / ovldata",
            supported_extensions: &[".zip", ".7z", ".rar"],
            default_destination_hint: "Win64/ovldata/",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "اسحب أرشيف المود هنا ليضعه EzzFrame تلقائياً داخل Win64/ovldata/ مع إمكانية الإزالة بضغطة زر.",
            guide_note_en: "Drop any mod archive here to install cleanly into Win64/ovldata/ with 1-click removal.",
        },
        ProfileKind::SpaceMarine2 => ProfileKindMeta {
            engine_label: "Swarm / PAK",
            supported_extensions: &[".zip", ".7z", ".rar", ".pak"],
            default_destination_hint: "client_pc/root/mods/",
            online_warning_ar: Some("تنبيه مهم: استخدم المودات في الطور الخاص (Private Mode / Offline) فقط لتجنب حظر الأونلاين."),
            online_warning_en: Some("Important: Use mods in Private / Offline mode only to avoid multiplayer restrictions."),
            guide_note_ar: "اسحب ملفات .pak أو أرشيف المود هنا ليضعها EzzFrame تلقائياً داخل client_pc/root/mods/.",
            guide_note_en: "Drop .pak mod archives here to install directly into client_pc/root/mods/.",
        },
        ProfileKind::HorizonPacked => ProfileKindMeta {
            engine_label: "Decima / Packed_DX12",
            supported_extensions: &[".zip", ".7z", ".rar", ".bin"],
            default_destination_hint: "Packed_DX12/",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "اسحب ملفات .bin أو أرشيف المود هنا ليضعها EzzFrame تلقائياً داخل مجلد Packed_DX12/ مع نسخ احتياطي.",
            guide_note_en: "Drop .bin patch files or mod archives here to install directly into Packed_DX12/ with backups.",
        },
        ProfileKind::PersonaReloaded => ProfileKindMeta {
            engine_label: "Persona / Reloaded-II",
            supported_extensions: &[".zip", ".7z", ".rar"],
            default_destination_hint: "Reloaded-II/Mods/",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "ثبّت Reloaded-II بضغطة زر بالأسفل، ثم اسحب مودات Persona 5 Royal هنا ليضعها EzzFrame داخل Reloaded-II/Mods/ وشغّل Reloaded-II.exe لتفعيلها.",
            guide_note_en: "Install Reloaded-II with 1 click below, drop mods here into Reloaded-II/Mods/, then launch Reloaded-II.exe to activate them.",
        },
        ProfileKind::DoomEternal => ProfileKindMeta {
            engine_label: "idTech 7 / EternalMod",
            supported_extensions: &[".zip", ".7z", ".rar"],
            default_destination_hint: "Mods/",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "حمّل EternalModInjector بالأسفل واسحبه هنا، ثم اسحب ملفات المودات المضغوطة ليضعها EzzFrame داخل مجلد Mods/ وشغّل EternalModInjector.bat.",
            guide_note_en: "Drop EternalModInjector below, then drop mod archives here into Mods/ and run EternalModInjector.bat.",
        },
        ProfileKind::ParadoxDocuments(_) => ProfileKindMeta {
            engine_label: "Clausewitz / Paradox",
            supported_extensions: &[".zip", ".7z", ".rar"],
            default_destination_hint: r"Documents\Paradox Interactive\<Game>\mod",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "اسحب أرشيف المود هنا ليضعه EzzFrame تلقائياً في مجلد Paradox Interactive داخل المستندات (Documents)، ثم فعّله من Paradox Launcher.",
            guide_note_en: "Drop any mod archive here — EzzFrame routes it to Documents\\Paradox Interactive\\<Game>\\mod so it appears in the Paradox Launcher.",
        },
        ProfileKind::FactorioAppData => ProfileKindMeta {
            engine_label: "Factorio / AppData",
            supported_extensions: &[".zip", ".7z", ".rar"],
            default_destination_hint: r"%AppData%\Factorio\mods",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "اسحب مود Factorio (.zip) هنا ليضعه EzzFrame تلقائياً داخل مجلد %APPDATA%\\Factorio\\mods (ثم فعّله من قائمة Mods داخل اللعبة).",
            guide_note_en: "Drop Factorio mod archives here — EzzFrame installs them directly into %APPDATA%\\Factorio\\mods.",
        },
        ProfileKind::Civ5Documents => ProfileKindMeta {
            engine_label: "Civ V / Documents",
            supported_extensions: &[".zip", ".7z", ".rar"],
            default_destination_hint: r"Documents\My Games\Sid Meier's Civilization 5\MODS",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "اسحب أرشيف المود هنا ليضعه EzzFrame تلقائياً داخل مجلد MODS في المستندات (Documents\\My Games\\Sid Meier's Civilization 5\\MODS).",
            guide_note_en: "Drop mod archives here — EzzFrame installs them into Documents\\My Games\\Sid Meier's Civilization 5\\MODS.",
        },
        ProfileKind::Civ7LocalAppData => ProfileKindMeta {
            engine_label: "Civ VII / LocalAppData",
            supported_extensions: &[".zip", ".7z", ".rar"],
            default_destination_hint: r"%LocalAppData%\Firaxis Games\Civ VII\Mods",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "اسحب أرشيف المود هنا ليضعه EzzFrame تلقائياً داخل مجلد %LOCALAPPDATA%\\Firaxis Games\\Sid Meier's Civilization VII\\Mods.",
            guide_note_en: "Drop mod archives here — EzzFrame installs them directly into %LOCALAPPDATA%\\Firaxis Games\\Sid Meier's Civilization VII\\Mods.",
        },
        ProfileKind::TerrariaTmod => ProfileKindMeta {
            engine_label: "Terraria / tModLoader",
            supported_extensions: &[".zip", ".7z", ".rar", ".tmod"],
            default_destination_hint: r"Documents\My Games\Terraria\tModLoader\Mods",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "تأكد من تثبيت tModLoader بالأسفل، ثم اسحب ملفات .tmod أو أرشيفات المود هنا ليضعها EzzFrame تلقائياً في مجلد tModLoader\\Mods.",
            guide_note_en: "Ensure tModLoader is installed below, then drop .tmod files or archives here into Documents\\My Games\\Terraria\\tModLoader\\Mods.",
        },
        ProfileKind::Aoe2DeUserMods => ProfileKindMeta {
            engine_label: "AoE II DE / Local Mods",
            supported_extensions: &[".zip", ".7z", ".rar"],
            default_destination_hint: r"Games\Age of Empires 2 DE\<id>\mods\local",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "اسحب أرشيف المود هنا ليضعه EzzFrame تلقائياً في مجلد mods\\local الخاص بحسابك داخل مجلد Games\\Age of Empires 2 DE.",
            guide_note_en: "Drop mod archives here — EzzFrame routes them into your Age of Empires 2 DE profile's mods\\local folder.",
        },
        ProfileKind::SlayTheSpire => ProfileKindMeta {
            engine_label: "Java / ModTheSpire",
            supported_extensions: &[".zip", ".7z", ".rar", ".jar"],
            default_destination_hint: "mods/ (ModTheSpire)",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "ثبّت ModTheSpire بضغطة زر بالأسفل، ثم اسحب ملفات .jar أو أرشيفات المود هنا ليضعها EzzFrame داخل mods/ وشغّل اللعبة عبر MTS.cmd.",
            guide_note_en: "Install ModTheSpire with 1 click below, then drop .jar mods here into mods/ and launch via MTS.cmd.",
        },
        ProfileKind::ArkhamUe3 => ProfileKindMeta {
            engine_label: "Unreal Engine 3 / DLC",
            supported_extensions: &[".zip", ".7z", ".rar"],
            default_destination_hint: "DLC/ • BmGame/",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "اسحب مودات البدلات والملفات هنا — يوجّه EzzFrame مجلدات DLC و BmGame (ومجلدات البدلات المرقّمة) إلى مسارها الصحيح تلقائياً.",
            guide_note_en: "Drop suit and asset mods here — EzzFrame automatically routes DLC/, BmGame/, and numbered skin folders into the right place.",
        },
        ProfileKind::DuniaPatch(sub) => ProfileKindMeta {
            engine_label: "Dunia / Patch Data",
            supported_extensions: &[".zip", ".7z", ".rar"],
            default_destination_hint: sub,
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "اسحب أرشيف المود (patch.dat / patch.fat) هنا ليضعه EzzFrame تلقائياً داخل مجلد البيانات الصحيح مع نسخة احتياطية كاملة للملفات الأصلية.",
            guide_note_en: "Drop patch.dat / patch.fat mod archives here — EzzFrame routes them into the game's data folder with automatic backups.",
        },
        ProfileKind::PreyPrecache => ProfileKindMeta {
            engine_label: "CryEngine / Precache",
            supported_extensions: &[".zip", ".7z", ".rar", ".pak"],
            default_destination_hint: "GameSDK/Precache/",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "لا تحتاج أداة إضافية — اسحب ملفات .pak أو أرشيف المود هنا ليضعها EzzFrame تلقائياً داخل GameSDK/Precache/.",
            guide_note_en: "No extra loader needed — drop .pak files or mod archives here to install cleanly into GameSDK/Precache/.",
        },
        ProfileKind::DivinityOs1Ee => ProfileKindMeta {
            engine_label: "Divinity / Larian Mods",
            supported_extensions: &[".zip", ".7z", ".rar", ".pak"],
            default_destination_hint: r"Documents\Larian Studios\DOS EE\Mods",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "اسحب ملفات .pak أو أرشيف المود هنا ليضعها EzzFrame تلقائياً في مجلد Larian Studios\\Divinity Original Sin Enhanced Edition\\Mods.",
            guide_note_en: "Drop .pak mod archives here — EzzFrame routes them into Documents\\Larian Studios\\Divinity Original Sin Enhanced Edition\\Mods.",
        },
        ProfileKind::CapcomNativePc => ProfileKindMeta {
            engine_label: "MT Framework / nativePC",
            supported_extensions: &[".zip", ".7z", ".rar"],
            default_destination_hint: "nativePC/",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "اسحب أرشيف المود هنا ليضعه EzzFrame تلقائياً داخل مجلد nativePC/ مع حفظ نسخة احتياطية لكل ملف يتم استبداله.",
            guide_note_en: "Drop mod archives here — EzzFrame routes files cleanly into nativePC/ with automatic backups of overwritten assets.",
        },
        ProfileKind::Re4Classic => ProfileKindMeta {
            engine_label: "RE4 (2005) / re4_tweaks",
            supported_extensions: &[".zip", ".7z", ".rar"],
            default_destination_hint: "BIO4/ • Bin32/",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "ثبّت re4_tweaks بضغطة زر بالأسفل، ثم اسحب مودات الشخصيات والملفات هنا لتُثبّت داخل مجلد BIO4/ مع نسخ احتياطي كامل.",
            guide_note_en: "Install re4_tweaks with 1 click below, then drop mod archives here to install into BIO4/ with backups.",
        },
        ProfileKind::HitmanSmf => ProfileKindMeta {
            engine_label: "Glacier / SMF",
            supported_extensions: &[".zip", ".7z", ".rar"],
            default_destination_hint: "Simple Mod Framework/Mods/",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "ثبّت Simple Mod Framework بضغطة زر بالأسفل، ثم اسحب موداتك هنا لتوضع داخل Simple Mod Framework/Mods/ وشغّل SMF لتفعيلها.",
            guide_note_en: "Install Simple Mod Framework with 1 click below, drop mods here into Simple Mod Framework/Mods/, then deploy via SMF.",
        },
        ProfileKind::FrostyModManager => ProfileKindMeta {
            engine_label: "Frostbite / Frosty",
            supported_extensions: &[".zip", ".7z", ".rar", ".fbmod"],
            default_destination_hint: "FrostyModManager/Mods/",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "ثبّت Frosty Mod Manager بضغطة زر بالأسفل، ثم اسحب ملفات .fbmod هنا وشغّل FrostyModManager.exe لتطبيق المودات وتشغيل اللعبة.",
            guide_note_en: "Install Frosty Mod Manager with 1 click below, drop .fbmod files here into FrostyModManager/Mods/, then apply via FrostyModManager.exe.",
        },
        ProfileKind::MgsvSnakeBite => ProfileKindMeta {
            engine_label: "Fox Engine / SnakeBite",
            supported_extensions: &[".zip", ".7z", ".rar", ".mgsv"],
            default_destination_hint: "SnakeBiteMods/",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "ثبّت SnakeBite من الرابط بالأسفل، واسحب ملفات .mgsv هنا ليجمعها EzzFrame داخل SnakeBiteMods/ لتطبيقها من خلال SnakeBite.",
            guide_note_en: "Install SnakeBite via the official link below and drop .mgsv files here into SnakeBiteMods/ for quick loading.",
        },
        ProfileKind::MassEffectTweaks => ProfileKindMeta {
            engine_label: "Mass Effect LE / ME3Tweaks",
            supported_extensions: &[".zip", ".7z", ".rar"],
            default_destination_hint: "ME3TweaksMods/",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "تعتمد مودات Mass Effect Legendary Edition على ME3Tweaks Mod Manager. حمّله من الرابط بالأسفل، ويمكنك سحب أرشيفاتك هنا لتنظيمها في مجلد واحد.",
            guide_note_en: "Mass Effect LE mods use ME3Tweaks Mod Manager. Download it below; archives dropped here are organized cleanly in ME3TweaksMods/.",
        },
        ProfileKind::StarWarsOutlaws => ProfileKindMeta {
            engine_label: "Snowdrop / SWO Loader",
            supported_extensions: &[".zip", ".7z", ".rar"],
            default_destination_hint: "Game Root (Snowdrop)",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "ثبّت Ultimate SWO ModLoader بضغطة زر بالأسفل، ثم اسحب أي مود لـ Star Wars Outlaws هنا لتثبيته تلقائياً مع نسخ احتياطي.",
            guide_note_en: "Install Ultimate SWO ModLoader with 1 click below, then drop any Star Wars Outlaws mod archive here.",
        },
        ProfileKind::EnshroudedShroudForge => ProfileKindMeta {
            engine_label: "Enshrouded / ShroudForge",
            supported_extensions: &[".zip", ".7z", ".rar"],
            default_destination_hint: "ShroudForge/ • Game Root",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "ثبّت ShroudForge بضغطة زر بالأسفل لتشغيل مودات Enshrouded، أو اسحب ملفات المود هنا لتثبيتها بأمان.",
            guide_note_en: "Install ShroudForge with 1 click below for Enshrouded mods, or drop mod archives directly here.",
        },
        ProfileKind::DarkSoulsRemasteredUxm => ProfileKindMeta {
            engine_label: "FromSoftware / UXM",
            supported_extensions: &[".zip", ".7z", ".rar", ".dcx"],
            default_destination_hint: "Game Root (parts • chr • param)",
            online_warning_ar: Some("تنبيه: استخدم المودات بالوضع الأوفلاين فقط في Dark Souls: Remastered لتجنب الحظر."),
            online_warning_en: Some("Note: Play offline when using mods in Dark Souls: Remastered to avoid online bans."),
            guide_note_ar: "ثبّت UXM بضغطة زر بالأسفل لفك وتفعيل الملفات الحرة، ثم اسحب موداتك (parts / chr / param) هنا لتثبيتها مع نسخة احتياطية.",
            guide_note_en: "Install UXM with 1 click below to unpack/patch for loose files, then drop your mod archives here.",
        },
        ProfileKind::MafiaToolkit => ProfileKindMeta {
            engine_label: "Illusion / MafiaToolkit",
            supported_extensions: &[".zip", ".7z", ".rar", ".asi"],
            default_destination_hint: "Game Root / sds_retail/",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "ثبّت MafiaToolkit بضغطة زر بالأسفل إذا تطلّب المود تعديل حزم .sds، أو اسحب أرشيف المود هنا لتثبيته مباشرة مع نسخ احتياطي.",
            guide_note_en: "Install MafiaToolkit with 1 click below for .sds patching, or drop ready-made mod archives right here.",
        },
        ProfileKind::DeusExModHook => ProfileKindMeta {
            engine_label: "Crystal / DXHRDC-ModHook",
            supported_extensions: &[".zip", ".7z", ".rar"],
            default_destination_hint: "mods/ (DXHRDC-ModHook)",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "ثبّت DXHRDC-ModHook بضغطة زر بالأسفل، ثم اسحب مودات Deus Ex هنا ليضعها EzzFrame تلقائياً في مجلد mods/.",
            guide_note_en: "Install DXHRDC-ModHook with 1 click below, then drop mod archives here into mods/.",
        },
        ProfileKind::AsiLoaderX64 => ProfileKindMeta {
            engine_label: "ASI Loader (x64)",
            supported_extensions: &[".zip", ".7z", ".rar", ".asi"],
            default_destination_hint: "Game Root / plugins/",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "ثبّت Ultimate ASI Loader بضغطة زر بالأسفل، ثم اسحب أي إضافة .asi أو أرشيف مود هنا لتثبيته تلقائياً.",
            guide_note_en: "Install Ultimate ASI Loader with 1 click below, then drop any .asi plugin or mod archive here.",
        },
        ProfileKind::SleepingDogsModLoader => ProfileKindMeta {
            engine_label: "Sleeping Dogs / ModLoader",
            supported_extensions: &[".zip", ".7z", ".rar"],
            default_destination_hint: "Game Root",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "حمّل Sleeping Dogs ModLoader من الرابط بالأسفل، أو اسحب أرشيف المود هنا ليضعه EzzFrame مع نسخة احتياطية كاملة.",
            guide_note_en: "Download Sleeping Dogs ModLoader below, or drop mod archives here with automatic backups.",
        },
        ProfileKind::FluffyManaged(_) => ProfileKindMeta {
            engine_label: "PC Port / Mod Loader",
            supported_extensions: &[".zip", ".7z", ".rar", ".psarc"],
            default_destination_hint: "Game Root / Mods/",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "حمّل المشغّل الرسمي بالأسفل إذا تطلبه المود، أو اسحب ملفات المود الجاهزة هنا ليضعها EzzFrame مع نسخة احتياطية.",
            guide_note_en: "Download the loader below if required by the mod, or drop ready-to-copy mod archives here with automatic backups.",
        },
        ProfileKind::ShadowOfMordorLoader => ProfileKindMeta {
            engine_label: "LithTech / DLL Loader",
            supported_extensions: &[".zip", ".7z", ".rar", ".dll"],
            default_destination_hint: "plugins/ • Game Root",
            online_warning_ar: None,
            online_warning_en: None,
            guide_note_ar: "حمّل SoM DLL Loader من Nexus Mods واسحبه هنا، ثم اسحب إضافات الـ .dll لتوضع تلقائياً داخل مجلد plugins/.",
            guide_note_en: "Download SoM DLL Loader from Nexus Mods and drop it here, then drop plugin .dll mods into plugins/.",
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
            guide_note_ar: "حمّل المود من Nexus Mods واسحبه هنا. يحتفظ EzzFrame بنسخة احتياطية من أي ملف يتم استبداله لتتمكن من إزالة المود بأمان في أي وقت.",
            guide_note_en: "Download the mod from Nexus Mods and drop it here. EzzFrame backs up any overwritten game files so you can uninstall cleanly anytime.",
        },
    }
}

pub fn profile_allows_offline_mods(kind: ProfileKind) -> bool {
    matches!(
        kind,
        ProfileKind::Gta5
            | ProfileKind::Rdr2
            | ProfileKind::FromSoftModEngine2(_)
            | ProfileKind::UnrealEngineOnline
            | ProfileKind::SpaceMarine2
            | ProfileKind::Bethesda(BethesdaGame::Fallout76)
    )
}

fn enrich_prereq_status(
    def: &PrereqDef,
    db: &ModEngineDb,
    installed: bool,
    managed_by_frameshift: bool,
    version: Option<String>,
    launch_path: Option<PathBuf>,
) -> ModPrerequisiteStatus {
    let auto_installable = matches!(def.spec, PrereqDownloadSpec::GitHubZip { .. });
    let meta = db.get_engine(def.id);
    let source_kind = meta
        .map(|m| m.source_kind.clone())
        .unwrap_or_else(|| {
            if auto_installable {
                "github".to_string()
            } else if def.official_url.to_ascii_lowercase().contains("nexusmods.com") {
                "nexus".to_string()
            } else {
                "official".to_string()
            }
        });

    ModPrerequisiteStatus {
        id: def.id.to_string(),
        name: def.name.to_string(),
        description_ar: def.description_ar.to_string(),
        description_en: def.description_en.to_string(),
        installed,
        managed_by_frameshift,
        auto_installable,
        official_url: def.official_url.to_string(),
        version,
        drop_hint_ar: def.drop_hint_ar.map(str::to_string),
        drop_hint_en: def.drop_hint_en.map(str::to_string),
        use_case_ar: meta.map(|m| m.use_case_ar.clone()),
        use_case_en: meta.map(|m| m.use_case_en.clone()),
        source_kind,
        is_shared_tool: meta.map(|m| m.is_shared_tool).unwrap_or(false),
        launch_path: launch_path.map(|p| p.to_string_lossy().to_string()),
    }
}

/// Official Steam hashed CDN cover URLs for recent Steam titles where Valve disabled
/// the legacy unhashed `/apps/{id}/header.jpg` path.
pub fn steam_hashed_cover_override(steam_app_id: &str) -> Option<&'static str> {
    match steam_app_id.trim() {
        // The Elder Scrolls IV: Oblivion Remastered
        "2623190" => Some("https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/2623190/a7cee9165bb1bfc092c390c5cff215ce0e381dfc/header.jpg"),
        // The Blood of Dawnwalker
        "3751260" => Some("https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/3751260/a7062f3b59d491c2678e3fd7ce2672858e480641/header.jpg"),
        // Yakuza Kiwami
        "3717330" => Some("https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/3717330/07bf98df23eb154febbf878a79ff02b915b6cc43/header.jpg"),
        // Yakuza Kiwami 2
        "3717340" => Some("https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/3717340/894621031b664c828e8114c42934a098e38d182b/header.jpg"),
        _ => None,
    }
}

pub fn resolve_default_steam_cover_url(steam_app_id: Option<&str>) -> Option<String> {
    let sid = steam_app_id?.trim();
    if sid.is_empty() || !sid.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if let Some(hashed) = steam_hashed_cover_override(sid) {
        return Some(hashed.to_string());
    }
    Some(format!(
        "https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/{sid}/header.jpg"
    ))
}

pub fn build_mod_catalog_games() -> Vec<ModCatalogGame> {
    build_mod_catalog_games_with_data_dir(None)
}

pub fn build_mod_catalog_games_with_data_dir(data_dir: Option<&Path>) -> Vec<ModCatalogGame> {
    let db = load_db(data_dir);
    CURATED_GAMES
        .iter()
        .map(|def| {
            let meta = profile_kind_meta(def.kind);
            let prerequisites = prereqs_for_profile(def.kind, def.profile_id)
                .into_iter()
                .map(|p| enrich_prereq_status(&p, &db, false, false, None, None))
                .collect();
            let first_sid = def.steam_app_ids.first().copied();

            ModCatalogGame {
                profile_id: def.profile_id.to_string(),
                name: def.display_name.to_string(),
                engine_label: meta.engine_label.to_string(),
                nexus_url: format!("https://www.nexusmods.com/{}/mods/", def.nexus_domain),
                steam_app_id: first_sid.map(str::to_string),
                cover_url: resolve_default_steam_cover_url(first_sid),
                install_destination_hint: meta.default_destination_hint.to_string(),
                online_warning_ar: meta.online_warning_ar.map(str::to_string),
                online_warning_en: meta.online_warning_en.map(str::to_string),
                guide_note_ar: meta.guide_note_ar.to_string(),
                guide_note_en: meta.guide_note_en.to_string(),
                allows_offline_mods: profile_allows_offline_mods(def.kind),
                prerequisites,
            }
        })
        .collect()
}

pub fn build_game_mod_status(
    game: &GameEntry,
    installed_mods: &[InstalledGameMod],
) -> GameModStatus {
    build_game_mod_status_with_data_dir(game, installed_mods, None)
}

pub fn build_game_mod_status_with_data_dir(
    game: &GameEntry,
    installed_mods: &[InstalledGameMod],
    data_dir: Option<&Path>,
) -> GameModStatus {
    let db = load_db(data_dir);
    let profile = resolve_game_mod_profile(game);
    let root = Path::new(&game.root_dir);
    let exe_dir = Path::new(&game.exe_path).parent().unwrap_or(root);

    let prereq_defs = prereqs_for_profile(profile.kind, &profile.profile_id);
    let prerequisites: Vec<ModPrerequisiteStatus> = prereq_defs
        .into_iter()
        .map(|def| {
            let managed = installed_mods
                .iter()
                .find(|m| m.prerequisite_id.as_deref() == Some(def.id));
            let shared_fluffy_found =
                def.id == "fluffy-mod-manager" && db.find_fluffy_install_dir(root, data_dir).is_some();
            let launch_path = db.resolve_launch_path(def.id, root, exe_dir, data_dir);
            let installed = (def.detect_fn)(root, exe_dir)
                || shared_fluffy_found
                || launch_path.is_some()
                || managed.is_some();
            enrich_prereq_status(
                &def,
                &db,
                installed,
                managed.is_some() || shared_fluffy_found,
                managed.and_then(|m| m.version.clone()),
                launch_path,
            )
        })
        .collect();

    let meta = profile_kind_meta(profile.kind);
    let install_destination_hint = if matches!(
        profile.kind,
        ProfileKind::UnrealEngine | ProfileKind::UnrealEngineOnline
    ) {
        detect_ue_paks_mods_dir(root)
            .and_then(|p| p.strip_prefix(root).ok().map(|r| r.to_string_lossy().to_string()))
            .unwrap_or_else(|| meta.default_destination_hint.to_string())
    } else {
        meta.default_destination_hint.to_string()
    };

    let mut guide_note_ar = meta.guide_note_ar.to_string();
    let mut guide_note_en = meta.guide_note_en.to_string();
    if matches!(
        profile.profile_id.as_str(),
        "wukong"
            | "stellarblade"
            | "stalker2"
            | "silenthill2"
            | "expedition33"
            | "mgsdelta"
            | "silenthillf"
    ) {
        guide_note_ar.push_str(
            " • ملاحظة مهمة: إذا لم تعمل مودات .pak، أضف -fileopenlog في خيارات التشغيل (Launch Options) داخل Steam/Epic.",
        );
        guide_note_en.push_str(
            " • Tip: If .pak mods do not load, add -fileopenlog to your Steam/Epic Launch Options.",
        );
    }

    let resolved_cover_url = resolve_default_steam_cover_url(
        game.steam_app_id.as_deref().or_else(|| {
            CURATED_GAMES
                .iter()
                .find(|d| d.profile_id == profile.profile_id)
                .and_then(|d| d.steam_app_ids.first().copied())
        }),
    );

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
        guide_note_ar,
        guide_note_en,
        allows_offline_mods: profile_allows_offline_mods(profile.kind),
        cover_url: resolved_cover_url,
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
    let stem = if file_path.is_dir() {
        file_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("Mod")
            .trim()
    } else {
        file_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Mod")
            .trim()
    };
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

    // Try WinRAR / UnRAR if installed
    let unrar_candidates = [
        PathBuf::from(r"C:\Program Files\WinRAR\UnRAR.exe"),
        PathBuf::from(r"C:\Program Files (x86)\WinRAR\UnRAR.exe"),
        PathBuf::from(r"C:\Program Files\WinRAR\WinRAR.exe"),
        PathBuf::from(r"C:\Program Files (x86)\WinRAR\WinRAR.exe"),
    ];
    for unrar in &unrar_candidates {
        if unrar.is_file() {
            let dest_arg = format!("{}\\", staging_dir.display());
            let mut cmd = Command::new(unrar);
            cmd.arg("x")
                .arg("-y")
                .arg("-o+")
                .arg(src_file)
                .arg(&dest_arg);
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
            "Could not extract .rar archive on this PC. Please install 7-Zip or WinRAR, or extract the folder and drop it directly into EzzFrame.".into(),
        )),
    }
}

fn stage_source_directory(src_dir: &Path, staging_dir: &Path) -> Result<(), AppError> {
    std::fs::create_dir_all(staging_dir)?;
    let dir_name = src_dir
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("mod");
    let target_root = staging_dir.join(dir_name);
    std::fs::create_dir_all(&target_root)?;

    for entry in WalkDir::new(src_dir).follow_links(false).into_iter() {
        let entry = entry.map_err(|e| AppError::Validation(format!("Failed reading mod folder: {e}")))?;
        if entry.path_is_symlink() {
            return Err(AppError::Validation(
                "Symlinks inside mod folders are blocked for security.".into(),
            ));
        }
        let rel = match entry.path().strip_prefix(src_dir) {
            Ok(r) if !r.as_os_str().is_empty() => r,
            _ => continue,
        };
        if is_junk_entry(rel) {
            continue;
        }
        let dest = target_root.join(rel);
        if entry.file_type().is_dir() {
            std::fs::create_dir_all(&dest)?;
        } else if entry.file_type().is_file() {
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::copy(entry.path(), &dest)?;
        }
    }
    Ok(())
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
        "exe" => {
            let fname = src_file
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("");
            if is_single_file_standalone_tool_exe(fname) {
                std::fs::copy(src_file, staging_dir.join(fname))?;
            } else {
                let db = load_db(None);
                if let Some(eng) = db.detect_single_exe_engine(fname) {
                    return Err(AppError::Validation(format!(
                        "Detected '{}', which needs its companion files. Please drop the full downloaded archive (.zip/.7z/.rar) or the entire extracted folder instead of only '{fname}'.",
                        eng.name
                    )));
                }
                return Err(AppError::Validation(
                    "Executable installers and scripts (.exe/.bat/.ps1) are blocked for your safety. Please drop a mod archive (.zip/.7z/.rar) or mod file (.pak/.asi/.lua).".into(),
                ));
            }
        }
        "msi" | "bat" | "cmd" | "ps1" | "vbs" | "scr" => {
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
        | "esl" | "bsa" | "ba2" | "cs" | "vb" | "dll" | "ini" | "cfg" | "xml" | "dcx"
        | "psarc" | "pack" | "sdkmod" | "package" | "ts4script" | "bin" | "stage" | "smpcmod"
        | "suit" | "modular" | "jar" | "tmod" | "fbmod" | "mgsv" => {
            let fname = src_file
                .file_name()
                .ok_or_else(|| AppError::Validation("Invalid mod filename".into()))?;
            std::fs::copy(src_file, staging_dir.join(fname))?;
        }
        _ => {
            return Err(AppError::Validation(format!(
                "Unsupported file type '.{ext}'. Please choose a .zip, .7z, .rar archive or a supported mod file (.pak, .dcx, .asi, .lua, .archive, .esp, .psarc, .pack, .dll)."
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

const FROMSOFT_ASSET_DIRS: &[&str] = &[
    "parts",
    "mtd",
    "chr",
    "param",
    "msg",
    "map",
    "menu",
    "sfx",
    "sound",
    "event",
    "script",
    "action",
    "font",
    "facegen",
    "movie",
    "obj",
    "other",
    "shader",
    "asset",
    "expression",
    "cutscene",
];

const NIER_DATA_DIRS: &[&str] = &[
    "pl", "wp", "ui", "em", "bg", "ba", "sound", "st", "et", "ev", "ph", "quest", "wd", "core",
];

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
        "mod",
        "dlc",
        "data",
        "data_pc",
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
        "ue4ss",
        "modules",
        "cache_pc",
        "psarc",
        "gamedata",
        "pcbanks",
        "ph",
        "source",
        "sdk_mods",
        "binaries",
        "returnofmodding",
        "client_pc",
        "packed_dx12",
        "win64",
        "ovldata",
        "generated",
        "public",
        "modengine2",
        "cookedpc",
        "override",
        "xcomgame",
        "nativepc",
        "bio4",
        "bin32",
        "gamesdk",
        "precache",
        "bmgame",
        "data_win32",
        "data_win64",
        "arc",
        "image",
        "rom",
        "skse",
        "f4se",
        "sfse",
        "nvse",
        "nativemods",
        "melonloader",
        "mcm",
    ];
    if global_reserved.contains(&low.as_str()) {
        return true;
    }
    if matches!(kind, ProfileKind::Witcher3) && (low.starts_with("mod") || low.starts_with("dlc")) {
        return true;
    }
    if matches!(
        kind,
        ProfileKind::SekiroModEngine | ProfileKind::FromSoftModEngine2(_)
    ) && FROMSOFT_ASSET_DIRS.contains(&low.as_str())
    {
        return true;
    }
    if matches!(kind, ProfileKind::NierAutomata) && NIER_DATA_DIRS.contains(&low.as_str()) {
        return true;
    }
    if matches!(kind, ProfileKind::ArkhamUe3)
        && !low.is_empty()
        && low.chars().all(|c| c.is_ascii_digit())
    {
        return true;
    }
    false
}

/// Unwrap single-folder outer wrappers (common on Nexus Mods, e.g. `MyMod_v1.2/...`)
/// unless the folder itself is a meaningful target folder or a structured mod package.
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
        // For Bannerlord: keep a module folder that directly contains SubModule.xml
        if matches!(kind, ProfileKind::BannerlordModules)
            && has_file_ci(&only.path(), "SubModule.xml")
        {
            break;
        }
        // For Stardew Valley / SMAPI: keep a mod folder that directly contains manifest.json
        if matches!(kind, ProfileKind::StardewSmapi)
            && has_file_ci(&only.path(), "manifest.json")
        {
            break;
        }
        // For Hades / Hades II: keep a mod folder that directly contains modfile.txt or manifest.json
        if matches!(kind, ProfileKind::Hades1 | ProfileKind::Hades2)
            && (has_file_ci(&only.path(), "modfile.txt")
                || has_file_ci(&only.path(), "manifest.json"))
        {
            break;
        }
        // For RimWorld: keep a mod folder that directly contains About/About.xml
        if matches!(kind, ProfileKind::ModsSubdir)
            && only.path().join("About").join("About.xml").is_file()
        {
            break;
        }
        current = only.path();
    }
    current
}

fn unwrap_prereq_single_root(staging_dir: &Path) -> PathBuf {
    let entries: Vec<_> = match std::fs::read_dir(staging_dir) {
        Ok(rd) => rd
            .flatten()
            .filter(|e| {
                let n = e.file_name().to_string_lossy().to_string();
                !n.eq_ignore_ascii_case("__MACOSX") && !n.eq_ignore_ascii_case(".DS_Store")
            })
            .collect(),
        Err(_) => return staging_dir.to_path_buf(),
    };
    if entries.len() != 1 {
        return staging_dir.to_path_buf();
    }
    let only = &entries[0];
    if !only.file_type().map(|t| t.is_dir()).unwrap_or(false) {
        return staging_dir.to_path_buf();
    }
    let low = only.file_name().to_string_lossy().to_ascii_lowercase();
    let keep = [
        "ue4ss",
        "binaries",
        "bepinex",
        "plugins",
        "red4ext",
        "r6",
        "bin",
        "engine",
        "archive",
        "data",
        "content",
        "mods",
        "mod",
        "scripts",
        "modengine2",
        "reframework",
        "themes",
    ];
    if keep.contains(&low.as_str()) {
        return staging_dir.to_path_buf();
    }
    only.path()
}

fn ensure_sekiro_modengine_ini(exe_dir: &Path) {
    let ini_path = exe_dir.join("modengine.ini");
    let _ = std::fs::create_dir_all(exe_dir.join("mods"));
    if !ini_path.is_file() {
        return;
    }
    let Ok(content) = std::fs::read_to_string(&ini_path) else {
        return;
    };
    let mut has_use = false;
    let mut has_dir = false;
    let mut out_lines = Vec::new();
    for line in content.lines() {
        let trimmed = line.trim();
        let low = trimmed.to_ascii_lowercase();
        if low.starts_with("usemodoverridedirectory") {
            out_lines.push("useModOverrideDirectory=1".to_string());
            has_use = true;
        } else if low.starts_with("modoverridedirectory") {
            out_lines.push("modOverrideDirectory=\"\\mods\"".to_string());
            has_dir = true;
        } else {
            out_lines.push(line.to_string());
        }
    }
    if !has_use {
        out_lines.push("useModOverrideDirectory=1".to_string());
    }
    if !has_dir {
        out_lines.push("modOverrideDirectory=\"\\mods\"".to_string());
    }
    let updated = out_lines.join("\r\n");
    let _ = std::fs::write(&ini_path, updated);
}

/// Ensures `[Archive]` contains `bInvalidateOlderFiles=1` and `sResourceDataDirsFinal=`
/// inside `<my_games_dir>/<Game>/<Game>Custom.ini` so loose-file mods load properly
/// in Skyrim SE, Fallout 4, and Starfield without clobbering existing INI entries.
fn ensure_bethesda_archive_invalidation_in_dir(my_games_dir: &Path, bg: BethesdaGame) {
    let (folder, ini_name) = match bg {
        BethesdaGame::SkyrimSe => ("Skyrim Special Edition", "SkyrimCustom.ini"),
        BethesdaGame::Fallout4 => ("Fallout4", "Fallout4Custom.ini"),
        BethesdaGame::Starfield => ("Starfield", "StarfieldCustom.ini"),
        BethesdaGame::FalloutNv | BethesdaGame::Fallout76 => return,
    };
    let game_docs_dir = my_games_dir.join(folder);
    if !my_games_dir.is_dir() {
        return;
    }
    let _ = std::fs::create_dir_all(&game_docs_dir);
    let ini_path = game_docs_dir.join(ini_name);
    let existing = std::fs::read_to_string(&ini_path).unwrap_or_default();

    let mut out_lines: Vec<String> = Vec::new();
    let mut in_archive = false;
    let mut saw_archive = false;
    let mut has_invalidate = false;
    let mut has_res_dirs = false;

    for line in existing.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if in_archive {
                if !has_invalidate {
                    out_lines.push("bInvalidateOlderFiles=1".to_string());
                    has_invalidate = true;
                }
                if !has_res_dirs {
                    out_lines.push("sResourceDataDirsFinal=".to_string());
                    has_res_dirs = true;
                }
            }
            in_archive = trimmed.eq_ignore_ascii_case("[Archive]");
            if in_archive {
                saw_archive = true;
            }
            out_lines.push(line.to_string());
            continue;
        }
        if in_archive {
            let low = trimmed.to_ascii_lowercase();
            if low.starts_with("binvalidateolderfiles") {
                out_lines.push("bInvalidateOlderFiles=1".to_string());
                has_invalidate = true;
                continue;
            }
            if low.starts_with("sresourcedatadirsfinal") {
                out_lines.push("sResourceDataDirsFinal=".to_string());
                has_res_dirs = true;
                continue;
            }
        }
        out_lines.push(line.to_string());
    }

    if !saw_archive {
        if !out_lines.is_empty() && !out_lines.last().map(|l| l.is_empty()).unwrap_or(true) {
            out_lines.push(String::new());
        }
        out_lines.push("[Archive]".to_string());
        out_lines.push("bInvalidateOlderFiles=1".to_string());
        out_lines.push("sResourceDataDirsFinal=".to_string());
    } else if in_archive {
        if !has_invalidate {
            out_lines.push("bInvalidateOlderFiles=1".to_string());
        }
        if !has_res_dirs {
            out_lines.push("sResourceDataDirsFinal=".to_string());
        }
    }

    let updated = format!("{}\r\n", out_lines.join("\r\n"));
    let _ = std::fs::write(&ini_path, updated);
}

fn ensure_bethesda_archive_invalidation(bg: BethesdaGame) {
    if let Ok(up) = std::env::var("USERPROFILE") {
        let trimmed = up.trim();
        if !trimmed.is_empty() {
            let my_games = PathBuf::from(trimmed).join("Documents").join("My Games");
            ensure_bethesda_archive_invalidation_in_dir(&my_games, bg);
        }
    }
}

/// Ensures any newly installed UE4SS Lua mod folder under `<exe_dir>/ue4ss/Mods/<ModName>/`
/// is enabled inside `<exe_dir>/ue4ss/Mods/mods.txt` (creating or updating `<ModName> : 1`).
fn ensure_ue4ss_mods_txt(exe_dir: &Path, installed_files: &[String]) {
    let mods_dir = exe_dir.join("ue4ss").join("Mods");
    if !mods_dir.is_dir() {
        return;
    }

    let mut mod_folders: Vec<String> = Vec::new();
    for file_str in installed_files {
        let p = Path::new(file_str);
        if let Ok(rel) = p.strip_prefix(&mods_dir) {
            if let Some(std::path::Component::Normal(first)) = rel.components().next() {
                if let Some(name) = first.to_str() {
                    // Only treat subdirectories (not loose files like mods.txt/mods.json) as mod folders
                    if rel.components().count() > 1
                        && !name.eq_ignore_ascii_case("shared")
                        && !mod_folders.iter().any(|m| m.eq_ignore_ascii_case(name))
                    {
                        let mod_dir = mods_dir.join(name);
                        // Skip folders that manage activation via enabled.txt directly (e.g. PalSchema)
                        if !mod_dir.join("enabled.txt").is_file() {
                            mod_folders.push(name.to_string());
                        }
                    }
                }
            }
        }
    }

    if mod_folders.is_empty() {
        return;
    }

    let mods_txt = mods_dir.join("mods.txt");
    let existing = std::fs::read_to_string(&mods_txt).unwrap_or_default();
    let mut out_lines: Vec<String> = existing.lines().map(|l| l.to_string()).collect();

    for folder in mod_folders {
        let mut found = false;
        for line in &mut out_lines {
            let trimmed = line.trim();
            if trimmed.starts_with(';') || trimmed.is_empty() {
                continue;
            }
            if let Some((lhs, _)) = trimmed.split_once(':') {
                if lhs.trim().eq_ignore_ascii_case(&folder) {
                    *line = format!("{folder} : 1");
                    found = true;
                    break;
                }
            }
        }
        if !found {
            // Insert before Keybinds : 1 if present (UE4SS convention), otherwise append
            let insert_pos = out_lines.iter().position(|l| {
                l.trim()
                    .split_once(':')
                    .map(|(lhs, _)| lhs.trim().eq_ignore_ascii_case("Keybinds"))
                    .unwrap_or(false)
            });
            let entry = format!("{folder} : 1");
            if let Some(idx) = insert_pos {
                out_lines.insert(idx, entry);
            } else {
                out_lines.push(entry);
            }
        }
    }

    let updated = format!("{}\r\n", out_lines.join("\r\n"));
    let _ = std::fs::write(&mods_txt, updated);
}

fn resolve_bg3_mods_dir(game_root: &Path) -> PathBuf {
    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        let trimmed = local_app_data.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed)
                .join("Larian Studios")
                .join("Baldur's Gate 3")
                .join("Mods");
        }
    }
    game_root.join("Data")
}

fn resolve_dos2_mods_dir(game_root: &Path) -> PathBuf {
    if let Ok(user_profile) = std::env::var("USERPROFILE") {
        let trimmed = user_profile.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed)
                .join("Documents")
                .join("Larian Studios")
                .join("Divinity Original Sin 2 Definitive Edition")
                .join("Mods");
        }
    }
    game_root.join("Data")
}

fn resolve_sims4_mods_dir(game_root: &Path) -> PathBuf {
    if let Ok(user_profile) = std::env::var("USERPROFILE") {
        let trimmed = user_profile.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed)
                .join("Documents")
                .join("Electronic Arts")
                .join("The Sims 4")
                .join("Mods");
        }
    }
    game_root.join("Mods")
}

fn detect_xcom2_mods_dir(game_root: &Path) -> PathBuf {
    let wotc = game_root.join("XCom2-WarOfTheChosen").join("XComGame");
    if wotc.is_dir() {
        return wotc.join("Mods");
    }
    let base = game_root.join("XComGame");
    if base.is_dir() {
        return base.join("Mods");
    }
    game_root.join("XComGame").join("Mods")
}

fn resolve_paradox_mods_dir(game_folder: &str, game_root: &Path) -> PathBuf {
    if let Ok(user_profile) = std::env::var("USERPROFILE") {
        let trimmed = user_profile.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed)
                .join("Documents")
                .join("Paradox Interactive")
                .join(game_folder)
                .join("mod");
        }
    }
    game_root.join("mod")
}

fn resolve_factorio_mods_dir(game_root: &Path) -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        let trimmed = appdata.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed).join("Factorio").join("mods");
        }
    }
    game_root.join("mods")
}

fn resolve_civ5_mods_dir(game_root: &Path) -> PathBuf {
    if let Ok(user_profile) = std::env::var("USERPROFILE") {
        let trimmed = user_profile.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed)
                .join("Documents")
                .join("My Games")
                .join("Sid Meier's Civilization 5")
                .join("MODS");
        }
    }
    game_root.join("MODS")
}

fn resolve_civ7_mods_dir(game_root: &Path) -> PathBuf {
    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        let trimmed = local_app_data.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed)
                .join("Firaxis Games")
                .join("Sid Meier's Civilization VII")
                .join("Mods");
        }
    }
    game_root.join("Mods")
}

fn resolve_terraria_tmod_dir(game_root: &Path) -> PathBuf {
    if let Ok(user_profile) = std::env::var("USERPROFILE") {
        let trimmed = user_profile.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed)
                .join("Documents")
                .join("My Games")
                .join("Terraria")
                .join("tModLoader")
                .join("Mods");
        }
    }
    game_root.join("Mods")
}

fn resolve_aoe2de_mods_dir(game_root: &Path) -> PathBuf {
    if let Ok(user_profile) = std::env::var("USERPROFILE") {
        let trimmed = user_profile.trim();
        if !trimmed.is_empty() {
            let base = PathBuf::from(trimmed)
                .join("Games")
                .join("Age of Empires 2 DE");
            if let Ok(rd) = std::fs::read_dir(&base) {
                for entry in rd.flatten() {
                    if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                        let name = entry.file_name().to_string_lossy().to_string();
                        if !name.is_empty() && name.chars().all(|c| c.is_ascii_digit()) {
                            return entry.path().join("mods").join("local");
                        }
                    }
                }
            }
            return base.join("mods").join("local");
        }
    }
    game_root.join("mods").join("local")
}

fn resolve_dos1_mods_dir(game_root: &Path) -> PathBuf {
    if let Ok(user_profile) = std::env::var("USERPROFILE") {
        let trimmed = user_profile.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed)
                .join("Documents")
                .join("Larian Studios")
                .join("Divinity Original Sin Enhanced Edition")
                .join("Mods");
        }
    }
    game_root.join("Data")
}

fn route_fromsoft_loose_file(rel: &Path, mod_base: &Path) -> PathBuf {
    let fname = rel
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if fname.ends_with(".partsbnd.dcx") || fname.ends_with(".partsbnd") {
        return mod_base.join("parts").join(rel);
    }
    if fname.ends_with(".chrbnd.dcx")
        || fname.ends_with(".anibnd.dcx")
        || fname.ends_with(".texbnd.dcx")
    {
        return mod_base.join("chr").join(rel);
    }
    if fname.ends_with(".mtdbnd.dcx") || fname.ends_with(".matbinbnd.dcx") {
        return mod_base.join("mtd").join(rel);
    }
    if fname.ends_with(".parambnd.dcx") || fname.ends_with(".param") {
        return mod_base.join("param").join(rel);
    }
    if fname.ends_with(".msgbnd.dcx") {
        return mod_base.join("msg").join(rel);
    }
    mod_base.join(rel)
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

fn find_file_parent(files: &[PathBuf], filename: &str) -> Option<PathBuf> {
    files.iter().find_map(|f| {
        let matched = f
            .file_name()
            .and_then(|s| s.to_str())
            .map(|n| n.eq_ignore_ascii_case(filename))
            .unwrap_or(false);
        if matched {
            Some(f.parent().map(Path::to_path_buf).unwrap_or_default())
        } else {
            None
        }
    })
}

fn find_dir_parent(files: &[PathBuf], dir_name_lower: &str) -> Option<PathBuf> {
    for f in files {
        let comps: Vec<_> = f.components().collect();
        // Exclude last component (filename); check directory components only
        if comps.len() < 2 {
            continue;
        }
        for i in 0..comps.len() - 1 {
            let name = comps[i].as_os_str().to_string_lossy().to_ascii_lowercase();
            if name == dir_name_lower {
                let mut prefix = PathBuf::new();
                for c in &comps[..i] {
                    prefix.push(c.as_os_str());
                }
                return Some(prefix);
            }
        }
    }
    None
}

fn map_from_prefix(
    effective_root: &Path,
    files: &[PathBuf],
    prefix: &Path,
    dest_base: PathBuf,
    label: String,
) -> RoutePlan {
    let copies: Vec<PlannedCopy> = files
        .iter()
        .filter_map(|rel| {
            let stripped = if prefix.as_os_str().is_empty() {
                rel.as_path()
            } else {
                rel.strip_prefix(prefix).ok()?
            };
            Some(PlannedCopy {
                src: effective_root.join(rel),
                dest: dest_base.join(stripped),
            })
        })
        .collect();
    RoutePlan {
        copies,
        route_label: label,
        target_dir: dest_base,
        detected_prereq_id: None,
        override_name: None,
    }
}

fn plan_mod_routing(
    effective_root: &Path,
    game_root: &Path,
    exe_dir: &Path,
    kind: ProfileKind,
    profile_id: &str,
    mod_slug: &str,
    allow_executables: bool,
    data_dir: Option<&Path>,
    db: &ModEngineDb,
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

    // Allowlisted exact official loader executables when matching their dedicated ManualDrop game profile
    let has_named = |target: &str| {
        all_files.iter().any(|f| {
            f.file_name()
                .and_then(|s| s.to_str())
                .map(|n| n.eq_ignore_ascii_case(target))
                .unwrap_or(false)
        })
    };

    let build_named_prereq_plan = |allowed_exes: &[&str],
                                   dest_base: &Path,
                                   label: &str,
                                   prereq_id: &str,
                                   override_name: &str|
     -> RoutePlan {
        let copies = all_files
            .iter()
            .filter(|f| {
                if !is_dangerous_script_or_installer(f) {
                    return true;
                }
                let fname = f.file_name().and_then(|s| s.to_str()).unwrap_or("");
                allowed_exes.iter().any(|a| fname.eq_ignore_ascii_case(a))
            })
            .map(|rel| PlannedCopy {
                src: effective_root.join(rel),
                dest: dest_base.join(rel),
            })
            .collect();
        RoutePlan {
            copies,
            route_label: label.to_string(),
            target_dir: dest_base.to_path_buf(),
            detected_prereq_id: Some(prereq_id.to_string()),
            override_name: Some(override_name.to_string()),
        }
    };

    // Universal Mod Engine / Manager drop detection from mod_engines_db.json
    if let Some(engine) = db.detect_dropped_engine(&all_files) {
        let allowed_refs: Vec<&str> = engine
            .allowlisted_drop_exes
            .iter()
            .map(String::as_str)
            .collect();
        match engine.id.as_str() {
            "fluffy-mod-manager" => {
                let dest_base = data_dir
                    .map(|dd| shared_tool_dir(dd, "fluffy-mod-manager"))
                    .unwrap_or_else(|| game_root.join("FluffyModManager"));
                // If Modmanager.exe is nested inside a subfolder, strip that wrapper prefix
                let pkg_prefix = find_file_parent(&all_files, "Modmanager.exe").unwrap_or_default();
                let copies = all_files
                    .iter()
                    .filter(|f| {
                        if !is_dangerous_script_or_installer(f) {
                            return true;
                        }
                        let fname = f.file_name().and_then(|s| s.to_str()).unwrap_or("");
                        allowed_refs.iter().any(|a| fname.eq_ignore_ascii_case(a))
                    })
                    .filter_map(|rel| {
                        let stripped = if pkg_prefix.as_os_str().is_empty() {
                            rel.as_path()
                        } else {
                            rel.strip_prefix(&pkg_prefix).ok()?
                        };
                        Some(PlannedCopy {
                            src: effective_root.join(rel),
                            dest: dest_base.join(stripped),
                        })
                    })
                    .collect();
                return Ok(RoutePlan {
                    copies,
                    route_label: "Fluffy Mod Manager (Shared Tool)".into(),
                    target_dir: dest_base,
                    detected_prereq_id: Some("fluffy-mod-manager".into()),
                    override_name: Some("Fluffy Mod Manager".into()),
                });
            }
            "overstrike" => {
                return Ok(build_named_prereq_plan(
                    &allowed_refs,
                    &game_root.join("Overstrike"),
                    "Overstrike Mod Manager",
                    "overstrike",
                    "Overstrike Mod Manager",
                ));
            }
            "frosty-mm" => {
                return Ok(build_named_prereq_plan(
                    &allowed_refs,
                    &game_root.join("FrostyModManager"),
                    "Frosty Mod Manager",
                    "frosty-mm",
                    "Frosty Mod Manager",
                ));
            }
            "reloaded-ii" => {
                return Ok(build_named_prereq_plan(
                    &allowed_refs,
                    &game_root.join("Reloaded-II"),
                    "Reloaded-II Mod Loader",
                    "reloaded-ii",
                    "Reloaded-II Mod Loader",
                ));
            }
            "hitman-smf" => {
                return Ok(build_named_prereq_plan(
                    &allowed_refs,
                    &game_root.join("Simple Mod Framework"),
                    "Simple Mod Framework",
                    "hitman-smf",
                    "Simple Mod Framework (SMF)",
                ));
            }
            "shroudforge" => {
                return Ok(build_named_prereq_plan(
                    &allowed_refs,
                    &game_root.join("ShroudForge"),
                    "ShroudForge Mod Loader",
                    "shroudforge",
                    "ShroudForge Mod Loader",
                ));
            }
            "uxm-selective" => {
                return Ok(build_named_prereq_plan(
                    &allowed_refs,
                    &game_root.join("UXM"),
                    "UXM Selective Unpack",
                    "uxm-selective",
                    "UXM Selective Unpack",
                ));
            }
            "mafia-toolkit" => {
                return Ok(build_named_prereq_plan(
                    &allowed_refs,
                    &game_root.join("MafiaToolkit"),
                    "MafiaToolkit",
                    "mafia-toolkit",
                    "MafiaToolkit",
                ));
            }
            "sleepingdogs-modloader" => {
                return Ok(build_named_prereq_plan(
                    &allowed_refs,
                    game_root,
                    "Sleeping Dogs ModLoader",
                    "sleepingdogs-modloader",
                    "Sleeping Dogs ModLoader",
                ));
            }
            "srmm" => {
                return Ok(build_named_prereq_plan(
                    &allowed_refs,
                    exe_dir,
                    "Shin Ryu Mod Manager",
                    "srmm",
                    "Shin Ryu Mod Manager (SRMM)",
                ));
            }
            "modengine2" => {
                return Ok(build_named_prereq_plan(
                    &allowed_refs,
                    exe_dir,
                    "Mod Engine 2",
                    "modengine2",
                    "Mod Engine 2",
                ));
            }
            "hades-modimporter" => {
                return Ok(build_named_prereq_plan(
                    &allowed_refs,
                    &game_root.join("Content"),
                    "Hades Mod Importer",
                    "hades-modimporter",
                    "Hades Mod Importer",
                ));
            }
            "snakebite" => {
                return Ok(build_named_prereq_plan(
                    &allowed_refs,
                    &game_root.join("SnakeBite"),
                    "SnakeBite Mod Manager",
                    "snakebite",
                    "SnakeBite Mod Manager",
                ));
            }
            "me3tweaks" => {
                return Ok(build_named_prereq_plan(
                    &allowed_refs,
                    &game_root.join("ME3Tweaks"),
                    "ME3Tweaks Mod Manager",
                    "me3tweaks",
                    "ME3Tweaks Mod Manager",
                ));
            }
            "reframework" if matches!(kind, ProfileKind::ReEngine(_)) && has_named("dinput8.dll") => {
                let dinput = all_files.iter().find(|f| {
                    f.file_name()
                        .and_then(|s| s.to_str())
                        .map(|n| n.eq_ignore_ascii_case("dinput8.dll"))
                        .unwrap_or(false)
                });
                if let Some(rel) = dinput {
                    return Ok(RoutePlan {
                        copies: vec![PlannedCopy {
                            src: effective_root.join(rel),
                            dest: game_root.join("dinput8.dll"),
                        }],
                        route_label: "REFramework (Game Root)".into(),
                        target_dir: game_root.to_path_buf(),
                        detected_prereq_id: Some("reframework".into()),
                        override_name: Some("REFramework".into()),
                    });
                }
            }
            "ue4ss" if matches!(kind, ProfileKind::UnrealEngine | ProfileKind::UnrealEngineOnline) => {
                return Ok(build_named_prereq_plan(
                    &allowed_refs,
                    exe_dir,
                    "UE4SS (Win64)",
                    "ue4ss",
                    "UE4SS",
                ));
            }
            "bepinex5" if matches!(kind, ProfileKind::UnityBepInEx) => {
                return Ok(build_named_prereq_plan(
                    &allowed_refs,
                    game_root,
                    "BepInEx 5 (Game Root)",
                    "bepinex5",
                    "BepInEx 5 (x64)",
                ));
            }
            "red4ext" if matches!(kind, ProfileKind::Cyberpunk2077) => {
                return Ok(build_named_prereq_plan(
                    &allowed_refs,
                    game_root,
                    "RED4ext (Cyberpunk Root)",
                    "red4ext",
                    "RED4ext",
                ));
            }
            "cet" if matches!(kind, ProfileKind::Cyberpunk2077) => {
                return Ok(build_named_prereq_plan(
                    &allowed_refs,
                    game_root,
                    "Cyber Engine Tweaks",
                    "cet",
                    "Cyber Engine Tweaks (CET)",
                ));
            }
            "archivexl" if matches!(kind, ProfileKind::Cyberpunk2077) => {
                return Ok(build_named_prereq_plan(
                    &allowed_refs,
                    game_root,
                    "ArchiveXL",
                    "archivexl",
                    "ArchiveXL",
                ));
            }
            "tweakxl" if matches!(kind, ProfileKind::Cyberpunk2077) => {
                return Ok(build_named_prereq_plan(
                    &allowed_refs,
                    game_root,
                    "TweakXL",
                    "tweakxl",
                    "TweakXL",
                ));
            }
            "redscript" if matches!(kind, ProfileKind::Cyberpunk2077) => {
                return Ok(build_named_prereq_plan(
                    &allowed_refs,
                    game_root,
                    "redscript",
                    "redscript",
                    "redscript",
                ));
            }
            "codeware" if matches!(kind, ProfileKind::Cyberpunk2077) => {
                return Ok(build_named_prereq_plan(
                    &allowed_refs,
                    game_root,
                    "Codeware",
                    "codeware",
                    "Codeware",
                ));
            }
            "cp-mod-settings" if matches!(kind, ProfileKind::Cyberpunk2077) => {
                return Ok(build_named_prereq_plan(
                    &allowed_refs,
                    game_root,
                    "Mod Settings",
                    "cp-mod-settings",
                    "Mod Settings",
                ));
            }
            "cp-input-loader" if matches!(kind, ProfileKind::Cyberpunk2077) => {
                return Ok(build_named_prereq_plan(
                    &allowed_refs,
                    game_root,
                    "Input Loader",
                    "cp-input-loader",
                    "Input Loader",
                ));
            }
            "bepinex6-il2cpp" if matches!(kind, ProfileKind::UnityBepInEx) => {
                return Ok(build_named_prereq_plan(
                    &allowed_refs,
                    game_root,
                    "BepInEx 6 (IL2CPP x64)",
                    "bepinex6-il2cpp",
                    "BepInEx 6 (IL2CPP x64)",
                ));
            }
            "melonloader" if matches!(kind, ProfileKind::UnityBepInEx) => {
                return Ok(build_named_prereq_plan(
                    &allowed_refs,
                    game_root,
                    "MelonLoader (Game Root)",
                    "melonloader",
                    "MelonLoader (x64)",
                ));
            }
            "bg3mm" => {
                return Ok(build_named_prereq_plan(
                    &allowed_refs,
                    &game_root.join("BG3ModManager"),
                    "BG3 Mod Manager",
                    "bg3mm",
                    "BG3 Mod Manager (BG3MM)",
                ));
            }
            "witcher3-script-merger" => {
                return Ok(build_named_prereq_plan(
                    &allowed_refs,
                    &game_root.join("ScriptMerger"),
                    "Witcher 3 Script Merger",
                    "witcher3-script-merger",
                    "Witcher 3 Script Merger",
                ));
            }
            "xcom2-aml" => {
                return Ok(build_named_prereq_plan(
                    &allowed_refs,
                    &game_root.join("AML"),
                    "Alternative Mod Launcher (AML)",
                    "xcom2-aml",
                    "Alternative Mod Launcher (AML)",
                ));
            }
            "irony-mod-manager" => {
                return Ok(build_named_prereq_plan(
                    &allowed_refs,
                    &game_root.join("IronyModManager"),
                    "Irony Mod Manager",
                    "irony-mod-manager",
                    "Irony Mod Manager",
                ));
            }
            "prey-chairloader" => {
                return Ok(build_named_prereq_plan(
                    &allowed_refs,
                    &game_root.join("Chairloader"),
                    "Chairloader",
                    "prey-chairloader",
                    "Chairloader (Prey Mod Loader)",
                ));
            }
            "fo76-quickconfig" => {
                return Ok(build_named_prereq_plan(
                    &allowed_refs,
                    &game_root.join("QuickConfiguration"),
                    "Fallout 76 Quick Configuration",
                    "fo76-quickconfig",
                    "Fallout 76 Quick Configuration",
                ));
            }
            "hollowknight-lumafly" => {
                return Ok(build_named_prereq_plan(
                    &allowed_refs,
                    &game_root.join("Lumafly"),
                    "Lumafly",
                    "hollowknight-lumafly",
                    "Lumafly (Hollow Knight Mod Manager)",
                ));
            }
            "nms-amumss" => {
                return Ok(build_named_prereq_plan(
                    &allowed_refs,
                    &game_root.join("AMUMSS"),
                    "AMUMSS",
                    "nms-amumss",
                    "AMUMSS (NMS Mod Merger & Builder)",
                ));
            }
            "totalwar-rpfm" => {
                return Ok(build_named_prereq_plan(
                    &allowed_refs,
                    &game_root.join("RPFM"),
                    "RPFM (Total War Pack Manager)",
                    "totalwar-rpfm",
                    "RPFM (Total War Pack Manager)",
                ));
            }
            "ndmodloader" if matches!(kind, ProfileKind::FluffyManaged(_)) => {
                return Ok(build_named_prereq_plan(
                    &allowed_refs,
                    game_root,
                    "ndmodloader (Game Root)",
                    "ndmodloader",
                    "ndmodloader (TLOU .psarc Loader)",
                ));
            }
            "obse64" if profile_id == "oblivionremastered" => {
                return Ok(build_named_prereq_plan(
                    &allowed_refs,
                    exe_dir,
                    "OBSE64 (Win64)",
                    "obse64",
                    "OBSE64 (Oblivion Remastered Script Extender)",
                ));
            }
            _ => {}
        }
    }

    match kind {
        ProfileKind::Bethesda(BethesdaGame::SkyrimSe) if has_named("skse64_loader.exe") => {
            return Ok(build_named_prereq_plan(
                &["skse64_loader.exe"],
                game_root,
                "SKSE64 (Game Root)",
                "skse64",
                "SKSE64 (Skyrim Script Extender)",
            ));
        }
        ProfileKind::Bethesda(BethesdaGame::Fallout4) if has_named("f4se_loader.exe") => {
            return Ok(build_named_prereq_plan(
                &["f4se_loader.exe"],
                game_root,
                "F4SE (Game Root)",
                "f4se",
                "F4SE (Fallout 4 Script Extender)",
            ));
        }
        ProfileKind::Bethesda(BethesdaGame::Starfield) if has_named("sfse_loader.exe") => {
            return Ok(build_named_prereq_plan(
                &["sfse_loader.exe"],
                game_root,
                "SFSE (Game Root)",
                "sfse",
                "SFSE (Starfield Script Extender)",
            ));
        }
        ProfileKind::Bethesda(BethesdaGame::FalloutNv) if has_named("nvse_loader.exe") => {
            return Ok(build_named_prereq_plan(
                &["nvse_loader.exe"],
                game_root,
                "xNVSE (Game Root)",
                "xnvse",
                "xNVSE (New Vegas Script Extender)",
            ));
        }
        ProfileKind::DoomEternal
            if has_named("EternalModInjector.bat") || has_named("DEternal_loadMods.exe") =>
        {
            return Ok(build_named_prereq_plan(
                &["EternalModInjector.bat", "DEternal_loadMods.exe"],
                game_root,
                "EternalModInjector",
                "eternal-mod-injector",
                "EternalModInjector",
            ));
        }
        _ => {}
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
            "This archive only contains executable installers (.exe/.bat) and no installable mod files. EzzFrame blocks external mod installers for your safety.".into(),
        ));
    }

    let top_dirs: HashSet<String> = safe_files
        .iter()
        .filter(|p| p.components().count() > 1)
        .filter_map(|p| first_component_lower(p))
        .collect();

    let has_safe_named = |target: &str| {
        safe_files.iter().any(|f| {
            f.file_name()
                .and_then(|s| s.to_str())
                .map(|n| n.eq_ignore_ascii_case(target))
                .unwrap_or(false)
        })
    };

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
            if has_safe_named("ScriptHookRDR2.dll") {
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
            if has_safe_named("vfs.asi") {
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
            let has_install_xml = has_safe_named("install.xml");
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
            if has_safe_named("ScriptHookV.dll") {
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

            let is_proxy_dll = |f: &Path| {
                f.file_name()
                    .and_then(|s| s.to_str())
                    .map(|n| {
                        matches!(
                            n.to_ascii_lowercase().as_str(),
                            "version.dll"
                                | "dinput8.dll"
                                | "winmm.dll"
                                | "winhttp.dll"
                                | "dxgi.dll"
                                | "d3d11.dll"
                                | "d3d12.dll"
                                | "dwmapi.dll"
                                | "bink2w64.dll"
                        )
                    })
                    .unwrap_or(false)
            };
            let has_asi_or_proxy = safe_files.iter().any(|f| has_ext(f, "asi") || is_proxy_dll(f));
            let has_script = safe_files
                .iter()
                .any(|f| has_ext(f, "cs") || has_ext(f, "vb") || (has_ext(f, "dll") && !is_proxy_dll(f)));
            if !has_asi_or_proxy && has_script {
                return Ok(map_all_to(game_root.join("scripts"), "GTA V (scripts/)"));
            }

            Ok(map_all_to(game_root.to_path_buf(), "ASI Plugin (Game Root)"))
        }

        ProfileKind::RockstarAsi { .. } => {
            if top_dirs.contains("scripts") {
                return Ok(map_all_to(exe_dir.to_path_buf(), "ASI / scripts/"));
            }
            if safe_files.iter().any(|f| has_ext(f, "asi")) {
                return Ok(map_all_to(exe_dir.to_path_buf(), "ASI Plugin (Game Root)"));
            }
            if safe_files.iter().any(|f| has_ext(f, "cs") || has_ext(f, "vb")) {
                return Ok(map_all_to(exe_dir.join("scripts"), "scripts/"));
            }
            Ok(map_all_to(exe_dir.to_path_buf(), "Game Root"))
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

        ProfileKind::WitcherClassic(sub) => {
            if top_dirs.contains("data") || top_dirs.contains("cookedpc") {
                return Ok(map_all_to(game_root.to_path_buf(), sub));
            }
            Ok(map_all_to(game_root.join(sub), sub))
        }

        ProfileKind::Bethesda(_) => {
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
                "nvse",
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
            let modinfo_parent = find_file_parent(&safe_files, "modinfo.ini");
            let natives_parent = find_dir_parent(&safe_files, "natives");
            let reframework_parent = find_dir_parent(&safe_files, "reframework");
            let has_lua = safe_files.iter().any(|f| has_ext(f, "lua"));
            let has_pak = safe_files.iter().any(|f| has_ext(f, "pak"));

            // 1. If this is a Fluffy Mod Manager package (modinfo.ini or natives/ or .pak)
            // and Fluffy Mod Manager is installed, place it directly into Fluffy's Games/<Game>/Mods/<mod_slug>/
            let is_fluffy_payload =
                modinfo_parent.is_some() || natives_parent.is_some() || (has_pak && !has_lua);
            if is_fluffy_payload {
                if let (Some(fluffy_dir), Some(fluffy_game)) = (
                    db.find_fluffy_install_dir(game_root, data_dir),
                    db.fluffy_game_folder(profile_id),
                ) {
                    let pkg_prefix = modinfo_parent
                        .clone()
                        .or_else(|| natives_parent.clone())
                        .unwrap_or_default();
                    let dest_base = fluffy_dir
                        .join("Games")
                        .join(fluffy_game)
                        .join("Mods")
                        .join(mod_slug);
                    let label = format!("Fluffy Mod Manager (Games/{fluffy_game}/Mods)");
                    return Ok(map_from_prefix(
                        effective_root,
                        &safe_files,
                        &pkg_prefix,
                        dest_base,
                        label,
                    ));
                }
            }

            // 2. REFramework folder or Lua script
            if let Some(rf_prefix) = reframework_parent {
                return Ok(map_from_prefix(
                    effective_root,
                    &safe_files,
                    &rf_prefix,
                    game_root.to_path_buf(),
                    "REFramework (reframework/)".into(),
                ));
            }
            if has_lua && natives_parent.is_none() && modinfo_parent.is_none() {
                return Ok(map_all_to(
                    game_root.join("reframework").join("autorun"),
                    "REFramework (autorun/)",
                ));
            }

            // 3. Nested or root natives/ loose files fallback (for REFramework Loose File Loader)
            if let Some(nat_prefix) = natives_parent {
                let natives_only: Vec<PathBuf> = safe_files
                    .iter()
                    .filter(|rel| {
                        let stripped = if nat_prefix.as_os_str().is_empty() {
                            rel.as_path()
                        } else {
                            match rel.strip_prefix(&nat_prefix) {
                                Ok(s) => s,
                                Err(_) => return false,
                            }
                        };
                        first_component_lower(stripped).as_deref() == Some("natives")
                    })
                    .cloned()
                    .collect();
                if !natives_only.is_empty() {
                    return Ok(map_from_prefix(
                        effective_root,
                        &natives_only,
                        &nat_prefix,
                        game_root.to_path_buf(),
                        "RE Engine (natives/ — Loose File Loader)".into(),
                    ));
                }
            }

            Ok(map_all_to(game_root.to_path_buf(), "RE Engine Root"))
        }

        ProfileKind::UnrealEngine | ProfileKind::UnrealEngineOnline => {
            if top_dirs.contains("ue4ss") {
                return Ok(map_all_to(exe_dir.to_path_buf(), "Unreal (UE4SS)"));
            }
            let has_ue4ss_lua = safe_files.iter().any(|f| {
                f.file_name()
                    .and_then(|s| s.to_str())
                    .map(|n| n.eq_ignore_ascii_case("main.lua"))
                    .unwrap_or(false)
            });
            if has_ue4ss_lua {
                let target = exe_dir.join("ue4ss").join("Mods").join(mod_slug);
                return Ok(map_all_to(target, "Unreal (ue4ss/Mods/)"));
            }
            let has_pak = safe_files
                .iter()
                .any(|f| has_ext(f, "pak") || has_ext(f, "ucas") || has_ext(f, "utoc"));
            if top_dirs.contains("content") {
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

        ProfileKind::SekiroModEngine => {
            // Recognize Sekiro Mod Engine drop (`dinput8.dll` + `modengine.ini`)
            if has_safe_named("modengine.ini") && has_safe_named("dinput8.dll") {
                let copies = safe_files
                    .iter()
                    .map(|rel| PlannedCopy {
                        src: effective_root.join(rel),
                        dest: exe_dir.join(rel),
                    })
                    .collect();
                return Ok(RoutePlan {
                    copies,
                    route_label: "Sekiro Mod Engine".into(),
                    target_dir: exe_dir.to_path_buf(),
                    detected_prereq_id: Some("sekiro-mod-engine".into()),
                    override_name: Some("Sekiro Mod Engine".into()),
                });
            }

            // Already contains top-level `mods/` folder -> place into exe_dir
            if top_dirs.contains("mods") {
                return Ok(map_all_to(exe_dir.to_path_buf(), "Sekiro (mods/)"));
            }

            let mods_base = exe_dir.join("mods");
            // Structured FromSoft folders (`parts/`, `mtd/`, `chr/`, `param/`, etc.)
            if FROMSOFT_ASSET_DIRS.iter().any(|d| top_dirs.contains(*d)) {
                return Ok(map_all_to(mods_base, "Sekiro (mods/)"));
            }

            // Loose FromSoft .dcx / .param files without a parent subfolder -> infer parts/chr/mtd/param
            let has_dcx = safe_files.iter().any(|f| has_ext(f, "dcx") || has_ext(f, "param"));
            if has_dcx {
                let copies = safe_files
                    .iter()
                    .map(|rel| PlannedCopy {
                        src: effective_root.join(rel),
                        dest: route_fromsoft_loose_file(rel, &mods_base),
                    })
                    .collect();
                return Ok(RoutePlan {
                    copies,
                    route_label: "Sekiro (mods/)".into(),
                    target_dir: mods_base,
                    detected_prereq_id: None,
                    override_name: None,
                });
            }

            Ok(map_all_to(mods_base, "Sekiro (mods/)"))
        }

        ProfileKind::FromSoftModEngine2(title) => {
            // Already contains top-level `mod/` folder -> place into exe_dir
            if top_dirs.contains("mod") {
                return Ok(map_all_to(exe_dir.to_path_buf(), "Mod Engine 2 (mod/)"));
            }

            // Elden Ring .dll plugin mods -> exe_dir/mods/ (for Elden Mod Loader)
            if matches!(title, FromSoftTitle::EldenRing) {
                if top_dirs.contains("mods") {
                    return Ok(map_all_to(exe_dir.to_path_buf(), "Elden Mod Loader (mods/)"));
                }
                let has_plugin_dll = safe_files.iter().any(|f| {
                    has_ext(f, "dll")
                        && !f
                            .file_name()
                            .and_then(|s| s.to_str())
                            .map(|n| n.eq_ignore_ascii_case("dinput8.dll"))
                            .unwrap_or(false)
                });
                let has_fromsoft_dirs = FROMSOFT_ASSET_DIRS.iter().any(|d| top_dirs.contains(*d))
                    || has_safe_named("regulation.bin");
                if has_plugin_dll && !has_fromsoft_dirs {
                    return Ok(map_all_to(
                        exe_dir.join("mods"),
                        "Elden Mod Loader (mods/)",
                    ));
                }
            }

            let mod_base = exe_dir.join("mod");
            if FROMSOFT_ASSET_DIRS.iter().any(|d| top_dirs.contains(*d))
                || has_safe_named("regulation.bin")
            {
                return Ok(map_all_to(mod_base, "Mod Engine 2 (mod/)"));
            }

            let has_dcx = safe_files.iter().any(|f| has_ext(f, "dcx") || has_ext(f, "param"));
            if has_dcx {
                let copies = safe_files
                    .iter()
                    .map(|rel| PlannedCopy {
                        src: effective_root.join(rel),
                        dest: route_fromsoft_loose_file(rel, &mod_base),
                    })
                    .collect();
                return Ok(RoutePlan {
                    copies,
                    route_label: "Mod Engine 2 (mod/)".into(),
                    target_dir: mod_base,
                    detected_prereq_id: None,
                    override_name: None,
                });
            }

            Ok(map_all_to(mod_base, "Mod Engine 2 (mod/)"))
        }

        ProfileKind::BaldursGate3 => {
            if top_dirs.contains("data") || top_dirs.contains("bin") {
                return Ok(map_all_to(game_root.to_path_buf(), "BG3 Root"));
            }
            if top_dirs.contains("generated") || top_dirs.contains("public") {
                return Ok(map_all_to(game_root.join("Data"), "BG3 (Data/)"));
            }
            if safe_files.iter().any(|f| has_ext(f, "pak")) {
                let target = resolve_bg3_mods_dir(game_root);
                return Ok(map_all_to(target, "BG3 (Larian Mods)"));
            }
            Ok(map_all_to(game_root.join("Data"), "BG3 (Data/)"))
        }

        ProfileKind::DivinityOs2 => {
            if top_dirs.contains("data") {
                return Ok(map_all_to(game_root.to_path_buf(), "DOS2 (Data/)"));
            }
            if safe_files.iter().any(|f| has_ext(f, "pak")) {
                let target = resolve_dos2_mods_dir(game_root);
                return Ok(map_all_to(target, "DOS2 (Larian Mods)"));
            }
            Ok(map_all_to(game_root.join("Data"), "DOS2 (Data/)"))
        }

        ProfileKind::DragonEngineSrmm => {
            if top_dirs.contains("mods") {
                return Ok(map_all_to(exe_dir.to_path_buf(), "SRMM (mods/)"));
            }
            Ok(map_all_to(
                exe_dir.join("mods").join(mod_slug),
                &format!("SRMM (mods/{mod_slug}/)"),
            ))
        }

        ProfileKind::InsomniacOverstrike => {
            Ok(map_all_to(
                game_root.join("Overstrike").join("Mods"),
                "Overstrike/Mods/",
            ))
        }

        ProfileKind::AlanWake2 => {
            if top_dirs.contains("data") || top_dirs.contains("plugins") {
                return Ok(map_all_to(game_root.to_path_buf(), "AW2 (data/)"));
            }
            if safe_files.iter().any(|f| has_ext(f, "asi")) {
                return Ok(map_all_to(game_root.join("plugins"), "AW2 (plugins/)"));
            }
            Ok(map_all_to(game_root.join("data"), "AW2 (data/)"))
        }

        ProfileKind::ControlNorthlight => {
            if has_safe_named("LooseFileLoader.asi") {
                let dest = if top_dirs.contains("plugins") {
                    game_root.to_path_buf()
                } else {
                    game_root.join("plugins")
                };
                let copies = safe_files
                    .iter()
                    .map(|rel| PlannedCopy {
                        src: effective_root.join(rel),
                        dest: dest.join(rel),
                    })
                    .collect();
                return Ok(RoutePlan {
                    copies,
                    route_label: "Control Loose Files Loader".into(),
                    target_dir: dest,
                    detected_prereq_id: Some("control-loose-loader".into()),
                    override_name: Some("Control Loose Files Loader".into()),
                });
            }
            if top_dirs.contains("data_pc") || top_dirs.contains("plugins") {
                return Ok(map_all_to(game_root.to_path_buf(), "Control (data_pc/)"));
            }
            if safe_files.iter().any(|f| has_ext(f, "asi")) {
                return Ok(map_all_to(game_root.join("plugins"), "Control (plugins/)"));
            }
            Ok(map_all_to(game_root.join("data_pc"), "Control (data_pc/)"))
        }

        ProfileKind::BorderlandsWillow2 => {
            if top_dirs.contains("sdk_mods") || top_dirs.contains("binaries") {
                return Ok(map_all_to(game_root.to_path_buf(), "Willow2 (sdk_mods/)"));
            }
            if safe_files.iter().any(|f| has_ext(f, "sdkmod")) {
                return Ok(map_all_to(
                    game_root.join("sdk_mods"),
                    "Willow2 (sdk_mods/)",
                ));
            }
            Ok(map_all_to(
                game_root.join("sdk_mods").join(mod_slug),
                &format!("Willow2 (sdk_mods/{mod_slug}/)"),
            ))
        }

        ProfileKind::Hades1 => {
            if top_dirs.contains("content") {
                return Ok(map_all_to(game_root.to_path_buf(), "Hades (Content/Mods/)"));
            }
            if top_dirs.contains("mods") {
                return Ok(map_all_to(
                    game_root.join("Content"),
                    "Hades (Content/Mods/)",
                ));
            }
            let single_mod_folder = top_dirs.len() == 1
                && safe_files.iter().all(|f| f.components().count() > 1);
            if single_mod_folder {
                return Ok(map_all_to(
                    game_root.join("Content").join("Mods"),
                    "Hades (Content/Mods/)",
                ));
            }
            Ok(map_all_to(
                game_root.join("Content").join("Mods").join(mod_slug),
                &format!("Hades (Content/Mods/{mod_slug}/)"),
            ))
        }

        ProfileKind::Hades2 => {
            if top_dirs.contains("returnofmodding") {
                return Ok(map_all_to(
                    exe_dir.to_path_buf(),
                    "Hades II (ReturnOfModding/)",
                ));
            }
            let plugins = exe_dir.join("ReturnOfModding").join("plugins");
            let single_mod_folder = top_dirs.len() == 1
                && safe_files.iter().all(|f| f.components().count() > 1);
            if single_mod_folder {
                return Ok(map_all_to(plugins, "Hades II (plugins/)"));
            }
            Ok(map_all_to(
                plugins.join(mod_slug),
                &format!("Hades II (plugins/{mod_slug}/)"),
            ))
        }

        ProfileKind::NiohModEnabler => {
            if has_safe_named("d3d11.dll") && has_safe_named("d3dx.ini") {
                let copies = safe_files
                    .iter()
                    .map(|rel| PlannedCopy {
                        src: effective_root.join(rel),
                        dest: exe_dir.join(rel),
                    })
                    .collect();
                return Ok(RoutePlan {
                    copies,
                    route_label: "Nioh Mod Enabler".into(),
                    target_dir: exe_dir.to_path_buf(),
                    detected_prereq_id: Some("nioh-mod-enabler".into()),
                    override_name: Some("Nioh Mod Enabler (3DMigoto)".into()),
                });
            }
            if top_dirs.contains("mods") {
                return Ok(map_all_to(exe_dir.to_path_buf(), "Nioh (Mods/)"));
            }
            Ok(map_all_to(
                exe_dir.join("Mods").join(mod_slug),
                &format!("Nioh (Mods/{mod_slug}/)"),
            ))
        }

        ProfileKind::StardewSmapi => {
            if top_dirs.contains("mods") {
                return Ok(map_all_to(game_root.to_path_buf(), "Stardew (Mods/)"));
            }
            let single_mod_folder = top_dirs.len() == 1
                && safe_files.iter().all(|f| f.components().count() > 1);
            if single_mod_folder {
                return Ok(map_all_to(game_root.join("Mods"), "Stardew (Mods/)"));
            }
            Ok(map_all_to(
                game_root.join("Mods").join(mod_slug),
                &format!("Stardew (Mods/{mod_slug}/)"),
            ))
        }

        ProfileKind::BannerlordModules => {
            if top_dirs.contains("modules") {
                return Ok(map_all_to(game_root.to_path_buf(), "Bannerlord (Modules/)"));
            }
            let single_mod_folder = top_dirs.len() == 1
                && safe_files.iter().all(|f| f.components().count() > 1);
            if single_mod_folder {
                return Ok(map_all_to(
                    game_root.join("Modules"),
                    "Bannerlord (Modules/)",
                ));
            }
            Ok(map_all_to(
                game_root.join("Modules").join(mod_slug),
                &format!("Bannerlord (Modules/{mod_slug}/)"),
            ))
        }

        ProfileKind::Xcom2Mods => {
            if top_dirs.contains("xcomgame") {
                return Ok(map_all_to(game_root.to_path_buf(), "XCOM 2 (Mods/)"));
            }
            let mods_dir = detect_xcom2_mods_dir(game_root);
            if top_dirs.contains("mods") {
                if let Some(parent) = mods_dir.parent() {
                    return Ok(map_all_to(parent.to_path_buf(), "XCOM 2 (Mods/)"));
                }
            }
            Ok(map_all_to(
                mods_dir.join(mod_slug),
                &format!("XCOM 2 (Mods/{mod_slug}/)"),
            ))
        }

        ProfileKind::Sims4Documents => {
            let target = resolve_sims4_mods_dir(game_root);
            if safe_files
                .iter()
                .all(|f| f.components().count() == 1 && (has_ext(f, "package") || has_ext(f, "ts4script")))
            {
                return Ok(map_all_to(target, "Sims 4 (Documents/Mods)"));
            }
            Ok(map_all_to(
                target.join(mod_slug),
                &format!("Sims 4 (Mods/{mod_slug}/)"),
            ))
        }

        ProfileKind::GhostOfTsushima => {
            if top_dirs.contains("cache_pc") {
                return Ok(map_all_to(game_root.to_path_buf(), "GoT (cache_pc/psarc/)"));
            }
            if top_dirs.contains("psarc") {
                return Ok(map_all_to(
                    game_root.join("cache_pc"),
                    "GoT (cache_pc/psarc/)",
                ));
            }
            if safe_files.iter().any(|f| has_ext(f, "psarc")) {
                return Ok(map_all_to(
                    game_root.join("cache_pc").join("psarc"),
                    "GoT (cache_pc/psarc/)",
                ));
            }
            Ok(map_all_to(game_root.to_path_buf(), "Game Root"))
        }

        ProfileKind::NoMansSky => {
            if top_dirs.contains("gamedata") {
                return Ok(map_all_to(game_root.to_path_buf(), "NMS (GAMEDATA/MODS/)"));
            }
            if top_dirs.contains("mods") {
                return Ok(map_all_to(
                    game_root.join("GAMEDATA"),
                    "NMS (GAMEDATA/MODS/)",
                ));
            }
            let target = game_root.join("GAMEDATA").join("MODS");
            if safe_files.iter().all(|f| f.components().count() == 1) {
                return Ok(map_all_to(target, "NMS (GAMEDATA/MODS/)"));
            }
            Ok(map_all_to(
                target.join(mod_slug),
                &format!("NMS (GAMEDATA/MODS/{mod_slug}/)"),
            ))
        }

        ProfileKind::DyingLight2 => {
            if top_dirs.contains("ph") {
                return Ok(map_all_to(game_root.to_path_buf(), "DL2 (ph/source/)"));
            }
            if top_dirs.contains("source") {
                return Ok(map_all_to(game_root.join("ph"), "DL2 (ph/source/)"));
            }
            if safe_files.iter().any(|f| has_ext(f, "pak")) {
                return Ok(map_all_to(
                    game_root.join("ph").join("source"),
                    "DL2 (ph/source/)",
                ));
            }
            Ok(map_all_to(game_root.to_path_buf(), "Game Root"))
        }

        ProfileKind::NierAutomata => {
            if top_dirs.contains("data") {
                return Ok(map_all_to(game_root.to_path_buf(), "NieR (data/)"));
            }
            if NIER_DATA_DIRS.iter().any(|d| top_dirs.contains(*d)) {
                return Ok(map_all_to(game_root.join("data"), "NieR (data/)"));
            }
            Ok(map_all_to(game_root.join("data"), "NieR (data/)"))
        }

        ProfileKind::TotalWarData => {
            if top_dirs.contains("data") {
                return Ok(map_all_to(game_root.to_path_buf(), "Total War (data/)"));
            }
            Ok(map_all_to(game_root.join("data"), "Total War (data/)"))
        }

        ProfileKind::CobraOvldata => {
            if top_dirs.contains("win64") {
                return Ok(map_all_to(game_root.to_path_buf(), "Win64/ovldata/"));
            }
            if top_dirs.contains("ovldata") {
                return Ok(map_all_to(game_root.join("Win64"), "Win64/ovldata/"));
            }
            let single_mod_folder = top_dirs.len() == 1
                && safe_files.iter().all(|f| f.components().count() > 1);
            let target = game_root.join("Win64").join("ovldata");
            if single_mod_folder {
                return Ok(map_all_to(target, "Win64/ovldata/"));
            }
            Ok(map_all_to(
                target.join(mod_slug),
                &format!("Win64/ovldata/{mod_slug}/"),
            ))
        }

        ProfileKind::SpaceMarine2 => {
            if top_dirs.contains("client_pc") {
                return Ok(map_all_to(
                    game_root.to_path_buf(),
                    "Space Marine 2 (mods/)",
                ));
            }
            Ok(map_all_to(
                game_root.join("client_pc").join("root").join("mods"),
                "Space Marine 2 (client_pc/root/mods/)",
            ))
        }

        ProfileKind::HorizonPacked => {
            if top_dirs.contains("packed_dx12") {
                return Ok(map_all_to(
                    game_root.to_path_buf(),
                    "Horizon (Packed_DX12/)",
                ));
            }
            if safe_files.iter().any(|f| has_ext(f, "bin")) {
                return Ok(map_all_to(
                    game_root.join("Packed_DX12"),
                    "Horizon (Packed_DX12/)",
                ));
            }
            Ok(map_all_to(game_root.to_path_buf(), "Game Root"))
        }

        ProfileKind::PersonaReloaded => {
            Ok(map_all_to(
                game_root.join("Reloaded-II").join("Mods").join(mod_slug),
                &format!("Reloaded-II/Mods/{mod_slug}/"),
            ))
        }

        ProfileKind::DoomEternal => {
            if top_dirs.contains("mods") {
                return Ok(map_all_to(game_root.to_path_buf(), "DOOM Eternal (Mods/)"));
            }
            Ok(map_all_to(
                game_root.join("Mods").join(mod_slug),
                &format!("DOOM Eternal (Mods/{mod_slug}/)"),
            ))
        }

        ProfileKind::ParadoxDocuments(game_folder) => {
            let target = resolve_paradox_mods_dir(game_folder, game_root);
            if safe_files.iter().any(|f| has_ext(f, "mod")) {
                return Ok(map_all_to(target, "Paradox (Documents/mod/)"));
            }
            Ok(map_all_to(
                target.join(mod_slug),
                &format!("Paradox (mod/{mod_slug}/)"),
            ))
        }

        ProfileKind::FactorioAppData => {
            let target = resolve_factorio_mods_dir(game_root);
            let single_mod_folder = top_dirs.len() == 1
                && safe_files.iter().all(|f| f.components().count() > 1);
            if single_mod_folder {
                return Ok(map_all_to(target, "Factorio (%AppData%/mods/)"));
            }
            Ok(map_all_to(
                target.join(mod_slug),
                &format!("Factorio (mods/{mod_slug}/)"),
            ))
        }

        ProfileKind::Civ5Documents => {
            let target = resolve_civ5_mods_dir(game_root);
            let single_mod_folder = top_dirs.len() == 1
                && safe_files.iter().all(|f| f.components().count() > 1);
            if single_mod_folder {
                return Ok(map_all_to(target, "Civ V (Documents/MODS/)"));
            }
            Ok(map_all_to(
                target.join(mod_slug),
                &format!("Civ V (MODS/{mod_slug}/)"),
            ))
        }

        ProfileKind::Civ7LocalAppData => {
            let target = resolve_civ7_mods_dir(game_root);
            let single_mod_folder = top_dirs.len() == 1
                && safe_files.iter().all(|f| f.components().count() > 1);
            if single_mod_folder {
                return Ok(map_all_to(target, "Civ VII (LocalAppData/Mods/)"));
            }
            Ok(map_all_to(
                target.join(mod_slug),
                &format!("Civ VII (Mods/{mod_slug}/)"),
            ))
        }

        ProfileKind::TerrariaTmod => {
            let target = resolve_terraria_tmod_dir(game_root);
            if safe_files.iter().any(|f| has_ext(f, "tmod")) {
                return Ok(map_all_to(target, "tModLoader (Mods/)"));
            }
            Ok(map_all_to(
                target.join(mod_slug),
                &format!("tModLoader (Mods/{mod_slug}/)"),
            ))
        }

        ProfileKind::Aoe2DeUserMods => {
            let target = resolve_aoe2de_mods_dir(game_root);
            let single_mod_folder = top_dirs.len() == 1
                && safe_files.iter().all(|f| f.components().count() > 1);
            if single_mod_folder {
                return Ok(map_all_to(target, "AoE II DE (mods/local/)"));
            }
            Ok(map_all_to(
                target.join(mod_slug),
                &format!("AoE II DE (mods/local/{mod_slug}/)"),
            ))
        }

        ProfileKind::SlayTheSpire => {
            if top_dirs.contains("mods") {
                return Ok(map_all_to(game_root.to_path_buf(), "ModTheSpire (mods/)"));
            }
            if safe_files.iter().any(|f| has_ext(f, "jar")) {
                return Ok(map_all_to(game_root.join("mods"), "ModTheSpire (mods/)"));
            }
            Ok(map_all_to(
                game_root.join("mods").join(mod_slug),
                &format!("ModTheSpire (mods/{mod_slug}/)"),
            ))
        }

        ProfileKind::ArkhamUe3 => {
            if top_dirs.contains("dlc") || top_dirs.contains("bmgame") {
                return Ok(map_all_to(game_root.to_path_buf(), "Arkham (DLC/BmGame)"));
            }
            let all_numeric_top = !top_dirs.is_empty()
                && top_dirs
                    .iter()
                    .all(|d| d.chars().all(|c| c.is_ascii_digit()));
            if all_numeric_top {
                return Ok(map_all_to(game_root.join("DLC"), "Arkham (DLC/)"));
            }
            Ok(map_all_to(game_root.to_path_buf(), "Arkham Root"))
        }

        ProfileKind::DuniaPatch(sub) => {
            let sub_low = sub.to_ascii_lowercase();
            if top_dirs.contains(&sub_low) {
                return Ok(map_all_to(game_root.to_path_buf(), sub));
            }
            Ok(map_all_to(game_root.join(sub), sub))
        }

        ProfileKind::PreyPrecache => {
            if top_dirs.contains("gamesdk") {
                return Ok(map_all_to(game_root.to_path_buf(), "Prey (GameSDK/Precache/)"));
            }
            if top_dirs.contains("precache") {
                return Ok(map_all_to(
                    game_root.join("GameSDK"),
                    "Prey (GameSDK/Precache/)",
                ));
            }
            if safe_files.iter().any(|f| has_ext(f, "pak")) {
                return Ok(map_all_to(
                    game_root.join("GameSDK").join("Precache"),
                    "Prey (GameSDK/Precache/)",
                ));
            }
            Ok(map_all_to(game_root.to_path_buf(), "Game Root"))
        }

        ProfileKind::DivinityOs1Ee => {
            if top_dirs.contains("data") {
                return Ok(map_all_to(game_root.to_path_buf(), "DOS EE (Data/)"));
            }
            if safe_files.iter().any(|f| has_ext(f, "pak")) {
                let target = resolve_dos1_mods_dir(game_root);
                return Ok(map_all_to(target, "DOS EE (Larian Mods)"));
            }
            Ok(map_all_to(game_root.join("Data"), "DOS EE (Data/)"))
        }

        ProfileKind::CapcomNativePc => {
            if let Some(modinfo_parent) = find_file_parent(&safe_files, "modinfo.ini") {
                if let (Some(fluffy_dir), Some(fluffy_game)) = (
                    db.find_fluffy_install_dir(game_root, data_dir),
                    db.fluffy_game_folder(profile_id),
                ) {
                    let dest_base = fluffy_dir
                        .join("Games")
                        .join(fluffy_game)
                        .join("Mods")
                        .join(mod_slug);
                    let label = format!("Fluffy Mod Manager (Games/{fluffy_game}/Mods)");
                    return Ok(map_from_prefix(
                        effective_root,
                        &safe_files,
                        &modinfo_parent,
                        dest_base,
                        label,
                    ));
                }
            }
            if top_dirs.contains("nativepc") {
                return Ok(map_all_to(game_root.to_path_buf(), "nativePC/"));
            }
            Ok(map_all_to(game_root.join("nativePC"), "nativePC/"))
        }

        ProfileKind::Re4Classic => {
            if top_dirs.contains("bio4") || top_dirs.contains("bin32") {
                return Ok(map_all_to(game_root.to_path_buf(), "RE4 (BIO4/)"));
            }
            Ok(map_all_to(game_root.join("BIO4"), "RE4 (BIO4/)"))
        }

        ProfileKind::HitmanSmf => {
            let target = game_root.join("Simple Mod Framework").join("Mods");
            let single_mod_folder = top_dirs.len() == 1
                && safe_files.iter().all(|f| f.components().count() > 1);
            if single_mod_folder {
                return Ok(map_all_to(target, "SMF (Mods/)"));
            }
            Ok(map_all_to(
                target.join(mod_slug),
                &format!("SMF (Mods/{mod_slug}/)"),
            ))
        }

        ProfileKind::FrostyModManager => {
            Ok(map_all_to(
                game_root.join("FrostyModManager").join("Mods"),
                "FrostyModManager/Mods/",
            ))
        }

        ProfileKind::MgsvSnakeBite => {
            Ok(map_all_to(
                game_root.join("SnakeBiteMods"),
                "SnakeBiteMods/",
            ))
        }

        ProfileKind::MassEffectTweaks => {
            Ok(map_all_to(
                game_root.join("ME3TweaksMods").join(mod_slug),
                &format!("ME3TweaksMods/{mod_slug}/"),
            ))
        }

        ProfileKind::FluffyManaged(_) => {
            if let (Some(fluffy_dir), Some(fluffy_game)) = (
                db.find_fluffy_install_dir(game_root, data_dir),
                db.fluffy_game_folder(profile_id),
            ) {
                let pkg_prefix = find_file_parent(&safe_files, "modinfo.ini").unwrap_or_default();
                let dest_base = fluffy_dir
                    .join("Games")
                    .join(fluffy_game)
                    .join("Mods")
                    .join(mod_slug);
                let label = format!("Fluffy Mod Manager (Games/{fluffy_game}/Mods)");
                return Ok(map_from_prefix(
                    effective_root,
                    &safe_files,
                    &pkg_prefix,
                    dest_base,
                    label,
                ));
            }
            Ok(map_all_to(game_root.to_path_buf(), "Game Root"))
        }

        ProfileKind::StarWarsOutlaws
        | ProfileKind::EnshroudedShroudForge
        | ProfileKind::DarkSoulsRemasteredUxm
        | ProfileKind::MafiaToolkit
        | ProfileKind::SleepingDogsModLoader => {
            Ok(map_all_to(game_root.to_path_buf(), "Game Root"))
        }

        ProfileKind::DeusExModHook => {
            if top_dirs.contains("mods") {
                return Ok(map_all_to(game_root.to_path_buf(), "DXHR (mods/)"));
            }
            Ok(map_all_to(
                game_root.join("mods").join(mod_slug),
                &format!("DXHR (mods/{mod_slug}/)"),
            ))
        }

        ProfileKind::AsiLoaderX64 => {
            if top_dirs.contains("plugins") || top_dirs.contains("scripts") {
                return Ok(map_all_to(exe_dir.to_path_buf(), "ASI / plugins/"));
            }
            if safe_files.iter().any(|f| has_ext(f, "asi")) {
                return Ok(map_all_to(exe_dir.join("plugins"), "ASI (plugins/)"));
            }
            Ok(map_all_to(exe_dir.to_path_buf(), "Game Root"))
        }

        ProfileKind::ShadowOfMordorLoader => {
            if top_dirs.contains("plugins") {
                return Ok(map_all_to(exe_dir.to_path_buf(), "SoM (plugins/)"));
            }
            if safe_files.iter().any(|f| {
                has_ext(f, "dll")
                    && !f
                        .file_name()
                        .and_then(|s| s.to_str())
                        .map(|n| n.eq_ignore_ascii_case("bink2w64.dll"))
                        .unwrap_or(false)
            }) {
                return Ok(map_all_to(exe_dir.join("plugins"), "SoM (plugins/)"));
            }
            Ok(map_all_to(exe_dir.to_path_buf(), "Game Root"))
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
                "File conflict: '{fname}' is currently used by EzzFrame (Frame Gen / OptiScaler / MFG) in this game. Please switch EzzFrame to a different proxy DLL (e.g. version.dll or winmm.dll) first, then install this mod."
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
    if !src_file.is_file() && !src_file.is_dir() {
        return Err(AppError::NotFound(format!(
            "Mod file or folder not found: {}",
            src_file.display()
        )));
    }

    let profile = resolve_game_mod_profile(game);
    let ac = detect_anticheat_for_game(&game.name, game_root, exe_path);
    if ac.is_hard_blocked() && !profile_allows_offline_mods(profile.kind) {
        return Err(AppError::AntiCheatBlocked(ac.names.join(", ")));
    }
    if is_game_exe_running(exe_path) {
        return Err(AppError::GameRunning(game.exe_path.clone()));
    }

    let display_name = clean_display_name(src_file);
    let mod_slug = slugify(&display_name);
    let ts = now_ts_string();
    let mod_id = format!("{mod_slug}-{ts}");

    let staging_dir = data_dir.join("tmp").join(format!("mod_stage_{mod_id}"));
    let stage_res = if src_file.is_dir() {
        let src_norm = src_file.to_string_lossy().to_ascii_lowercase();
        let stage_norm = staging_dir.to_string_lossy().to_ascii_lowercase();
        if stage_norm.starts_with(&src_norm) {
            Err(AppError::Validation(
                "Cannot install a parent folder that contains EzzFrame's staging directory.".into(),
            ))
        } else {
            stage_source_directory(src_file, &staging_dir)
        }
    } else {
        stage_source_file(src_file, &staging_dir)
    };
    if let Err(e) = stage_res {
        let _ = std::fs::remove_dir_all(&staging_dir);
        return Err(e);
    }

    let db = load_db(Some(data_dir));
    let exe_dir = exe_path.parent().unwrap_or(game_root);
    let effective_root = unwrap_staging_root(&staging_dir, profile.kind);
    let plan = match plan_mod_routing(
        &effective_root,
        game_root,
        exe_dir,
        profile.kind,
        &profile.profile_id,
        &mod_slug,
        false,
        Some(data_dir),
        &db,
    ) {
        Ok(p) => p,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&staging_dir);
            return Err(e);
        }
    };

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

    match plan.detected_prereq_id.as_deref() {
        Some("sekiro-mod-engine") => ensure_sekiro_modengine_ini(exe_dir),
        Some("nioh-mod-enabler") => {
            let _ = std::fs::create_dir_all(exe_dir.join("Mods"));
        }
        Some("reframework") => {
            let _ = std::fs::create_dir_all(game_root.join("reframework").join("autorun"));
        }
        Some("fluffy-mod-manager") => {
            if let Some(fg) = db.fluffy_game_folder(&profile.profile_id) {
                let _ = std::fs::create_dir_all(
                    plan.target_dir.join("Games").join(fg).join("Mods"),
                );
            }
        }
        _ => {}
    }

    match profile.kind {
        ProfileKind::Bethesda(bg) => ensure_bethesda_archive_invalidation(bg),
        ProfileKind::UnrealEngine | ProfileKind::UnrealEngineOnline => {
            ensure_ue4ss_mods_txt(exe_dir, &installed_files);
        }
        _ => {}
    }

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

fn synthetic_prereq_from_db(
    db: &ModEngineDb,
    engine_id: &str,
    game_root: &Path,
    exe_dir: &Path,
    data_dir: Option<&Path>,
) -> Option<ModPrerequisiteStatus> {
    let meta = db.get_engine(engine_id)?;
    let launch_path = db.resolve_launch_path(engine_id, game_root, exe_dir, data_dir);
    let installed = (engine_id == "fluffy-mod-manager"
        && db.find_fluffy_install_dir(game_root, data_dir).is_some())
        || launch_path.is_some();
    Some(ModPrerequisiteStatus {
        id: meta.id.clone(),
        name: meta.name.clone(),
        description_ar: meta.use_case_ar.clone(),
        description_en: meta.use_case_en.clone(),
        installed,
        managed_by_frameshift: installed,
        auto_installable: false,
        official_url: meta.official_url.clone(),
        version: None,
        drop_hint_ar: Some(
            "حمّل الأداة من الرابط الرسمي واسحبها هنا ليتعرف عليها EzzFrame تلقائياً".into(),
        ),
        drop_hint_en: Some(
            "Download the tool from its official page and drop it here — EzzFrame will install it automatically".into(),
        ),
        use_case_ar: Some(meta.use_case_ar.clone()),
        use_case_en: Some(meta.use_case_en.clone()),
        source_kind: meta.source_kind.clone(),
        is_shared_tool: meta.is_shared_tool,
        launch_path: launch_path.map(|p| p.to_string_lossy().to_string()),
    })
}

/// Inspects a mod archive or folder before installation so the UI can detect
/// whether it is a Mod Engine itself or a game mod that needs specific
/// prerequisites (e.g., Fluffy Mod Manager vs REFramework on RE3, UE4SS vs .pak
/// on Unreal, ArchiveXL/CET on Cyberpunk, SKSE64 on Skyrim, etc.).
pub fn inspect_local_mod_for_game(
    game: &GameEntry,
    src_file: &Path,
    data_dir: &Path,
    installed_mods: &[InstalledGameMod],
) -> Result<ModArchiveInspection, AppError> {
    let game_root = Path::new(&game.root_dir);
    let exe_path = Path::new(&game.exe_path);
    let exe_dir = exe_path.parent().unwrap_or(game_root);

    if !src_file.is_file() && !src_file.is_dir() {
        return Err(AppError::NotFound(format!(
            "Mod file or folder not found: {}",
            src_file.display()
        )));
    }

    let db = load_db(Some(data_dir));
    let profile = resolve_game_mod_profile(game);
    let status = build_game_mod_status_with_data_dir(game, installed_mods, Some(data_dir));
    let display_name = clean_display_name(src_file);
    let file_path_str = src_file.to_string_lossy().to_string();

    // Quick check for blocked single-file extensions before staging
    if src_file.is_file() {
        let ext = src_file
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if ext == "oiv" {
            return Ok(ModArchiveInspection {
                file_path: file_path_str,
                display_name,
                detected_kind: "game_mod".into(),
                detected_engine_id: None,
                detected_engine_name: None,
                mod_format_label_ar: "حزمة OpenIV (.oiv)".into(),
                mod_format_label_en: "OpenIV Package (.oiv)".into(),
                required_prerequisites: Vec::new(),
                missing_prerequisites: Vec::new(),
                can_install_directly: false,
                warning_ar: Some(
                    "ملفات .oiv تعدل أرشيفات .rpf الداخلية مباشرة وتحتاج برنامج OpenIV لتثبيتها بأمان.".into(),
                ),
                warning_en: Some(
                    "OpenIV (.oiv) packages patch .rpf archives directly and must be installed using OpenIV.".into(),
                ),
            });
        }
        if matches!(ext.as_str(), "exe" | "msi" | "bat" | "cmd" | "ps1" | "vbs" | "scr") {
            let fname = src_file
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("");
            if ext == "exe" && is_single_file_standalone_tool_exe(fname) {
                if let Some(eng) = db.detect_single_exe_engine(fname) {
                    return Ok(ModArchiveInspection {
                        file_path: file_path_str,
                        display_name,
                        detected_kind: "mod_engine".into(),
                        detected_engine_id: Some(eng.id.clone()),
                        detected_engine_name: Some(eng.name.clone()),
                        mod_format_label_ar: format!("أداة / مشغّل مودات: {}", eng.name),
                        mod_format_label_en: format!("Mod Engine / Loader: {}", eng.name),
                        required_prerequisites: Vec::new(),
                        missing_prerequisites: Vec::new(),
                        can_install_directly: true,
                        warning_ar: None,
                        warning_en: None,
                    });
                }
            }
            if ext == "exe" {
                if let Some(eng) = db.detect_single_exe_engine(fname) {
                    return Ok(ModArchiveInspection {
                        file_path: file_path_str,
                        display_name,
                        detected_kind: "game_mod".into(),
                        detected_engine_id: Some(eng.id.clone()),
                        detected_engine_name: Some(eng.name.clone()),
                        mod_format_label_ar: format!("ملف تنفيذي لأداة {}", eng.name),
                        mod_format_label_en: format!("{} executable", eng.name),
                        required_prerequisites: Vec::new(),
                        missing_prerequisites: Vec::new(),
                        can_install_directly: false,
                        warning_ar: Some(format!(
                            "تم التعرف على {}! لكن هذه الأداة تحتاج ملفاتها المرافقة لتعمل. اسحب ملف الأرشيف المضغوط (.zip/.7z/.rar) كاملاً أو مجلد الأداة كاملاً بدلاً من {} وحده.",
                            eng.name, fname
                        )),
                        warning_en: Some(format!(
                            "{} detected! This tool requires its companion files to work. Please drop the full downloaded archive (.zip/.7z/.rar) or extracted folder instead of {} alone.",
                            eng.name, fname
                        )),
                    });
                }
            }
            return Ok(ModArchiveInspection {
                file_path: file_path_str,
                display_name,
                detected_kind: "game_mod".into(),
                detected_engine_id: None,
                detected_engine_name: None,
                mod_format_label_ar: "ملف تنفيذي غير مدعوم مباشرة".into(),
                mod_format_label_en: "Unsupported direct executable".into(),
                required_prerequisites: Vec::new(),
                missing_prerequisites: Vec::new(),
                can_install_directly: false,
                warning_ar: Some(
                    "لحمايتك، يمنع EzzFrame تثبيت ملفات .exe/.bat المباشرة. اسحب الأرشيف المضغوط (.zip/.7z/.rar) أو مجلد الأداة كاملاً.".into(),
                ),
                warning_en: Some(
                    "For your safety, direct .exe/.bat files are blocked. Drop the original archive (.zip/.7z/.rar) or extracted folder instead.".into(),
                ),
            });
        }
    }

    let ts = now_ts_string();
    let staging_dir = data_dir
        .join("tmp")
        .join(format!("mod_inspect_{}_{ts}", slugify(&display_name)));
    let stage_res = if src_file.is_dir() {
        stage_source_directory(src_file, &staging_dir)
    } else {
        stage_source_file(src_file, &staging_dir)
    };
    if let Err(e) = stage_res {
        let _ = std::fs::remove_dir_all(&staging_dir);
        return Err(e);
    }

    let effective_root = unwrap_staging_root(&staging_dir, profile.kind);
    let all_files = collect_staged_files(&effective_root);
    let _ = std::fs::remove_dir_all(&staging_dir);

    if all_files.is_empty() {
        return Ok(ModArchiveInspection {
            file_path: file_path_str,
            display_name,
            detected_kind: "game_mod".into(),
            detected_engine_id: None,
            detected_engine_name: None,
            mod_format_label_ar: "أرشيف فارغ".into(),
            mod_format_label_en: "Empty archive".into(),
            required_prerequisites: Vec::new(),
            missing_prerequisites: Vec::new(),
            can_install_directly: false,
            warning_ar: Some("الملف أو المجلد المختار لا يحتوي على ملفات مود صالحة.".into()),
            warning_en: Some("The selected archive or folder contains no installable files.".into()),
        });
    }

    if all_files.iter().any(|f| has_ext(f, "oiv")) {
        return Ok(ModArchiveInspection {
            file_path: file_path_str,
            display_name,
            detected_kind: "game_mod".into(),
            detected_engine_id: None,
            detected_engine_name: None,
            mod_format_label_ar: "حزمة OpenIV (.oiv)".into(),
            mod_format_label_en: "OpenIV Package (.oiv)".into(),
            required_prerequisites: Vec::new(),
            missing_prerequisites: Vec::new(),
            can_install_directly: false,
            warning_ar: Some(
                "هذا الأرشيف يحتوي على ملف .oiv يحتاج برنامج OpenIV لتثبيته بأمان.".into(),
            ),
            warning_en: Some(
                "This archive contains an OpenIV (.oiv) package that must be installed with OpenIV.".into(),
            ),
        });
    }

    let has_named = |target: &str| {
        all_files.iter().any(|f| {
            f.file_name()
                .and_then(|s| s.to_str())
                .map(|n| n.eq_ignore_ascii_case(target))
                .unwrap_or(false)
        })
    };

    // 1. Check if the dropped file IS a Mod Engine / Loader itself
    let detected_engine: Option<(String, String)> =
        if let Some(eng) = db.detect_dropped_engine(&all_files) {
            Some((eng.id.clone(), eng.name.clone()))
        } else if matches!(profile.kind, ProfileKind::ReEngine(_))
            && has_named("dinput8.dll")
            && find_dir_parent(&all_files, "natives").is_none()
        {
            Some(("reframework".into(), "REFramework".into()))
        } else if matches!(profile.kind, ProfileKind::SekiroModEngine)
            && has_named("dinput8.dll")
            && has_named("modengine.ini")
        {
            Some(("sekiro-mod-engine".into(), "Sekiro Mod Engine".into()))
        } else if matches!(profile.kind, ProfileKind::NiohModEnabler)
            && has_named("d3d11.dll")
            && has_named("d3dx.ini")
        {
            Some(("nioh-mod-enabler".into(), "Nioh Mod Enabler (3DMigoto)".into()))
        } else {
            None
        };

    if let Some((eng_id, eng_name)) = detected_engine {
        return Ok(ModArchiveInspection {
            file_path: file_path_str,
            display_name,
            detected_kind: "mod_engine".into(),
            detected_engine_id: Some(eng_id),
            detected_engine_name: Some(eng_name.clone()),
            mod_format_label_ar: format!("أداة / مشغّل مودات: {eng_name}"),
            mod_format_label_en: format!("Mod Engine / Loader: {eng_name}"),
            required_prerequisites: Vec::new(),
            missing_prerequisites: Vec::new(),
            can_install_directly: true,
            warning_ar: None,
            warning_en: None,
        });
    }

    // Check if archive only has unknown executables (would be blocked by install)
    let safe_files: Vec<PathBuf> = all_files
        .iter()
        .filter(|f| !is_dangerous_script_or_installer(f))
        .cloned()
        .collect();
    if safe_files.is_empty() {
        return Ok(ModArchiveInspection {
            file_path: file_path_str,
            display_name,
            detected_kind: "game_mod".into(),
            detected_engine_id: None,
            detected_engine_name: None,
            mod_format_label_ar: "مثبّت تنفيذي خارجي (.exe/.bat)".into(),
            mod_format_label_en: "External executable installer (.exe/.bat)".into(),
            required_prerequisites: Vec::new(),
            missing_prerequisites: Vec::new(),
            can_install_directly: false,
            warning_ar: Some(
                "هذا الأرشيف يحتوي فقط على ملفات تنفيذية غير معروفة ولا يحتوي ملفات مود قابلة للتثبيت. يمنع EzzFrame المثبّتات المجهولة لحمايتك.".into(),
            ),
            warning_en: Some(
                "This archive only contains unrecognized executable installers and no installable mod files. EzzFrame blocks untrusted installers for your safety.".into(),
            ),
        });
    }

    // 2. Analyze mod archive content signatures to determine exact format & required engines
    let has_modinfo = find_file_parent(&safe_files, "modinfo.ini").is_some();
    let has_natives = find_dir_parent(&safe_files, "natives").is_some();
    let has_reframework_dir = find_dir_parent(&safe_files, "reframework").is_some();
    let has_ue4ss_dir = find_dir_parent(&safe_files, "ue4ss").is_some();
    let has_bepinex_dir = find_dir_parent(&safe_files, "bepinex").is_some();
    let has_fomod = find_dir_parent(&safe_files, "fomod").is_some();
    let has_lua = safe_files.iter().any(|f| has_ext(f, "lua"));
    let has_main_lua = safe_files.iter().any(|f| {
        f.file_name()
            .and_then(|s| s.to_str())
            .map(|n| n.eq_ignore_ascii_case("main.lua"))
            .unwrap_or(false)
    });
    let has_pak = safe_files
        .iter()
        .any(|f| has_ext(f, "pak") || has_ext(f, "ucas") || has_ext(f, "utoc"));
    let has_asi = safe_files.iter().any(|f| has_ext(f, "asi"));
    let has_dll = safe_files.iter().any(|f| has_ext(f, "dll"));
    let has_cs_vb = safe_files
        .iter()
        .any(|f| has_ext(f, "cs") || has_ext(f, "vb"));
    let has_dcx = safe_files.iter().any(|f| has_ext(f, "dcx"));
    let has_fbmod = safe_files.iter().any(|f| has_ext(f, "fbmod"));
    let has_mgsv = safe_files.iter().any(|f| has_ext(f, "mgsv"));
    let has_tmod = safe_files.iter().any(|f| has_ext(f, "tmod"));
    let has_jar = safe_files.iter().any(|f| has_ext(f, "jar"));
    let has_xl = safe_files.iter().any(|f| has_ext(f, "xl"));
    let has_reds = safe_files.iter().any(|f| has_ext(f, "reds"));
    let has_yaml = safe_files
        .iter()
        .any(|f| has_ext(f, "yaml") || has_ext(f, "yml"));
    let has_insomniac = safe_files
        .iter()
        .any(|f| has_ext(f, "stage") || has_ext(f, "smpcmod") || has_ext(f, "suit"));

    let mut req_ids: Vec<&str> = Vec::new();
    let mut format_ar = String::from("أرشيف مود قياسي");
    let mut format_en = String::from("Standard mod archive");
    let mut warning_ar: Option<String> = None;
    let mut warning_en: Option<String> = None;

    match profile.kind {
        ProfileKind::ReEngine(_) => {
            if has_modinfo || has_natives {
                req_ids.push("fluffy-mod-manager");
                if has_reframework_dir || has_lua {
                    req_ids.push("reframework");
                    format_ar = "حزمة Fluffy + سكربت REFramework".into();
                    format_en = "Fluffy Mod Manager package + REFramework script".into();
                } else if has_modinfo {
                    format_ar = "حزمة مود بصيغة Fluffy Mod Manager (modinfo.ini)".into();
                    format_en = "Fluffy Mod Manager package (modinfo.ini)".into();
                } else {
                    format_ar = "مود ملفات RE Engine (natives/)".into();
                    format_en = "RE Engine asset mod (natives/)".into();
                }

                let fluffy_ready = db.find_fluffy_install_dir(game_root, Some(data_dir)).is_some();
                if fluffy_ready {
                    if let Some(fg) = db.fluffy_game_folder(&profile.profile_id) {
                        warning_ar = Some(format!(
                            "سيتم وضع المود تلقائياً داخل Fluffy Mod Manager (Games/{fg}/Mods) — بعد التثبيت اضغط «تشغيل الأداة» وفعّله من القائمة."
                        ));
                        warning_en = Some(format!(
                            "This mod will be placed inside Fluffy Mod Manager (Games/{fg}/Mods) — click Launch after install to toggle it on."
                        ));
                    }
                } else if has_natives {
                    warning_ar = Some(
                        "هذا المود مصمم لـ Fluffy Mod Manager. حمّل Fluffy من الرابط بالأسفل واسحبه هنا أولاً، أو اضغط «تثبيت على أي حال» لوضعه في natives/ (يحتاج تفعيل Loose File Loader في REFramework).".into(),
                    );
                    warning_en = Some(
                        "This mod is packaged for Fluffy Mod Manager. Download & drop Fluffy below first, or click Install Anyway to extract natives/ directly (requires REFramework Loose File Loader).".into(),
                    );
                }
            } else if has_reframework_dir || has_lua {
                req_ids.push("reframework");
                format_ar = "سكربت / إضافة REFramework (.lua)".into();
                format_en = "REFramework script / plugin (.lua)".into();
            } else if has_pak {
                req_ids.push("fluffy-mod-manager");
                format_ar = "حزمة RE Engine (.pak)".into();
                format_en = "RE Engine package (.pak)".into();
            }
        }
        ProfileKind::FluffyManaged(_) => {
            req_ids.push("fluffy-mod-manager");
            format_ar = if has_modinfo {
                "حزمة مود بصيغة Fluffy Mod Manager (modinfo.ini)".into()
            } else {
                "حزمة مود للعبة (Fluffy Mod Manager)".into()
            };
            format_en = if has_modinfo {
                "Fluffy Mod Manager package (modinfo.ini)".into()
            } else {
                "Game mod package (Fluffy Mod Manager)".into()
            };
        }
        ProfileKind::CapcomNativePc => {
            if has_modinfo {
                req_ids.push("fluffy-mod-manager");
                format_ar = "حزمة مود بصيغة Fluffy Mod Manager (modinfo.ini)".into();
                format_en = "Fluffy Mod Manager package (modinfo.ini)".into();
            } else {
                format_ar = "مود ملفات Capcom (nativePC/)".into();
                format_en = "Capcom asset mod (nativePC/)".into();
            }
        }
        ProfileKind::UnrealEngine | ProfileKind::UnrealEngineOnline => {
            if has_ue4ss_dir || has_main_lua {
                req_ids.push("ue4ss");
                format_ar = "مود سكربت Unreal Engine (UE4SS / Lua)".into();
                format_en = "Unreal Engine script mod (UE4SS / Lua)".into();
            } else if has_pak {
                format_ar = "حزمة Unreal Engine (.pak — يعمل مباشرة)".into();
                format_en = "Unreal Engine package (.pak — native)".into();
            }
        }
        ProfileKind::UnityBepInEx => {
            let any_unity_loader_ready = status.prerequisites.iter().any(|p| {
                p.installed
                    && matches!(
                        p.id.as_str(),
                        "bepinex5" | "bepinex6-il2cpp" | "melonloader" | "redloader"
                    )
            });
            if !any_unity_loader_ready {
                if find_dir_parent(&safe_files, "mods").is_some() && !has_bepinex_dir {
                    if status.prerequisites.iter().any(|p| p.id == "redloader") {
                        req_ids.push("redloader");
                    } else if status.prerequisites.iter().any(|p| p.id == "melonloader") {
                        req_ids.push("melonloader");
                    } else {
                        req_ids.push("bepinex5");
                    }
                } else {
                    req_ids.push("bepinex5");
                }
            }
            format_ar = "إضافة Unity (BepInEx / MelonLoader / RedLoader)".into();
            format_en = "Unity plugin mod (BepInEx / MelonLoader / RedLoader)".into();
        }
        ProfileKind::Cyberpunk2077 => {
            let mut tags: Vec<&str> = Vec::new();
            if find_dir_parent(&safe_files, "red4ext").is_some() {
                req_ids.push("red4ext");
                tags.push("RED4ext");
            }
            if find_dir_parent(&safe_files, "cyber_engine_tweaks").is_some() || has_lua {
                req_ids.push("cet");
                tags.push("CET");
            }
            if has_reds || find_dir_parent(&safe_files, "scripts").is_some() {
                req_ids.push("redscript");
                tags.push("redscript");
            }
            if has_xl {
                req_ids.push("red4ext");
                req_ids.push("archivexl");
                tags.push("ArchiveXL");
            }
            if has_yaml || find_dir_parent(&safe_files, "tweaks").is_some() {
                req_ids.push("red4ext");
                req_ids.push("tweakxl");
                tags.push("TweakXL");
            }
            if tags.is_empty() {
                format_ar = "مود أرشيف Cyberpunk 2077 (.archive)".into();
                format_en = "Cyberpunk 2077 archive mod (.archive)".into();
            } else {
                let joined = tags.join(" + ");
                format_ar = format!("مود Cyberpunk 2077 ({joined})");
                format_en = format!("Cyberpunk 2077 mod ({joined})");
            }
        }
        ProfileKind::Rdr2 => {
            let is_lml = find_dir_parent(&safe_files, "lml").is_some()
                || find_file_parent(&safe_files, "install.xml").is_some()
                || find_dir_parent(&safe_files, "stream").is_some();
            if is_lml {
                req_ids.push("ultimate-asi-loader");
                req_ids.push("lml-rdr2");
                format_ar = "حزمة Lenny's Mod Loader (LML)".into();
                format_en = "Lenny's Mod Loader package (LML)".into();
            }
            if has_asi {
                req_ids.push("ultimate-asi-loader");
                req_ids.push("scripthook-rdr2");
                if !is_lml {
                    format_ar = "مود سكربت RDR2 (.asi)".into();
                    format_en = "RDR2 script plugin (.asi)".into();
                }
            }
        }
        ProfileKind::Gta5 => {
            if has_cs_vb || find_dir_parent(&safe_files, "scripts").is_some() {
                req_ids.push("scripthook-v");
                req_ids.push("scripthookv-dotnet");
                format_ar = "مود سكربت GTA V (scripts/ .cs/.dll)".into();
                format_en = "GTA V ScriptHookVDotNet mod (scripts/)".into();
            } else if has_asi {
                req_ids.push("scripthook-v");
                format_ar = "إضافة GTA V (.asi)".into();
                format_en = "GTA V ASI plugin (.asi)".into();
            }
        }
        ProfileKind::Bethesda(bg) => {
            if find_dir_parent(&safe_files, "skse").is_some()
                && matches!(bg, BethesdaGame::SkyrimSe)
            {
                req_ids.push("skse64");
                if has_dll {
                    req_ids.push("address-library-skse");
                }
                format_ar = "مود SKSE64 (Skyrim SE)".into();
                format_en = "SKSE64 plugin mod (Skyrim SE)".into();
            } else if find_dir_parent(&safe_files, "f4se").is_some()
                && matches!(bg, BethesdaGame::Fallout4)
            {
                req_ids.push("f4se");
                if has_dll {
                    req_ids.push("address-library-f4se");
                }
                format_ar = "مود F4SE (Fallout 4)".into();
                format_en = "F4SE plugin mod (Fallout 4)".into();
            } else if find_dir_parent(&safe_files, "sfse").is_some()
                && matches!(bg, BethesdaGame::Starfield)
            {
                req_ids.push("sfse");
                if has_dll {
                    req_ids.push("address-library-sfse");
                }
                format_ar = "مود SFSE (Starfield)".into();
                format_en = "SFSE plugin mod (Starfield)".into();
            } else if find_dir_parent(&safe_files, "nvse").is_some()
                && matches!(bg, BethesdaGame::FalloutNv)
            {
                req_ids.push("xnvse");
                format_ar = "مود xNVSE (Fallout: New Vegas)".into();
                format_en = "xNVSE plugin mod (Fallout: New Vegas)".into();
            } else {
                format_ar = "مود ملفات Data/ (.esp / .esm / .ba2)".into();
                format_en = "Bethesda Data/ mod (.esp / .esm / .ba2)".into();
            }
        }
        ProfileKind::BaldursGate3 => {
            if find_dir_parent(&safe_files, "nativemods").is_some() || has_dll {
                req_ids.push("bg3-native-mod-loader");
                format_ar = "إضافة أصلية لـ Baldur's Gate 3 (NativeMods .dll)".into();
                format_en = "Baldur's Gate 3 native plugin (NativeMods .dll)".into();
            } else if has_pak {
                req_ids.push("bg3se");
                req_ids.push("bg3mm");
                format_ar = "حزمة Baldur's Gate 3 (.pak)".into();
                format_en = "Baldur's Gate 3 package (.pak)".into();
            }
        }
        ProfileKind::BannerlordModules => {
            if find_file_parent(&safe_files, "SubModule.xml").is_some() {
                req_ids.push("bannerlord-harmony");
                format_ar = "مود وحدة Bannerlord (SubModule.xml)".into();
                format_en = "Bannerlord module (SubModule.xml)".into();
            }
        }
        ProfileKind::ModsSubdir if profile.profile_id == "rimworld" => {
            if find_file_parent(&safe_files, "About.xml").is_some() {
                req_ids.push("rimworld-harmony");
                format_ar = "مود RimWorld (About/About.xml)".into();
                format_en = "RimWorld mod (About/About.xml)".into();
            }
        }
        ProfileKind::Sims4Documents => {
            if safe_files.iter().any(|f| has_ext(f, "ts4script")) {
                req_ids.push("sims4-xml-injector");
                format_ar = "مود سكربت The Sims 4 (.ts4script)".into();
                format_en = "The Sims 4 script mod (.ts4script)".into();
            } else {
                format_ar = "مود The Sims 4 (.package)".into();
                format_en = "The Sims 4 package mod (.package)".into();
            }
        }
        ProfileKind::CobraOvldata => {
            req_ids.push("cobra-acse");
            format_ar = "مود محرك Cobra (ovldata)".into();
            format_en = "Cobra Engine mod (ovldata)".into();
        }
        ProfileKind::FromSoftModEngine2(title) => {
            if matches!(title, FromSoftTitle::EldenRing) && has_dll && !has_dcx {
                req_ids.push("elden-mod-loader");
                format_ar = "إضافة Elden Ring (.dll)".into();
                format_en = "Elden Ring DLL plugin (.dll)".into();
            } else {
                req_ids.push("modengine2");
                format_ar = "مود ملفات FromSoftware (Mod Engine 2)".into();
                format_en = "FromSoftware asset mod (Mod Engine 2)".into();
            }
        }
        ProfileKind::SekiroModEngine => {
            req_ids.push("sekiro-mod-engine");
            format_ar = "مود Sekiro (mods/ .dcx)".into();
            format_en = "Sekiro mod (mods/ .dcx)".into();
        }
        ProfileKind::InsomniacOverstrike => {
            if has_insomniac {
                req_ids.push("overstrike");
                format_ar = "مود بدلة/شخصية Spider-Man (Overstrike)".into();
                format_en = "Spider-Man suit/asset mod (Overstrike)".into();
            }
        }
        ProfileKind::FrostyModManager => {
            if has_fbmod {
                req_ids.push("frosty-mm");
                format_ar = "حزمة Frostbite (.fbmod — Frosty)".into();
                format_en = "Frostbite package (.fbmod — Frosty)".into();
            }
        }
        ProfileKind::DragonEngineSrmm => {
            req_ids.push("srmm");
            format_ar = "مود Dragon Engine (SRMM)".into();
            format_en = "Dragon Engine mod (SRMM)".into();
        }
        ProfileKind::PersonaReloaded => {
            req_ids.push("reloaded-ii");
            format_ar = "مود Reloaded-II".into();
            format_en = "Reloaded-II mod package".into();
        }
        ProfileKind::HitmanSmf => {
            req_ids.push("hitman-smf");
            format_ar = "حزمة Simple Mod Framework (HITMAN)".into();
            format_en = "Simple Mod Framework pack (HITMAN)".into();
        }
        ProfileKind::MgsvSnakeBite => {
            if has_mgsv {
                req_ids.push("snakebite");
                format_ar = "حزمة SnakeBite (.mgsv)".into();
                format_en = "SnakeBite package (.mgsv)".into();
            }
        }
        ProfileKind::MassEffectTweaks => {
            req_ids.push("me3tweaks");
            format_ar = "حزمة ME3Tweaks".into();
            format_en = "ME3Tweaks mod package".into();
        }
        ProfileKind::StardewSmapi => {
            req_ids.push("smapi");
            format_ar = "مود Stardew Valley (SMAPI)".into();
            format_en = "Stardew Valley mod (SMAPI)".into();
        }
        ProfileKind::DoomEternal => {
            req_ids.push("eternal-mod-injector");
            format_ar = "مود DOOM Eternal (EternalModInjector)".into();
            format_en = "DOOM Eternal mod (EternalModInjector)".into();
        }
        ProfileKind::NiohModEnabler => {
            req_ids.push("nioh-mod-enabler");
            format_ar = "مود Nioh (3DMigoto)".into();
            format_en = "Nioh 3DMigoto mod".into();
        }
        ProfileKind::AlanWake2 => {
            req_ids.push("aw2-mod-loader");
            format_ar = "مود ملفات Alan Wake 2 (data/)".into();
            format_en = "Alan Wake 2 loose file mod (data/)".into();
        }
        ProfileKind::ControlNorthlight => {
            if find_dir_parent(&safe_files, "data_pc").is_some() {
                req_ids.push("control-loose-loader");
                format_ar = "مود ملفات Control (data_pc/)".into();
                format_en = "Control loose file mod (data_pc/)".into();
            } else if has_asi {
                req_ids.push("ultimate-asi-loader-x64");
                format_ar = "إضافة ASI (.asi)".into();
                format_en = "ASI plugin (.asi)".into();
            }
        }
        ProfileKind::BorderlandsWillow2 => {
            req_ids.push("willow2-sdk");
            format_ar = "مود Willow2 PythonSDK".into();
            format_en = "Willow2 PythonSDK mod".into();
        }
        ProfileKind::Hades1 => {
            req_ids.push("hades-modimporter");
            format_ar = "مود Hades (ModImporter)".into();
            format_en = "Hades mod (ModImporter)".into();
        }
        ProfileKind::Hades2 => {
            req_ids.push("hell2modding");
            format_ar = "مود Hades II (Hell2Modding)".into();
            format_en = "Hades II mod (Hell2Modding)".into();
        }
        ProfileKind::TerrariaTmod => {
            if has_tmod {
                req_ids.push("tmodloader");
                format_ar = "مود Terraria (.tmod)".into();
                format_en = "Terraria mod (.tmod)".into();
            }
        }
        ProfileKind::SlayTheSpire => {
            if has_jar {
                req_ids.push("modthespire");
                format_ar = "مود Slay the Spire (.jar)".into();
                format_en = "Slay the Spire mod (.jar)".into();
            }
        }
        ProfileKind::StarWarsOutlaws => {
            req_ids.push("swo-modloader");
        }
        ProfileKind::EnshroudedShroudForge => {
            req_ids.push("shroudforge");
        }
        ProfileKind::DarkSoulsRemasteredUxm => {
            req_ids.push("uxm-selective");
        }
        ProfileKind::MafiaToolkit => {
            req_ids.push("mafia-toolkit");
        }
        ProfileKind::DeusExModHook => {
            req_ids.push("dxhr-modhook");
        }
        ProfileKind::SleepingDogsModLoader => {
            req_ids.push("sleepingdogs-modloader");
        }
        ProfileKind::ShadowOfMordorLoader => {
            req_ids.push("som-dll-loader");
        }
        ProfileKind::RockstarAsi { x64 } => {
            if has_asi {
                req_ids.push(if x64 {
                    "ultimate-asi-loader-x64"
                } else {
                    "ultimate-asi-loader-x86"
                });
                format_ar = "إضافة ASI (.asi)".into();
                format_en = "ASI plugin (.asi)".into();
            }
        }
        ProfileKind::AsiLoaderX64 => {
            if has_asi {
                req_ids.push("ultimate-asi-loader-x64");
                format_ar = "إضافة ASI (.asi)".into();
                format_en = "ASI plugin (.asi)".into();
            }
        }
        _ => {
            // Universal signature fallback for ANY game (even Generic / custom games!)
            if has_modinfo {
                req_ids.push("fluffy-mod-manager");
                format_ar = "حزمة مود بصيغة Fluffy Mod Manager (modinfo.ini)".into();
                format_en = "Fluffy Mod Manager package (modinfo.ini)".into();
            } else if has_reframework_dir {
                req_ids.push("reframework");
                format_ar = "مود REFramework".into();
                format_en = "REFramework mod".into();
            } else if has_bepinex_dir {
                req_ids.push("bepinex5");
                format_ar = "مود BepInEx (Unity)".into();
                format_en = "BepInEx mod (Unity)".into();
            } else if has_ue4ss_dir {
                req_ids.push("ue4ss");
                format_ar = "مود UE4SS (Unreal Engine)".into();
                format_en = "UE4SS mod (Unreal Engine)".into();
            } else if has_fbmod {
                req_ids.push("frosty-mm");
                format_ar = "حزمة Frostbite (.fbmod)".into();
                format_en = "Frostbite mod (.fbmod)".into();
            }
        }
    }

    if has_fomod && warning_ar.is_none() {
        warning_ar = Some(
            "هذا الأرشيف يحتوي على معالج خيارات (FOMOD). سيثبّت EzzFrame الملفات الأساسية، لكن قد تحتاج لاختيار الخيارات يدوياً إذا كان المود متعدد الإصدارات.".into(),
        );
        warning_en = Some(
            "This archive contains a FOMOD installer folder. EzzFrame can extract its files, though multi-option FOMOD mods may require manual selection.".into(),
        );
    }

    // Deduplicate req_ids and resolve full ModPrerequisiteStatus entries
    let mut seen_ids = HashSet::new();
    let mut required_prerequisites = Vec::new();
    for id in req_ids {
        if !seen_ids.insert(id) {
            continue;
        }
        if let Some(existing) = status.prerequisites.iter().find(|p| p.id == id) {
            required_prerequisites.push(existing.clone());
        } else if let Some(synth) =
            synthetic_prereq_from_db(&db, id, game_root, exe_dir, Some(data_dir))
        {
            required_prerequisites.push(synth);
        }
    }

    let missing_prerequisites: Vec<ModPrerequisiteStatus> = required_prerequisites
        .iter()
        .filter(|p| !p.installed)
        .cloned()
        .collect();

    Ok(ModArchiveInspection {
        file_path: file_path_str,
        display_name,
        detected_kind: "game_mod".into(),
        detected_engine_id: None,
        detected_engine_name: None,
        mod_format_label_ar: format_ar,
        mod_format_label_en: format_en,
        required_prerequisites,
        missing_prerequisites,
        can_install_directly: true,
        warning_ar,
        warning_en,
    })
}

/// Safely launches an installed external mod manager/tool (.exe/.bat/.cmd)
/// after verifying it resides inside EzzFrame's tools directory or one of the
/// user's registered game directories.
pub fn launch_mod_tool(
    tool_path: &Path,
    data_dir: &Path,
    allowed_game_roots: &[PathBuf],
) -> Result<(), AppError> {
    if !tool_path.is_file() {
        return Err(AppError::NotFound(format!(
            "Mod tool executable not found: {}",
            tool_path.display()
        )));
    }
    let ext = tool_path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if !matches!(ext.as_str(), "exe" | "bat" | "cmd") {
        return Err(AppError::Validation(
            "Only verified .exe/.bat/.cmd mod tools can be launched.".into(),
        ));
    }

    let canonical_tool = std::fs::canonicalize(tool_path).unwrap_or_else(|_| tool_path.to_path_buf());
    let tools_root = data_dir.join("tools");
    let canonical_tools = std::fs::canonicalize(&tools_root).unwrap_or(tools_root);

    let mut allowed = canonical_tool.starts_with(&canonical_tools);
    if !allowed {
        for root in allowed_game_roots {
            let canon_root = std::fs::canonicalize(root).unwrap_or_else(|_| root.clone());
            if canonical_tool.starts_with(&canon_root) {
                allowed = true;
                break;
            }
        }
    }
    if !allowed {
        return Err(AppError::Validation(
            "Refused to launch an executable outside EzzFrame's tools or game directories.".into(),
        ));
    }

    let work_dir = tool_path.parent().unwrap_or(data_dir);
    if ext == "bat" || ext == "cmd" {
        let mut cmd = Command::new("cmd");
        cmd.args(["/C", "start", ""])
            .arg(tool_path)
            .current_dir(work_dir);
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd.spawn()?;
    } else {
        Command::new(tool_path).current_dir(work_dir).spawn()?;
    }
    Ok(())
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

    let body = crate::packages::fetch_github_latest_release_json(repo)?;
    let release: Release = serde_json::from_str(&body)?;
    if let Some(asset) = release.assets.iter().find(|a| matcher.matches(&a.name)) {
        return Ok((
            normalize_release_tag(&release.tag_name),
            asset.name.clone(),
            asset.browser_download_url.clone(),
        ));
    }

    // Fallback: search recent releases including prereleases (needed for BepInEx 6 IL2CPP, Nautilus, etc.)
    if let Ok(list_body) = crate::packages::fetch_github_releases_list_json(repo) {
        if let Ok(releases) = serde_json::from_str::<Vec<Release>>(&list_body) {
            for rel in releases {
                if let Some(asset) = rel.assets.iter().find(|a| matcher.matches(&a.name)) {
                    return Ok((
                        normalize_release_tag(&rel.tag_name),
                        asset.name.clone(),
                        asset.browser_download_url.clone(),
                    ));
                }
            }
        }
    }

    Err(AppError::Validation(format!(
        "No matching release ZIP found in {repo} ({})",
        release.tag_name
    )))
}

fn download_https_file(
    url: &str,
    dest: &Path,
    label: &str,
    on_progress: Option<&mut dyn FnMut(crate::models::DownloadProgressEvent)>,
) -> Result<(), AppError> {
    crate::http::download_file_with_progress(
        url,
        dest,
        "gameMod",
        label,
        None,
        3,
        on_progress,
    )
}

pub fn install_prerequisite_for_game(
    game: &GameEntry,
    prerequisite_id: &str,
    data_dir: &Path,
    active_frameshift_proxies: &[String],
) -> Result<InstalledGameMod, AppError> {
    install_prerequisite_for_game_with_progress(
        game,
        prerequisite_id,
        data_dir,
        active_frameshift_proxies,
        None,
    )
}

pub fn install_prerequisite_for_game_with_progress(
    game: &GameEntry,
    prerequisite_id: &str,
    data_dir: &Path,
    active_frameshift_proxies: &[String],
    on_progress: Option<&mut dyn FnMut(crate::models::DownloadProgressEvent)>,
) -> Result<InstalledGameMod, AppError> {
    let game_root = Path::new(&game.root_dir);
    let exe_path = Path::new(&game.exe_path);
    if !game_root.is_dir() {
        return Err(AppError::NotFound(format!(
            "Game folder not found: {}",
            game_root.display()
        )));
    }
    let profile = resolve_game_mod_profile(game);
    let ac = detect_anticheat_for_game(&game.name, game_root, exe_path);
    if ac.is_hard_blocked() && !profile_allows_offline_mods(profile.kind) {
        return Err(AppError::AntiCheatBlocked(ac.names.join(", ")));
    }
    if is_game_exe_running(exe_path) {
        return Err(AppError::GameRunning(game.exe_path.clone()));
    }

    let def = prereqs_for_profile(profile.kind, &profile.profile_id)
        .into_iter()
        .find(|d| d.id == prerequisite_id)
        .ok_or_else(|| {
            AppError::NotFound(format!(
                "Prerequisite '{prerequisite_id}' is not defined for this game"
            ))
        })?;

    let (repo, asset_match, extract_only_file, create_subdirs, install_target, unwrap_single_root) =
        match def.spec {
            PrereqDownloadSpec::GitHubZip {
                repo,
                asset_match,
                extract_only_file,
                create_subdirs,
                install_target,
                unwrap_single_root,
            } => (
                repo,
                asset_match,
                extract_only_file,
                create_subdirs,
                install_target,
                unwrap_single_root,
            ),
            PrereqDownloadSpec::ManualDrop => {
                return Err(AppError::Validation(format!(
                    "{} must be downloaded from its official site and dropped into EzzFrame.",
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
        download_https_file(&download_url, &cache_zip, def.name, on_progress)?;
    }

    let ts = now_ts_string();
    let mod_id = format!("prereq-{}-{ts}", def.id);
    let staging_dir = data_dir.join("tmp").join(format!("prereq_stage_{mod_id}"));
    let is_direct_exe = asset_name.to_ascii_lowercase().ends_with(".exe");
    let stage_res = if is_direct_exe {
        std::fs::create_dir_all(&staging_dir)
            .and_then(|_| std::fs::copy(&cache_zip, staging_dir.join(&asset_name)).map(|_| ()))
            .map_err(AppError::Io)
    } else {
        stage_source_file(&cache_zip, &staging_dir)
    };
    if let Err(e) = stage_res {
        let _ = std::fs::remove_dir_all(&staging_dir);
        return Err(e);
    }

    let effective_staging = if unwrap_single_root {
        unwrap_prereq_single_root(&staging_dir)
    } else {
        staging_dir.clone()
    };

    let exe_dir = exe_path.parent().unwrap_or(game_root);
    let target_base = resolve_install_target(install_target, game_root, exe_dir);

    let staged_files = collect_staged_files(&effective_staging);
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
                    src: effective_staging.join(rel),
                    dest: target_base.join(only_fname),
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
                src: effective_staging.join(rel),
                dest: target_base.join(rel),
            });
        }
    }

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
        let _ = std::fs::create_dir_all(target_base.join(subdir));
    }

    Ok(InstalledGameMod {
        mod_id,
        game_id: game.id.clone(),
        name: def.name.to_string(),
        source_filename: asset_name,
        route_label: "Core Framework".into(),
        target_dir: target_base.to_string_lossy().to_string(),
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

    // 3. Prune empty subfolders created by the mod without touching game_root or shared external bases
    let root_norm = game_root.to_string_lossy().to_ascii_lowercase();
    let target_path = Path::new(&entry.target_dir);
    let target_norm = target_path.to_string_lossy().to_ascii_lowercase();
    let shared_external_names = [
        "mods",
        "mod",
        "local",
        "data",
        "documents",
        "games",
        "larian studios",
        "paradox interactive",
        "electronic arts",
        "factorio",
    ];
    let target_is_mod_subdir = !entry.target_dir.trim().is_empty()
        && !target_norm.starts_with(&root_norm)
        && target_path
            .file_name()
            .and_then(|s| s.to_str())
            .map(|n| !shared_external_names.contains(&n.to_ascii_lowercase().as_str()))
            .unwrap_or(false);

    for file_str in &entry.installed_files {
        let mut cur = Path::new(file_str).parent().map(Path::to_path_buf);
        while let Some(dir) = cur {
            let dir_norm = dir.to_string_lossy().to_ascii_lowercase();
            let allowed = if dir_norm.starts_with(&root_norm) {
                dir_norm != root_norm
            } else if !target_norm.is_empty() && dir_norm.starts_with(&target_norm) {
                dir_norm != target_norm || target_is_mod_subdir
            } else {
                false
            };
            if !allowed {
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

        // Core RDR2 prerequisites installed above should now all show installed!
        let st = build_game_mod_status(&game, &[installed_sh.clone(), installed_lml.clone(), installed_mod.clone()]);
        for core_id in ["ultimate-asi-loader", "scripthook-rdr2", "lml-rdr2"] {
            assert!(
                st.prerequisites
                    .iter()
                    .find(|p| p.id == core_id)
                    .unwrap()
                    .installed,
                "Expected RDR2 core prereq '{core_id}' to be detected as installed"
            );
        }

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

        // Proxy DLL conflict with active EzzFrame proxy is blocked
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
    fn sekiro_mod_engine_setup_and_mod_routing() {
        let tmp = tempdir().unwrap();
        let data_dir = tmp.path().join("AppData");
        let sekiro_root = tmp.path().join("Sekiro");
        let sekiro = make_game("Sekiro: Shadows Die Twice", &sekiro_root, "sekiro_test.exe", Some("814380"));

        let st_before = build_game_mod_status(&sekiro, &[]);
        assert_eq!(st_before.prerequisites.len(), 1);
        assert_eq!(st_before.prerequisites[0].id, "sekiro-mod-engine");
        assert!(!st_before.prerequisites[0].installed);

        // 1. Drop Sekiro Mod Engine zip -> installs dinput8.dll + auto-patches modengine.ini + creates mods/
        let me_zip = tmp.path().join("SekiroModEngine-6-0-1-16.zip");
        write_zip(
            &me_zip,
            &[
                ("dinput8.dll", b"ME_DLL"),
                (
                    "modengine.ini",
                    b"[files]\r\nuseModOverrideDirectory=0\r\nmodOverrideDirectory=\"\\old\"\r\n",
                ),
            ],
        );
        let me_installed = install_local_mod_for_game(&sekiro, &me_zip, &data_dir, &[]).unwrap();
        assert_eq!(me_installed.prerequisite_id.as_deref(), Some("sekiro-mod-engine"));
        assert!(sekiro_root.join("dinput8.dll").is_file());
        assert!(sekiro_root.join("mods").is_dir());
        let ini_text = std::fs::read_to_string(sekiro_root.join("modengine.ini")).unwrap();
        assert!(ini_text.contains("useModOverrideDirectory=1"));
        assert!(ini_text.contains("modOverrideDirectory=\"\\mods\""));

        let st_after_me = build_game_mod_status(&sekiro, &[me_installed]);
        assert!(st_after_me.prerequisites[0].installed);

        // 2. Drop 2B Shinobi layout (mtd/ + parts/) -> lands inside mods/mtd/ and mods/parts/
        let mod_2b = tmp.path().join("2B Shinobi main file-1904-1-0-1716384773.zip");
        write_zip(
            &mod_2b,
            &[
                ("mtd/allmaterialbnd.mtdbnd.dcx", b"MTD"),
                ("parts/am_m_9000.partsbnd.dcx", b"PART_2B"),
            ],
        );
        let res_2b = install_local_mod_for_game(&sekiro, &mod_2b, &data_dir, &[]).unwrap();
        assert!(sekiro_root.join("mods/mtd/allmaterialbnd.mtdbnd.dcx").is_file());
        assert!(sekiro_root.join("mods/parts/am_m_9000.partsbnd.dcx").is_file());
        assert!(!sekiro_root.join("mtd").exists());
        assert_eq!(res_2b.route_label, "Sekiro (mods/)");

        // 3. Drop Edit Shinobi wrapped layout (edit_Shinobi/parts/*.partsbnd.dcx) -> preserves parts/ inside mods/
        let mod_edit = tmp.path().join("Edit Shinobi-3076-1.zip");
        write_zip(
            &mod_edit,
            &[("edit_Shinobi/parts/lg_m_9000.partsbnd.dcx", b"PART_EDIT")],
        );
        install_local_mod_for_game(&sekiro, &mod_edit, &data_dir, &[]).unwrap();
        assert!(sekiro_root.join("mods/parts/lg_m_9000.partsbnd.dcx").is_file());
        assert!(!sekiro_root.join("lg_m_9000.partsbnd.dcx").exists());

        // 4. Drop loose .partsbnd.dcx file -> auto-routed into mods/parts/
        let loose_dcx = tmp.path().join("wp_a_0300.partsbnd.dcx");
        std::fs::write(&loose_dcx, b"WEAPON").unwrap();
        install_local_mod_for_game(&sekiro, &loose_dcx, &data_dir, &[]).unwrap();
        assert!(sekiro_root.join("mods/parts/wp_a_0300.partsbnd.dcx").is_file());
    }

    #[test]
    fn fromsoft_me2_bethesda_and_specialized_profiles_route_correctly() {
        let tmp = tempdir().unwrap();
        let data_dir = tmp.path().join("AppData");

        // 1. Dark Souls III (nested Game/DarkSoulsIII.exe) routes parts/ + regulation.bin to Game/mod/
        let ds3_root = tmp.path().join("DARK SOULS III");
        let ds3_game_dir = ds3_root.join("Game");
        std::fs::create_dir_all(&ds3_game_dir).unwrap();
        let ds3_exe = ds3_game_dir.join("DarkSoulsIII.exe");
        std::fs::write(&ds3_exe, b"MZ").unwrap();
        let ds3 = GameEntry {
            id: "test-ds3".into(),
            name: "DARK SOULS III".into(),
            source: GameSource::Steam,
            root_dir: ds3_root.to_string_lossy().to_string(),
            exe_path: ds3_exe.to_string_lossy().to_string(),
            candidate_exes: vec![ds3_exe.to_string_lossy().to_string()],
            steam_app_id: Some("374320".into()),
            anticheat: AntiCheatStatus::default(),
        };
        let ds3_mod = tmp.path().join("CindersArmor.zip");
        write_zip(&ds3_mod, &[("parts/hd_m_1000.partsbnd.dcx", b"HELM")]);
        install_local_mod_for_game(&ds3, &ds3_mod, &data_dir, &[]).unwrap();
        assert!(ds3_game_dir.join("mod/parts/hd_m_1000.partsbnd.dcx").is_file());

        // Verify ModEngine2 single-root unwrapping helper
        let me2_stage = tmp.path().join("me2_stage");
        std::fs::create_dir_all(me2_stage.join("ModEngine-2.1.0.0-win64/modengine2")).unwrap();
        std::fs::write(
            me2_stage.join("ModEngine-2.1.0.0-win64/modengine2_launcher.exe"),
            b"MZ",
        )
        .unwrap();
        let unwrapped = unwrap_prereq_single_root(&me2_stage);
        assert!(unwrapped.join("modengine2_launcher.exe").is_file());

        // 2. Skyrim SE SKSE64 ManualDrop allows skse64_loader.exe and detects ready
        let skyrim_root = tmp.path().join("SkyrimSE");
        let skyrim = make_game("Skyrim Special Edition", &skyrim_root, "SkyrimSE.exe", Some("489830"));
        let skse_zip = tmp.path().join("skse64_2_02_06.zip");
        write_zip(
            &skse_zip,
            &[
                ("skse64_2_02_06/skse64_loader.exe", b"LOADER"),
                ("skse64_2_02_06/skse64_1_6_1170.dll", b"DLL"),
                ("skse64_2_02_06/Data/Scripts/Actor.pex", b"PEX"),
            ],
        );
        let skse_res = install_local_mod_for_game(&skyrim, &skse_zip, &data_dir, &[]).unwrap();
        assert_eq!(skse_res.prerequisite_id.as_deref(), Some("skse64"));
        assert!(skyrim_root.join("skse64_loader.exe").is_file());
        assert!(skyrim_root.join("Data/Scripts/Actor.pex").is_file());
        assert!(build_game_mod_status(&skyrim, &[]).prerequisites[0].installed);

        // 3. Bannerlord routes module folder with SubModule.xml into Modules/
        let bl_root = tmp.path().join("Bannerlord");
        let bl = make_game("Mount & Blade II: Bannerlord", &bl_root, "Bannerlord.exe", Some("261550"));
        let bl_mod = tmp.path().join("Harmony-2006.zip");
        write_zip(
            &bl_mod,
            &[("Bannerlord.Harmony/SubModule.xml", b"<Module/>")],
        );
        install_local_mod_for_game(&bl, &bl_mod, &data_dir, &[]).unwrap();
        assert!(bl_root.join("Modules/Bannerlord.Harmony/SubModule.xml").is_file());

        // 4. Ghost of Tsushima routes .psarc into cache_pc/psarc/
        let got_root = tmp.path().join("GoT");
        let got = make_game("Ghost of Tsushima", &got_root, "GhostOfTsushima.exe", Some("2215430"));
        let psarc_zip = tmp.path().join("BlackArmor.zip");
        write_zip(&psarc_zip, &[("black_armor.psarc", b"PSARC")]);
        install_local_mod_for_game(&got, &psarc_zip, &data_dir, &[]).unwrap();
        assert!(got_root.join("cache_pc/psarc/black_armor.psarc").is_file());

        // 5. No Man's Sky routes into GAMEDATA/MODS/
        let nms_root = tmp.path().join("NMS");
        let nms = make_game("No Man's Sky", &nms_root, "NMS.exe", Some("275850"));
        let nms_zip = tmp.path().join("FastActions.zip");
        write_zip(&nms_zip, &[("FastActions.pak", b"PAK")]);
        install_local_mod_for_game(&nms, &nms_zip, &data_dir, &[]).unwrap();
        assert!(nms_root.join("GAMEDATA/MODS/FastActions.pak").is_file());

        // 6. Dying Light 2 routes .pak into ph/source/
        let dl2_root = tmp.path().join("DL2");
        let dl2 = make_game("Dying Light 2 Stay Human", &dl2_root, "DyingLightGame_x64_rwdi.exe", Some("534380"));
        let dl2_zip = tmp.path().join("BetterParkour.zip");
        write_zip(&dl2_zip, &[("data3.pak", b"DL2PAK")]);
        install_local_mod_for_game(&dl2, &dl2_zip, &data_dir, &[]).unwrap();
        assert!(dl2_root.join("ph/source/data3.pak").is_file());

        // 7. NieR:Automata routes pl/ into data/pl/
        let nier_root = tmp.path().join("NieR");
        let nier = make_game("NieR:Automata", &nier_root, "NieRAutomata.exe", Some("524220"));
        let nier_zip = tmp.path().join("Custom2B.zip");
        write_zip(&nier_zip, &[("pl/pl0000.dtt", b"DTT")]);
        install_local_mod_for_game(&nier, &nier_zip, &data_dir, &[]).unwrap();
        assert!(nier_root.join("data/pl/pl0000.dtt").is_file());

        // 8. Hades II detects d3d12.dll in Ship/ and routes mods into Ship/ReturnOfModding/plugins/
        let h2_root = tmp.path().join("HadesII");
        let h2_ship = h2_root.join("Ship");
        std::fs::create_dir_all(&h2_ship).unwrap();
        let h2_exe = h2_ship.join("Hades2.exe");
        std::fs::write(&h2_exe, b"MZ").unwrap();
        let h2 = GameEntry {
            id: "test-h2".into(),
            name: "Hades II".into(),
            source: GameSource::Steam,
            root_dir: h2_root.to_string_lossy().to_string(),
            exe_path: h2_exe.to_string_lossy().to_string(),
            candidate_exes: vec![h2_exe.to_string_lossy().to_string()],
            steam_app_id: Some("1145350".into()),
            anticheat: AntiCheatStatus::default(),
        };
        assert!(!build_game_mod_status(&h2, &[]).prerequisites[0].installed);
        std::fs::write(h2_ship.join("d3d12.dll"), b"H2M").unwrap();
        assert!(build_game_mod_status(&h2, &[]).prerequisites[0].installed);
        let h2_mod = tmp.path().join("BoonMod.zip");
        write_zip(&h2_mod, &[("MyBoonMod/manifest.json", b"{}"), ("MyBoonMod/main.lua", b"")]);
        install_local_mod_for_game(&h2, &h2_mod, &data_dir, &[]).unwrap();
        assert!(h2_ship.join("ReturnOfModding/plugins/MyBoonMod/main.lua").is_file());

        // 9. Unreal Engine routes UE4SS Lua script mod into exe_dir/ue4ss/Mods/
        let ue_root = tmp.path().join("SilentHill2");
        let ue_bin = ue_root.join("SHProto/Binaries/Win64");
        std::fs::create_dir_all(&ue_bin).unwrap();
        std::fs::create_dir_all(ue_root.join("SHProto/Content/Paks")).unwrap();
        let ue_exe = ue_bin.join("SHProto-Win64-Shipping.exe");
        std::fs::write(&ue_exe, b"MZ").unwrap();
        let sh2 = GameEntry {
            id: "test-sh2".into(),
            name: "SILENT HILL 2".into(),
            source: GameSource::Steam,
            root_dir: ue_root.to_string_lossy().to_string(),
            exe_path: ue_exe.to_string_lossy().to_string(),
            candidate_exes: vec![ue_exe.to_string_lossy().to_string()],
            steam_app_id: Some("2124490".into()),
            anticheat: AntiCheatStatus::default(),
        };
        let lua_zip = tmp.path().join("FreeCamMod.zip");
        write_zip(&lua_zip, &[("Scripts/main.lua", b"print('hi')")]);
        install_local_mod_for_game(&sh2, &lua_zip, &data_dir, &[]).unwrap();
        assert!(ue_bin.join("ue4ss/Mods/freecammod/Scripts/main.lua").is_file());
    }

    #[test]
    fn github_asset_matchers_cover_verified_release_filenames() {
        assert!(AssetMatcher::PrefixAndNotContains("ModEngine-", "pdb").matches("ModEngine-2.1.0.0-win64.zip"));
        assert!(AssetMatcher::ExactOrFallback("EldenModLoader.zip", "EldenModLoader.zip").matches("EldenModLoader.zip"));
        assert!(AssetMatcher::PrefixAndNotContains("BG3SE-Updater-", "pdb").matches("BG3SE-Updater-20261012.zip"));
        assert!(AssetMatcher::PrefixAndNotContains("ScriptExtender-Updater-", "pdb").matches("ScriptExtender-Updater-v5.zip"));
        assert!(AssetMatcher::PrefixAndNotContains("nvse_", "pdb").matches("nvse_6_4_9.7z"));
        assert!(AssetMatcher::PrefixAndNotContains("UE4SS_v", "zDEV").matches("UE4SS_v4.0.0.zip"));
        assert!(!AssetMatcher::PrefixAndNotContains("UE4SS_v", "zDEV").matches("zDEV-UE4SS_v4.0.0.zip"));
        assert!(AssetMatcher::PrefixAndNotContains("ShinRyuModManager-Windows-", "Slim").matches("ShinRyuModManager-Windows-5.1.1.zip"));
        assert!(!AssetMatcher::PrefixAndNotContains("ShinRyuModManager-Windows-", "Slim").matches("ShinRyuModManager-Windows-Slim-5.1.1.zip"));
        assert!(AssetMatcher::PrefixAndNotContains("Overstrike_", "pdb").matches("Overstrike_v1.9.1.zip"));
        assert!(AssetMatcher::ExactOrFallback("d3d12.dll", "d3d12.dll").matches("d3d12.dll"));
        assert!(AssetMatcher::ExactOrFallback("willow2-sdk.zip", "willow2-sdk.zip").matches("willow2-sdk.zip"));
        assert!(AssetMatcher::ExactOrFallback("mod-loader.zip", "mod-loader.zip").matches("mod-loader.zip"));
        assert!(AssetMatcher::ExactOrFallback("ModTheSpire.zip", "ModTheSpire.zip").matches("ModTheSpire.zip"));
        assert!(AssetMatcher::PrefixAndNotContains("re4_tweaks", "pdb").matches("re4_tweaks1.9.1.zip"));
        assert!(AssetMatcher::ExactOrFallback("Release.zip", "Release.zip").matches("Release.zip"));
        assert!(AssetMatcher::ExactOrFallback("FrostyModManager.zip", "FrostyModManager.zip").matches("FrostyModManager.zip"));
        assert!(AssetMatcher::ExactOrFallback("version.dll", "version.dll").matches("version.dll"));
        assert!(AssetMatcher::PrefixAndNotContains("shroudforge-", "sha256").matches("shroudforge-1.8.5-49872768295.zip"));
        assert!(AssetMatcher::PrefixAndNotContains("UXM.Selective.Unpack.", ".7z").matches("UXM.Selective.Unpack.2.4.2.0.zip"));
        assert!(AssetMatcher::PrefixAndNotContains("MafiaToolkit-", "pdb").matches("MafiaToolkit-2.36-win-x64.zip"));
        assert!(AssetMatcher::PrefixAndNotContains("dxhrdc_modhook_", "pdb").matches("dxhrdc_modhook_1.1.0.0.zip"));
        assert!(AssetMatcher::PrefixAndNotContains("Codeware-", "pdb").matches("Codeware-1.23.1.zip"));
        assert!(!AssetMatcher::PrefixAndNotContains("Codeware-", "pdb").matches("Codeware-1.23.1-pdb.zip"));
        assert!(AssetMatcher::PrefixAndNotContains("mod_settings_", "pdb").matches("mod_settings_v0.2.39.zip"));
        assert!(AssetMatcher::PrefixAndNotContains("input_loader_", "pdb").matches("input_loader_v0.2.7.zip"));
        assert!(AssetMatcher::PrefixAndNotContains("JohnnyGuitarNVSE-", "pdb").matches("JohnnyGuitarNVSE-5.28.zip"));
        assert!(AssetMatcher::PrefixAndNotContains("v", "Setup").matches("v1.12.9.zip"));
        assert!(!AssetMatcher::PrefixAndNotContains("v", "Setup").matches("Setup_v1.12.9.exe"));
        assert!(AssetMatcher::ExactOrFallback("BG3ModManager_Latest.zip", "BG3ModManager_Latest.zip").matches("BG3ModManager_Latest.zip"));
        assert!(AssetMatcher::ExactOrFallback("LemonUI.zip", "LemonUI.zip").matches("LemonUI.zip"));
        assert!(AssetMatcher::PrefixAndNotContains("BepInEx-Unity.IL2CPP-win-x64-", "pdb").matches("BepInEx-Unity.IL2CPP-win-x64-6.0.0-pre.2.zip"));
        assert!(AssetMatcher::ExactOrFallback("MelonLoader.x64.zip", "MelonLoader.x64.zip").matches("MelonLoader.x64.zip"));
        assert!(AssetMatcher::PrefixAndNotContains("Nautilus_SN.STABLE_", "pdb").matches("Nautilus_SN.STABLE_1.0.0.57.zip"));
        assert!(AssetMatcher::ExactOrFallback("Jotunn.dll", "Jotunn.dll").matches("Jotunn.dll"));
        assert!(AssetMatcher::ExactOrFallback("Lumafly-Windows.zip", "Lumafly-Windows.zip").matches("Lumafly-Windows.zip"));
        assert!(AssetMatcher::PrefixAndNotContains("p5rpc.modloader", "Metadata").matches("p5rpc.modloader2.9.5.7z"));
        assert!(AssetMatcher::PrefixAndNotContains("P5R.CostumeFramework", "Metadata").matches("P5R.CostumeFramework1.1.0.7z"));
        assert!(AssetMatcher::ExactOrFallback("Bannerlord.Harmony.7z", "Bannerlord.Harmony.7z").matches("Bannerlord.Harmony.7z"));
        assert!(AssetMatcher::ExactOrFallback("Bannerlord.ButterLib.7z", "Bannerlord.ButterLib.7z").matches("Bannerlord.ButterLib.7z"));
        assert!(AssetMatcher::ExactOrFallback("Bannerlord.UIExtenderEx.7z", "Bannerlord.UIExtenderEx.7z").matches("Bannerlord.UIExtenderEx.7z"));
        assert!(AssetMatcher::ExactOrFallback("Bannerlord.MBOptionScreen.7z", "Bannerlord.MBOptionScreen.7z").matches("Bannerlord.MBOptionScreen.7z"));
        assert!(AssetMatcher::ExactOrFallback("HarmonyMod.zip", "HarmonyMod.zip").matches("HarmonyMod.zip"));
        assert!(AssetMatcher::PrefixAndNotContains("HugsLib_", "pdb").matches("HugsLib_12.0.0.zip"));
        assert!(AssetMatcher::PrefixAndNotContains("Chairloader-", "pdb").matches("Chairloader-1.3.4.zip"));
        assert!(AssetMatcher::PrefixAndNotContains("XCOM2_AlternativeModLauncher_", "pdb").matches("XCOM2_AlternativeModLauncher_1.6.0.zip"));
        assert!(AssetMatcher::ExactOrFallback("win-x64.zip", "win-x64.zip").matches("win-x64.zip"));
        assert!(AssetMatcher::ContainsAndEndsWith("FULL", ".7z").matches("UPDATE.-.5.6.2.0.FULL.7z"));
        assert!(AssetMatcher::ContainsAndEndsWith("windows-msvc", ".zip").matches("rpfm-v5.3.4-x86_64-pc-windows-msvc.zip"));
    }

    #[test]
    fn remaining_profiles_route_correctly() {
        let tmp = tempdir().unwrap();
        let data_dir = tmp.path().join("AppData");

        // Slay the Spire -> ModTheSpire mods/ for .jar
        let sts_root = tmp.path().join("SlayTheSpire");
        let sts = make_game("Slay the Spire", &sts_root, "SlayTheSpire.exe", Some("646570"));
        let jar_file = tmp.path().join("BaseMod.jar");
        std::fs::write(&jar_file, b"PK").unwrap();
        install_local_mod_for_game(&sts, &jar_file, &data_dir, &[]).unwrap();
        assert!(sts_root.join("mods/BaseMod.jar").is_file());

        // Arkham Knight -> numbered skin folder into DLC/
        let ak_root = tmp.path().join("ArkhamKnight");
        let ak = make_game("Batman: Arkham Knight", &ak_root, "BatmanAK.exe", Some("208650"));
        let ak_zip = tmp.path().join("BattinsonSuit.zip");
        write_zip(&ak_zip, &[("405332/Content/BmGame/CookedPCConsole/suit.upk", b"UPK")]);
        install_local_mod_for_game(&ak, &ak_zip, &data_dir, &[]).unwrap();
        assert!(ak_root.join("DLC/405332/Content/BmGame/CookedPCConsole/suit.upk").is_file());

        // Far Cry 3 -> patch.dat / patch.fat into data_win32/
        let fc3_root = tmp.path().join("FarCry3");
        let fc3 = make_game("Far Cry 3", &fc3_root, "farcry3.exe", Some("220240"));
        let fc3_zip = tmp.path().join("ZiggysMod.zip");
        write_zip(&fc3_zip, &[("patch.dat", b"DAT"), ("patch.fat", b"FAT")]);
        install_local_mod_for_game(&fc3, &fc3_zip, &data_dir, &[]).unwrap();
        assert!(fc3_root.join("data_win32/patch.dat").is_file());
        assert!(fc3_root.join("data_win32/patch.fat").is_file());

        // Watch Dogs -> data_win64/
        let wd_root = tmp.path().join("WatchDogs");
        let wd = make_game("Watch Dogs", &wd_root, "watch_dogs.exe", Some("243470"));
        let wd_zip = tmp.path().join("LivingCity.zip");
        write_zip(&wd_zip, &[("patch.dat", b"WD")]);
        install_local_mod_for_game(&wd, &wd_zip, &data_dir, &[]).unwrap();
        assert!(wd_root.join("data_win64/patch.dat").is_file());

        // Prey -> GameSDK/Precache/
        let prey_root = tmp.path().join("Prey");
        let prey = make_game("Prey", &prey_root, "Prey.exe", Some("480490"));
        let prey_zip = tmp.path().join("RealLights.zip");
        write_zip(&prey_zip, &[("patch_lights.pak", b"PAK")]);
        install_local_mod_for_game(&prey, &prey_zip, &data_dir, &[]).unwrap();
        assert!(prey_root.join("GameSDK/Precache/patch_lights.pak").is_file());

        // RE5 -> nativePC/
        let re5_root = tmp.path().join("RE5");
        let re5 = make_game("Resident Evil 5", &re5_root, "re5dx9.exe", Some("21690"));
        let re5_zip = tmp.path().join("ChrisSkin.zip");
        write_zip(&re5_zip, &[("arc/DX9/pl00.arc", b"ARC")]);
        install_local_mod_for_game(&re5, &re5_zip, &data_dir, &[]).unwrap();
        assert!(re5_root.join("nativePC/arc/DX9/pl00.arc").is_file());

        // Dead Space -> FrostyModManager/Mods/
        let ds_root = tmp.path().join("DeadSpace");
        let ds = make_game("Dead Space", &ds_root, "Dead Space.exe", Some("1693980"));
        let fbmod = tmp.path().join("ClassicSuit.fbmod");
        std::fs::write(&fbmod, b"FB").unwrap();
        install_local_mod_for_game(&ds, &fbmod, &data_dir, &[]).unwrap();
        assert!(ds_root.join("FrostyModManager/Mods/ClassicSuit.fbmod").is_file());
    }

    #[test]
    fn supports_extracted_folder_drop_offline_anticheat_mods_and_external_uninstall_pruning() {
        let tmp = tempdir().unwrap();
        let data_dir = tmp.path().join("AppData");

        // 1. Dropping an already-extracted mod folder onto Sekiro routes cleanly into mods/parts/
        let sekiro_root = tmp.path().join("Sekiro");
        let sekiro = make_game("Sekiro: Shadows Die Twice", &sekiro_root, "sekiro_test.exe", Some("814380"));
        let extracted_mod_dir = tmp.path().join("edit_Shinobi");
        std::fs::create_dir_all(extracted_mod_dir.join("parts")).unwrap();
        std::fs::write(
            extracted_mod_dir.join("parts/am_m_9000.partsbnd.dcx"),
            b"EXTRACTED",
        )
        .unwrap();
        let res_dir = install_local_mod_for_game(&sekiro, &extracted_mod_dir, &data_dir, &[]).unwrap();
        assert_eq!(res_dir.name, "edit Shinobi");
        assert!(sekiro_root.join("mods/parts/am_m_9000.partsbnd.dcx").is_file());

        // Also dropping a folder named directly `parts` preserves `parts/`
        let direct_parts = tmp.path().join("parts");
        std::fs::create_dir_all(&direct_parts).unwrap();
        std::fs::write(direct_parts.join("am_m_9010.partsbnd.dcx"), b"DIRECT").unwrap();
        install_local_mod_for_game(&sekiro, &direct_parts, &data_dir, &[]).unwrap();
        assert!(sekiro_root.join("mods/parts/am_m_9010.partsbnd.dcx").is_file());

        // 2. Elden Ring allows offline mods (Mod Engine 2) while Apex Legends remains blocked
        let er_root = tmp.path().join("ELDEN RING");
        let er_game_dir = er_root.join("Game");
        std::fs::create_dir_all(&er_game_dir).unwrap();
        let er_exe = er_game_dir.join("eldenring.exe");
        std::fs::write(&er_exe, b"MZ").unwrap();
        let er = GameEntry {
            id: "test-er".into(),
            name: "ELDEN RING".into(),
            source: GameSource::Steam,
            root_dir: er_root.to_string_lossy().to_string(),
            exe_path: er_exe.to_string_lossy().to_string(),
            candidate_exes: vec![er_exe.to_string_lossy().to_string()],
            steam_app_id: Some("1245620".into()),
            anticheat: AntiCheatStatus::default(),
        };
        let er_status = build_game_mod_status(&er, &[]);
        assert!(er_status.allows_offline_mods);
        let er_zip = tmp.path().join("CoolArmor.zip");
        write_zip(&er_zip, &[("parts/bd_m_1000.partsbnd.dcx", b"ER")]);
        install_local_mod_for_game(&er, &er_zip, &data_dir, &[]).unwrap();
        assert!(er_game_dir.join("mod/parts/bd_m_1000.partsbnd.dcx").is_file());

        let apex_root = tmp.path().join("Apex Legends");
        let apex = make_game("Apex Legends", &apex_root, "r5apex.exe", Some("1172470"));
        assert!(!build_game_mod_status(&apex, &[]).allows_offline_mods);
        let apex_err = install_local_mod_for_game(&apex, &er_zip, &data_dir, &[]);
        assert!(matches!(apex_err, Err(AppError::AntiCheatBlocked(_))));

        // 3. External folder uninstall prunes the empty mod subdir while keeping parent Mods/ intact
        let ext_mods_base = tmp.path().join("ExternalDocs/Paradox/CK3/mod");
        let ext_mod_dir = ext_mods_base.join("my-cool-mod");
        let ext_file = ext_mod_dir.join("common/traits.txt");
        std::fs::create_dir_all(ext_file.parent().unwrap()).unwrap();
        std::fs::write(&ext_file, b"TRAIT").unwrap();
        let fake_entry = InstalledGameMod {
            mod_id: "my-cool-mod-1".into(),
            game_id: "ck3".into(),
            name: "My Cool Mod".into(),
            source_filename: "my-cool-mod.zip".into(),
            route_label: "Paradox (mod/my-cool-mod/)".into(),
            target_dir: ext_mod_dir.to_string_lossy().to_string(),
            installed_at: "1".into(),
            is_prerequisite: false,
            prerequisite_id: None,
            version: None,
            installed_files: vec![ext_file.to_string_lossy().to_string()],
            backups: Vec::new(),
        };
        uninstall_game_mod_entry(
            &fake_entry,
            &tmp.path().join("CK3"),
            &tmp.path().join("CK3/ck3.exe"),
            &[],
        )
        .unwrap();
        assert!(!ext_file.exists());
        assert!(!ext_mod_dir.exists());
        assert!(ext_mods_base.is_dir());
    }

    #[test]
    fn builds_full_mod_catalog_with_valid_metadata() {
        let catalog = build_mod_catalog_games();
        let db = crate::mod_engines_db::embedded_db();
        assert_eq!(catalog.len(), CURATED_GAMES.len());
        assert!(catalog.len() >= 200);
        let mut seen = HashSet::new();
        for g in &catalog {
            assert!(seen.insert(g.profile_id.clone()), "Duplicate profile_id: {}", g.profile_id);
            assert!(!g.name.trim().is_empty());
            assert!(g.nexus_url.starts_with("https://www.nexusmods.com/"));
            assert!(!g.engine_label.is_empty());
            for p in &g.prerequisites {
                assert!(
                    db.get_engine(&p.id).is_some(),
                    "Prerequisite '{}' on '{}' is missing from mod_engines_db.json",
                    p.id,
                    g.profile_id
                );
            }
        }
        let by_id = |id: &str| catalog.iter().find(|g| g.profile_id == id).unwrap();

        assert_eq!(by_id("rdr2").prerequisites.len(), 5);
        assert_eq!(by_id("gta5").prerequisites.len(), 6);
        assert_eq!(by_id("cyberpunk2077").prerequisites.len(), 9);
        assert_eq!(by_id("sekiro").prerequisites.len(), 1);
        assert_eq!(by_id("eldenring").prerequisites.len(), 2);
        assert!(by_id("eldenring").prerequisites.iter().all(|p| p.auto_installable));
        assert_eq!(by_id("darksouls3").prerequisites.len(), 1);
        assert!(by_id("darksouls3").prerequisites[0].auto_installable);
        assert_eq!(by_id("armoredcore6").prerequisites.len(), 1);
        assert!(by_id("armoredcore6").prerequisites[0].auto_installable);
        assert_eq!(by_id("bg3").prerequisites.len(), 5);
        assert!(by_id("bg3").prerequisites[0].auto_installable);
        assert!(by_id("bg3").prerequisites[1].auto_installable);
        assert!(by_id("divinityos2").prerequisites[0].auto_installable);
        assert_eq!(by_id("falloutnv").prerequisites.len(), 4);
        assert!(by_id("falloutnv").prerequisites[0].auto_installable);
        assert!(by_id("falloutnv").prerequisites[1].auto_installable);
        assert_eq!(by_id("skyrimse").prerequisites.len(), 3);
        assert_eq!(by_id("skyrimse").prerequisites[0].id, "skse64");
        assert_eq!(by_id("skyrimse").prerequisites[1].id, "address-library-skse");
        assert_eq!(by_id("fallout4").prerequisites.len(), 3);
        assert_eq!(by_id("fallout4").prerequisites[0].id, "f4se");
        assert_eq!(by_id("starfield").prerequisites.len(), 2);
        assert_eq!(by_id("starfield").prerequisites[0].id, "sfse");
        assert_eq!(by_id("fallout76").prerequisites.len(), 1);
        assert!(by_id("fallout76").prerequisites[0].auto_installable);
        assert_eq!(by_id("bannerlord").prerequisites.len(), 4);
        assert!(by_id("bannerlord").prerequisites.iter().all(|p| p.auto_installable));
        assert_eq!(by_id("rimworld").prerequisites.len(), 2);
        assert!(by_id("rimworld").prerequisites.iter().all(|p| p.auto_installable));
        assert_eq!(by_id("witcher3").prerequisites[0].id, "witcher3-script-merger");
        assert_eq!(by_id("sims4").prerequisites[0].id, "sims4-xml-injector");
        assert_eq!(by_id("planetzoo").prerequisites[0].id, "cobra-acse");
        assert_eq!(by_id("jwe2").prerequisites[0].id, "cobra-acse");
        assert!(by_id("jwe2").prerequisites[0].official_url.contains("jurassicworldevolution2"));
        assert_eq!(by_id("nierautomata").prerequisites[0].id, "special-k");
        assert_eq!(by_id("prey").prerequisites[0].id, "prey-chairloader");
        assert!(by_id("prey").prerequisites[0].auto_installable);
        assert_eq!(by_id("xcom2").prerequisites[0].id, "xcom2-aml");
        assert!(by_id("xcom2").prerequisites[0].auto_installable);
        assert_eq!(by_id("ck3").prerequisites[0].id, "irony-mod-manager");
        assert!(by_id("ck3").prerequisites[0].auto_installable);
        assert_eq!(by_id("nomanssky").prerequisites[0].id, "nms-amumss");
        assert!(by_id("nomanssky").prerequisites[0].auto_installable);
        assert_eq!(by_id("totalwarthreekingdoms").prerequisites[0].id, "totalwar-rpfm");
        assert!(by_id("totalwarthreekingdoms").prerequisites[0].auto_installable);
        assert_eq!(by_id("persona3reload").prerequisites.len(), 2);
        assert_eq!(by_id("persona3reload").prerequisites[1].id, "reloaded-ii");
        assert_eq!(by_id("persona5royal").prerequisites.len(), 3);
        assert_eq!(by_id("tlou1").prerequisites.len(), 2);
        assert_eq!(by_id("tlou1").prerequisites[1].id, "ndmodloader");
        assert!(by_id("subnautica").prerequisites.iter().any(|p| p.id == "subnautica-nautilus"));
        assert!(by_id("valheim").prerequisites.iter().any(|p| p.id == "valheim-jotunn"));
        assert!(by_id("hollowknight").prerequisites.iter().any(|p| p.id == "hollowknight-lumafly"));
        assert!(by_id("thelongdark").prerequisites.iter().any(|p| p.id == "melonloader"));
        assert!(by_id("schedule1").prerequisites.iter().any(|p| p.id == "melonloader"));
        assert!(by_id("yakuza0").prerequisites[0].auto_installable);
        assert!(by_id("spidermanremastered").prerequisites[0].auto_installable);
        assert!(by_id("alanwake2").prerequisites[0].auto_installable);
        assert_eq!(by_id("control").prerequisites.len(), 2);
        assert!(by_id("borderlands2").prerequisites[0].auto_installable);
        assert!(by_id("hades").prerequisites[0].auto_installable);
        assert!(by_id("hades2").prerequisites[0].auto_installable);
        assert!(by_id("silenthill2").prerequisites[0].auto_installable);
        assert!(by_id("thebloodofdawnwalker").prerequisites[0].auto_installable);
        assert_eq!(
            by_id("thebloodofdawnwalker").nexus_url,
            "https://www.nexusmods.com/thebloodofdawnwalker/mods/"
        );
        assert!(by_id("cuphead").prerequisites[0].auto_installable);
        assert!(by_id("oriwillowisps").prerequisites[0].auto_installable);
        assert!(by_id("rdr1").prerequisites[0].auto_installable);
        assert!(by_id("gta4").prerequisites[0].auto_installable);
        assert!(by_id("gta4").prerequisites.iter().any(|p| p.id == "gta4-fusionfix" && p.auto_installable));
        assert!(by_id("gtasa").prerequisites.iter().any(|p| p.id == "gtasa-cleo5" && p.auto_installable));
        assert!(by_id("gtasa").prerequisites.iter().any(|p| p.id == "gta-modloader" && p.auto_installable));
        assert_eq!(by_id("slaythespire").prerequisites.len(), 3);
        assert!(by_id("slaythespire").prerequisites.iter().all(|p| p.auto_installable));
        assert!(by_id("sonsoftheforest").prerequisites.iter().any(|p| p.id == "redloader" && p.auto_installable));
        assert!(by_id("palworld").prerequisites.iter().any(|p| p.id == "palworld-palschema" && p.auto_installable));
        assert!(by_id("satisfactory").prerequisites.iter().any(|p| p.id == "satisfactory-smm"));
        assert!(by_id("oblivionremastered").prerequisites.iter().any(|p| p.id == "obse64"));
        assert!(by_id("re4_2005").prerequisites[0].auto_installable);
        assert!(by_id("hitmanwoa").prerequisites[0].auto_installable);
        assert!(by_id("deadspace").prerequisites[0].auto_installable);
        assert_eq!(by_id("terraria").prerequisites[0].id, "tmodloader");
        assert_eq!(by_id("mgsv").prerequisites[0].id, "snakebite");
        assert_eq!(by_id("masseffectle").prerequisites[0].id, "me3tweaks");
        assert!(by_id("starwarsoutlaws").prerequisites[0].auto_installable);
        assert!(by_id("enshrouded").prerequisites[0].auto_installable);
        assert!(by_id("darksoulsremastered").prerequisites[0].auto_installable);
        assert!(by_id("mafia1de").prerequisites[0].auto_installable);
        assert!(by_id("deusexhr").prerequisites[0].auto_installable);
        assert!(by_id("evilwithin1").prerequisites[0].auto_installable);
        assert!(by_id("wolfenstein2").prerequisites[0].auto_installable);
        assert_eq!(by_id("godofwar").prerequisites[0].id, "fluffy-mod-manager");
        assert_eq!(by_id("tlou1").prerequisites[0].id, "fluffy-mod-manager");
        assert_eq!(by_id("unchartedlot").prerequisites[0].id, "fluffy-mod-manager");
        assert_eq!(by_id("sleepingdogs").prerequisites[0].id, "sleepingdogs-modloader");
        assert!(by_id("sleepingdogs").prerequisites[0].auto_installable);
        assert_eq!(by_id("re3").prerequisites.len(), 2);
        assert_eq!(by_id("re3").prerequisites[0].id, "reframework");
        assert!(by_id("re3").prerequisites[0].auto_installable);
        assert_eq!(by_id("re3").prerequisites[1].id, "fluffy-mod-manager");
        assert!(!by_id("re3").prerequisites[1].auto_installable);
        assert!(by_id("re3").prerequisites[1].is_shared_tool);
        assert_eq!(by_id("sf6").prerequisites.len(), 2);
        assert_eq!(by_id("shadowofmordor").prerequisites[0].id, "som-dll-loader");
        assert_eq!(by_id("bannerlord").install_destination_hint, "Modules/");
        assert_eq!(by_id("ghostoftsushima").install_destination_hint, "cache_pc/psarc/");
        assert_eq!(by_id("nomanssky").install_destination_hint, "GAMEDATA/MODS/");
        assert_eq!(by_id("arkhamknight").install_destination_hint, "DLC/ • BmGame/");
        assert_eq!(by_id("farcry3").install_destination_hint, "data_win32");
        assert_eq!(by_id("watchdogs").install_destination_hint, "data_win64");
        assert_eq!(by_id("prey").install_destination_hint, "GameSDK/Precache/");
        assert!(by_id("ck3").install_destination_hint.contains("Paradox"));
        assert!(by_id("factorio").install_destination_hint.contains("AppData"));
    }

    #[test]
    fn universal_mod_engine_db_fluffy_re3_and_archive_inspection_work() {
        let tmp = tempdir().unwrap();
        let data_dir = tmp.path().join("AppData");

        // 1. Setup Resident Evil 3 and Resident Evil 2
        let re3_root = tmp.path().join("ResidentEvil3");
        let re3 = make_game("Resident Evil 3", &re3_root, "re3.exe", Some("952060"));
        let re2_root = tmp.path().join("ResidentEvil2");
        let re2 = make_game("Resident Evil 2", &re2_root, "re2.exe", Some("883710"));

        // Initially neither REFramework nor Fluffy is installed
        let st_before = build_game_mod_status_with_data_dir(&re3, &[], Some(&data_dir));
        assert_eq!(st_before.prerequisites.len(), 2);
        assert!(!st_before.prerequisites[0].installed);
        assert!(!st_before.prerequisites[1].installed);
        assert!(st_before.prerequisites[0].use_case_ar.is_some());
        assert!(st_before.prerequisites[1].use_case_ar.is_some());

        // 2. Inspect a Fluffy-packaged RE3 outfit mod BEFORE Fluffy is installed
        let outfit_zip = tmp.path().join("Jill_Classic_Outfit.zip");
        write_zip(
            &outfit_zip,
            &[
                ("JillClassic/modinfo.ini", b"name=Jill Classic\n"),
                ("JillClassic/natives/stm/character/jill.mesh.2008058288", b"MESH"),
            ],
        );
        let insp_outfit = inspect_local_mod_for_game(&re3, &outfit_zip, &data_dir, &[]).unwrap();
        assert_eq!(insp_outfit.detected_kind, "game_mod");
        assert_eq!(insp_outfit.missing_prerequisites.len(), 1);
        assert_eq!(insp_outfit.missing_prerequisites[0].id, "fluffy-mod-manager");
        assert!(insp_outfit.can_install_directly);

        // If installed anyway without Fluffy, nested natives/ unwraps cleanly to game_root/natives/
        let loose_install = install_local_mod_for_game(&re3, &outfit_zip, &data_dir, &[]).unwrap();
        assert!(re3_root.join("natives/stm/character/jill.mesh.2008058288").is_file());
        uninstall_game_mod_entry(&loose_install, &re3_root, Path::new(&re3.exe_path), &[]).unwrap();

        // 3. Inspect a REFramework Lua script mod BEFORE REFramework is installed
        let lua_zip = tmp.path().join("FirstPersonCam.zip");
        write_zip(&lua_zip, &[("fp_cam.lua", b"reframework.on_frame(function() end)")]);
        let insp_lua = inspect_local_mod_for_game(&re3, &lua_zip, &data_dir, &[]).unwrap();
        assert_eq!(insp_lua.missing_prerequisites.len(), 1);
        assert_eq!(insp_lua.missing_prerequisites[0].id, "reframework");
        assert!(insp_lua.missing_prerequisites[0].auto_installable);

        // 4. Drop Fluffy Mod Manager (.zip with Modmanager.exe) onto RE3!
        let fluffy_zip = tmp.path().join("modmanager.zip");
        write_zip(
            &fluffy_zip,
            &[
                ("FluffyModManager/Modmanager.exe", b"MZFLUFFY"),
                ("FluffyModManager/7z.exe", b"MZ7Z"),
                ("FluffyModManager/readme.txt", b"Fluffy"),
            ],
        );
        let insp_fluffy = inspect_local_mod_for_game(&re3, &fluffy_zip, &data_dir, &[]).unwrap();
        assert_eq!(insp_fluffy.detected_kind, "mod_engine");
        assert_eq!(insp_fluffy.detected_engine_id.as_deref(), Some("fluffy-mod-manager"));
        assert!(insp_fluffy.missing_prerequisites.is_empty());

        let installed_fluffy = install_local_mod_for_game(&re3, &fluffy_zip, &data_dir, &[]).unwrap();
        assert_eq!(installed_fluffy.prerequisite_id.as_deref(), Some("fluffy-mod-manager"));
        assert!(data_dir.join("tools/fluffy-mod-manager/Modmanager.exe").is_file());
        assert!(data_dir.join("tools/fluffy-mod-manager/Games/RE3R/Mods").is_dir());

        // Fluffy is now Ready + Launchable on BOTH RE3 AND RE2 (shared!)
        let st_re3_after = build_game_mod_status_with_data_dir(&re3, &[], Some(&data_dir));
        assert!(st_re3_after.prerequisites[1].installed);
        assert!(st_re3_after.prerequisites[1].launch_path.is_some());
        let st_re2_after = build_game_mod_status_with_data_dir(&re2, &[], Some(&data_dir));
        assert!(st_re2_after.prerequisites[1].installed);
        assert!(st_re2_after.prerequisites[1].launch_path.is_some());

        // 5. Now inspect & install the RE3 outfit mod — zero missing prereqs & routes straight into Fluffy!
        let insp_outfit_ready = inspect_local_mod_for_game(&re3, &outfit_zip, &data_dir, &[]).unwrap();
        assert!(insp_outfit_ready.missing_prerequisites.is_empty());
        let installed_outfit = install_local_mod_for_game(&re3, &outfit_zip, &data_dir, &[]).unwrap();
        assert!(installed_outfit.route_label.contains("Games/RE3R/Mods"));
        assert!(data_dir
            .join("tools/fluffy-mod-manager/Games/RE3R/Mods/jill-classic-outfit/modinfo.ini")
            .is_file());
        assert!(data_dir
            .join("tools/fluffy-mod-manager/Games/RE3R/Mods/jill-classic-outfit/natives/stm/character/jill.mesh.2008058288")
            .is_file());

        // 6. Cyberpunk .xl inspection detects both red4ext + archivexl
        let cp_root = tmp.path().join("Cyberpunk2077");
        let cp = make_game("Cyberpunk 2077", &cp_root, "Cyberpunk2077.exe", Some("1091500"));
        let xl_zip = tmp.path().join("CyberJacket.zip");
        write_zip(
            &xl_zip,
            &[
                ("archive/pc/mod/jacket.archive", b"ARC"),
                ("archive/pc/mod/jacket.archive.xl", b"factories: []"),
            ],
        );
        let insp_cp = inspect_local_mod_for_game(&cp, &xl_zip, &data_dir, &[]).unwrap();
        let cp_missing_ids: Vec<&str> = insp_cp
            .missing_prerequisites
            .iter()
            .map(|p| p.id.as_str())
            .collect();
        assert!(cp_missing_ids.contains(&"red4ext"));
        assert!(cp_missing_ids.contains(&"archivexl"));

        // 7. Generic unknown game still detects Fluffy modinfo.ini via universal DB fallback
        let unk_root = tmp.path().join("SomeUnknownGame");
        let unk = make_game("Some Unknown Game", &unk_root, "unknown.exe", None);
        let insp_unk = inspect_local_mod_for_game(&unk, &outfit_zip, &data_dir, &[]).unwrap();
        assert_eq!(insp_unk.required_prerequisites.len(), 1);
        assert_eq!(insp_unk.required_prerequisites[0].id, "fluffy-mod-manager");

        // 8. launch_mod_tool rejects executables outside tools/ and allowed game roots
        let outside_exe = tmp.path().join("evil.exe");
        std::fs::write(&outside_exe, b"MZ").unwrap();
        assert!(launch_mod_tool(&outside_exe, &data_dir, &[re3_root.clone()]).is_err());

        // 9. Single-file standalone SDModLoader.exe drop works, bare Modmanager.exe guides user to full archive, evil.exe blocked
        let sd_root = tmp.path().join("SleepingDogs");
        let sd = make_game("Sleeping Dogs: Definitive Edition", &sd_root, "sdhdship.exe", Some("307690"));
        let sd_exe = tmp.path().join("SDModLoader.exe");
        std::fs::write(&sd_exe, b"MZSD").unwrap();
        let insp_sd = inspect_local_mod_for_game(&sd, &sd_exe, &data_dir, &[]).unwrap();
        assert_eq!(insp_sd.detected_kind, "mod_engine");
        assert!(insp_sd.can_install_directly);
        let inst_sd = install_local_mod_for_game(&sd, &sd_exe, &data_dir, &[]).unwrap();
        assert_eq!(inst_sd.prerequisite_id.as_deref(), Some("sleepingdogs-modloader"));
        assert!(sd_root.join("SDModLoader.exe").is_file());

        let bare_fluffy = tmp.path().join("Modmanager.exe");
        std::fs::write(&bare_fluffy, b"MZFLUFFY").unwrap();
        let insp_bare_fluffy = inspect_local_mod_for_game(&re3, &bare_fluffy, &data_dir, &[]).unwrap();
        assert!(!insp_bare_fluffy.can_install_directly);
        assert_eq!(insp_bare_fluffy.detected_engine_id.as_deref(), Some("fluffy-mod-manager"));
        assert!(insp_bare_fluffy.warning_en.as_deref().unwrap().contains("companion files"));

        let insp_evil = inspect_local_mod_for_game(&re3, &outside_exe, &data_dir, &[]).unwrap();
        assert!(!insp_evil.can_install_directly);
        assert!(insp_evil.detected_engine_id.is_none());

        // 10. Remote DB JSON parser handles UTF-8 BOM and rejects empty engine list
        let bom_json = "\u{FEFF}{\"schemaVersion\":2,\"engines\":[],\"fluffyGameFolders\":{}}";
        assert!(crate::mod_engines_db::parse_mod_engines_db_json(bom_json).is_err());
    }

    #[test]
    fn core_dependency_libraries_and_new_engines_detect_and_route_correctly() {
        let tmp = tempdir().unwrap();
        let data_dir = tmp.path().join("AppData");

        // 1. Bannerlord SubModule inspection warns about Harmony before install, clears after
        let bl_root = tmp.path().join("Bannerlord");
        let bl = make_game("Mount & Blade II: Bannerlord", &bl_root, "Bannerlord.exe", Some("261550"));
        let bl_mod = tmp.path().join("Diplomacy.zip");
        write_zip(&bl_mod, &[("Diplomacy/SubModule.xml", b"<Module/>")]);
        let insp_bl = inspect_local_mod_for_game(&bl, &bl_mod, &data_dir, &[]).unwrap();
        assert!(insp_bl.missing_prerequisites.iter().any(|p| p.id == "bannerlord-harmony"));
        std::fs::create_dir_all(bl_root.join("Modules/Bannerlord.Harmony")).unwrap();
        let insp_bl_after = inspect_local_mod_for_game(&bl, &bl_mod, &data_dir, &[]).unwrap();
        assert!(insp_bl_after.missing_prerequisites.is_empty());

        // 2. RimWorld About.xml inspection requires rimworld-harmony
        let rw_root = tmp.path().join("RimWorld");
        let rw = make_game("RimWorld", &rw_root, "RimWorldWin64.exe", Some("294100"));
        let rw_mod = tmp.path().join("WallLight.zip");
        write_zip(&rw_mod, &[("WallLight/About/About.xml", b"<ModMetaData/>")]);
        let insp_rw = inspect_local_mod_for_game(&rw, &rw_mod, &data_dir, &[]).unwrap();
        assert!(insp_rw.missing_prerequisites.iter().any(|p| p.id == "rimworld-harmony"));
        std::fs::create_dir_all(rw_root.join("Mods/HarmonyMod")).unwrap();
        assert!(inspect_local_mod_for_game(&rw, &rw_mod, &data_dir, &[])
            .unwrap()
            .missing_prerequisites
            .is_empty());

        // 3. Skyrim SE SKSE .dll plugin inspection detects both SKSE64 and Address Library
        let sky_root = tmp.path().join("SkyrimSE");
        let sky = make_game("Skyrim Special Edition", &sky_root, "SkyrimSE.exe", Some("489830"));
        let skse_dll_zip = tmp.path().join("EngineFixes.zip");
        write_zip(&skse_dll_zip, &[("SKSE/Plugins/EngineFixes.dll", b"MZ")]);
        let insp_sky = inspect_local_mod_for_game(&sky, &skse_dll_zip, &data_dir, &[]).unwrap();
        let sky_missing: Vec<&str> = insp_sky.missing_prerequisites.iter().map(|p| p.id.as_str()).collect();
        assert!(sky_missing.contains(&"skse64"));
        assert!(sky_missing.contains(&"address-library-skse"));

        // 4. BG3 dropping BG3ModManager archive installs into BG3ModManager/ & exposes launch_path
        let bg3_root = tmp.path().join("BG3");
        let bg3 = make_game("Baldur's Gate 3", &bg3_root, "bg3.exe", Some("1086940"));
        let bg3mm_zip = tmp.path().join("BG3ModManager_Latest.zip");
        write_zip(&bg3mm_zip, &[("BG3ModManager.exe", b"MZBG3"), ("Resources/AppFeatures.json", b"{}")]);
        let insp_bg3mm = inspect_local_mod_for_game(&bg3, &bg3mm_zip, &data_dir, &[]).unwrap();
        assert_eq!(insp_bg3mm.detected_kind, "mod_engine");
        assert_eq!(insp_bg3mm.detected_engine_id.as_deref(), Some("bg3mm"));
        install_local_mod_for_game(&bg3, &bg3mm_zip, &data_dir, &[]).unwrap();
        assert!(bg3_root.join("BG3ModManager/BG3ModManager.exe").is_file());
        let bg3_st = build_game_mod_status_with_data_dir(&bg3, &[], Some(&data_dir));
        let bg3mm_st = bg3_st.prerequisites.iter().find(|p| p.id == "bg3mm").unwrap();
        assert!(bg3mm_st.installed);
        assert!(bg3mm_st.launch_path.is_some());

        // 5. Witcher 3 Script Merger drop routes to ScriptMerger/ & exposes launch_path
        let w3_root = tmp.path().join("Witcher3");
        let w3 = make_game("The Witcher 3: Wild Hunt", &w3_root, "witcher3.exe", Some("292030"));
        let w3_sm = tmp.path().join("ScriptMerger.zip");
        write_zip(&w3_sm, &[("WitcherScriptMerger.exe", b"MZW3"), ("kdiff3.exe", b"MZK")]);
        install_local_mod_for_game(&w3, &w3_sm, &data_dir, &[]).unwrap();
        let w3_st = build_game_mod_status_with_data_dir(&w3, &[], Some(&data_dir));
        assert!(w3_st.prerequisites[0].installed);
        assert!(w3_st.prerequisites[0].launch_path.is_some());

        // 6. Unity IL2CPP detection clears Unity mod warning when BepInEx 6 IL2CPP is installed
        let vr_root = tmp.path().join("VRising");
        let vr = make_game("V Rising", &vr_root, "VRising.exe", Some("1604030"));
        std::fs::create_dir_all(vr_root.join("BepInEx/core")).unwrap();
        std::fs::write(vr_root.join("BepInEx/core/BepInEx.Core.dll"), b"MZ").unwrap();
        let vr_plugin = tmp.path().join("ModernCamera.zip");
        write_zip(&vr_plugin, &[("BepInEx/plugins/ModernCamera.dll", b"MZ")]);
        let insp_vr = inspect_local_mod_for_game(&vr, &vr_plugin, &data_dir, &[]).unwrap();
        assert!(insp_vr.missing_prerequisites.is_empty());
    }

    #[test]
    fn prerelease_audit_fixes_auto_config_and_new_loaders() {
        let tmp = tempdir().unwrap();
        let data_dir = tmp.path().join("AppData");

        // 1. Bethesda ArchiveInvalidation INI helper preserves existing settings and enables loose files
        let my_games = tmp.path().join("My Games");
        std::fs::create_dir_all(my_games.join("Fallout4")).unwrap();
        let fo4_ini = my_games.join("Fallout4").join("Fallout4Custom.ini");
        std::fs::write(
            &fo4_ini,
            "[General]\r\nsStartingConsoleCommand=bat test\r\n[Archive]\r\nbInvalidateOlderFiles=0\r\n",
        )
        .unwrap();
        ensure_bethesda_archive_invalidation_in_dir(&my_games, BethesdaGame::Fallout4);
        let fo4_text = std::fs::read_to_string(&fo4_ini).unwrap();
        assert!(fo4_text.contains("sStartingConsoleCommand=bat test"));
        assert!(fo4_text.contains("bInvalidateOlderFiles=1"));
        assert!(fo4_text.contains("sResourceDataDirsFinal="));
        assert!(!fo4_text.contains("bInvalidateOlderFiles=0"));

        // Fresh StarfieldCustom.ini creation
        ensure_bethesda_archive_invalidation_in_dir(&my_games, BethesdaGame::Starfield);
        let sf_text =
            std::fs::read_to_string(my_games.join("Starfield").join("StarfieldCustom.ini"))
                .unwrap();
        assert!(sf_text.contains("[Archive]"));
        assert!(sf_text.contains("bInvalidateOlderFiles=1"));
        assert!(sf_text.contains("sResourceDataDirsFinal="));

        // 2. UE4SS mods.txt auto-enabler inserts before Keybinds, updates : 0 -> : 1, skips enabled.txt mods
        let ue_exe_dir = tmp.path().join("UEGame").join("Binaries").join("Win64");
        let ue_mods_dir = ue_exe_dir.join("ue4ss").join("Mods");
        std::fs::create_dir_all(ue_mods_dir.join("CoolLuaMod").join("Scripts")).unwrap();
        std::fs::create_dir_all(ue_mods_dir.join("DisabledMod").join("Scripts")).unwrap();
        std::fs::create_dir_all(ue_mods_dir.join("PalSchema").join("dlls")).unwrap();
        std::fs::write(ue_mods_dir.join("PalSchema").join("enabled.txt"), "").unwrap();
        std::fs::write(
            ue_mods_dir.join("mods.txt"),
            "DisabledMod : 0\r\nKeybinds : 1\r\n",
        )
        .unwrap();
        let installed = vec![
            ue_mods_dir
                .join("CoolLuaMod")
                .join("Scripts")
                .join("main.lua")
                .to_string_lossy()
                .to_string(),
            ue_mods_dir
                .join("DisabledMod")
                .join("Scripts")
                .join("main.lua")
                .to_string_lossy()
                .to_string(),
            ue_mods_dir
                .join("PalSchema")
                .join("dlls")
                .join("main.dll")
                .to_string_lossy()
                .to_string(),
        ];
        ensure_ue4ss_mods_txt(&ue_exe_dir, &installed);
        let mods_txt = std::fs::read_to_string(ue_mods_dir.join("mods.txt")).unwrap();
        assert!(mods_txt.contains("DisabledMod : 1"));
        assert!(!mods_txt.contains("DisabledMod : 0"));
        assert!(mods_txt.contains("CoolLuaMod : 1"));
        assert!(!mods_txt.contains("PalSchema"));
        assert!(mods_txt.find("CoolLuaMod : 1").unwrap() < mods_txt.find("Keybinds : 1").unwrap());

        // 3. Detection false-positive regressions
        let ctrl_root = tmp.path().join("Control");
        std::fs::create_dir_all(ctrl_root.join("data_pc")).unwrap();
        std::fs::write(ctrl_root.join("dinput8.dll"), b"MZ").unwrap();
        assert!(!detect_control_loose_loader(&ctrl_root, &ctrl_root));
        std::fs::create_dir_all(ctrl_root.join("plugins")).unwrap();
        std::fs::write(ctrl_root.join("plugins").join("LooseFileLoader.asi"), b"MZ").unwrap();
        assert!(detect_control_loose_loader(&ctrl_root, &ctrl_root));

        let re4_root = tmp.path().join("RE4");
        std::fs::create_dir_all(&re4_root).unwrap();
        std::fs::write(re4_root.join("version.dll"), b"MZ").unwrap();
        assert!(!detect_fluffy_mm(&re4_root, &re4_root));

        let rdr2_root = tmp.path().join("RDR2");
        std::fs::create_dir_all(&rdr2_root).unwrap();
        std::fs::write(rdr2_root.join("version.dll"), b"MZ").unwrap();
        assert!(!detect_rdr2_ocu(&rdr2_root, &rdr2_root));

        let tlou_root = tmp.path().join("TLOU1");
        std::fs::create_dir_all(tlou_root.join("mods")).unwrap();
        assert!(!detect_ndmodloader(&tlou_root, &tlou_root));
        assert!(!detect_dxhr_modhook(&tlou_root, &tlou_root));

        // 4. ME3TweaksModManager subfolder resolves launch_path
        let me_root = tmp.path().join("MELE");
        std::fs::create_dir_all(me_root.join("ME3TweaksModManager")).unwrap();
        std::fs::write(
            me_root
                .join("ME3TweaksModManager")
                .join("ME3TweaksModManager.exe"),
            b"MZ",
        )
        .unwrap();
        let db = load_db(Some(&data_dir));
        assert!(db
            .resolve_launch_path("me3tweaks", &me_root, &me_root, Some(&data_dir))
            .is_some());

        // 5. re-engine-auto falls back to ManualDrop (no broken REFramework.zip 1-click), curated RE4 stays 1-click
        let auto_re_root = tmp.path().join("UnknownREGame");
        std::fs::create_dir_all(&auto_re_root).unwrap();
        std::fs::write(auto_re_root.join("re_chunk_000.pak"), b"KPKA").unwrap();
        let auto_re = make_game("Unknown Capcom RE Title", &auto_re_root, "game.exe", None);
        let auto_st = build_game_mod_status_with_data_dir(&auto_re, &[], Some(&data_dir));
        let auto_rf = auto_st
            .prerequisites
            .iter()
            .find(|p| p.id == "reframework")
            .unwrap();
        assert!(!auto_rf.auto_installable);

        let re4_game = make_game("Resident Evil 4", &re4_root, "re4.exe", Some("2050650"));
        let re4_st = build_game_mod_status_with_data_dir(&re4_game, &[], Some(&data_dir));
        let re4_rf = re4_st
            .prerequisites
            .iter()
            .find(|p| p.id == "reframework")
            .unwrap();
        assert!(re4_rf.auto_installable);

        // 6. -fileopenlog guidance & new loaders registered in embedded DB
        let wk_root = tmp.path().join("Wukong");
        let wk = make_game("Black Myth: Wukong", &wk_root, "b1.exe", Some("2358720"));
        let wk_st = build_game_mod_status_with_data_dir(&wk, &[], Some(&data_dir));
        assert!(wk_st.guide_note_en.contains("-fileopenlog"));
        assert!(wk_st.guide_note_ar.contains("-fileopenlog"));

        for new_id in [
            "bepinex-config-manager",
            "redloader",
            "palworld-palschema",
            "satisfactory-smm",
            "obse64",
            "gtav-gameconfig",
            "gta4-fusionfix",
            "gtasa-cleo5",
            "gta-modloader",
            "sts-basemod",
            "sts-stslib",
        ] {
            assert!(
                db.get_engine(new_id).is_some(),
                "Engine '{new_id}' missing from mod_engines_db.json"
            );
        }
    }

    #[test]
    fn curated_nexus_slugs_and_hashed_steam_covers_are_valid() {
        let catalog = build_mod_catalog_games();
        let expected_nexus = [
            ("deadspace", "https://www.nexusmods.com/deadspace2023/mods/"),
            ("hoi4", "https://www.nexusmods.com/heartsofironiv/mods/"),
            ("totalwarshogun2", "https://www.nexusmods.com/totalwarshogun2/mods/"),
            ("gtavc", "https://www.nexusmods.com/grandtheftautovicecity/mods/"),
            ("borderlandstps", "https://www.nexusmods.com/borderlandspresequel/mods/"),
        ];
        for (pid, url) in expected_nexus {
            let entry = catalog
                .iter()
                .find(|g| g.profile_id == pid)
                .unwrap_or_else(|| panic!("missing profile {pid}"));
            assert_eq!(entry.nexus_url, url);
        }

        for hashed_id in ["2623190", "3751260", "3717330", "3717340"] {
            let entry = catalog
                .iter()
                .find(|g| g.steam_app_id.as_deref() == Some(hashed_id))
                .unwrap_or_else(|| panic!("missing steamAppId {hashed_id}"));
            let cover = entry.cover_url.as_deref().expect("cover_url must exist");
            assert!(
                cover.contains(&format!("/apps/{hashed_id}/")) && cover.ends_with("/header.jpg") && cover.len() > 95,
                "Expected hashed Steam CDN cover for {hashed_id}, got {cover}"
            );
        }
    }
}
