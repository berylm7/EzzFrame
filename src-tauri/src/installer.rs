use crate::analyzer::{classify_existing_dll, detect_anticheat_for_game, PROXY_ORDER};
use crate::ini::{serialize_ini, validate_and_sanitize};
use crate::models::{
    AppError, ArabicPatchManifest, BackupRecord, GameEntry, IniConfig, InstallManifest,
    InstalledGameMod, MfgUnlockerManifest, MfgUnlockerPackageInfo, OptiScalerConfig,
    OptiScalerManifest, OptiScalerPackageInfo, PackageCapabilities, PackageInfo, ProxyRole,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use sysinfo::{ProcessesToUpdate, System};
use walkdir::WalkDir;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallRequest {
    pub game_id: String,
    #[serde(default)]
    pub game_name: String,
    pub game_root: PathBuf,
    pub exe_path: PathBuf,
    pub proxy_name: String,
    pub config: IniConfig,
    pub confirm_anticheat: bool,
    pub allow_backup_foreign: bool,
    #[serde(default)]
    pub upgrade_gen_a_dlssg_path: Option<PathBuf>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum ElevatedOperation {
    Install {
        req: InstallRequest,
        pkg: PackageInfo,
        backups_dir: PathBuf,
        known_hashes: HashMap<String, String>,
    },
    ApplyIni {
        exe_dir: PathBuf,
        cfg: IniConfig,
        caps: PackageCapabilities,
    },
    Upgrade {
        exe_dir: PathBuf,
        game_id: String,
        current_proxy: String,
        pkg: PackageInfo,
    },
    SwitchProxy {
        exe_dir: PathBuf,
        old_proxy: String,
        new_proxy: String,
        pkg: PackageInfo,
        backups_dir: PathBuf,
        known_hashes: HashMap<String, String>,
        allow_backup_foreign: bool,
    },
    Uninstall {
        exe_dir: PathBuf,
        installed_proxies: Vec<String>,
        backups: Vec<BackupRecord>,
    },
    SwapDll {
        src_path: PathBuf,
        dst_path: PathBuf,
    },
    InstallOptiScaler {
        game: GameEntry,
        pkg: OptiScalerPackageInfo,
        cfg: OptiScalerConfig,
        backups_dir: PathBuf,
        existing_manifest: Option<OptiScalerManifest>,
    },
    UninstallOptiScaler {
        manifest: OptiScalerManifest,
        exe_path: PathBuf,
    },
    InstallMfgUnlocker {
        game: GameEntry,
        pkg: MfgUnlockerPackageInfo,
        proxy_name: String,
        backups_dir: PathBuf,
        existing_manifest: Option<MfgUnlockerManifest>,
    },
    UninstallMfgUnlocker {
        manifest: MfgUnlockerManifest,
        exe_path: PathBuf,
    },
    InstallArabicPatchFromFile {
        patch_key: String,
        game_name: String,
        game_root: PathBuf,
        src_file: PathBuf,
        archive_type: String,
        install_subdir: String,
        version: String,
        translator: String,
        backups_dir: PathBuf,
        check_anticheat: bool,
        existing_manifest: Option<ArabicPatchManifest>,
    },
    UninstallArabicPatch {
        manifest: ArabicPatchManifest,
    },
    InstallLocalMod {
        game: GameEntry,
        src_file: PathBuf,
        data_dir: PathBuf,
        active_proxies: Vec<String>,
    },
    InstallModPrerequisite {
        game: GameEntry,
        prerequisite_id: String,
        data_dir: PathBuf,
        active_proxies: Vec<String>,
    },
    UninstallGameModEntry {
        entry: InstalledGameMod,
        game_root: PathBuf,
        exe_path: PathBuf,
        other_mods: Vec<InstalledGameMod>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ElevatedPlan {
    pub operation: ElevatedOperation,
    pub result_path: PathBuf,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ElevatedResult {
    pub ok: bool,
    pub error: Option<String>,
    pub manifest: Option<InstallManifest>,
    pub backups: Option<Vec<BackupRecord>>,
    #[serde(default)]
    pub optiscaler_manifest: Option<OptiScalerManifest>,
    #[serde(default)]
    pub mfg_manifest: Option<MfgUnlockerManifest>,
    #[serde(default)]
    pub arabic_manifest: Option<ArabicPatchManifest>,
    #[serde(default)]
    pub installed_game_mod: Option<InstalledGameMod>,
}

fn map_io_err(e: std::io::Error) -> AppError {
    if e.kind() == std::io::ErrorKind::PermissionDenied {
        AppError::AccessDenied(e.to_string())
    } else {
        AppError::Io(e)
    }
}

pub fn is_game_exe_running(exe_path: &Path) -> bool {
    let Some(target) = exe_path.file_name().and_then(|s| s.to_str()) else {
        return false;
    };
    let mut sys = System::new();
    sys.refresh_processes(ProcessesToUpdate::All, true);
    sys.processes()
        .values()
        .any(|p| p.name().to_string_lossy().eq_ignore_ascii_case(target))
}

fn proxy_source_path(pkg: &PackageInfo, proxy_name: &str) -> Result<PathBuf, AppError> {
    if !PROXY_ORDER
        .iter()
        .any(|p| p.eq_ignore_ascii_case(proxy_name))
    {
        return Err(AppError::Validation(format!(
            "Unsupported proxy filename: {proxy_name}"
        )));
    }
    let root = Path::new(&pkg.root_dir);
    let p = if proxy_name.eq_ignore_ascii_case("version.dll") {
        root.join("version.dll")
    } else {
        root.join("alternatives").join(proxy_name)
    };
    if !p.is_file() {
        return Err(AppError::NotFound(format!(
            "Proxy {proxy_name} not found in package {}",
            pkg.version
        )));
    }
    Ok(p)
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<Vec<PathBuf>, AppError> {
    let mut created = Vec::new();
    for entry in WalkDir::new(src) {
        let entry = entry.map_err(|e| AppError::Validation(e.to_string()))?;
        let rel = entry
            .path()
            .strip_prefix(src)
            .map_err(|e| AppError::Validation(e.to_string()))?;
        let target = dst.join(rel);
        if entry.file_type().is_dir() {
            std::fs::create_dir_all(&target).map_err(map_io_err)?;
        } else {
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent).map_err(map_io_err)?;
            }
            std::fs::copy(entry.path(), &target).map_err(map_io_err)?;
            created.push(target);
        }
    }
    Ok(created)
}

fn timestamp_secs() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs().to_string())
        .unwrap_or_else(|_| "0".into())
}

pub fn install_mod(
    req: &InstallRequest,
    pkg: &PackageInfo,
    backups_dir: &Path,
    known_hashes: &HashMap<String, String>,
) -> Result<InstallManifest, AppError> {
    if !PROXY_ORDER
        .iter()
        .any(|p| p.eq_ignore_ascii_case(&req.proxy_name))
    {
        return Err(AppError::Validation(format!(
            "Unsupported proxy filename: {}",
            req.proxy_name
        )));
    }

    if is_game_exe_running(&req.exe_path) {
        return Err(AppError::GameRunning(
            req.exe_path.to_string_lossy().to_string(),
        ));
    }

    let exe_dir = req
        .exe_path
        .parent()
        .ok_or_else(|| AppError::Validation("Invalid EXE path".into()))?;

    let fallback_name = req
        .game_root
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    let game_name = if !req.game_name.trim().is_empty() {
        req.game_name.as_str()
    } else {
        fallback_name
    };
    let ac = detect_anticheat_for_game(game_name, &req.game_root, &req.exe_path);
    if ac.is_hard_blocked() || (ac.is_hybrid_warning() && !req.confirm_anticheat) {
        return Err(AppError::AntiCheatBlocked(ac.names.join(", ")));
    }

    let validated_ini = validate_and_sanitize(&req.config, &pkg.capabilities)
        .map_err(|errs| AppError::Validation(errs.join("; ")))?;

    let proxy_src = proxy_source_path(pkg, &req.proxy_name)?;
    let proxy_dst = exe_dir.join(&req.proxy_name);
    let mut backups: Vec<BackupRecord> = Vec::new();

    // Check target proxy slot for foreign conflict
    if proxy_dst.is_file() {
        let role = classify_existing_dll(&proxy_dst, &pkg.proxy_hashes, known_hashes);
        if matches!(role, ProxyRole::ForeignConflict { .. }) {
            if !req.allow_backup_foreign {
                return Err(AppError::Validation(format!(
                    "{} already exists and belongs to another mod or the game. Choose another proxy or enable backup & replace.",
                    req.proxy_name
                )));
            }
            let game_backup_dir = backups_dir.join(&req.game_id);
            std::fs::create_dir_all(&game_backup_dir).map_err(map_io_err)?;
            let bak_path = game_backup_dir.join(&req.proxy_name);
            std::fs::copy(&proxy_dst, &bak_path).map_err(map_io_err)?;
            backups.push(BackupRecord {
                filename: req.proxy_name.clone(),
                backup_path: bak_path.to_string_lossy().to_string(),
                target_path: Some(proxy_dst.to_string_lossy().to_string()),
            });
        }
    }

    // Optional reversible upgrade of game's legacy Gen-A nvngx_dlssg.dll -> package's official NVIDIA 310.x runtime
    if let Some(ref gen_a_target) = req.upgrade_gen_a_dlssg_path {
        if gen_a_target.is_file() {
            let game_backup_dir = backups_dir.join(&req.game_id);
            std::fs::create_dir_all(&game_backup_dir).map_err(map_io_err)?;
            let bak_path = game_backup_dir.join("nvngx_dlssg.gen_a.bak.dll");
            if !bak_path.is_file() {
                std::fs::copy(gen_a_target, &bak_path).map_err(map_io_err)?;
            }
            backups.push(BackupRecord {
                filename: "nvngx_dlssg.dll".into(),
                backup_path: bak_path.to_string_lossy().to_string(),
                target_path: Some(gen_a_target.to_string_lossy().to_string()),
            });
        }
    }

    // Perform copy with rollback guard
    let mut created_files: Vec<PathBuf> = Vec::new();
    let had_dlssg_dir = exe_dir.join("dlssg_sm86").exists();

    let copy_result: Result<(), AppError> = (|| {
        // 1. Clean up any legacy 0.3.x or other dlssg_for_sm86 proxies so strictly one exists
        for &name in &PROXY_ORDER {
            if name.eq_ignore_ascii_case(&req.proxy_name) {
                continue;
            }
            let p = exe_dir.join(name);
            if p.is_file() {
                let role = classify_existing_dll(&p, &pkg.proxy_hashes, known_hashes);
                if matches!(
                    role,
                    ProxyRole::InstalledCurrent | ProxyRole::LegacyDlssgProxy
                ) {
                    std::fs::remove_file(&p).map_err(map_io_err)?;
                }
            }
        }

        // 2. Copy chosen proxy DLL
        crate::http::clear_readonly_if_needed(&proxy_dst);
        std::fs::copy(&proxy_src, &proxy_dst).map_err(map_io_err)?;
        created_files.push(proxy_dst.clone());

        // 3. Copy dlssg_sm86 payload tree
        let payload_src = Path::new(&pkg.root_dir).join("dlssg_sm86");
        let payload_dst = exe_dir.join("dlssg_sm86");
        let copied = copy_dir_recursive(&payload_src, &payload_dst)?;
        created_files.extend(copied);

        // 4. Write validated dlssg_sm86.ini
        let ini_dst = exe_dir.join("dlssg_sm86.ini");
        crate::http::clear_readonly_if_needed(&ini_dst);
        std::fs::write(&ini_dst, serialize_ini(&validated_ini)).map_err(map_io_err)?;
        created_files.push(ini_dst);

        // 5. If requested, replace game's Gen-A nvngx_dlssg.dll with the bundled official NVIDIA 310.x runtime
        if let Some(ref gen_a_target) = req.upgrade_gen_a_dlssg_path {
            if gen_a_target.is_file() {
                let runtime_src = Path::new(&pkg.root_dir)
                    .join("dlssg_sm86")
                    .join("runtime")
                    .join("nvngx_dlssg.dll");
                crate::http::clear_readonly_if_needed(gen_a_target);
                std::fs::copy(&runtime_src, gen_a_target).map_err(map_io_err)?;
            }
        }

        Ok(())
    })();

    if let Err(err) = copy_result {
        // Rollback newly created files and restore backups
        for f in created_files.iter().rev() {
            let _ = std::fs::remove_file(f);
        }
        if !had_dlssg_dir {
            let _ = std::fs::remove_dir_all(exe_dir.join("dlssg_sm86"));
        }
        for b in &backups {
            let dst = b
                .target_path
                .as_deref()
                .map(PathBuf::from)
                .unwrap_or_else(|| exe_dir.join(&b.filename));
            let _ = std::fs::copy(&b.backup_path, dst);
        }
        return Err(err);
    }

    Ok(InstallManifest {
        game_id: req.game_id.clone(),
        package_id: pkg.id.clone(),
        exe_dir: exe_dir.to_string_lossy().to_string(),
        proxy_name: req.proxy_name.clone(),
        installed_at: timestamp_secs(),
        backups,
    })
}

pub fn apply_ini_only(
    exe_dir: &Path,
    cfg: &IniConfig,
    caps: &PackageCapabilities,
) -> Result<(), AppError> {
    let validated =
        validate_and_sanitize(cfg, caps).map_err(|errs| AppError::Validation(errs.join("; ")))?;
    let ini_path = exe_dir.join("dlssg_sm86.ini");
    std::fs::write(&ini_path, serialize_ini(&validated)).map_err(map_io_err)?;
    Ok(())
}

pub fn upgrade_mod(
    exe_dir: &Path,
    game_id: &str,
    current_proxy: &str,
    pkg: &PackageInfo,
) -> Result<InstallManifest, AppError> {
    let proxy_src = proxy_source_path(pkg, current_proxy)?;
    let proxy_dst = exe_dir.join(current_proxy);
    std::fs::copy(&proxy_src, &proxy_dst).map_err(map_io_err)?;

    let dlssg_dst = exe_dir.join("dlssg_sm86");
    // Clear version-tied PTX JIT cache, preserve logs/!
    let jit_dir = dlssg_dst.join("jit");
    if jit_dir.exists() {
        let _ = std::fs::remove_dir_all(&jit_dir);
    }

    // Replace binary payload subdirectories cleanly while keeping logs/
    for sub in ["backend", "kernels", "runtime", "xefg", "sr", "rr"] {
        let dst_sub = dlssg_dst.join(sub);
        if dst_sub.exists() {
            std::fs::remove_dir_all(&dst_sub).map_err(map_io_err)?;
        }
        let src_sub = Path::new(&pkg.root_dir).join("dlssg_sm86").join(sub);
        if src_sub.is_dir() {
            copy_dir_recursive(&src_sub, &dst_sub)?;
        }
    }

    Ok(InstallManifest {
        game_id: game_id.to_string(),
        package_id: pkg.id.clone(),
        exe_dir: exe_dir.to_string_lossy().to_string(),
        proxy_name: current_proxy.to_string(),
        installed_at: timestamp_secs(),
        backups: Vec::new(),
    })
}

pub fn switch_proxy(
    exe_dir: &Path,
    old_proxy: &str,
    new_proxy: &str,
    pkg: &PackageInfo,
    backups_dir: &Path,
    known_hashes: &HashMap<String, String>,
    allow_backup_foreign: bool,
) -> Result<Vec<BackupRecord>, AppError> {
    if old_proxy.eq_ignore_ascii_case(new_proxy) {
        return Ok(Vec::new());
    }
    let proxy_src = proxy_source_path(pkg, new_proxy)?;
    let new_dst = exe_dir.join(new_proxy);
    let mut backups = Vec::new();

    if new_dst.is_file() {
        let role = classify_existing_dll(&new_dst, &pkg.proxy_hashes, known_hashes);
        if matches!(role, ProxyRole::ForeignConflict { .. }) {
            if !allow_backup_foreign {
                return Err(AppError::Validation(format!(
                    "{new_proxy} conflicts with an existing foreign DLL"
                )));
            }
            std::fs::create_dir_all(backups_dir).map_err(map_io_err)?;
            let bak = backups_dir.join(new_proxy);
            std::fs::copy(&new_dst, &bak).map_err(map_io_err)?;
            backups.push(BackupRecord {
                filename: new_proxy.to_string(),
                backup_path: bak.to_string_lossy().to_string(),
                target_path: Some(new_dst.to_string_lossy().to_string()),
            });
        }
    }

    std::fs::copy(&proxy_src, &new_dst).map_err(map_io_err)?;

    let old_path = exe_dir.join(old_proxy);
    if old_path.is_file() {
        let role = classify_existing_dll(&old_path, &pkg.proxy_hashes, known_hashes);
        if matches!(
            role,
            ProxyRole::InstalledCurrent | ProxyRole::LegacyDlssgProxy
        ) {
            std::fs::remove_file(&old_path).map_err(map_io_err)?;
        }
    }

    Ok(backups)
}

pub fn uninstall_mod(
    exe_dir: &Path,
    installed_proxies: &[String],
    backups: &[BackupRecord],
) -> Result<(), AppError> {
    for proxy in installed_proxies {
        let p = exe_dir.join(proxy);
        if p.is_file() {
            std::fs::remove_file(&p).map_err(map_io_err)?;
        }
    }
    let ini = exe_dir.join("dlssg_sm86.ini");
    if ini.is_file() {
        std::fs::remove_file(&ini).map_err(map_io_err)?;
    }
    let dlssg_dir = exe_dir.join("dlssg_sm86");
    if dlssg_dir.exists() {
        std::fs::remove_dir_all(&dlssg_dir).map_err(map_io_err)?;
    }
    for bak in backups {
        let src = Path::new(&bak.backup_path);
        if src.is_file() {
            let dst = bak
                .target_path
                .as_deref()
                .map(PathBuf::from)
                .unwrap_or_else(|| exe_dir.join(&bak.filename));
            std::fs::copy(src, dst).map_err(map_io_err)?;
        }
    }
    Ok(())
}

/// Runs an elevated operation plan written to disk by the unelevated GUI process.
pub fn run_elevated_op_file(plan_path: &Path) -> Result<(), AppError> {
    let raw = std::fs::read_to_string(plan_path)?;
    let plan: ElevatedPlan = serde_json::from_str(&raw)?;
    let ok_res = || ElevatedResult {
        ok: true,
        ..ElevatedResult::default()
    };
    let err_res = |e: AppError| ElevatedResult {
        ok: false,
        error: Some(e.to_string()),
        ..ElevatedResult::default()
    };

    let res = match plan.operation {
        ElevatedOperation::Install {
            req,
            pkg,
            backups_dir,
            known_hashes,
        } => match install_mod(&req, &pkg, &backups_dir, &known_hashes) {
            Ok(m) => ElevatedResult {
                manifest: Some(m),
                ..ok_res()
            },
            Err(e) => err_res(e),
        },
        ElevatedOperation::ApplyIni { exe_dir, cfg, caps } => {
            match apply_ini_only(&exe_dir, &cfg, &caps) {
                Ok(()) => ok_res(),
                Err(e) => err_res(e),
            }
        }
        ElevatedOperation::Upgrade {
            exe_dir,
            game_id,
            current_proxy,
            pkg,
        } => match upgrade_mod(&exe_dir, &game_id, &current_proxy, &pkg) {
            Ok(m) => ElevatedResult {
                manifest: Some(m),
                ..ok_res()
            },
            Err(e) => err_res(e),
        },
        ElevatedOperation::SwitchProxy {
            exe_dir,
            old_proxy,
            new_proxy,
            pkg,
            backups_dir,
            known_hashes,
            allow_backup_foreign,
        } => match switch_proxy(
            &exe_dir,
            &old_proxy,
            &new_proxy,
            &pkg,
            &backups_dir,
            &known_hashes,
            allow_backup_foreign,
        ) {
            Ok(baks) => ElevatedResult {
                backups: Some(baks),
                ..ok_res()
            },
            Err(e) => err_res(e),
        },
        ElevatedOperation::Uninstall {
            exe_dir,
            installed_proxies,
            backups,
        } => match uninstall_mod(&exe_dir, &installed_proxies, &backups) {
            Ok(()) => ok_res(),
            Err(e) => err_res(e),
        },
        ElevatedOperation::SwapDll { src_path, dst_path } => {
            let validated = (|| -> Result<(), AppError> {
                let data_root = std::fs::canonicalize(crate::state::AppState::default_data_dir())
                    .map_err(|e| AppError::Validation(format!("Data dir unavailable: {e}")))?;
                let canon_src = std::fs::canonicalize(&src_path)
                    .map_err(|e| AppError::Validation(format!("Invalid source DLL: {e}")))?;
                if !canon_src.starts_with(&data_root) || !canon_src.is_file() {
                    return Err(AppError::Validation(
                        "Refused elevated SwapDll: source outside EzzFrame data directory".into(),
                    ));
                }
                let allowed_dst = [
                    "nvngx_dlss.dll",
                    "nvngx_dlssg.dll",
                    "nvngx_dlssd.dll",
                    "libxess.dll",
                    "amd_fidelityfx_dx12.dll",
                ];
                let dst_leaf = dst_path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("");
                if !dst_path.is_file()
                    || !allowed_dst
                        .iter()
                        .any(|a| a.eq_ignore_ascii_case(dst_leaf))
                {
                    return Err(AppError::Validation(format!(
                        "Refused elevated SwapDll: unsupported target DLL {dst_leaf}"
                    )));
                }
                crate::http::clear_readonly_if_needed(&dst_path);
                std::fs::copy(&canon_src, &dst_path)?;
                Ok(())
            })();
            match validated {
                Ok(()) => ok_res(),
                Err(e) => err_res(e),
            }
        }
        ElevatedOperation::InstallOptiScaler {
            game,
            pkg,
            cfg,
            backups_dir,
            existing_manifest,
        } => match crate::optiscaler::install_optiscaler(
            &game,
            &pkg,
            &cfg,
            &backups_dir,
            existing_manifest.as_ref(),
        ) {
            Ok(m) => ElevatedResult {
                optiscaler_manifest: Some(m),
                ..ok_res()
            },
            Err(e) => err_res(e),
        },
        ElevatedOperation::UninstallOptiScaler { manifest, exe_path } => {
            match crate::optiscaler::uninstall_optiscaler(&manifest, &exe_path) {
                Ok(()) => ok_res(),
                Err(e) => err_res(e),
            }
        }
        ElevatedOperation::InstallMfgUnlocker {
            game,
            pkg,
            proxy_name,
            backups_dir,
            existing_manifest,
        } => match crate::mfg_unlocker::install_mfg_unlocker(
            &game,
            &pkg,
            &proxy_name,
            &backups_dir,
            existing_manifest.as_ref(),
        ) {
            Ok(m) => ElevatedResult {
                mfg_manifest: Some(m),
                ..ok_res()
            },
            Err(e) => err_res(e),
        },
        ElevatedOperation::UninstallMfgUnlocker { manifest, exe_path } => {
            match crate::mfg_unlocker::uninstall_mfg_unlocker(&manifest, &exe_path) {
                Ok(()) => ok_res(),
                Err(e) => err_res(e),
            }
        }
        ElevatedOperation::InstallArabicPatchFromFile {
            patch_key,
            game_name,
            game_root,
            src_file,
            archive_type,
            install_subdir,
            version,
            translator,
            backups_dir,
            check_anticheat,
            existing_manifest,
        } => {
            let mut prev_uninstalled = false;
            match crate::arabic_patches::install_arabic_patch_from_file_with_prev(
                &patch_key,
                &game_name,
                &game_root,
                &src_file,
                &archive_type,
                &install_subdir,
                &version,
                &translator,
                &backups_dir,
                check_anticheat,
                existing_manifest.as_ref(),
                &mut prev_uninstalled,
            ) {
                Ok(m) => ElevatedResult {
                    arabic_manifest: Some(m),
                    ..ok_res()
                },
                Err(e) => err_res(e),
            }
        }
        ElevatedOperation::UninstallArabicPatch { manifest } => {
            match crate::arabic_patches::uninstall_arabic_patch(&manifest) {
                Ok(()) => ok_res(),
                Err(e) => err_res(e),
            }
        }
        ElevatedOperation::InstallLocalMod {
            game,
            src_file,
            data_dir,
            active_proxies,
        } => match crate::game_mods::install_local_mod_for_game(
            &game,
            &src_file,
            &data_dir,
            &active_proxies,
        ) {
            Ok(m) => ElevatedResult {
                installed_game_mod: Some(m),
                ..ok_res()
            },
            Err(e) => err_res(e),
        },
        ElevatedOperation::InstallModPrerequisite {
            game,
            prerequisite_id,
            data_dir,
            active_proxies,
        } => match crate::game_mods::install_prerequisite_for_game(
            &game,
            &prerequisite_id,
            &data_dir,
            &active_proxies,
        ) {
            Ok(m) => ElevatedResult {
                installed_game_mod: Some(m),
                ..ok_res()
            },
            Err(e) => err_res(e),
        },
        ElevatedOperation::UninstallGameModEntry {
            entry,
            game_root,
            exe_path,
            other_mods,
        } => match crate::game_mods::uninstall_game_mod_entry(
            &entry,
            &game_root,
            &exe_path,
            &other_mods,
        ) {
            Ok(()) => ok_res(),
            Err(e) => err_res(e),
        },
    };
    std::fs::write(&plan.result_path, serde_json::to_string_pretty(&res)?)?;
    Ok(())
}

fn to_wide_null(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(std::iter::once(0)).collect()
}

/// Spawns the current executable elevated via Windows UAC (`runas`) to complete a protected-directory op.
pub fn dispatch_elevated_operation(op: ElevatedOperation) -> Result<ElevatedResult, AppError> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{WaitForSingleObject, INFINITE};
    use windows_sys::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;

    let exe = std::env::current_exe()?;
    let elev_dir = crate::state::AppState::default_data_dir().join("elevated");
    std::fs::create_dir_all(&elev_dir)?;
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = std::process::id();
    let plan_path = elev_dir.join(format!("plan_{pid}_{nanos}.json"));
    let result_path = elev_dir.join(format!("res_{pid}_{nanos}.json"));

    let plan = ElevatedPlan {
        operation: op,
        result_path: result_path.clone(),
    };
    std::fs::write(&plan_path, serde_json::to_string_pretty(&plan)?)?;

    let verb = to_wide_null(OsStr::new("runas"));
    let file = to_wide_null(exe.as_os_str());
    let params_str = format!("--elevated-op \"{}\"", plan_path.display());
    let params = to_wide_null(OsStr::new(&params_str));

    let mut sei: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    sei.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    sei.fMask = SEE_MASK_NOCLOSEPROCESS;
    sei.lpVerb = verb.as_ptr();
    sei.lpFile = file.as_ptr();
    sei.lpParameters = params.as_ptr();
    sei.nShow = SW_HIDE;

    let launched = unsafe { ShellExecuteExW(&mut sei) };
    if launched == 0 {
        let _ = std::fs::remove_file(&plan_path);
        return Err(AppError::AccessDenied(
            "Administrator elevation was cancelled or failed.".into(),
        ));
    }

    if !sei.hProcess.is_null() {
        unsafe {
            WaitForSingleObject(sei.hProcess, INFINITE);
            CloseHandle(sei.hProcess);
        }
    }

    let _ = std::fs::remove_file(&plan_path);
    if !result_path.is_file() {
        return Err(AppError::AccessDenied(
            "Elevated operation did not produce a result.".into(),
        ));
    }
    let raw = std::fs::read_to_string(&result_path)?;
    let _ = std::fs::remove_file(&result_path);
    let res: ElevatedResult = serde_json::from_str(&raw)?;
    if !res.ok {
        return Err(AppError::Validation(
            res.error.unwrap_or_else(|| "Elevated operation failed".into()),
        ));
    }
    Ok(res)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packages::import_package_zip;
    use std::io::Write;
    use tempfile::tempdir;
    use zip::write::SimpleFileOptions;

    fn make_pkg(tmp: &Path) -> (PackageInfo, HashMap<String, String>) {
        let zip_path = tmp.join("dlssg_for_sm86-0.4.3-bugfix2.zip");
        let f = std::fs::File::create(&zip_path).unwrap();
        let mut w = zip::ZipWriter::new(f);
        let opts = SimpleFileOptions::default();
        for rel in [
            "version.dll",
            "alternatives/winmm.dll",
            "alternatives/dxgi.dll",
            "dlssg_sm86.ini",
            "dlssg_sm86/backend/sm86_backend.dll",
            "dlssg_sm86/kernels/fg_kernels.dll",
            "dlssg_sm86/runtime/nvngx_dlssg.dll",
            "dlssg_sm86/xefg/xefg_kernels.dll",
        ] {
            w.start_file(format!("dlssg_for_sm86-0.4.3-bugfix2/{rel}"), opts)
                .unwrap();
            w.write_all(format!("bin-{rel}").as_bytes()).unwrap();
        }
        w.finish().unwrap();
        import_package_zip(&zip_path, &tmp.join("pkgs")).unwrap()
    }

    #[test]
    fn blocks_install_on_anticheat_without_confirmation() {
        let tmp = tempdir().unwrap();
        let (pkg, hashes) = make_pkg(tmp.path());
        let game_root = tmp.path().join("OnlineGame");
        std::fs::create_dir_all(game_root.join("EasyAntiCheat")).unwrap();
        std::fs::write(
            game_root.join("EasyAntiCheat/EasyAntiCheat_EOS_Setup.exe"),
            b"ac",
        )
        .unwrap();
        let exe = game_root.join("Game.exe");
        std::fs::write(&exe, b"MZ").unwrap();

        let req = InstallRequest {
            game_id: "g1".into(),
            game_name: "Online Game".into(),
            game_root,
            exe_path: exe,
            proxy_name: "version.dll".into(),
            config: IniConfig::default(),
            confirm_anticheat: false,
            allow_backup_foreign: false,
            upgrade_gen_a_dlssg_path: None,
        };
        let res = install_mod(&req, &pkg, &tmp.path().join("backups"), &hashes);
        assert!(matches!(res, Err(AppError::AntiCheatBlocked(_))));
    }

    #[test]
    fn installs_cleans_legacy_03x_keeps_optiscaler_and_uninstalls_cleanly() {
        let tmp = tempdir().unwrap();
        let (pkg, hashes) = make_pkg(tmp.path());
        let game_root = tmp.path().join("ألعاب").join("SinglePlayer");
        let exe_dir = game_root.join("bin");
        std::fs::create_dir_all(&exe_dir).unwrap();
        let exe = exe_dir.join("Game.exe");
        std::fs::write(&exe, b"MZ").unwrap();

        std::fs::write(
            exe_dir.join("winmm.dll"),
            b"MZ...dlssg_sm86.ini...sm86_backend.dll",
        )
        .unwrap();
        std::fs::write(
            exe_dir.join("dbghelp.dll"),
            b"MZ...dlssg_sm86.ini...sm86_backend.dll",
        )
        .unwrap();
        std::fs::write(exe_dir.join("dxgi.dll"), b"OPTISCALER_FOREIGN_DLL").unwrap();
        std::fs::write(exe_dir.join("OptiScaler.ini"), b"[OptiScaler]").unwrap();

        let req = InstallRequest {
            game_id: "g2".into(),
            game_name: "Safe Game".into(),
            game_root: game_root.clone(),
            exe_path: exe.clone(),
            proxy_name: "version.dll".into(),
            config: IniConfig::default(),
            confirm_anticheat: false,
            allow_backup_foreign: false,
            upgrade_gen_a_dlssg_path: None,
        };
        let manifest = install_mod(&req, &pkg, &tmp.path().join("backups"), &hashes).unwrap();
        assert!(exe_dir.join("version.dll").exists());
        assert!(exe_dir.join("dlssg_sm86.ini").exists());
        assert!(exe_dir.join("dlssg_sm86/backend/sm86_backend.dll").exists());
        assert!(!exe_dir.join("winmm.dll").exists());
        assert!(!exe_dir.join("dbghelp.dll").exists());
        assert_eq!(
            std::fs::read(exe_dir.join("dxgi.dll")).unwrap(),
            b"OPTISCALER_FOREIGN_DLL"
        );

        uninstall_mod(&exe_dir, &[manifest.proxy_name], &manifest.backups).unwrap();
        assert!(!exe_dir.join("version.dll").exists());
        assert!(!exe_dir.join("dlssg_sm86.ini").exists());
        assert!(!exe_dir.join("dlssg_sm86").exists());
        assert_eq!(
            std::fs::read(exe_dir.join("dxgi.dll")).unwrap(),
            b"OPTISCALER_FOREIGN_DLL"
        );
    }

    #[test]
    fn upgrade_clears_jit_cache_but_preserves_logs() {
        let tmp = tempdir().unwrap();
        let (pkg, hashes) = make_pkg(tmp.path());
        let exe_dir = tmp.path().join("GameDir");
        std::fs::create_dir_all(&exe_dir).unwrap();
        let exe = exe_dir.join("Game.exe");
        std::fs::write(&exe, b"MZ").unwrap();

        let req = InstallRequest {
            game_id: "g3".into(),
            game_name: "Upgrade Game".into(),
            game_root: exe_dir.clone(),
            exe_path: exe,
            proxy_name: "version.dll".into(),
            config: IniConfig::default(),
            confirm_anticheat: false,
            allow_backup_foreign: false,
            upgrade_gen_a_dlssg_path: None,
        };
        install_mod(&req, &pkg, &tmp.path().join("backups"), &hashes).unwrap();

        std::fs::create_dir_all(exe_dir.join("dlssg_sm86/jit")).unwrap();
        std::fs::write(exe_dir.join("dlssg_sm86/jit/old.cubin"), b"old-jit").unwrap();
        std::fs::create_dir_all(exe_dir.join("dlssg_sm86/logs")).unwrap();
        std::fs::write(exe_dir.join("dlssg_sm86/logs/dlssg_sm86.log"), b"old-log").unwrap();

        upgrade_mod(&exe_dir, "g3", "version.dll", &pkg).unwrap();
        assert!(!exe_dir.join("dlssg_sm86/jit/old.cubin").exists());
        assert_eq!(
            std::fs::read_to_string(exe_dir.join("dlssg_sm86/logs/dlssg_sm86.log")).unwrap(),
            "old-log"
        );
    }

    #[test]
    fn rolls_back_and_restores_backup_when_payload_copy_fails() {
        let tmp = tempdir().unwrap();
        let (pkg, hashes) = make_pkg(tmp.path());
        // Corrupt package by removing dlssg_sm86 dir so copy fails after proxy copy
        std::fs::remove_dir_all(Path::new(&pkg.root_dir).join("dlssg_sm86")).unwrap();

        let exe_dir = tmp.path().join("RollbackGame");
        std::fs::create_dir_all(&exe_dir).unwrap();
        let exe = exe_dir.join("Game.exe");
        std::fs::write(&exe, b"MZ").unwrap();
        std::fs::write(exe_dir.join("version.dll"), b"ORIGINAL_FOREIGN_VERSION").unwrap();

        let req = InstallRequest {
            game_id: "g4".into(),
            game_name: "Rollback Game".into(),
            game_root: exe_dir.clone(),
            exe_path: exe,
            proxy_name: "version.dll".into(),
            config: IniConfig::default(),
            confirm_anticheat: false,
            allow_backup_foreign: true,
            upgrade_gen_a_dlssg_path: None,
        };
        let res = install_mod(&req, &pkg, &tmp.path().join("backups"), &hashes);
        assert!(res.is_err());
        assert_eq!(
            std::fs::read(exe_dir.join("version.dll")).unwrap(),
            b"ORIGINAL_FOREIGN_VERSION"
        );
        assert!(!exe_dir.join("dlssg_sm86.ini").exists());
    }

    #[test]
    fn upgrades_gen_a_dlssg_with_backup_and_restores_on_uninstall() {
        let tmp = tempdir().unwrap();
        let (pkg, hashes) = make_pkg(tmp.path());
        let root = tmp.path().join("SH2");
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
        let gen_a = sl_dir.join("nvngx_dlssg.dll");
        std::fs::write(&gen_a, b"LEGACY_GEN_A_3_7_0_0").unwrap();

        let req = InstallRequest {
            game_id: "sh2".into(),
            game_name: "Silent Hill 2".into(),
            game_root: root,
            exe_path: exe,
            proxy_name: "version.dll".into(),
            config: IniConfig::default(),
            confirm_anticheat: false,
            allow_backup_foreign: false,
            upgrade_gen_a_dlssg_path: Some(gen_a.clone()),
        };
        let manifest = install_mod(&req, &pkg, &tmp.path().join("backups"), &hashes).unwrap();
        assert_eq!(
            std::fs::read(&gen_a).unwrap(),
            b"bin-dlssg_sm86/runtime/nvngx_dlssg.dll"
        );

        uninstall_mod(&exe_dir, &[manifest.proxy_name], &manifest.backups).unwrap();
        assert_eq!(std::fs::read(&gen_a).unwrap(), b"LEGACY_GEN_A_3_7_0_0");
    }
}
