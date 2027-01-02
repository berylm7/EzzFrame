use crate::analyzer::detect_anticheat_for_game;
use crate::http::download_file_with_progress;
use crate::installer::is_game_exe_running;
use crate::models::{
    AppError, BackupRecord, DownloadProgressEvent, GameEntry, GameSource, GpuFamily, GraphicsApi,
    OptiScalerConfig, OptiScalerGameStatus, OptiScalerManifest, OptiScalerPackageInfo,
};
use crate::packages::normalize_release_tag;
use serde::Deserialize;
use std::fs::File;
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const OPTISCALER_LATEST_RELEASE_URL: &str =
    "https://api.github.com/repos/optiscaler/OptiScaler/releases/latest";

pub const OPTISCALER_PROXIES: &[&str] = &[
    "dxgi.dll",
    "winmm.dll",
    "version.dll",
    "dbghelp.dll",
    "d3d12.dll",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptiScalerReleaseAsset {
    pub tag: String,
    pub asset_name: String,
    pub download_url: String,
}

pub fn parse_optiscaler_release_json(raw: &str) -> Result<OptiScalerReleaseAsset, AppError> {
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
            "Empty OptiScaler release tag from GitHub".into(),
        ));
    }
    let asset = parsed
        .assets
        .iter()
        .find(|a| a.name.to_ascii_lowercase().ends_with(".7z"))
        .or_else(|| {
            parsed
                .assets
                .iter()
                .find(|a| a.name.to_ascii_lowercase().ends_with(".zip"))
        })
        .ok_or_else(|| {
            AppError::Validation("Latest OptiScaler release has no .7z or .zip asset".into())
        })?;

    Ok(OptiScalerReleaseAsset {
        tag,
        asset_name: asset.name.clone(),
        download_url: asset.browser_download_url.clone(),
    })
}

pub fn fetch_latest_optiscaler_release() -> Result<OptiScalerReleaseAsset, AppError> {
    let body = crate::packages::fetch_github_latest_release_json("optiscaler/OptiScaler")?;
    parse_optiscaler_release_json(&body)
}

pub fn download_optiscaler_archive(url: &str, dest_path: &Path) -> Result<(), AppError> {
    download_optiscaler_archive_with_progress(url, dest_path, "OptiScaler", None)
}

pub fn download_optiscaler_archive_with_progress(
    url: &str,
    dest_path: &Path,
    label: &str,
    on_progress: Option<&mut dyn FnMut(DownloadProgressEvent)>,
) -> Result<(), AppError> {
    download_file_with_progress(url, dest_path, "optiscaler", label, None, 3, on_progress)
}

fn safe_rel_entry(raw: &str) -> Result<PathBuf, AppError> {
    let norm = raw.replace('\\', "/");
    if norm.starts_with('/') || norm.contains(':') {
        return Err(AppError::Validation(format!(
            "Unsafe path in OptiScaler archive: {raw}"
        )));
    }
    let mut out = PathBuf::new();
    for comp in Path::new(&norm).components() {
        match comp {
            Component::Normal(p) => out.push(p),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(AppError::Validation(format!(
                    "Path traversal detected in OptiScaler archive: {raw}"
                )));
            }
        }
    }
    Ok(out)
}

pub fn extract_optiscaler_archive(
    archive_path: &Path,
    optiscaler_root: &Path,
    version: &str,
) -> Result<OptiScalerPackageInfo, AppError> {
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
    let staging_dir = optiscaler_root.join(format!("{clean_ver}-{ts}"));
    std::fs::create_dir_all(&staging_dir)?;

    let ext = archive_path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    let extract_res: Result<(), AppError> = if ext == "7z" {
        sevenz_rust::decompress_file_with_extract_fn(
            archive_path,
            &staging_dir,
            |entry, reader, _dest| {
                let rel = safe_rel_entry(entry.name())
                    .map_err(|e| sevenz_rust::Error::other(e.to_string()))?;
                let out_path = staging_dir.join(rel);
                if entry.is_directory() {
                    std::fs::create_dir_all(&out_path)?;
                } else {
                    if let Some(parent) = out_path.parent() {
                        std::fs::create_dir_all(parent)?;
                    }
                    let mut out_file = File::create(&out_path)?;
                    std::io::copy(reader, &mut out_file)?;
                }
                Ok(true)
            },
        )
        .map_err(|e| AppError::Validation(format!("Failed extracting OptiScaler .7z: {e}")))
    } else {
        let f = File::open(archive_path)?;
        let mut archive = zip::ZipArchive::new(f)?;
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i)?;
            let rel = safe_rel_entry(entry.name())?;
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
    };

    if let Err(e) = extract_res {
        let _ = std::fs::remove_dir_all(&staging_dir);
        return Err(e);
    }

    // Locate OptiScaler.dll (root or 1 nested directory)
    let resolved_root = if staging_dir.join("OptiScaler.dll").is_file() {
        staging_dir.clone()
    } else {
        let mut found = None;
        for entry in walkdir::WalkDir::new(&staging_dir)
            .max_depth(3)
            .into_iter()
            .flatten()
        {
            if entry.file_type().is_file()
                && entry
                    .file_name()
                    .to_string_lossy()
                    .eq_ignore_ascii_case("OptiScaler.dll")
            {
                if let Some(parent) = entry.path().parent() {
                    found = Some(parent.to_path_buf());
                    break;
                }
            }
        }
        match found {
            Some(p) => p,
            None => {
                let _ = std::fs::remove_dir_all(&staging_dir);
                return Err(AppError::Validation(
                    "Invalid OptiScaler archive: missing OptiScaler.dll".into(),
                ));
            }
        }
    };

    // Prune older cached OptiScaler version directories now that the new archive is verified
    if let Ok(entries) = std::fs::read_dir(optiscaler_root) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path != staging_dir && path.is_dir() {
                let _ = std::fs::remove_dir_all(&path);
            }
        }
    }

    Ok(OptiScalerPackageInfo {
        version: version.to_string(),
        root_dir: resolved_root.to_string_lossy().to_string(),
        downloaded_at: ts.to_string(),
    })
}

pub fn default_config_for_gpu(family: GpuFamily, proxy_name: String) -> OptiScalerConfig {
    match family {
        GpuFamily::AmdRdna4 | GpuFamily::AmdRdna3 | GpuFamily::AmdRdna2 => OptiScalerConfig {
            upscaler: "fsr4".into(),
            fsr4_int8_mode: "auto".into(),
            frame_gen: "fsrfg".into(),
            spoof_dxgi: true,
            watermark: false,
            proxy_name,
        },
        GpuFamily::IntelArc => OptiScalerConfig {
            upscaler: "fsr4".into(),
            fsr4_int8_mode: "forceLite".into(),
            frame_gen: "fsrfg".into(),
            spoof_dxgi: true,
            watermark: false,
            proxy_name,
        },
        // GTX 16xx (Turing), GTX 10xx/9xx (Pascal/Maxwell), RX 5000 (RDNA 1), and Polaris/APUs:
        // Default to fast, crash-free FSR 3.1 + FSR-FG with DXGI spoofing enabled so games expose
        // DLSS inputs that OptiScaler translates into FSR 3.1 / XeSS / FSR-FG.
        GpuFamily::NvidiaGtx16
        | GpuFamily::NvidiaGtx
        | GpuFamily::AmdRdna1
        | GpuFamily::AmdOther => OptiScalerConfig {
            upscaler: "fsr31".into(),
            fsr4_int8_mode: "forceLite".into(),
            frame_gen: "fsrfg".into(),
            spoof_dxgi: true,
            watermark: false,
            proxy_name,
        },
        GpuFamily::NvidiaRtx | GpuFamily::Unknown => OptiScalerConfig {
            upscaler: "fsr4".into(),
            fsr4_int8_mode: "forceLite".into(),
            frame_gen: "fsrfg".into(),
            spoof_dxgi: false,
            watermark: false,
            proxy_name,
        },
    }
}

pub fn recommend_optiscaler_proxy(
    exe_dir: &Path,
    graphics_api: GraphicsApi,
    source: GameSource,
    active_opti_proxy: Option<&str>,
) -> String {
    let order: &[&str] = if graphics_api == GraphicsApi::VulkanOnly || source == GameSource::Xbox {
        &["winmm.dll", "version.dll", "dbghelp.dll", "dxgi.dll", "d3d12.dll"]
    } else {
        OPTISCALER_PROXIES
    };

    for &candidate in order {
        if let Some(active) = active_opti_proxy {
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

pub fn render_optiscaler_ini(template: &str, cfg: &OptiScalerConfig) -> String {
    let (dx12_up, dx11_up, vk_up, fsr4_update) = match cfg.upscaler.as_str() {
        "fsr4" => ("fsr31", "fsr31_12", "fsr31_12", "true"),
        "fsr31" => ("fsr31", "fsr31", "fsr31", "false"),
        "xess" => ("xess", "xess_12", "xess", "false"),
        _ => ("auto", "auto", "auto", "auto"),
    };

    let int8_val = match cfg.fsr4_int8_mode.as_str() {
        "forceLite" => "3",
        "forceFull" => "1",
        "off" => "0",
        _ => "auto",
    };

    let (fg_enabled, fg_input, fg_output) = match cfg.frame_gen.as_str() {
        "fsrfg" => ("true", "upscaler", "fsrfg"),
        "nukems" => ("true", "nukems", "nukems"),
        _ => ("false", "nofg", "nofg"),
    };

    let dxgi_spoof = if cfg.spoof_dxgi { "true" } else { "false" };
    let watermark = if cfg.watermark { "true" } else { "false" };

    let mut current_section = String::new();
    let mut out_lines: Vec<String> = Vec::new();
    let mut seen_keys: std::collections::HashSet<(&'static str, &'static str)> =
        std::collections::HashSet::new();

    for raw_line in template.lines() {
        let trimmed = raw_line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            current_section = trimmed[1..trimmed.len() - 1].to_ascii_lowercase();
            out_lines.push(raw_line.to_string());
            continue;
        }
        if trimmed.is_empty() || trimmed.starts_with(';') || trimmed.starts_with('#') {
            out_lines.push(raw_line.to_string());
            continue;
        }
        if let Some((k, _)) = raw_line.split_once('=') {
            let key = k.trim();
            let key_low = key.to_ascii_lowercase();
            let replacement: Option<(&'static str, &'static str, String)> =
                match (current_section.as_str(), key_low.as_str()) {
                    ("upscalers", "dx12upscaler") => {
                        Some(("upscalers", "Dx12Upscaler", format!("Dx12Upscaler={dx12_up}")))
                    }
                    ("upscalers", "dx11upscaler") => {
                        Some(("upscalers", "Dx11Upscaler", format!("Dx11Upscaler={dx11_up}")))
                    }
                    ("upscalers", "vulkanupscaler") => Some((
                        "upscalers",
                        "VulkanUpscaler",
                        format!("VulkanUpscaler={vk_up}"),
                    )),
                    ("framegen", "enabled") => {
                        Some(("framegen", "Enabled", format!("Enabled={fg_enabled}")))
                    }
                    ("framegen", "fginput") => {
                        Some(("framegen", "FGInput", format!("FGInput={fg_input}")))
                    }
                    ("framegen", "fgoutput") => {
                        Some(("framegen", "FGOutput", format!("FGOutput={fg_output}")))
                    }
                    ("fsr", "fsr4update") => {
                        Some(("fsr", "Fsr4Update", format!("Fsr4Update={fsr4_update}")))
                    }
                    ("fsr", "fsr4forceenableint8") => Some((
                        "fsr",
                        "Fsr4ForceEnableInt8",
                        format!("Fsr4ForceEnableInt8={int8_val}"),
                    )),
                    ("fsr", "fsr4enablewatermark") => Some((
                        "fsr",
                        "Fsr4EnableWatermark",
                        format!("Fsr4EnableWatermark={watermark}"),
                    )),
                    ("spoofing", "dxgi") => {
                        Some(("spoofing", "Dxgi", format!("Dxgi={dxgi_spoof}")))
                    }
                    _ => None,
                };
            if let Some((sec_id, key_id, rep)) = replacement {
                seen_keys.insert((sec_id, key_id));
                out_lines.push(rep);
                continue;
            }
        }
        out_lines.push(raw_line.to_string());
    }

    if out_lines.is_empty() {
        return format!(
            "[Upscalers]\r\nDx12Upscaler={dx12_up}\r\nDx11Upscaler={dx11_up}\r\nVulkanUpscaler={vk_up}\r\n\r\n[FrameGen]\r\nEnabled={fg_enabled}\r\nFGInput={fg_input}\r\nFGOutput={fg_output}\r\n\r\n[FSR]\r\nFsr4Update={fsr4_update}\r\nFsr4ForceEnableInt8={int8_val}\r\nFsr4EnableWatermark={watermark}\r\n\r\n[Spoofing]\r\nDxgi={dxgi_spoof}\r\n"
        );
    }

    // Append any required keys that were absent or commented out in the upstream template
    let required: [(&str, &str, &str, String); 10] = [
        ("upscalers", "Upscalers", "Dx12Upscaler", format!("Dx12Upscaler={dx12_up}")),
        ("upscalers", "Upscalers", "Dx11Upscaler", format!("Dx11Upscaler={dx11_up}")),
        ("upscalers", "Upscalers", "VulkanUpscaler", format!("VulkanUpscaler={vk_up}")),
        ("framegen", "FrameGen", "Enabled", format!("Enabled={fg_enabled}")),
        ("framegen", "FrameGen", "FGInput", format!("FGInput={fg_input}")),
        ("framegen", "FrameGen", "FGOutput", format!("FGOutput={fg_output}")),
        ("fsr", "FSR", "Fsr4Update", format!("Fsr4Update={fsr4_update}")),
        ("fsr", "FSR", "Fsr4ForceEnableInt8", format!("Fsr4ForceEnableInt8={int8_val}")),
        ("fsr", "FSR", "Fsr4EnableWatermark", format!("Fsr4EnableWatermark={watermark}")),
        ("spoofing", "Spoofing", "Dxgi", format!("Dxgi={dxgi_spoof}")),
    ];
    for (sec_low, sec_title, key_id, line) in required {
        if seen_keys.contains(&(sec_low, key_id)) {
            continue;
        }
        // Insert right after matching [Section] header if present, else append at end
        if let Some(pos) = out_lines.iter().position(|l| {
            let t = l.trim();
            t.starts_with('[')
                && t.ends_with(']')
                && t[1..t.len() - 1].eq_ignore_ascii_case(sec_low)
        }) {
            out_lines.insert(pos + 1, line);
        } else {
            out_lines.push(String::new());
            out_lines.push(format!("[{sec_title}]"));
            out_lines.push(line);
        }
    }

    out_lines.join("\r\n") + "\r\n"
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), AppError> {
    std::fs::create_dir_all(dst)?;
    for entry in walkdir::WalkDir::new(src).into_iter().flatten() {
        let rel = entry
            .path()
            .strip_prefix(src)
            .map_err(|e| AppError::Validation(e.to_string()))?;
        if rel.as_os_str().is_empty() {
            continue;
        }
        let target = dst.join(rel);
        if entry.file_type().is_dir() {
            std::fs::create_dir_all(&target).map_err(|e| {
                if e.kind() == std::io::ErrorKind::PermissionDenied {
                    AppError::AccessDenied(target.to_string_lossy().to_string())
                } else {
                    AppError::Io(e)
                }
            })?;
        } else {
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent).map_err(|e| {
                    if e.kind() == std::io::ErrorKind::PermissionDenied {
                        AppError::AccessDenied(parent.to_string_lossy().to_string())
                    } else {
                        AppError::Io(e)
                    }
                })?;
            }
            std::fs::copy(entry.path(), &target).map_err(|e| {
                if e.kind() == std::io::ErrorKind::PermissionDenied {
                    AppError::AccessDenied(target.to_string_lossy().to_string())
                } else {
                    AppError::Io(e)
                }
            })?;
        }
    }
    Ok(())
}

pub fn install_optiscaler(
    game: &GameEntry,
    pkg: &OptiScalerPackageInfo,
    cfg: &OptiScalerConfig,
    backups_dir: &Path,
    existing_manifest: Option<&OptiScalerManifest>,
) -> Result<OptiScalerManifest, AppError> {
    // Hard Anti-Cheat protection (online-only competitive titles; hybrid story/online titles allowed with UI warning)
    let ac = detect_anticheat_for_game(
        &game.name,
        Path::new(&game.root_dir),
        Path::new(&game.exe_path),
    );
    if ac.is_hard_blocked() {
        return Err(AppError::AntiCheatBlocked(ac.names.join(", ")));
    }
    if is_game_exe_running(Path::new(&game.exe_path)) {
        return Err(AppError::GameRunning(game.exe_path.clone()));
    }

    let proxy = cfg.proxy_name.trim();
    if !OPTISCALER_PROXIES
        .iter()
        .any(|p| p.eq_ignore_ascii_case(proxy))
    {
        return Err(AppError::Validation(format!(
            "Unsupported OptiScaler proxy filename: {proxy}"
        )));
    }

    let pkg_root = Path::new(&pkg.root_dir);
    let opti_dll = pkg_root.join("OptiScaler.dll");
    if !opti_dll.is_file() {
        return Err(AppError::NotFound(
            "OptiScaler.dll missing from cached OptiScaler package".into(),
        ));
    }

    let exe_dir = Path::new(&game.exe_path)
        .parent()
        .ok_or_else(|| AppError::Validation("Invalid game EXE path".into()))?;

    // If previously installed on a different proxy, uninstall cleanly first (propagate errors!)
    if let Some(prev) = existing_manifest {
        uninstall_optiscaler(prev, Path::new(&game.exe_path))?;
    }

    let game_backup_dir = backups_dir.join(&game.id).join("optiscaler");
    std::fs::create_dir_all(&game_backup_dir)?;

    let mut backups: Vec<BackupRecord> = Vec::new();
    let mut installed_files: Vec<String> = Vec::new();
    let mut installed_dirs: Vec<String> = Vec::new();

    let mut backup_if_exists = |filename: &str| -> Result<(), AppError> {
        let target = exe_dir.join(filename);
        if target.is_file() {
            let bak = game_backup_dir.join(format!("{filename}.bak"));
            if !bak.exists() {
                std::fs::copy(&target, &bak)?;
            }
            backups.push(BackupRecord {
                filename: filename.to_string(),
                backup_path: bak.to_string_lossy().to_string(),
                target_path: Some(target.to_string_lossy().to_string()),
            });
        }
        Ok(())
    };

    // 1. Copy OptiScaler.dll as chosen proxy filename
    backup_if_exists(proxy)?;
    crate::http::clear_readonly_if_needed(&exe_dir.join(proxy));
    if let Err(e) = std::fs::copy(&opti_dll, exe_dir.join(proxy)) {
        if e.kind() == std::io::ErrorKind::PermissionDenied {
            return Err(AppError::AccessDenied(exe_dir.to_string_lossy().to_string()));
        }
        return Err(AppError::Io(e));
    }
    installed_files.push(proxy.to_string());

    // 2. Write configured OptiScaler.ini
    let map_perm = |e: std::io::Error| {
        if e.kind() == std::io::ErrorKind::PermissionDenied {
            AppError::AccessDenied(exe_dir.to_string_lossy().to_string())
        } else {
            AppError::Io(e)
        }
    };
    let template_ini = std::fs::read_to_string(pkg_root.join("OptiScaler.ini")).unwrap_or_default();
    let rendered_ini = render_optiscaler_ini(&template_ini, cfg);
    backup_if_exists("OptiScaler.ini")?;
    std::fs::write(exe_dir.join("OptiScaler.ini"), rendered_ini).map_err(&map_perm)?;
    installed_files.push("OptiScaler.ini".to_string());

    // 3. Copy bundled runtime companions (Fakenvapi, Nukem dlssg_to_fsr3, etc.)
    for companion in [
        "fakenvapi.dll",
        "fakenvapi.ini",
        "dlssg_to_fsr3_amd_is_better.dll",
    ] {
        let src = pkg_root.join(companion);
        if src.is_file() {
            backup_if_exists(companion)?;
            std::fs::copy(&src, exe_dir.join(companion)).map_err(&map_perm)?;
            installed_files.push(companion.to_string());
        }
    }

    // 4. Copy bundled FFX 2.4 / FSR 4.1.2 / XeSS 3.0.2 directories (never touch game's own Licenses/)
    for dir_name in ["D3D12_Optiscaler", "DlssOverrides"] {
        let src = pkg_root.join(dir_name);
        if src.is_dir() {
            copy_dir_recursive(&src, &exe_dir.join(dir_name))?;
            installed_dirs.push(dir_name.to_string());
        }
    }

    Ok(OptiScalerManifest {
        game_id: game.id.clone(),
        version: pkg.version.clone(),
        exe_dir: exe_dir.to_string_lossy().to_string(),
        proxy_name: proxy.to_string(),
        installed_files,
        installed_dirs,
        backups,
        config: cfg.clone(),
    })
}

pub fn uninstall_optiscaler(
    manifest: &OptiScalerManifest,
    exe_path: &Path,
) -> Result<(), AppError> {
    if is_game_exe_running(exe_path) {
        return Err(AppError::GameRunning(exe_path.to_string_lossy().to_string()));
    }
    let exe_dir = Path::new(&manifest.exe_dir);

    let map_perm = |e: std::io::Error| {
        if e.kind() == std::io::ErrorKind::PermissionDenied {
            AppError::AccessDenied(exe_dir.to_string_lossy().to_string())
        } else {
            AppError::Io(e)
        }
    };

    for f in &manifest.installed_files {
        let p = exe_dir.join(f);
        if p.exists() {
            std::fs::remove_file(&p).map_err(&map_perm)?;
        }
    }
    for log_name in ["OptiScaler.log", "fakenvapi.log", "dlssg_to_fsr3.log"] {
        let p = exe_dir.join(log_name);
        if p.exists() {
            let _ = std::fs::remove_file(&p);
        }
    }
    for d in &manifest.installed_dirs {
        let p = exe_dir.join(d);
        if p.is_dir() {
            std::fs::remove_dir_all(&p).map_err(&map_perm)?;
        }
    }
    for bak in &manifest.backups {
        let src = Path::new(&bak.backup_path);
        let dst = bak
            .target_path
            .as_deref()
            .map(PathBuf::from)
            .unwrap_or_else(|| exe_dir.join(&bak.filename));
        if src.is_file() {
            // Only delete backup AFTER restore copy succeeds!
            std::fs::copy(src, &dst).map_err(&map_perm)?;
            let _ = std::fs::remove_file(src);
        }
    }
    Ok(())
}

pub fn build_optiscaler_status(
    game: &GameEntry,
    graphics_api: GraphicsApi,
    gpu_family: GpuFamily,
    pkg: Option<&OptiScalerPackageInfo>,
    manifest: Option<&OptiScalerManifest>,
) -> OptiScalerGameStatus {
    let exe_dir = Path::new(&game.exe_path)
        .parent()
        .unwrap_or_else(|| Path::new(&game.root_dir));

    let installed = manifest
        .map(|m| Path::new(&m.exe_dir).join(&m.proxy_name).is_file())
        .unwrap_or(false);

    let active_proxy = if installed {
        manifest.map(|m| m.proxy_name.clone())
    } else {
        None
    };

    let recommended_proxy = recommend_optiscaler_proxy(
        exe_dir,
        graphics_api,
        game.source.clone(),
        active_proxy.as_deref(),
    );

    let config = if installed {
        manifest
            .map(|m| m.config.clone())
            .unwrap_or_else(|| default_config_for_gpu(gpu_family, recommended_proxy.clone()))
    } else {
        default_config_for_gpu(gpu_family, recommended_proxy.clone())
    };

    let engine_ready = pkg
        .map(|p| Path::new(&p.root_dir).join("OptiScaler.dll").is_file())
        .unwrap_or(false);

    OptiScalerGameStatus {
        installed,
        installed_version: if installed {
            manifest.map(|m| m.version.clone())
        } else {
            None
        },
        active_proxy,
        recommended_proxy,
        available_proxies: OPTISCALER_PROXIES.iter().map(|s| s.to_string()).collect(),
        config,
        engine_ready,
        engine_version: pkg.map(|p| p.version.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::AntiCheatStatus;
    use tempfile::tempdir;

    #[test]
    fn parses_optiscaler_github_release_7z_asset() {
        let raw = r#"{
            "tag_name": "v0.9.5",
            "assets": [
                { "name": "Optiscaler_0.9.5-final.20261116.7z", "browser_download_url": "https://github.com/optiscaler/OptiScaler/releases/download/v0.9.5/Optiscaler_0.9.5-final.20261116.7z" }
            ]
        }"#;
        let info = parse_optiscaler_release_json(raw).unwrap();
        assert_eq!(info.tag, "0.9.5");
        assert!(info.asset_name.ends_with(".7z"));
    }

    #[test]
    fn picks_gpu_smart_defaults_for_rx6000_rx5000_gtx_and_rtx() {
        let rx6000 = default_config_for_gpu(GpuFamily::AmdRdna2, "dxgi.dll".into());
        assert_eq!(rx6000.upscaler, "fsr4");
        assert_eq!(rx6000.fsr4_int8_mode, "auto");
        assert!(rx6000.spoof_dxgi);

        let rx5000 = default_config_for_gpu(GpuFamily::AmdRdna1, "dxgi.dll".into());
        assert_eq!(rx5000.upscaler, "fsr31");
        assert_eq!(rx5000.fsr4_int8_mode, "forceLite");
        assert_eq!(rx5000.frame_gen, "fsrfg");
        assert!(rx5000.spoof_dxgi);

        let gtx16 = default_config_for_gpu(GpuFamily::NvidiaGtx16, "dxgi.dll".into());
        assert_eq!(gtx16.upscaler, "fsr31");
        assert_eq!(gtx16.fsr4_int8_mode, "forceLite");
        assert_eq!(gtx16.frame_gen, "fsrfg");
        assert!(gtx16.spoof_dxgi);

        let gtx10 = default_config_for_gpu(GpuFamily::NvidiaGtx, "dxgi.dll".into());
        assert_eq!(gtx10.upscaler, "fsr31");
        assert_eq!(gtx10.frame_gen, "fsrfg");
        assert!(gtx10.spoof_dxgi);

        let rtx = default_config_for_gpu(GpuFamily::NvidiaRtx, "dxgi.dll".into());
        assert!(!rtx.spoof_dxgi);
    }

    #[test]
    fn renders_optiscaler_ini_keys_cleanly() {
        let template = "[Upscalers]\nDx12Upscaler=auto\nDx11Upscaler=auto\nVulkanUpscaler=auto\n[FrameGen]\nEnabled=auto\nFGInput=auto\nFGOutput=auto\n[FSR]\nFsr4Update=auto\nFsr4ForceEnableInt8=auto\nFsr4EnableWatermark=auto\n[Spoofing]\nDxgi=auto\n";
        let cfg = OptiScalerConfig {
            upscaler: "fsr4".into(),
            fsr4_int8_mode: "forceLite".into(),
            frame_gen: "fsrfg".into(),
            spoof_dxgi: true,
            watermark: true,
            proxy_name: "dxgi.dll".into(),
        };
        let rendered = render_optiscaler_ini(template, &cfg);
        assert!(rendered.contains("Dx12Upscaler=fsr31"));
        assert!(rendered.contains("Dx11Upscaler=fsr31_12"));
        assert!(rendered.contains("Fsr4Update=true"));
        assert!(rendered.contains("Fsr4ForceEnableInt8=3"));
        assert!(rendered.contains("Fsr4EnableWatermark=true"));
        assert!(rendered.contains("Enabled=true"));
        assert!(rendered.contains("FGInput=upscaler"));
        assert!(rendered.contains("FGOutput=fsrfg"));
        assert!(rendered.contains("Dxgi=true"));
    }

    #[test]
    fn installs_backs_up_and_uninstalls_optiscaler_cleanly_and_blocks_anticheat() {
        let tmp = tempdir().unwrap();
        let pkg_dir = tmp.path().join("pkg");
        std::fs::create_dir_all(pkg_dir.join("D3D12_Optiscaler")).unwrap();
        std::fs::write(pkg_dir.join("OptiScaler.dll"), b"OPTI_BIN").unwrap();
        std::fs::write(pkg_dir.join("OptiScaler.ini"), "[FSR]\nFsr4Update=auto\n").unwrap();
        std::fs::write(pkg_dir.join("fakenvapi.dll"), b"FAKE_NVAPI").unwrap();
        std::fs::write(pkg_dir.join("D3D12_Optiscaler/amd_fidelityfx_dx12.dll"), b"FFX24")
            .unwrap();

        let game_dir = tmp.path().join("SinglePlayerGame");
        std::fs::create_dir_all(&game_dir).unwrap();
        let exe = game_dir.join("Game.exe");
        std::fs::write(&exe, b"EXE").unwrap();
        // Existing dxgi.dll to test backup & restore
        std::fs::write(game_dir.join("dxgi.dll"), b"ORIG_DXGI").unwrap();

        let game = GameEntry {
            id: "sp1".into(),
            name: "Single Player Game".into(),
            source: GameSource::Manual,
            root_dir: game_dir.to_string_lossy().to_string(),
            exe_path: exe.to_string_lossy().to_string(),
            candidate_exes: vec![exe.to_string_lossy().to_string()],
            steam_app_id: None,
            anticheat: AntiCheatStatus::default(),
        };
        let pkg = OptiScalerPackageInfo {
            version: "0.9.5".into(),
            root_dir: pkg_dir.to_string_lossy().to_string(),
            downloaded_at: "0".into(),
        };
        let cfg = default_config_for_gpu(GpuFamily::AmdRdna2, "dxgi.dll".into());
        let backups = tmp.path().join("backups");

        let manifest = install_optiscaler(&game, &pkg, &cfg, &backups, None).unwrap();
        assert_eq!(std::fs::read(game_dir.join("dxgi.dll")).unwrap(), b"OPTI_BIN");
        assert!(game_dir.join("fakenvapi.dll").is_file());
        assert!(game_dir.join("D3D12_Optiscaler/amd_fidelityfx_dx12.dll").is_file());

        uninstall_optiscaler(&manifest, &exe).unwrap();
        assert_eq!(std::fs::read(game_dir.join("dxgi.dll")).unwrap(), b"ORIG_DXGI");
        assert!(!game_dir.join("fakenvapi.dll").exists());
        assert!(!game_dir.join("D3D12_Optiscaler").exists());

        // Anti-Cheat hard block test
        let ac_game = GameEntry {
            name: "Apex Legends".into(),
            ..game
        };
        let blocked = install_optiscaler(&ac_game, &pkg, &cfg, &backups, None);
        assert!(matches!(blocked, Err(AppError::AntiCheatBlocked(_))));

        // Old OptiScaler cache folders are pruned automatically when extracting a newer version
        let opti_root = tmp.path().join("optiscaler_store");
        let stale_dir = opti_root.join("0.9.4-1000");
        std::fs::create_dir_all(&stale_dir).unwrap();
        std::fs::write(stale_dir.join("OptiScaler.dll"), b"OLD").unwrap();

        let new_zip = tmp.path().join("opti_0.9.5.zip");
        {
            use std::io::Write;
            let f = std::fs::File::create(&new_zip).unwrap();
            let mut w = zip::ZipWriter::new(f);
            w.start_file("OptiScaler.dll", zip::write::SimpleFileOptions::default())
                .unwrap();
            w.write_all(b"NEW_OPTI").unwrap();
            w.finish().unwrap();
        }
        let extracted = extract_optiscaler_archive(&new_zip, &opti_root, "0.9.5").unwrap();
        assert!(Path::new(&extracted.root_dir).join("OptiScaler.dll").is_file());
        assert!(!stale_dir.exists(), "stale OptiScaler cache directory must be pruned");
    }
}
