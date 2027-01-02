use crate::models::AppError;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const EMBEDDED_MOD_ENGINES_DB_JSON: &str = include_str!("mod_engines_db.json");

pub const REMOTE_MOD_ENGINES_DB_URL: &str =
    "https://raw.githubusercontent.com/berylm7/EzzFrame/main/src-tauri/src/mod_engines_db.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineMeta {
    pub id: String,
    pub name: String,
    pub category: String,
    pub source_kind: String,
    #[serde(default)]
    pub is_shared_tool: bool,
    pub use_case_ar: String,
    pub use_case_en: String,
    pub official_url: String,
    #[serde(default)]
    pub launch_exe_candidates: Vec<String>,
    #[serde(default)]
    pub allowlisted_drop_exes: Vec<String>,
    #[serde(default)]
    pub drop_signature_files: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModEngineDb {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub engines: Vec<EngineMeta>,
    #[serde(default)]
    pub fluffy_game_folders: HashMap<String, String>,
}

fn default_schema_version() -> u32 {
    1
}

static EMBEDDED_DB: OnceLock<ModEngineDb> = OnceLock::new();

pub fn embedded_db() -> &'static ModEngineDb {
    EMBEDDED_DB.get_or_init(|| {
        parse_mod_engines_db_json(EMBEDDED_MOD_ENGINES_DB_JSON)
            .expect("Embedded mod_engines_db.json must be valid JSON")
    })
}

pub fn parse_mod_engines_db_json(raw: &str) -> Result<ModEngineDb, AppError> {
    let clean = raw.trim_start_matches('\u{FEFF}');
    let parsed: ModEngineDb = serde_json::from_str(clean)?;
    if parsed.engines.is_empty() {
        return Err(AppError::Validation(
            "Mod engines database JSON contains no engine entries".into(),
        ));
    }
    Ok(parsed)
}

/// Loads the mod engines catalog with graceful fallback order:
/// 1. User override at `<data_dir>/mod_engines_db.json`
/// 2. Remote-synced cache at `<data_dir>/cache/mod_engines_db.json` (only if at least as rich as embedded)
/// 3. Embedded `mod_engines_db.json` compiled into the binary
pub fn load_db(data_dir: Option<&Path>) -> ModEngineDb {
    let embedded = embedded_db();
    if let Some(dir) = data_dir {
        let override_path = dir.join("mod_engines_db.json");
        if override_path.is_file() {
            if let Ok(raw) = std::fs::read_to_string(&override_path) {
                if let Ok(parsed) = parse_mod_engines_db_json(&raw) {
                    return parsed;
                }
            }
        }

        let cache_path = dir.join("cache").join("mod_engines_db.json");
        if cache_path.is_file() {
            if let Ok(raw) = std::fs::read_to_string(&cache_path) {
                if let Ok(parsed) = parse_mod_engines_db_json(&raw) {
                    if parsed.schema_version >= embedded.schema_version
                        && parsed.engines.len() >= embedded.engines.len()
                    {
                        return parsed;
                    }
                }
            }
        }
    }
    embedded.clone()
}

/// Fetches the latest `mod_engines_db.json` from GitHub Raw and caches it locally.
/// Falls back cleanly to cached/embedded DB when offline (unless `force_refresh` is true).
pub fn sync_remote_db(data_dir: &Path, force_refresh: bool) -> Result<ModEngineDb, AppError> {
    let cache_path = data_dir.join("cache").join("mod_engines_db.json");
    let fetch_live = || -> Result<ModEngineDb, AppError> {
        let (body, _) = crate::http::get_text_with_retry(REMOTE_MOD_ENGINES_DB_URL, &[], 2)
            .map_err(|e| AppError::Validation(format!("Failed fetching mod engines DB: {e}")))?;
        let parsed = parse_mod_engines_db_json(&body)?;
        if let Some(parent) = cache_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(&cache_path, body.trim_start_matches('\u{FEFF}'));
        Ok(parsed)
    };

    if force_refresh {
        return fetch_live().or_else(|e| {
            if cache_path.is_file() {
                Ok(load_db(Some(data_dir)))
            } else {
                Err(e)
            }
        });
    }

    match fetch_live() {
        Ok(live) => Ok(live),
        Err(_) => Ok(load_db(Some(data_dir))),
    }
}

/// True only for known single-file standalone tool executables that work
/// without companion files when dropped directly onto EzzFrame.
pub fn is_single_file_standalone_tool_exe(filename: &str) -> bool {
    filename.eq_ignore_ascii_case("SDModLoader.exe")
}

pub fn shared_tool_dir(data_dir: &Path, engine_id: &str) -> PathBuf {
    data_dir.join("tools").join(engine_id)
}

fn find_file_ci(dir: &Path, filename: &str) -> Option<PathBuf> {
    if !dir.is_dir() {
        return None;
    }
    let direct = dir.join(filename);
    if direct.is_file() {
        return Some(direct);
    }
    if let Ok(rd) = std::fs::read_dir(dir) {
        for entry in rd.flatten() {
            if entry.file_type().map(|t| t.is_file()).unwrap_or(false) {
                if let Some(name) = entry.file_name().to_str() {
                    if name.eq_ignore_ascii_case(filename) {
                        return Some(entry.path());
                    }
                }
            }
        }
    }
    None
}

impl ModEngineDb {
    pub fn get_engine(&self, id: &str) -> Option<&EngineMeta> {
        self.engines.iter().find(|e| e.id.eq_ignore_ascii_case(id))
    }

    pub fn fluffy_game_folder(&self, profile_id: &str) -> Option<&str> {
        self.fluffy_game_folders
            .get(profile_id)
            .map(String::as_str)
    }

    /// Locates an existing Fluffy Mod Manager installation in:
    /// 1. EzzFrame's shared tools directory (`<data_dir>/tools/fluffy-mod-manager`)
    /// 2. `<game_root>/FluffyModManager`
    /// 3. `<game_root>` directly
    pub fn find_fluffy_install_dir(
        &self,
        game_root: &Path,
        data_dir: Option<&Path>,
    ) -> Option<PathBuf> {
        if let Some(dd) = data_dir {
            let shared = shared_tool_dir(dd, "fluffy-mod-manager");
            if find_file_ci(&shared, "Modmanager.exe").is_some() {
                return Some(shared);
            }
        }
        let sub = game_root.join("FluffyModManager");
        if find_file_ci(&sub, "Modmanager.exe").is_some() {
            return Some(sub);
        }
        if find_file_ci(game_root, "Modmanager.exe").is_some() {
            return Some(game_root.to_path_buf());
        }
        None
    }

    /// Finds the launchable executable path for a mod engine/manager if installed.
    pub fn resolve_launch_path(
        &self,
        engine_id: &str,
        game_root: &Path,
        exe_dir: &Path,
        data_dir: Option<&Path>,
    ) -> Option<PathBuf> {
        let meta = self.get_engine(engine_id)?;
        if meta.launch_exe_candidates.is_empty() {
            return None;
        }

        let mut search_dirs: Vec<PathBuf> = Vec::new();
        if meta.is_shared_tool {
            if let Some(dd) = data_dir {
                search_dirs.push(shared_tool_dir(dd, &meta.id));
            }
        }

        match engine_id {
            "fluffy-mod-manager" => {
                search_dirs.push(game_root.join("FluffyModManager"));
                search_dirs.push(game_root.to_path_buf());
            }
            "overstrike" => {
                search_dirs.push(game_root.join("Overstrike"));
            }
            "frosty-mm" => {
                search_dirs.push(game_root.join("FrostyModManager"));
            }
            "reloaded-ii" => {
                search_dirs.push(game_root.join("Reloaded-II"));
            }
            "hitman-smf" => {
                search_dirs.push(game_root.join("Simple Mod Framework"));
            }
            "shroudforge" => {
                search_dirs.push(game_root.join("ShroudForge"));
            }
            "uxm-selective" => {
                search_dirs.push(game_root.join("UXM"));
            }
            "mafia-toolkit" => {
                search_dirs.push(game_root.join("MafiaToolkit"));
            }
            "hades-modimporter" => {
                search_dirs.push(game_root.join("Content"));
            }
            "lml-rdr2" => {
                search_dirs.push(game_root.join("lml"));
                search_dirs.push(game_root.join("ModManager"));
                search_dirs.push(game_root.to_path_buf());
            }
            "snakebite" => {
                search_dirs.push(game_root.join("SnakeBite"));
                search_dirs.push(game_root.to_path_buf());
            }
            "me3tweaks" => {
                search_dirs.push(game_root.join("ME3TweaksModManager"));
                search_dirs.push(game_root.join("ME3Tweaks"));
                search_dirs.push(game_root.to_path_buf());
            }
            "modengine2" => {
                search_dirs.push(game_root.join("Game"));
                search_dirs.push(game_root.join("ModEngine2"));
            }
            "satisfactory-smm" => {
                search_dirs.push(game_root.join("SMM"));
                search_dirs.push(game_root.join("SatisfactoryModManager"));
                if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
                    let trimmed = local_app_data.trim();
                    if !trimmed.is_empty() {
                        search_dirs.push(
                            PathBuf::from(trimmed)
                                .join("Programs")
                                .join("satisfactory-mod-manager"),
                        );
                    }
                }
            }
            "bg3mm" => {
                search_dirs.push(game_root.join("BG3ModManager"));
            }
            "witcher3-script-merger" => {
                search_dirs.push(game_root.join("ScriptMerger"));
                search_dirs.push(game_root.join("WitcherScriptMerger"));
            }
            "xcom2-aml" => {
                search_dirs.push(game_root.join("AML"));
                search_dirs.push(game_root.join("AlternativeModLauncher"));
            }
            "irony-mod-manager" => {
                search_dirs.push(game_root.join("IronyModManager"));
            }
            "prey-chairloader" => {
                search_dirs.push(game_root.join("Chairloader"));
            }
            "fo76-quickconfig" => {
                search_dirs.push(game_root.join("QuickConfiguration"));
            }
            "hollowknight-lumafly" => {
                search_dirs.push(game_root.join("Lumafly"));
            }
            "nms-amumss" => {
                search_dirs.push(game_root.join("AMUMSS"));
            }
            "totalwar-rpfm" => {
                search_dirs.push(game_root.join("RPFM"));
            }
            _ => {}
        }

        if exe_dir != game_root {
            search_dirs.push(exe_dir.to_path_buf());
        }
        search_dirs.push(game_root.to_path_buf());

        for dir in search_dirs {
            for candidate in &meta.launch_exe_candidates {
                if let Some(found) = find_file_ci(&dir, candidate) {
                    return Some(found);
                }
            }
        }

        None
    }

    /// Detects if a staged archive/folder matches a known Mod Engine by exact
    /// signature filenames from the database.
    pub fn detect_dropped_engine(&self, staged_files: &[PathBuf]) -> Option<&EngineMeta> {
        let has_named = |target: &str| {
            staged_files.iter().any(|f| {
                f.file_name()
                    .and_then(|s| s.to_str())
                    .map(|n| n.eq_ignore_ascii_case(target))
                    .unwrap_or(false)
            })
        };

        for engine in &self.engines {
            if engine.drop_signature_files.is_empty() {
                continue;
            }
            if engine.drop_signature_files.iter().any(|sig| has_named(sig)) {
                return Some(engine);
            }
        }
        None
    }

    /// Detects if a single dropped `.exe` filename matches a known Mod Engine
    /// (used to either accept true single-file standalone tools or guide the
    /// user to drop the full archive/folder for multi-file tools like Fluffy).
    pub fn detect_single_exe_engine(&self, filename: &str) -> Option<&EngineMeta> {
        self.engines.iter().find(|engine| {
            engine
                .drop_signature_files
                .iter()
                .any(|sig| sig.eq_ignore_ascii_case(filename))
                || engine
                    .launch_exe_candidates
                    .iter()
                    .any(|exe| exe.eq_ignore_ascii_case(filename))
        })
    }
}
