pub mod analyzer;
pub mod arabic_patches;
pub mod dlss_swapper;
pub mod game_mods;
pub mod ini;
pub mod installer;
pub mod logs;
pub mod mfg_unlocker;
pub mod models;
pub mod nvapi_drs;
pub mod optiscaler;
pub mod packages;
pub mod save_files;
pub mod scanner;
pub mod state;
pub mod system;

use crate::analyzer::{analyze_game, PROXY_ORDER};
use crate::arabic_patches::{
    fetch_or_load_arabic_catalog, install_arabic_patch_from_catalog,
    install_arabic_patch_from_file, run_arabic_installer_from_catalog, uninstall_arabic_patch,
};
use crate::dlss_swapper::{
    ensure_cached_dll, fetch_or_load_manifest, resolve_authoritative_record, restore_game_dll,
    scan_game_swappable_dlls, swap_game_dll, validate_swappable_target_path,
};
use crate::game_mods::{
    build_game_mod_status, build_mod_catalog_games, install_local_mod_for_game,
    install_prerequisite_for_game, uninstall_game_mod_entry,
};
use crate::ini::{preset_config, PresetKind};
use crate::installer::{
    apply_ini_only, dispatch_elevated_operation, install_mod, switch_proxy, uninstall_mod,
    upgrade_mod, ElevatedOperation, InstallRequest,
};
use crate::logs::inspect_game_log;
use crate::mfg_unlocker::{
    build_mfg_unlocker_status, download_mfg_unlocker_archive, extract_mfg_unlocker_archive,
    fetch_latest_mfg_unlocker_release, fetch_sha256sums, install_mfg_unlocker,
    uninstall_mfg_unlocker,
};
use crate::models::{
    AppError, AppUpdateInfo, ArabicCatalog, ArabicInstallerLaunchResult, ArabicPatchEntry,
    ArabicPatchManifest, AutoUpdateResult, DlssManifestSummary, DlssMfgDriverOverride,
    DlssMfgDriverStatus, DlssPresetOverride, DlssPresetStatus, GameAnalysis, GameArtwork,
    GameEntry, GameModStatus, GameSwappableDll, IniConfig, LogDiagnostics, ManifestDllRecord,
    MfgUnlockerGameStatus, MfgUnlockerPackageInfo, ModCatalogGame, OptiScalerConfig,
    OptiScalerGameStatus,
    OptiScalerPackageInfo, PackageCapabilities, PackageInfo, ResolvedSavePath, RestoreAllSummary,
    SaveFileCatalog, SaveFileManifest, SwappableDllKind, SystemReadiness,
};
use crate::save_files::{
    download_and_verify_catalog_save, export_save_folder_to_zip, fetch_or_load_save_catalog,
    install_save_from_file, normalize_dir_key, resolve_save_target_dir, restore_save_backup,
    validate_save_target_dir,
};
use crate::nvapi_drs::{
    read_game_dlss_mfg_override, read_game_dlss_preset, set_game_dlss_mfg_override,
    set_game_dlss_preset,
};
use crate::optiscaler::{
    build_optiscaler_status, download_optiscaler_archive, extract_optiscaler_archive,
    fetch_latest_optiscaler_release, install_optiscaler, uninstall_optiscaler,
};
use crate::packages::{
    check_app_update, detect_download_zips, download_release_zip, fetch_latest_github_release,
    import_package_zip, should_update_engine,
};
use crate::scanner::{
    create_manual_game_entry, deduplicate_games, load_game_artwork, scan_all_games,
};
use crate::state::AppState;
use crate::system::probe_system_readiness;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use tauri::State;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BootstrapState {
    pub system: SystemReadiness,
    pub language: String,
    pub active_package_id: Option<String>,
    pub packages: Vec<PackageInfo>,
    pub detected_download_zips: Vec<String>,
    pub custom_scan_dirs: Vec<String>,
    pub games: Vec<GameEntry>,
}

pub struct ManagerContext {
    pub data_dir: PathBuf,
    pub state_path: PathBuf,
    pub state: AppState,
    pub games_cache: Vec<GameEntry>,
}

impl ManagerContext {
    pub fn new() -> Self {
        let data_dir = AppState::default_data_dir();
        let state_path = data_dir.join("state.json");
        let state = match AppState::load(&state_path) {
            Ok(s) => s,
            Err(_) => {
                if state_path.is_file() {
                    let backup = state_path.with_extension("json.corrupt");
                    let _ = std::fs::copy(&state_path, &backup);
                }
                AppState::default()
            }
        };
        let mut ctx = Self {
            data_dir,
            state_path,
            state,
            games_cache: Vec::new(),
        };
        ctx.refresh_games_cache();
        ctx
    }

    pub fn save(&self) -> Result<(), AppError> {
        self.state.save(&self.state_path)
    }

    pub fn active_package(&self) -> Option<PackageInfo> {
        if let Some(ref id) = self.state.active_package_id {
            if let Some(p) = self.state.packages.iter().find(|p| &p.id == id) {
                return Some(p.clone());
            }
        }
        self.state.packages.first().cloned()
    }

    pub fn refresh_games_cache(&mut self) {
        let custom_dirs: Vec<PathBuf> = self
            .state
            .custom_scan_dirs
            .iter()
            .map(PathBuf::from)
            .collect();
        let mut combined = scan_all_games(&custom_dirs);
        for mg in &self.state.manual_games {
            if Path::new(&mg.root_dir).exists() {
                combined.push(mg.clone());
            }
        }
        let mut scanned = deduplicate_games(combined);

        // Apply persisted EXE overrides
        for g in &mut scanned {
            if let Some(override_exe) = self.state.exe_overrides.get(&g.id) {
                if Path::new(override_exe).is_file() {
                    g.exe_path = override_exe.clone();
                }
            }
        }

        scanned.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        self.games_cache = scanned;
    }

    pub fn find_game(&self, game_id: &str) -> Result<GameEntry, AppError> {
        self.games_cache
            .iter()
            .find(|g| g.id == game_id)
            .cloned()
            .ok_or_else(|| AppError::NotFound(format!("Game not found: {game_id}")))
    }

    pub fn active_frameshift_proxies_for(&self, game_id: &str) -> Vec<String> {
        let mut proxies = Vec::new();
        if let Some(m) = self.state.manifests.get(game_id) {
            if !m.proxy_name.is_empty() {
                proxies.push(m.proxy_name.clone());
            }
        }
        if let Some(m) = self.state.optiscaler_manifests.get(game_id) {
            if !m.proxy_name.is_empty() {
                proxies.push(m.proxy_name.clone());
            }
        }
        if let Some(m) = self.state.mfg_unlocker_manifests.get(game_id) {
            if !m.proxy_name.is_empty() {
                proxies.push(m.proxy_name.clone());
            }
        }
        proxies
    }

    pub fn analyze_by_id(&self, game_id: &str) -> Result<GameAnalysis, AppError> {
        let game = self.find_game(game_id)?;
        let active_pkg = self.active_package();
        let mut analysis = analyze_game(
            Path::new(&game.root_dir),
            Path::new(&game.exe_path),
            active_pkg.as_ref(),
            &self.state.known_hashes,
        );
        // Merge title-level anti-cheat detection (e.g. Steam name vs folder name)
        let title_ac = crate::analyzer::detect_anticheat_for_game(
            &game.name,
            Path::new(&game.root_dir),
            Path::new(&game.exe_path),
        );
        if title_ac.detected {
            analysis.anticheat.detected = true;
            for n in title_ac.names {
                if !analysis.anticheat.names.contains(&n) {
                    analysis.anticheat.names.push(n);
                }
            }
        }
        if let Some(manifest) = self.state.manifests.get(game_id) {
            analysis.installed_package_id = Some(manifest.package_id.clone());
            if let Some(ref active) = active_pkg {
                if analysis.installed && manifest.package_id != active.id {
                    analysis.needs_upgrade = true;
                }
            }
        }
        Ok(analysis)
    }
}

fn default_download_search_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(home) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
        dirs.push(home.join("Downloads"));
        dirs.push(home.join("Desktop"));
    }
    dirs
}

#[tauri::command]
fn get_bootstrap_state(ctx: State<'_, Mutex<ManagerContext>>) -> Result<BootstrapState, AppError> {
    let guard = ctx
        .lock()
        .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
    let system = probe_system_readiness();
    let detected = detect_download_zips(&default_download_search_dirs())
        .into_iter()
        .map(|p| p.to_string_lossy().to_string())
        .collect();

    Ok(BootstrapState {
        system,
        language: guard.state.language.clone(),
        active_package_id: guard.state.active_package_id.clone(),
        packages: guard.state.packages.clone(),
        detected_download_zips: detected,
        custom_scan_dirs: guard.state.custom_scan_dirs.clone(),
        games: guard.games_cache.clone(),
    })
}

#[tauri::command]
fn set_language(language: String, ctx: State<'_, Mutex<ManagerContext>>) -> Result<(), AppError> {
    let mut guard = ctx
        .lock()
        .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
    guard.state.language = if language == "en" {
        "en".into()
    } else {
        "ar".into()
    };
    guard.save()
}

#[tauri::command]
fn import_package(
    zip_path: String,
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<PackageInfo, AppError> {
    let mut guard = ctx
        .lock()
        .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
    let pkgs_dir = guard.data_dir.join("packages");
    let (info, hashes) = import_package_zip(Path::new(&zip_path), &pkgs_dir)?;
    for (h, label) in hashes {
        guard.state.known_hashes.insert(h, label);
    }
    guard.state.active_package_id = Some(info.id.clone());
    guard.state.packages.insert(0, info.clone());
    guard.save()?;
    Ok(info)
}

#[tauri::command]
fn set_active_package(
    package_id: String,
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<(), AppError> {
    let mut guard = ctx
        .lock()
        .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
    if !guard.state.packages.iter().any(|p| p.id == package_id) {
        return Err(AppError::NotFound(format!("Package not found: {package_id}")));
    }
    guard.state.active_package_id = Some(package_id);
    guard.save()
}

#[tauri::command]
fn delete_package(
    package_id: String,
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<(), AppError> {
    let mut guard = ctx
        .lock()
        .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
    if let Some(pos) = guard.state.packages.iter().position(|p| p.id == package_id) {
        let removed = guard.state.packages.remove(pos);
        let _ = std::fs::remove_dir_all(&removed.root_dir);
    }
    if guard.state.active_package_id.as_deref() == Some(package_id.as_str()) {
        guard.state.active_package_id = guard.state.packages.first().map(|p| p.id.clone());
    }
    guard.save()
}

#[tauri::command]
fn scan_games(ctx: State<'_, Mutex<ManagerContext>>) -> Result<Vec<GameEntry>, AppError> {
    let mut guard = ctx
        .lock()
        .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
    guard.refresh_games_cache();
    Ok(guard.games_cache.clone())
}

#[tauri::command]
fn add_manual_game(
    input_path: String,
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<GameEntry, AppError> {
    let entry = create_manual_game_entry(Path::new(&input_path))?;
    let mut guard = ctx
        .lock()
        .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
    if let Some(pos) = guard
        .state
        .manual_games
        .iter()
        .position(|g| g.id == entry.id)
    {
        guard.state.manual_games[pos] = entry.clone();
    } else {
        guard.state.manual_games.push(entry.clone());
    }
    guard.save()?;
    guard.refresh_games_cache();
    Ok(entry)
}

#[tauri::command]
fn remove_game(game_id: String, ctx: State<'_, Mutex<ManagerContext>>) -> Result<(), AppError> {
    let mut guard = ctx
        .lock()
        .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
    guard.state.manual_games.retain(|g| g.id != game_id);
    guard.state.exe_overrides.remove(&game_id);
    guard.save()?;
    guard.refresh_games_cache();
    Ok(())
}

#[tauri::command]
fn set_custom_scan_dirs(
    dirs: Vec<String>,
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<Vec<GameEntry>, AppError> {
    let mut guard = ctx
        .lock()
        .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
    guard.state.custom_scan_dirs = dirs;
    guard.save()?;
    guard.refresh_games_cache();
    Ok(guard.games_cache.clone())
}

#[tauri::command]
fn set_game_exe(
    game_id: String,
    exe_path: String,
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<GameEntry, AppError> {
    let mut guard = ctx
        .lock()
        .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
    let game = guard.find_game(&game_id)?;
    let canon_root = std::fs::canonicalize(Path::new(&game.root_dir))
        .map_err(|_| AppError::NotFound("Game folder no longer exists".into()))?;
    let canon_exe = std::fs::canonicalize(Path::new(&exe_path))
        .map_err(|_| AppError::NotFound("Selected executable does not exist".into()))?;
    let is_exe = canon_exe
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.eq_ignore_ascii_case("exe"))
        .unwrap_or(false);
    if !canon_exe.is_file() || !is_exe || !canon_exe.starts_with(&canon_root) {
        return Err(AppError::Validation(
            "Selected executable must be a .exe inside the game folder".into(),
        ));
    }
    guard
        .state
        .exe_overrides
        .insert(game_id.clone(), exe_path);
    guard.save()?;
    guard.refresh_games_cache();
    guard.find_game(&game_id)
}

#[tauri::command]
fn analyze_game_cmd(
    game_id: String,
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<GameAnalysis, AppError> {
    let guard = ctx
        .lock()
        .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
    guard.analyze_by_id(&game_id)
}

#[tauri::command]
fn get_preset_config(
    preset: PresetKind,
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<IniConfig, AppError> {
    let guard = ctx
        .lock()
        .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
    let caps = guard
        .active_package()
        .map(|p| p.capabilities)
        .unwrap_or(PackageCapabilities {
            has_xefg: true,
            has_sr: false,
            has_rr: false,
        });
    Ok(preset_config(preset, &caps))
}

#[tauri::command]
fn install_game_mod(
    game_id: String,
    proxy_name: String,
    config: IniConfig,
    confirm_anticheat: bool,
    allow_backup_foreign: bool,
    upgrade_gen_a_runtime: Option<bool>,
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<GameAnalysis, AppError> {
    let mut guard = ctx
        .lock()
        .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
    let game = guard.find_game(&game_id)?;
    let pkg = guard
        .active_package()
        .ok_or_else(|| AppError::Validation("No dlssg_for_sm86 package imported yet".into()))?;
    let backups_dir = guard.data_dir.join("backups");

    let upgrade_gen_a_dlssg_path = if upgrade_gen_a_runtime.unwrap_or(false) {
        let current = guard.analyze_by_id(&game_id)?;
        if current.dlssg_generation == crate::models::DlssgGeneration::GenA {
            current.dlssg_path.map(PathBuf::from)
        } else {
            None
        }
    } else {
        None
    };

    let ac = crate::analyzer::detect_anticheat_for_game(
        &game.name,
        Path::new(&game.root_dir),
        Path::new(&game.exe_path),
    );
    if ac.detected {
        return Err(AppError::AntiCheatBlocked(ac.names.join(", ")));
    }
    if installer::is_game_exe_running(Path::new(&game.exe_path)) {
        return Err(AppError::GameRunning(game.exe_path.clone()));
    }

    // Prevent conflict: cleanly remove OptiScaler & MFG Unlocker first (propagate failures!)
    if let Some(opti_manifest) = guard.state.optiscaler_manifests.get(&game_id).cloned() {
        uninstall_optiscaler(&opti_manifest, Path::new(&game.exe_path))?;
        guard.state.optiscaler_manifests.remove(&game_id);
        let _ = guard.save();
    }
    if let Some(mfg_manifest) = guard.state.mfg_unlocker_manifests.get(&game_id).cloned() {
        uninstall_mfg_unlocker(&mfg_manifest, Path::new(&game.exe_path))?;
        guard.state.mfg_unlocker_manifests.remove(&game_id);
        let _ = guard.save();
    }

    let req = InstallRequest {
        game_id: game.id.clone(),
        game_name: game.name.clone(),
        game_root: PathBuf::from(&game.root_dir),
        exe_path: PathBuf::from(&game.exe_path),
        proxy_name,
        config,
        confirm_anticheat,
        allow_backup_foreign,
        upgrade_gen_a_dlssg_path,
    };

    let mut manifest = match install_mod(&req, &pkg, &backups_dir, &guard.state.known_hashes) {
        Ok(m) => m,
        Err(AppError::AccessDenied(_)) => {
            let res = dispatch_elevated_operation(ElevatedOperation::Install {
                req,
                pkg: pkg.clone(),
                backups_dir,
                known_hashes: guard.state.known_hashes.clone(),
            })?;
            res.manifest
                .ok_or_else(|| AppError::Validation("Missing install manifest".into()))?
        }
        Err(e) => return Err(e),
    };

    // Preserve prior backup records on reinstall so original game files are never orphaned
    if let Some(prev) = guard.state.manifests.get(&game_id) {
        for old_bak in &prev.backups {
            if !manifest
                .backups
                .iter()
                .any(|b| b.backup_path == old_bak.backup_path)
            {
                manifest.backups.push(old_bak.clone());
            }
        }
    }

    guard.state.manifests.insert(game_id.clone(), manifest);
    guard.save()?;
    guard.analyze_by_id(&game_id)
}

#[tauri::command]
fn apply_game_ini(
    game_id: String,
    config: IniConfig,
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<GameAnalysis, AppError> {
    let guard = ctx
        .lock()
        .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
    let game = guard.find_game(&game_id)?;
    let exe_dir = Path::new(&game.exe_path)
        .parent()
        .unwrap_or_else(|| Path::new(&game.root_dir))
        .to_path_buf();
    let caps = guard
        .active_package()
        .map(|p| p.capabilities)
        .unwrap_or(PackageCapabilities {
            has_xefg: true,
            has_sr: false,
            has_rr: false,
        });

    if let Err(AppError::AccessDenied(_)) = apply_ini_only(&exe_dir, &config, &caps) {
        dispatch_elevated_operation(ElevatedOperation::ApplyIni {
            exe_dir,
            cfg: config,
            caps,
        })?;
    }
    guard.analyze_by_id(&game_id)
}

#[tauri::command]
fn upgrade_game_mod(
    game_id: String,
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<GameAnalysis, AppError> {
    let mut guard = ctx
        .lock()
        .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
    let game = guard.find_game(&game_id)?;
    if installer::is_game_exe_running(Path::new(&game.exe_path)) {
        return Err(AppError::GameRunning(game.exe_path));
    }
    let pkg = guard
        .active_package()
        .ok_or_else(|| AppError::Validation("No active package selected".into()))?;
    let analysis = guard.analyze_by_id(&game_id)?;
    let current_proxy = analysis
        .installed_proxy
        .unwrap_or_else(|| "version.dll".into());
    let exe_dir = PathBuf::from(&analysis.exe_dir);

    let mut manifest = match upgrade_mod(&exe_dir, &game.id, &current_proxy, &pkg) {
        Ok(m) => m,
        Err(AppError::AccessDenied(_)) => {
            let res = dispatch_elevated_operation(ElevatedOperation::Upgrade {
                exe_dir,
                game_id: game.id.clone(),
                current_proxy,
                pkg: pkg.clone(),
            })?;
            res.manifest
                .ok_or_else(|| AppError::Validation("Missing upgrade manifest".into()))?
        }
        Err(e) => return Err(e),
    };

    if let Some(prev) = guard.state.manifests.get(&game_id) {
        manifest.backups = prev.backups.clone();
    }
    guard.state.manifests.insert(game_id.clone(), manifest);
    guard.save()?;
    guard.analyze_by_id(&game_id)
}

#[tauri::command]
fn switch_game_proxy(
    game_id: String,
    new_proxy: String,
    allow_backup_foreign: bool,
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<GameAnalysis, AppError> {
    let mut guard = ctx
        .lock()
        .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
    let game = guard.find_game(&game_id)?;
    if installer::is_game_exe_running(Path::new(&game.exe_path)) {
        return Err(AppError::GameRunning(game.exe_path));
    }
    let pkg = guard
        .active_package()
        .ok_or_else(|| AppError::Validation("No active package selected".into()))?;
    let analysis = guard.analyze_by_id(&game_id)?;
    let old_proxy = analysis
        .installed_proxy
        .unwrap_or_else(|| "version.dll".into());
    let exe_dir = PathBuf::from(&analysis.exe_dir);
    let backups_dir = guard.data_dir.join("backups").join(&game_id);

    let new_backups = match switch_proxy(
        &exe_dir,
        &old_proxy,
        &new_proxy,
        &pkg,
        &backups_dir,
        &guard.state.known_hashes,
        allow_backup_foreign,
    ) {
        Ok(b) => b,
        Err(AppError::AccessDenied(_)) => {
            let res = dispatch_elevated_operation(ElevatedOperation::SwitchProxy {
                exe_dir,
                old_proxy,
                new_proxy: new_proxy.clone(),
                pkg: pkg.clone(),
                backups_dir,
                known_hashes: guard.state.known_hashes.clone(),
                allow_backup_foreign,
            })?;
            res.backups.unwrap_or_default()
        }
        Err(e) => return Err(e),
    };

    if let Some(manifest) = guard.state.manifests.get_mut(&game_id) {
        manifest.proxy_name = new_proxy;
        manifest.backups.extend(new_backups);
    }
    guard.save()?;
    guard.analyze_by_id(&game_id)
}

#[tauri::command]
fn uninstall_game_mod(
    game_id: String,
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<GameAnalysis, AppError> {
    let mut guard = ctx
        .lock()
        .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
    let game = guard.find_game(&game_id)?;
    if installer::is_game_exe_running(Path::new(&game.exe_path)) {
        return Err(AppError::GameRunning(game.exe_path));
    }

    let analysis = guard.analyze_by_id(&game_id)?;
    let exe_dir = PathBuf::from(&analysis.exe_dir);

    let mut proxies_to_remove: Vec<String> = Vec::new();
    if let Some(p) = analysis.installed_proxy {
        proxies_to_remove.push(p);
    }
    for lp in analysis.legacy_proxies {
        if !proxies_to_remove.contains(&lp) {
            proxies_to_remove.push(lp);
        }
    }
    // Safety filter: only remove known proxy filenames
    proxies_to_remove.retain(|p| PROXY_ORDER.iter().any(|k| k.eq_ignore_ascii_case(p)));

    let backups = guard
        .state
        .manifests
        .get(&game_id)
        .map(|m| m.backups.clone())
        .unwrap_or_default();

    if let Err(AppError::AccessDenied(_)) = uninstall_mod(&exe_dir, &proxies_to_remove, &backups) {
        dispatch_elevated_operation(ElevatedOperation::Uninstall {
            exe_dir,
            installed_proxies: proxies_to_remove,
            backups,
        })?;
    }

    guard.state.manifests.remove(&game_id);
    guard.save()?;
    guard.analyze_by_id(&game_id)
}

#[tauri::command]
fn inspect_game_log_cmd(
    game_id: String,
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<LogDiagnostics, AppError> {
    let guard = ctx
        .lock()
        .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
    let game = guard.find_game(&game_id)?;
    Ok(inspect_game_log(Path::new(&game.exe_path)))
}

#[tauri::command]
fn open_folder(path: String) -> Result<(), AppError> {
    let trimmed = path.trim();
    if trimmed.is_empty()
        || trimmed.starts_with('/')
        || trimmed.starts_with('-')
        || trimmed.starts_with(r"\\")
    {
        return Err(AppError::Validation("Invalid folder path".into()));
    }
    let p = Path::new(trimmed);
    if !p.is_dir() {
        return Err(AppError::NotFound(format!(
            "Folder does not exist: {trimmed}"
        )));
    }
    Command::new("explorer.exe").arg(p).spawn()?;
    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
enum LaunchTarget {
    SteamUri(String),
    Executable { exe: PathBuf, work_dir: PathBuf },
}

fn find_root_ue_bootstrapper(root_dir: &Path, exe_path: &Path) -> Option<PathBuf> {
    let exe_low = exe_path.to_string_lossy().to_ascii_lowercase();
    let is_deep_ue = exe_low.contains(r"\binaries\win64\")
        || exe_low.contains("/binaries/win64/")
        || exe_low.ends_with("-win64-shipping.exe");
    if !is_deep_ue {
        return None;
    }
    let blocked = [
        "unins",
        "uninstall",
        "crash",
        "redist",
        "prereq",
        "setup",
        "dxsetup",
        "vcredist",
        "easyanticheat",
        "battleye",
        "report",
    ];
    let mut candidates: Vec<PathBuf> = std::fs::read_dir(root_dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            if !p.is_file() {
                return false;
            }
            let name = p
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            name.ends_with(".exe") && !blocked.iter().any(|b| name.contains(b))
        })
        .collect();
    candidates.sort();
    if candidates.len() == 1 {
        return candidates.into_iter().next();
    }
    None
}

fn resolve_launch_target(game: Option<&GameEntry>, exe_path: &Path) -> LaunchTarget {
    if let Some(g) = game {
        if let Some(ref app_id) = g.steam_app_id {
            let trimmed = app_id.trim();
            if !trimmed.is_empty() && trimmed.chars().all(|c| c.is_ascii_digit()) {
                return LaunchTarget::SteamUri(format!("steam://rungameid/{trimmed}"));
            }
        }
        let root = Path::new(&g.root_dir);
        if let Some(boot) = find_root_ue_bootstrapper(root, exe_path) {
            return LaunchTarget::Executable {
                exe: boot,
                work_dir: root.to_path_buf(),
            };
        }
    }
    let work_dir = exe_path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    LaunchTarget::Executable {
        exe: exe_path.to_path_buf(),
        work_dir,
    }
}

#[tauri::command]
fn launch_game(
    exe_path: String,
    game_id: Option<String>,
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<(), AppError> {
    let game = match game_id {
        Some(id) => {
            let guard = ctx
                .lock()
                .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
            Some(guard.find_game(&id)?)
        }
        None => {
            return Err(AppError::Validation(
                "Missing gameId for game launch".into(),
            ));
        }
    };
    let resolved_exe = game
        .as_ref()
        .map(|g| PathBuf::from(&g.exe_path))
        .unwrap_or_else(|| PathBuf::from(&exe_path));
    let target = resolve_launch_target(game.as_ref(), &resolved_exe);
    match target {
        LaunchTarget::SteamUri(uri) => shell_open_target(&uri),
        LaunchTarget::Executable { exe, work_dir } => {
            let is_exe = exe
                .extension()
                .and_then(|s| s.to_str())
                .map(|s| s.eq_ignore_ascii_case("exe"))
                .unwrap_or(false);
            if !exe.is_file() || !is_exe {
                return Err(AppError::NotFound(format!(
                    "Game executable not found: {}",
                    exe.display()
                )));
            }
            shell_open_with_dir(&exe.to_string_lossy(), Some(&work_dir)).or_else(|_| {
                let mut cmd = Command::new(&exe);
                cmd.current_dir(&work_dir);
                cmd.spawn()?;
                Ok(())
            })
        }
    }
}

pub(crate) fn shell_open_target(target_str: &str) -> Result<(), AppError> {
    shell_open_with_dir(target_str, None)
}

fn shell_open_with_dir(target_str: &str, work_dir: Option<&Path>) -> Result<(), AppError> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let verb: Vec<u16> = std::ffi::OsStr::new("open")
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let target: Vec<u16> = std::ffi::OsStr::new(target_str)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let dir_wide: Option<Vec<u16>> = work_dir.map(|d| {
        d.as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    });
    let dir_ptr = dir_wide
        .as_ref()
        .map(|v| v.as_ptr())
        .unwrap_or(std::ptr::null());

    let res = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            target.as_ptr(),
            std::ptr::null(),
            dir_ptr,
            SW_SHOWNORMAL,
        )
    };
    if (res as isize) <= 32 {
        return Err(AppError::Validation(format!(
            "Failed to launch target in Windows (code {})",
            res as isize
        )));
    }
    Ok(())
}

#[tauri::command]
fn open_external_url(url: String) -> Result<(), AppError> {
    let trimmed = url.trim();
    if !trimmed.starts_with("https://")
        || trimmed.chars().any(|c| c.is_control() || c == '"' || c == '\'')
    {
        return Err(AppError::Validation(
            "Only valid https:// URLs are allowed".into(),
        ));
    }
    shell_open_target(trimmed)
}

#[tauri::command]
fn open_hags_settings() -> Result<(), AppError> {
    shell_open_target("ms-settings:display-advancedgraphics")
}

#[tauri::command]
async fn get_game_artwork(
    game_id: String,
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<GameArtwork, AppError> {
    let (game, cache_dir) = {
        let guard = ctx
            .lock()
            .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
        (
            guard.find_game(&game_id)?,
            guard.data_dir.join("cache").join("artwork"),
        )
    };
    tauri::async_runtime::spawn_blocking(move || load_game_artwork(&game, &cache_dir))
        .await
        .map_err(|e| AppError::Validation(format!("Artwork task failed: {e}")))
}

#[tauri::command]
async fn check_app_update_cmd() -> Result<AppUpdateInfo, AppError> {
    let current = env!("CARGO_PKG_VERSION").to_string();
    tauri::async_runtime::spawn_blocking(move || check_app_update(&current))
        .await
        .map_err(|e| AppError::Validation(format!("Update check task failed: {e}")))
}

#[tauri::command]
async fn install_app_update_cmd(
    app: tauri::AppHandle,
    _download_url: Option<String>,
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<(), AppError> {
    let updates_dir = {
        let guard = ctx
            .lock()
            .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
        guard.data_dir.join("cache").join("updates")
    };

    // Always resolve authoritative update asset URL from official GitHub release API
    let current = env!("CARGO_PKG_VERSION").to_string();
    let dest = tauri::async_runtime::spawn_blocking(move || -> Result<PathBuf, AppError> {
        let info = check_app_update(&current);
        let url = info.download_url.ok_or_else(|| {
            AppError::Validation("No verified FrameShift update installer available".into())
        })?;
        if !url.starts_with("https://github.com/berylm7/FrameShift/releases/") {
            return Err(AppError::Validation("Unexpected update URL host".into()));
        }
        let raw_leaf = url
            .split('?')
            .next()
            .unwrap_or("")
            .rsplit('/')
            .next()
            .unwrap_or("FrameShift-setup.exe");
        let clean_name: String = raw_leaf
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-' || *c == '_')
            .collect();
        let filename = if clean_name.to_ascii_lowercase().ends_with(".exe")
            && !clean_name.contains("..")
        {
            clean_name
        } else {
            "FrameShift-setup.exe".into()
        };
        let dest = updates_dir.join(filename);
        download_release_zip(&url, &dest)?;
        Ok(dest)
    })
    .await
    .map_err(|e| AppError::Validation(format!("Update download task failed: {e}")))??;

    // Launch NSIS installer in passive update mode with auto-relaunch:
    //   /P      = passive progress UI only (no wizard clicks or reinstall prompts)
    //   /UPDATE = clean in-place upgrade preserving settings & shortcuts
    //   /R      = automatically relaunch the updated FrameShift when finished
    Command::new(&dest)
        .args(["/P", "/UPDATE", "/R"])
        .spawn()?;

    // Exit the current running instance right away so the installer replaces frameshift.exe cleanly
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(200));
        app.exit(0);
    });

    Ok(())
}

#[tauri::command]
fn get_game_dlss_preset_cmd(
    game_id: String,
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<DlssPresetStatus, AppError> {
    let game = {
        let guard = ctx
            .lock()
            .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
        guard.find_game(&game_id)?
    };
    let exe_name = Path::new(&game.exe_path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    if exe_name.is_empty() {
        return Ok(DlssPresetStatus {
            supported: false,
            preset: DlssPresetOverride::Default,
            has_driver_profile: false,
        });
    }
    Ok(read_game_dlss_preset(exe_name))
}

#[tauri::command]
fn set_game_dlss_preset_cmd(
    game_id: String,
    preset: DlssPresetOverride,
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<DlssPresetStatus, AppError> {
    let game = {
        let guard = ctx
            .lock()
            .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
        guard.find_game(&game_id)?
    };
    let ac = crate::analyzer::detect_anticheat_for_game(
        &game.name,
        Path::new(&game.root_dir),
        Path::new(&game.exe_path),
    );
    if ac.detected {
        return Err(AppError::AntiCheatBlocked(ac.names.join(", ")));
    }
    let exe_name = Path::new(&game.exe_path)
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(|| AppError::Validation("Invalid game executable name".into()))?;
    set_game_dlss_preset(&game.name, exe_name, preset)
}

#[tauri::command]
fn get_game_dlss_mfg_override_cmd(
    game_id: String,
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<DlssMfgDriverStatus, AppError> {
    let game = {
        let guard = ctx
            .lock()
            .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
        guard.find_game(&game_id)?
    };
    let exe_name = Path::new(&game.exe_path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    if exe_name.is_empty() {
        return Ok(DlssMfgDriverStatus {
            supported: false,
            mode: DlssMfgDriverOverride::Default,
            has_driver_profile: false,
        });
    }
    Ok(read_game_dlss_mfg_override(exe_name))
}

#[tauri::command]
fn set_game_dlss_mfg_override_cmd(
    game_id: String,
    mode: DlssMfgDriverOverride,
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<DlssMfgDriverStatus, AppError> {
    let game = {
        let guard = ctx
            .lock()
            .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
        guard.find_game(&game_id)?
    };
    let ac = crate::analyzer::detect_anticheat_for_game(
        &game.name,
        Path::new(&game.root_dir),
        Path::new(&game.exe_path),
    );
    if ac.detected {
        return Err(AppError::AntiCheatBlocked(ac.names.join(", ")));
    }
    let exe_name = Path::new(&game.exe_path)
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(|| AppError::Validation("Invalid game executable name".into()))?;
    set_game_dlss_mfg_override(&game.name, exe_name, mode)
}

#[tauri::command]
fn restore_all_games_cmd(
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<RestoreAllSummary, AppError> {
    let mut guard = ctx
        .lock()
        .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
    let games = guard.games_cache.clone();
    let backups_dir = guard.data_dir.join("backups");

    let mut restored_frame_gen = 0usize;
    let mut restored_dlls = 0usize;
    let mut skipped = 0usize;
    let mut cleared_manifests = Vec::new();

    for game in &games {
        // 1. Restore Frame Gen install if present
        if let Ok(analysis) = guard.analyze_by_id(&game.id) {
            if analysis.installed {
                let exe_dir = PathBuf::from(&analysis.exe_dir);
                let mut proxies: Vec<String> = Vec::new();
                if let Some(ref p) = analysis.installed_proxy {
                    proxies.push(p.clone());
                }
                for lp in &analysis.legacy_proxies {
                    if !proxies.contains(lp) {
                        proxies.push(lp.clone());
                    }
                }
                proxies.retain(|p| PROXY_ORDER.iter().any(|k| k.eq_ignore_ascii_case(p)));
                let backups = guard
                    .state
                    .manifests
                    .get(&game.id)
                    .map(|m| m.backups.clone())
                    .unwrap_or_default();

                match uninstall_mod(&exe_dir, &proxies, &backups) {
                    Ok(()) => {
                        restored_frame_gen += 1;
                        cleared_manifests.push(game.id.clone());
                    }
                    Err(AppError::AccessDenied(_)) => {
                        if dispatch_elevated_operation(ElevatedOperation::Uninstall {
                            exe_dir,
                            installed_proxies: proxies,
                            backups,
                        })
                        .is_ok()
                        {
                            restored_frame_gen += 1;
                            cleared_manifests.push(game.id.clone());
                        } else {
                            skipped += 1;
                        }
                    }
                    Err(_) => {
                        skipped += 1;
                    }
                }
            }
        }

        // 2. Restore any OptiScaler install for this game
        if let Some(opti_manifest) = guard.state.optiscaler_manifests.get(&game.id).cloned() {
            match uninstall_optiscaler(&opti_manifest, Path::new(&game.exe_path)) {
                Ok(()) => {
                    restored_frame_gen += 1;
                    guard.state.optiscaler_manifests.remove(&game.id);
                }
                Err(_) => {
                    skipped += 1;
                }
            }
        }

        // 2b. Restore any MFG Unlocker install for this game
        if let Some(mfg_manifest) = guard.state.mfg_unlocker_manifests.get(&game.id).cloned() {
            match uninstall_mfg_unlocker(&mfg_manifest, Path::new(&game.exe_path)) {
                Ok(()) => {
                    restored_frame_gen += 1;
                    guard.state.mfg_unlocker_manifests.remove(&game.id);
                }
                Err(_) => {
                    skipped += 1;
                }
            }
        }

        // 3. Restore any DLSS Swapper backups for this game
        let dlls = scan_game_swappable_dlls(Path::new(&game.root_dir), &backups_dir, &game.id);
        for dll in dlls {
            if !dll.has_backup {
                continue;
            }
            let dst = PathBuf::from(&dll.path);
            match restore_game_dll(
                Path::new(&game.exe_path),
                &game.id,
                dll.kind,
                &dst,
                &backups_dir,
            ) {
                Ok(()) => restored_dlls += 1,
                Err(AppError::AccessDenied(_)) => {
                    let bak = backups_dir
                        .join(&game.id)
                        .join("swapper")
                        .join(format!("{}_orig.dll", dll.kind.cache_key()));
                    if dispatch_elevated_operation(ElevatedOperation::SwapDll {
                        src_path: bak.clone(),
                        dst_path: dst,
                    })
                    .is_ok()
                    {
                        let _ = std::fs::remove_file(&bak);
                        restored_dlls += 1;
                    } else {
                        skipped += 1;
                    }
                }
                Err(_) => skipped += 1,
            }
        }
    }

    for id in cleared_manifests {
        guard.state.manifests.remove(&id);
    }
    let _ = guard.save();

    Ok(RestoreAllSummary {
        restored_frame_gen,
        restored_dlls,
        skipped,
    })
}

#[tauri::command]
async fn get_dlss_manifest(
    force_refresh: bool,
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<DlssManifestSummary, AppError> {
    let data_dir = {
        let guard = ctx
            .lock()
            .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
        guard.data_dir.clone()
    };
    tauri::async_runtime::spawn_blocking(move || fetch_or_load_manifest(&data_dir, force_refresh))
        .await
        .map_err(|e| AppError::Validation(format!("DLSS manifest task failed: {e}")))?
}

#[tauri::command]
fn scan_game_dlss_dlls(
    game_id: String,
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<Vec<GameSwappableDll>, AppError> {
    let guard = ctx
        .lock()
        .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
    let game = guard.find_game(&game_id)?;
    let backups_dir = guard.data_dir.join("backups");
    Ok(scan_game_swappable_dlls(
        Path::new(&game.root_dir),
        &backups_dir,
        &game.id,
    ))
}

#[tauri::command]
async fn swap_game_dlss_cmd(
    game_id: String,
    target_path: String,
    record: ManifestDllRecord,
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<Vec<GameSwappableDll>, AppError> {
    let (game, data_dir) = {
        let guard = ctx
            .lock()
            .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
        (guard.find_game(&game_id)?, guard.data_dir.clone())
    };
    tauri::async_runtime::spawn_blocking(move || -> Result<Vec<GameSwappableDll>, AppError> {
        let cache_dir = data_dir.join("dlss_cache");
        let backups_dir = data_dir.join("backups");
        let verified_record = resolve_authoritative_record(&data_dir, &record)?;
        let dst = validate_swappable_target_path(
            Path::new(&game.root_dir),
            Path::new(&target_path),
            verified_record.kind,
        )?;

        match swap_game_dll(
            &game.name,
            Path::new(&game.root_dir),
            Path::new(&game.exe_path),
            &game.id,
            &dst,
            &verified_record,
            &cache_dir,
            &backups_dir,
        ) {
            Ok(()) => {}
            Err(AppError::AccessDenied(_)) => {
                let src = ensure_cached_dll(&verified_record, &cache_dir)?;
                dispatch_elevated_operation(ElevatedOperation::SwapDll {
                    src_path: src,
                    dst_path: dst,
                })?;
            }
            Err(e) => return Err(e),
        }

        Ok(scan_game_swappable_dlls(
            Path::new(&game.root_dir),
            &backups_dir,
            &game.id,
        ))
    })
    .await
    .map_err(|e| AppError::Validation(format!("DLSS swap task failed: {e}")))?
}

#[tauri::command]
async fn restore_game_dlss_cmd(
    game_id: String,
    kind: SwappableDllKind,
    target_path: String,
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<Vec<GameSwappableDll>, AppError> {
    let (game, data_dir) = {
        let guard = ctx
            .lock()
            .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
        (guard.find_game(&game_id)?, guard.data_dir.clone())
    };
    tauri::async_runtime::spawn_blocking(move || -> Result<Vec<GameSwappableDll>, AppError> {
        let backups_dir = data_dir.join("backups");
        let dst =
            validate_swappable_target_path(Path::new(&game.root_dir), Path::new(&target_path), kind)?;

        match restore_game_dll(Path::new(&game.exe_path), &game.id, kind, &dst, &backups_dir) {
            Ok(()) => {}
            Err(AppError::AccessDenied(_)) => {
                let bak = backups_dir
                    .join(&game.id)
                    .join("swapper")
                    .join(format!("{}_orig.dll", kind.cache_key()));
                dispatch_elevated_operation(ElevatedOperation::SwapDll {
                    src_path: bak.clone(),
                    dst_path: dst,
                })?;
                let _ = std::fs::remove_file(&bak);
            }
            Err(e) => return Err(e),
        }

        Ok(scan_game_swappable_dlls(
            Path::new(&game.root_dir),
            &backups_dir,
            &game.id,
        ))
    })
    .await
    .map_err(|e| AppError::Validation(format!("DLSS restore task failed: {e}")))?
}

#[tauri::command]
async fn auto_sync_engine_package(
    force: bool,
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<AutoUpdateResult, AppError> {
    const CHECK_COOLDOWN_SECS: u64 = 6 * 3600;
    let now_ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let (data_dir, active_version, last_check_ts, has_any_package) = {
        let guard = ctx
            .lock()
            .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
        let active_ver = guard.active_package().map(|p| p.version);
        let has_pkg = !guard.state.packages.is_empty();
        (
            guard.data_dir.clone(),
            active_ver,
            guard.state.last_engine_check_ts,
            has_pkg,
        )
    };

    if !force && has_any_package && now_ts.saturating_sub(last_check_ts) < CHECK_COOLDOWN_SECS {
        return Ok(AutoUpdateResult {
            status: "up_to_date".into(),
            version: active_version,
            package: None,
        });
    }

    let pkgs_dir = data_dir.join("packages");
    let cache_dir = data_dir.join("cache").join("engine");
    let active_ver_bg = active_version.clone();

    let bg_outcome = tauri::async_runtime::spawn_blocking(move || {
        match fetch_latest_github_release() {
            Ok(release) => {
                if !should_update_engine(active_ver_bg.as_deref(), &release.tag) {
                    return Ok((false, Some(release.tag), None));
                }
                let tmp_zip = cache_dir.join(&release.asset_name);
                download_release_zip(&release.download_url, &tmp_zip)?;
                let imported = import_package_zip(&tmp_zip, &pkgs_dir);
                let _ = std::fs::remove_file(&tmp_zip);
                let (info, hashes) = imported?;
                Ok((true, Some(info.version.clone()), Some((info, hashes))))
            }
            Err(net_err) => {
                // Offline fallback on first run: silently import a local archive if present in Downloads
                if !has_any_package {
                    for local_zip in detect_download_zips(&default_download_search_dirs()) {
                        if let Ok((info, hashes)) = import_package_zip(&local_zip, &pkgs_dir) {
                            return Ok((true, Some(info.version.clone()), Some((info, hashes))));
                        }
                    }
                }
                Err(net_err)
            }
        }
    })
    .await
    .map_err(|e| AppError::Validation(format!("Auto-update task panicked: {e}")))?;

    match bg_outcome {
        Ok((true, ver, Some((info, hashes)))) => {
            let mut guard = ctx
                .lock()
                .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
            for (h, label) in hashes {
                guard.state.known_hashes.insert(h, label);
            }
            guard.state.active_package_id = Some(info.id.clone());
            guard.state.packages.insert(0, info.clone());
            guard.state.last_engine_check_ts = now_ts;
            guard.save()?;
            Ok(AutoUpdateResult {
                status: "updated".into(),
                version: ver,
                package: Some(info),
            })
        }
        Ok((_, ver, _)) => {
            let mut guard = ctx
                .lock()
                .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
            guard.state.last_engine_check_ts = now_ts;
            let _ = guard.save();
            Ok(AutoUpdateResult {
                status: "up_to_date".into(),
                version: ver.or(active_version),
                package: None,
            })
        }
        Err(_) => Ok(AutoUpdateResult {
            status: "offline".into(),
            version: active_version,
            package: None,
        }),
    }
}

#[tauri::command]
async fn auto_sync_optiscaler_cmd(
    force: bool,
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<Option<OptiScalerPackageInfo>, AppError> {
    const CHECK_COOLDOWN_SECS: u64 = 12 * 3600;
    let now_ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let (data_dir, current_pkg, last_check) = {
        let guard = ctx
            .lock()
            .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
        (
            guard.data_dir.clone(),
            guard.state.optiscaler_package.clone(),
            guard.state.last_optiscaler_check_ts,
        )
    };

    let has_valid = current_pkg
        .as_ref()
        .map(|p| Path::new(&p.root_dir).join("OptiScaler.dll").is_file())
        .unwrap_or(false);

    if !force && has_valid && now_ts.saturating_sub(last_check) < CHECK_COOLDOWN_SECS {
        return Ok(current_pkg);
    }

    let current_ver = current_pkg.as_ref().map(|p| p.version.clone());
    let opti_root = data_dir.join("optiscaler");
    let cache_dir = data_dir.join("cache").join("optiscaler");

    let fetched = tauri::async_runtime::spawn_blocking(move || {
        let release = fetch_latest_optiscaler_release()?;
        if has_valid
            && current_ver
                .as_deref()
                .map(|v| v.eq_ignore_ascii_case(&release.tag))
                .unwrap_or(false)
        {
            return Ok(None);
        }
        let archive_path = cache_dir.join(&release.asset_name);
        download_optiscaler_archive(&release.download_url, &archive_path)?;
        let extracted = extract_optiscaler_archive(&archive_path, &opti_root, &release.tag);
        let _ = std::fs::remove_file(&archive_path);
        extracted.map(Some)
    })
    .await
    .map_err(|e| AppError::Validation(format!("OptiScaler sync task failed: {e}")))?;

    match fetched {
        Ok(Some(info)) => {
            let mut guard = ctx
                .lock()
                .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
            guard.state.optiscaler_package = Some(info.clone());
            guard.state.last_optiscaler_check_ts = now_ts;
            guard.save()?;
            Ok(Some(info))
        }
        Ok(None) => {
            let mut guard = ctx
                .lock()
                .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
            guard.state.last_optiscaler_check_ts = now_ts;
            let _ = guard.save();
            Ok(current_pkg)
        }
        Err(e) => {
            if has_valid {
                Ok(current_pkg)
            } else if force {
                Err(e)
            } else {
                Ok(None)
            }
        }
    }
}

#[tauri::command]
fn get_optiscaler_status_cmd(
    game_id: String,
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<OptiScalerGameStatus, AppError> {
    let guard = ctx
        .lock()
        .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
    let game = guard.find_game(&game_id)?;
    let analysis = guard.analyze_by_id(&game_id)?;
    let sys = probe_system_readiness();
    Ok(build_optiscaler_status(
        &game,
        analysis.graphics_api,
        sys.gpu_family,
        guard.state.optiscaler_package.as_ref(),
        guard.state.optiscaler_manifests.get(&game_id),
    ))
}

#[tauri::command]
async fn install_optiscaler_cmd(
    game_id: String,
    config: OptiScalerConfig,
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<OptiScalerGameStatus, AppError> {
    // Ensure OptiScaler v0.9.5+ package is downloaded & cached first
    let pkg = match auto_sync_optiscaler_cmd(false, ctx.clone()).await? {
        Some(p) if Path::new(&p.root_dir).join("OptiScaler.dll").is_file() => p,
        _ => auto_sync_optiscaler_cmd(true, ctx.clone())
            .await?
            .ok_or_else(|| {
                AppError::Validation(
                    "Could not download OptiScaler — please check your internet connection.".into(),
                )
            })?,
    };

    let mut guard = ctx
        .lock()
        .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
    let game = guard.find_game(&game_id)?;
    let analysis = guard.analyze_by_id(&game_id)?;

    // Check anti-cheat & running game BEFORE removing any previous engine
    let ac = crate::analyzer::detect_anticheat_for_game(
        &game.name,
        Path::new(&game.root_dir),
        Path::new(&game.exe_path),
    );
    if ac.detected {
        return Err(AppError::AntiCheatBlocked(ac.names.join(", ")));
    }
    if installer::is_game_exe_running(Path::new(&game.exe_path)) {
        return Err(AppError::GameRunning(game.exe_path.clone()));
    }

    // Prevent conflict: cleanly remove dlssg_for_sm86 and MFG Unlocker first (propagate failures!)
    if analysis.installed {
        let exe_dir = PathBuf::from(&analysis.exe_dir);
        let mut proxies: Vec<String> = Vec::new();
        if let Some(ref p) = analysis.installed_proxy {
            proxies.push(p.clone());
        }
        for lp in &analysis.legacy_proxies {
            if !proxies.contains(lp) {
                proxies.push(lp.clone());
            }
        }
        proxies.retain(|p| PROXY_ORDER.iter().any(|k| k.eq_ignore_ascii_case(p)));
        let backups = guard
            .state
            .manifests
            .get(&game_id)
            .map(|m| m.backups.clone())
            .unwrap_or_default();
        uninstall_mod(&exe_dir, &proxies, &backups)?;
        guard.state.manifests.remove(&game_id);
        let _ = guard.save();
    }
    if let Some(mfg_manifest) = guard.state.mfg_unlocker_manifests.get(&game_id).cloned() {
        uninstall_mfg_unlocker(&mfg_manifest, Path::new(&game.exe_path))?;
        guard.state.mfg_unlocker_manifests.remove(&game_id);
        let _ = guard.save();
    }

    let backups_dir = guard.data_dir.join("backups");
    let prev = guard.state.optiscaler_manifests.get(&game_id).cloned();
    let manifest = install_optiscaler(&game, &pkg, &config, &backups_dir, prev.as_ref())?;
    guard
        .state
        .optiscaler_manifests
        .insert(game_id.clone(), manifest);
    guard.save()?;

    let sys = probe_system_readiness();
    Ok(build_optiscaler_status(
        &game,
        analysis.graphics_api,
        sys.gpu_family,
        guard.state.optiscaler_package.as_ref(),
        guard.state.optiscaler_manifests.get(&game_id),
    ))
}

#[tauri::command]
fn uninstall_optiscaler_cmd(
    game_id: String,
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<OptiScalerGameStatus, AppError> {
    let mut guard = ctx
        .lock()
        .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
    let game = guard.find_game(&game_id)?;
    let analysis = guard.analyze_by_id(&game_id)?;
    if let Some(manifest) = guard.state.optiscaler_manifests.get(&game_id).cloned() {
        uninstall_optiscaler(&manifest, Path::new(&game.exe_path))?;
        guard.state.optiscaler_manifests.remove(&game_id);
        guard.save()?;
    }
    let sys = probe_system_readiness();
    Ok(build_optiscaler_status(
        &game,
        analysis.graphics_api,
        sys.gpu_family,
        guard.state.optiscaler_package.as_ref(),
        guard.state.optiscaler_manifests.get(&game_id),
    ))
}

#[tauri::command]
async fn auto_sync_mfg_unlocker_cmd(
    force: bool,
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<Option<MfgUnlockerPackageInfo>, AppError> {
    const CHECK_COOLDOWN_SECS: u64 = 12 * 3600;
    let now_ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let (data_dir, current_pkg, last_check) = {
        let guard = ctx
            .lock()
            .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
        (
            guard.data_dir.clone(),
            guard.state.mfg_unlocker_package.clone(),
            guard.state.last_mfg_unlocker_check_ts,
        )
    };

    let has_valid = current_pkg
        .as_ref()
        .map(|p| Path::new(&p.dll_path).is_file())
        .unwrap_or(false);

    if !force && has_valid && now_ts.saturating_sub(last_check) < CHECK_COOLDOWN_SECS {
        return Ok(current_pkg);
    }

    let current_ver = current_pkg.as_ref().map(|p| p.version.clone());
    let mfg_root = data_dir.join("mfg_unlocker");
    let cache_dir = data_dir.join("cache").join("mfg_unlocker");

    let fetched = tauri::async_runtime::spawn_blocking(move || {
        let release = fetch_latest_mfg_unlocker_release()?;
        if has_valid
            && current_ver
                .as_deref()
                .map(|v| v.eq_ignore_ascii_case(&release.tag))
                .unwrap_or(false)
        {
            return Ok(None);
        }
    // Fail closed if SHA256SUMS.txt is published by the release but cannot be fetched
    let hashes = match release.sha256sums_url.as_deref() {
        Some(u) => Some(fetch_sha256sums(u)?),
        None => None,
    };
        let archive_path = cache_dir.join(&release.asset_name);
        download_mfg_unlocker_archive(&release.download_url, &archive_path)?;
        let extracted = extract_mfg_unlocker_archive(
            &archive_path,
            &mfg_root,
            &release.tag,
            hashes.as_ref(),
        );
        let _ = std::fs::remove_file(&archive_path);
        extracted.map(Some)
    })
    .await
    .map_err(|e| AppError::Validation(format!("MFG Unlocker sync task failed: {e}")))?;

    match fetched {
        Ok(Some(info)) => {
            let mut guard = ctx
                .lock()
                .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
            guard.state.mfg_unlocker_package = Some(info.clone());
            guard.state.last_mfg_unlocker_check_ts = now_ts;
            guard.save()?;
            Ok(Some(info))
        }
        Ok(None) => {
            let mut guard = ctx
                .lock()
                .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
            guard.state.last_mfg_unlocker_check_ts = now_ts;
            let _ = guard.save();
            Ok(current_pkg)
        }
        Err(e) => {
            if has_valid {
                Ok(current_pkg)
            } else if force {
                Err(e)
            } else {
                Ok(None)
            }
        }
    }
}

#[tauri::command]
fn get_mfg_unlocker_status_cmd(
    game_id: String,
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<MfgUnlockerGameStatus, AppError> {
    let guard = ctx
        .lock()
        .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
    let game = guard.find_game(&game_id)?;
    let analysis = guard.analyze_by_id(&game_id)?;
    Ok(build_mfg_unlocker_status(
        &game,
        analysis.graphics_api,
        guard.state.mfg_unlocker_package.as_ref(),
        guard.state.mfg_unlocker_manifests.get(&game_id),
    ))
}

#[tauri::command]
async fn install_mfg_unlocker_cmd(
    game_id: String,
    proxy_name: String,
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<MfgUnlockerGameStatus, AppError> {
    let pkg = match auto_sync_mfg_unlocker_cmd(false, ctx.clone()).await? {
        Some(p) if Path::new(&p.dll_path).is_file() => p,
        _ => auto_sync_mfg_unlocker_cmd(true, ctx.clone())
            .await?
            .ok_or_else(|| {
                AppError::Validation(
                    "Could not download MFG Unlocker — please check your internet connection."
                        .into(),
                )
            })?,
    };

    let mut guard = ctx
        .lock()
        .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
    let game = guard.find_game(&game_id)?;
    let analysis = guard.analyze_by_id(&game_id)?;

    // Check anti-cheat & running game BEFORE removing any previous engine
    let ac = crate::analyzer::detect_anticheat_for_game(
        &game.name,
        Path::new(&game.root_dir),
        Path::new(&game.exe_path),
    );
    if ac.detected {
        return Err(AppError::AntiCheatBlocked(ac.names.join(", ")));
    }
    if installer::is_game_exe_running(Path::new(&game.exe_path)) {
        return Err(AppError::GameRunning(game.exe_path.clone()));
    }

    // Prevent conflict: cleanly remove dlssg_for_sm86 and OptiScaler first (propagate failures!)
    if analysis.installed {
        let exe_dir = PathBuf::from(&analysis.exe_dir);
        let mut proxies: Vec<String> = Vec::new();
        if let Some(ref p) = analysis.installed_proxy {
            proxies.push(p.clone());
        }
        for lp in &analysis.legacy_proxies {
            if !proxies.contains(lp) {
                proxies.push(lp.clone());
            }
        }
        proxies.retain(|p| PROXY_ORDER.iter().any(|k| k.eq_ignore_ascii_case(p)));
        let backups = guard
            .state
            .manifests
            .get(&game_id)
            .map(|m| m.backups.clone())
            .unwrap_or_default();
        uninstall_mod(&exe_dir, &proxies, &backups)?;
        guard.state.manifests.remove(&game_id);
        let _ = guard.save();
    }
    if let Some(opti_manifest) = guard.state.optiscaler_manifests.get(&game_id).cloned() {
        uninstall_optiscaler(&opti_manifest, Path::new(&game.exe_path))?;
        guard.state.optiscaler_manifests.remove(&game_id);
        let _ = guard.save();
    }

    let backups_dir = guard.data_dir.join("backups");
    let prev = guard.state.mfg_unlocker_manifests.get(&game_id).cloned();
    let manifest = install_mfg_unlocker(&game, &pkg, &proxy_name, &backups_dir, prev.as_ref())?;
    guard
        .state
        .mfg_unlocker_manifests
        .insert(game_id.clone(), manifest);
    guard.save()?;

    Ok(build_mfg_unlocker_status(
        &game,
        analysis.graphics_api,
        guard.state.mfg_unlocker_package.as_ref(),
        guard.state.mfg_unlocker_manifests.get(&game_id),
    ))
}

#[tauri::command]
fn uninstall_mfg_unlocker_cmd(
    game_id: String,
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<MfgUnlockerGameStatus, AppError> {
    let mut guard = ctx
        .lock()
        .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
    let game = guard.find_game(&game_id)?;
    let analysis = guard.analyze_by_id(&game_id)?;
    if let Some(manifest) = guard.state.mfg_unlocker_manifests.get(&game_id).cloned() {
        uninstall_mfg_unlocker(&manifest, Path::new(&game.exe_path))?;
        guard.state.mfg_unlocker_manifests.remove(&game_id);
        guard.save()?;
    }

    Ok(build_mfg_unlocker_status(
        &game,
        analysis.graphics_api,
        guard.state.mfg_unlocker_package.as_ref(),
        guard.state.mfg_unlocker_manifests.get(&game_id),
    ))
}

#[tauri::command]
async fn get_arabic_catalog_cmd(
    force_refresh: bool,
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<ArabicCatalog, AppError> {
    let data_dir = {
        let guard = ctx
            .lock()
            .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
        guard.data_dir.clone()
    };
    tauri::async_runtime::spawn_blocking(move || {
        fetch_or_load_arabic_catalog(&data_dir, force_refresh)
    })
    .await
    .map_err(|e| AppError::Validation(format!("Arabic catalog task failed: {e}")))?
}

#[tauri::command]
fn get_installed_arabic_patches_cmd(
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<Vec<ArabicPatchManifest>, AppError> {
    let guard = ctx
        .lock()
        .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
    Ok(guard.state.arabic_manifests.values().cloned().collect())
}

#[tauri::command]
async fn install_arabic_patch_cmd(
    entry: ArabicPatchEntry,
    game_root: String,
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<ArabicPatchManifest, AppError> {
    let root_bg = PathBuf::from(&game_root);
    if !root_bg.is_dir() {
        return Err(AppError::NotFound(format!(
            "Game folder does not exist: {game_root}"
        )));
    }
    let (data_dir, backups_dir, cache_dir, existing_manifest) = {
        let guard = ctx
            .lock()
            .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
        (
            guard.data_dir.clone(),
            guard.data_dir.join("backups"),
            guard.data_dir.join("cache"),
            guard.state.arabic_manifests.get(&entry.id).cloned(),
        )
    };

    let entry_id = entry.id.clone();
    let manifest = tauri::async_runtime::spawn_blocking(move || -> Result<ArabicPatchManifest, AppError> {
        // Resolve authoritative entry from official Arabic catalog (never trust frontend URLs/hashes)
        let catalog = fetch_or_load_arabic_catalog(&data_dir, false)?;
        let verified_entry = catalog
            .games
            .into_iter()
            .find(|e| e.id == entry_id)
            .ok_or_else(|| {
                AppError::NotFound(format!("Arabic patch '{entry_id}' not found in catalog"))
            })?;
        if let Some(prev) = existing_manifest {
            uninstall_arabic_patch(&prev)?;
        }
        install_arabic_patch_from_catalog(&verified_entry, &root_bg, &backups_dir, &cache_dir)
    })
    .await
    .map_err(|e| AppError::Validation(format!("Arabic install task failed: {e}")))??;

    let mut guard = ctx
        .lock()
        .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
    guard
        .state
        .arabic_manifests
        .insert(manifest.patch_key.clone(), manifest.clone());
    guard.save()?;
    Ok(manifest)
}

#[tauri::command]
async fn run_arabic_installer_cmd(
    entry: ArabicPatchEntry,
    game_root: Option<String>,
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<ArabicInstallerLaunchResult, AppError> {
    let (data_dir, backups_dir, cache_dir, existing_manifest) = {
        let guard = ctx
            .lock()
            .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
        (
            guard.data_dir.clone(),
            guard.data_dir.join("backups"),
            guard.data_dir.join("cache"),
            guard.state.arabic_manifests.get(&entry.id).cloned(),
        )
    };

    let entry_id = entry.id.clone();
    let root_bg = game_root.map(PathBuf::from);
    let result = tauri::async_runtime::spawn_blocking(move || -> Result<ArabicInstallerLaunchResult, AppError> {
        // Resolve authoritative entry from official Arabic catalog (never trust frontend URLs/hashes)
        let catalog = fetch_or_load_arabic_catalog(&data_dir, false)?;
        let verified_entry = catalog
            .games
            .into_iter()
            .find(|e| e.id == entry_id)
            .ok_or_else(|| {
                AppError::NotFound(format!("Arabic installer '{entry_id}' not found in catalog"))
            })?;
        if let Some(prev) = existing_manifest {
            uninstall_arabic_patch(&prev)?;
        }
        run_arabic_installer_from_catalog(
            &verified_entry,
            root_bg.as_deref(),
            &backups_dir,
            &cache_dir,
        )
    })
    .await
    .map_err(|e| AppError::Validation(format!("Arabic installer task failed: {e}")))??;

    if let Some(ref manifest) = result.manifest {
        let mut guard = ctx
            .lock()
            .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
        guard
            .state
            .arabic_manifests
            .insert(manifest.patch_key.clone(), manifest.clone());
        guard.save()?;
    }

    Ok(result)
}

#[tauri::command]
fn install_local_arabic_patch_cmd(
    patch_path: String,
    game_root: String,
    game_name: String,
    game_id: String,
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<ArabicPatchManifest, AppError> {
    let mut guard = ctx
        .lock()
        .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
    let backups_dir = guard.data_dir.join("backups");
    let patch_key = format!("local-{game_id}");
    let manifest = install_arabic_patch_from_file(
        &patch_key,
        &game_name,
        Path::new(&game_root),
        Path::new(&patch_path),
        "",
        "auto_ue_mods",
        "Local",
        "Local file",
        &backups_dir,
    )?;
    guard
        .state
        .arabic_manifests
        .insert(manifest.patch_key.clone(), manifest.clone());
    guard.save()?;
    Ok(manifest)
}

#[tauri::command]
fn uninstall_arabic_patch_cmd(
    patch_key: String,
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<(), AppError> {
    let mut guard = ctx
        .lock()
        .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
    if let Some(manifest) = guard.state.arabic_manifests.get(&patch_key).cloned() {
        uninstall_arabic_patch(&manifest)?;
        guard.state.arabic_manifests.remove(&patch_key);
        guard.save()?;
    }
    Ok(())
}

#[tauri::command]
async fn get_save_catalog_cmd(
    force_refresh: bool,
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<SaveFileCatalog, AppError> {
    let data_dir = {
        let guard = ctx
            .lock()
            .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
        guard.data_dir.clone()
    };
    tauri::async_runtime::spawn_blocking(move || {
        fetch_or_load_save_catalog(&data_dir, force_refresh)
    })
    .await
    .map_err(|e| AppError::Validation(format!("Save catalog task failed: {e}")))?
}

#[tauri::command]
fn get_installed_saves_cmd(
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<Vec<SaveFileManifest>, AppError> {
    let guard = ctx
        .lock()
        .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
    Ok(guard.state.save_manifests.values().cloned().collect())
}

#[tauri::command]
fn resolve_save_path_cmd(
    save_path: String,
    steam_app_id: Option<String>,
    game_root: Option<String>,
) -> Result<ResolvedSavePath, AppError> {
    let root_pb = game_root.map(PathBuf::from);
    resolve_save_target_dir(&save_path, steam_app_id.as_deref(), root_pb.as_deref())
}

#[tauri::command]
async fn install_save_file_cmd(
    entry_id: String,
    target_dir: String,
    game_id: Option<String>,
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<SaveFileManifest, AppError> {
    let target_pb = PathBuf::from(&target_dir);
    validate_save_target_dir(&target_pb)?;

    let (data_dir, backups_dir, cache_dir, matched_game) = {
        let guard = ctx
            .lock()
            .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
        let matched = game_id
            .as_deref()
            .and_then(|gid| guard.find_game(gid).ok());
        (
            guard.data_dir.clone(),
            guard.data_dir.join("backups"),
            guard.data_dir.join("cache"),
            matched,
        )
    };

    let matched_root = matched_game.as_ref().map(|g| PathBuf::from(&g.root_dir));
    let matched_exe = matched_game.as_ref().map(|g| PathBuf::from(&g.exe_path));

    if let Some(ref exe) = matched_exe {
        if installer::is_game_exe_running(exe) {
            return Err(AppError::GameRunning(exe.to_string_lossy().to_string()));
        }
    }

    // 1. Download & verify the new save archive BEFORE modifying or restoring any existing saves
    let (verified_entry, tmp_file, ext) =
        tauri::async_runtime::spawn_blocking(move || {
            let catalog = fetch_or_load_save_catalog(&data_dir, false)?;
            let verified_entry = catalog
                .saves
                .into_iter()
                .find(|e| e.id == entry_id)
                .ok_or_else(|| {
                    AppError::NotFound(format!("Save file '{entry_id}' not found in catalog"))
                })?;
            let (tmp_file, ext) = download_and_verify_catalog_save(&verified_entry, &cache_dir)?;
            Ok::<_, AppError>((verified_entry, tmp_file, ext))
        })
        .await
        .map_err(|e| AppError::Validation(format!("Save file download task failed: {e}")))??;

    // 2. Restore any previously installed save targeting this same folder so the player's
    //    true original save is always preserved as the backup (even when switching chapters).
    let mut guard = ctx
        .lock()
        .map_err(|_| AppError::Validation("State lock poisoned".into()))?;

    let target_key = normalize_dir_key(&target_pb);
    let conflicting: Vec<(String, SaveFileManifest)> = guard
        .state
        .save_manifests
        .iter()
        .filter(|(k, m)| {
            *k == &verified_entry.id || normalize_dir_key(Path::new(&m.target_dir)) == target_key
        })
        .map(|(k, m)| (k.clone(), m.clone()))
        .collect();

    for (prev_key, prev_manifest) in conflicting {
        if let Err(e) = restore_save_backup(&prev_manifest, matched_exe.as_deref()) {
            let _ = std::fs::remove_file(&tmp_file);
            return Err(e);
        }
        guard.state.save_manifests.remove(&prev_key);
        let _ = guard.save();
    }

    let install_res = install_save_from_file(
        &verified_entry.id,
        &verified_entry.name,
        &verified_entry.title,
        &target_pb,
        &tmp_file,
        &ext,
        &verified_entry.version,
        &verified_entry.author,
        verified_entry.steam_app_id.clone(),
        matched_root.as_deref(),
        matched_exe.as_deref(),
        &backups_dir,
    );
    let _ = std::fs::remove_file(&tmp_file);
    let manifest = install_res?;

    guard
        .state
        .save_manifests
        .insert(manifest.save_key.clone(), manifest.clone());
    guard.save()?;
    Ok(manifest)
}

#[tauri::command]
fn install_local_save_file_cmd(
    save_path: String,
    target_dir: String,
    game_name: String,
    save_title: String,
    save_id: String,
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<SaveFileManifest, AppError> {
    let target_pb = PathBuf::from(&target_dir);
    validate_save_target_dir(&target_pb)?;

    let mut guard = ctx
        .lock()
        .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
    let backups_dir = guard.data_dir.join("backups");
    let save_key = format!("local-{save_id}");
    let target_key = normalize_dir_key(&target_pb);

    let conflicting: Vec<(String, SaveFileManifest)> = guard
        .state
        .save_manifests
        .iter()
        .filter(|(k, m)| {
            *k == &save_key || normalize_dir_key(Path::new(&m.target_dir)) == target_key
        })
        .map(|(k, m)| (k.clone(), m.clone()))
        .collect();

    for (prev_key, prev_manifest) in conflicting {
        restore_save_backup(&prev_manifest, None)?;
        guard.state.save_manifests.remove(&prev_key);
        let _ = guard.save();
    }

    let manifest = install_save_from_file(
        &save_key,
        &game_name,
        &save_title,
        &target_pb,
        Path::new(&save_path),
        "",
        "Local",
        "Local file",
        None,
        None,
        None,
        &backups_dir,
    )?;
    guard
        .state
        .save_manifests
        .insert(manifest.save_key.clone(), manifest.clone());
    guard.save()?;
    Ok(manifest)
}

#[tauri::command]
fn restore_save_file_cmd(
    save_key: String,
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<(), AppError> {
    let mut guard = ctx
        .lock()
        .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
    if let Some(manifest) = guard.state.save_manifests.get(&save_key).cloned() {
        let matched_exe = manifest
            .steam_app_id
            .as_deref()
            .and_then(|sid| {
                guard
                    .games_cache
                    .iter()
                    .find(|g| g.steam_app_id.as_deref() == Some(sid))
            })
            .map(|g| PathBuf::from(&g.exe_path));
        restore_save_backup(&manifest, matched_exe.as_deref())?;
        guard.state.save_manifests.remove(&save_key);
        guard.save()?;
    }
    Ok(())
}

#[tauri::command]
async fn export_save_folder_cmd(
    source_dir: String,
    dest_zip_path: String,
) -> Result<usize, AppError> {
    tauri::async_runtime::spawn_blocking(move || {
        export_save_folder_to_zip(Path::new(&source_dir), Path::new(&dest_zip_path))
    })
    .await
    .map_err(|e| AppError::Validation(format!("Save export task failed: {e}")))?
}

#[tauri::command]
fn get_mod_catalog_cmd() -> Vec<ModCatalogGame> {
    build_mod_catalog_games()
}

#[tauri::command]
fn get_game_mod_status_cmd(
    game_id: String,
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<GameModStatus, AppError> {
    let guard = ctx
        .lock()
        .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
    let game = guard.find_game(&game_id)?;
    let mods = guard
        .state
        .game_mods
        .get(&game_id)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    Ok(build_game_mod_status(&game, mods))
}

#[tauri::command]
async fn install_game_mod_file_cmd(
    game_id: String,
    file_path: String,
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<GameModStatus, AppError> {
    let (game, data_dir, active_proxies) = {
        let guard = ctx
            .lock()
            .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
        let game = guard.find_game(&game_id)?;
        (
            game,
            guard.data_dir.clone(),
            guard.active_frameshift_proxies_for(&game_id),
        )
    };

    let game_clone = game.clone();
    let src_pb = PathBuf::from(&file_path);
    let installed = tauri::async_runtime::spawn_blocking(move || {
        install_local_mod_for_game(&game_clone, &src_pb, &data_dir, &active_proxies)
    })
    .await
    .map_err(|e| AppError::Validation(format!("Mod install task failed: {e}")))??;

    let mut guard = ctx
        .lock()
        .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
    let list = guard.state.game_mods.entry(game_id.clone()).or_default();
    if let Some(ref pid) = installed.prerequisite_id {
        list.retain(|m| m.prerequisite_id.as_deref() != Some(pid.as_str()));
    }
    list.insert(0, installed);
    let snapshot = list.clone();
    guard.save()?;
    Ok(build_game_mod_status(&game, &snapshot))
}

#[tauri::command]
async fn install_mod_prerequisite_cmd(
    game_id: String,
    prerequisite_id: String,
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<GameModStatus, AppError> {
    let (game, data_dir, active_proxies) = {
        let guard = ctx
            .lock()
            .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
        let game = guard.find_game(&game_id)?;
        (
            game,
            guard.data_dir.clone(),
            guard.active_frameshift_proxies_for(&game_id),
        )
    };

    let game_clone = game.clone();
    let pid_clone = prerequisite_id.clone();
    let installed = tauri::async_runtime::spawn_blocking(move || {
        install_prerequisite_for_game(&game_clone, &pid_clone, &data_dir, &active_proxies)
    })
    .await
    .map_err(|e| AppError::Validation(format!("Prerequisite install task failed: {e}")))??;

    let mut guard = ctx
        .lock()
        .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
    let list = guard.state.game_mods.entry(game_id.clone()).or_default();
    list.retain(|m| m.prerequisite_id.as_deref() != Some(prerequisite_id.as_str()));
    list.push(installed);
    let snapshot = list.clone();
    guard.save()?;
    Ok(build_game_mod_status(&game, &snapshot))
}

#[tauri::command]
fn uninstall_game_mod_entry_cmd(
    game_id: String,
    mod_id: String,
    ctx: State<'_, Mutex<ManagerContext>>,
) -> Result<GameModStatus, AppError> {
    let mut guard = ctx
        .lock()
        .map_err(|_| AppError::Validation("State lock poisoned".into()))?;
    let game = guard.find_game(&game_id)?;
    let existing = guard
        .state
        .game_mods
        .get(&game_id)
        .cloned()
        .unwrap_or_default();
    if let Some(target) = existing.iter().find(|m| m.mod_id == mod_id) {
        uninstall_game_mod_entry(
            target,
            Path::new(&game.root_dir),
            Path::new(&game.exe_path),
            &existing,
        )?;
        let list = guard.state.game_mods.entry(game_id.clone()).or_default();
        list.retain(|m| m.mod_id != mod_id);
        let snapshot = list.clone();
        guard.save()?;
        return Ok(build_game_mod_status(&game, &snapshot));
    }
    Ok(build_game_mod_status(&game, &existing))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Mutex::new(ManagerContext::new()))
        .invoke_handler(tauri::generate_handler![
            get_bootstrap_state,
            set_language,
            import_package,
            set_active_package,
            delete_package,
            auto_sync_engine_package,
            auto_sync_optiscaler_cmd,
            get_optiscaler_status_cmd,
            install_optiscaler_cmd,
            uninstall_optiscaler_cmd,
            auto_sync_mfg_unlocker_cmd,
            get_mfg_unlocker_status_cmd,
            install_mfg_unlocker_cmd,
            uninstall_mfg_unlocker_cmd,
            get_arabic_catalog_cmd,
            get_installed_arabic_patches_cmd,
            install_arabic_patch_cmd,
            run_arabic_installer_cmd,
            install_local_arabic_patch_cmd,
            uninstall_arabic_patch_cmd,
            get_save_catalog_cmd,
            get_installed_saves_cmd,
            resolve_save_path_cmd,
            install_save_file_cmd,
            install_local_save_file_cmd,
            restore_save_file_cmd,
            export_save_folder_cmd,
            get_mod_catalog_cmd,
            get_game_mod_status_cmd,
            install_game_mod_file_cmd,
            install_mod_prerequisite_cmd,
            uninstall_game_mod_entry_cmd,
            scan_games,
            add_manual_game,
            remove_game,
            set_custom_scan_dirs,
            set_game_exe,
            analyze_game_cmd,
            get_preset_config,
            install_game_mod,
            apply_game_ini,
            upgrade_game_mod,
            switch_game_proxy,
            uninstall_game_mod,
            inspect_game_log_cmd,
            open_folder,
            launch_game,
            open_external_url,
            open_hags_settings,
            get_game_artwork,
            check_app_update_cmd,
            install_app_update_cmd,
            get_game_dlss_preset_cmd,
            set_game_dlss_preset_cmd,
            get_game_dlss_mfg_override_cmd,
            set_game_dlss_mfg_override_cmd,
            restore_all_games_cmd,
            get_dlss_manifest,
            scan_game_dlss_dlls,
            swap_game_dlss_cmd,
            restore_game_dlss_cmd,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod launch_tests {
    use super::*;
    use crate::models::{AntiCheatStatus, GameSource};
    use tempfile::tempdir;

    #[test]
    fn resolves_steam_uri_and_ue_root_bootstrapper_and_direct_exe() {
        let tmp = tempdir().unwrap();
        let root = tmp.path().join("PBZero");
        let bin = root.join("PBZero").join("Binaries").join("Win64");
        std::fs::create_dir_all(&bin).unwrap();
        let shipping = bin.join("PBZero-Win64-Shipping.exe");
        let bootstrapper = root.join("PBZero.exe");
        let uninst = root.join("unins000.exe");
        std::fs::write(&shipping, b"MZ").unwrap();
        std::fs::write(&bootstrapper, b"MZ").unwrap();
        std::fs::write(&uninst, b"MZ").unwrap();

        let steam_game = GameEntry {
            id: "steam-1".into(),
            name: "Phantom Blade Zero".into(),
            source: GameSource::Steam,
            root_dir: root.to_string_lossy().to_string(),
            exe_path: shipping.to_string_lossy().to_string(),
            candidate_exes: vec![shipping.to_string_lossy().to_string()],
            steam_app_id: Some("2456780".into()),
            anticheat: AntiCheatStatus::default(),
        };
        assert_eq!(
            resolve_launch_target(Some(&steam_game), &shipping),
            LaunchTarget::SteamUri("steam://rungameid/2456780".into())
        );

        let manual_ue = GameEntry {
            steam_app_id: None,
            source: GameSource::Manual,
            ..steam_game
        };
        assert_eq!(
            resolve_launch_target(Some(&manual_ue), &shipping),
            LaunchTarget::Executable {
                exe: bootstrapper.clone(),
                work_dir: root.clone(),
            }
        );

        let direct = tmp.path().join("IndieGame").join("game.exe");
        assert_eq!(
            resolve_launch_target(None, &direct),
            LaunchTarget::Executable {
                exe: direct.clone(),
                work_dir: tmp.path().join("IndieGame"),
            }
        );
    }
}
