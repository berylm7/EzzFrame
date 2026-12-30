use dlssg_manager_lib::analyzer::analyze_game;
use dlssg_manager_lib::ini::{preset_config, PresetKind};
use dlssg_manager_lib::installer::{install_mod, switch_proxy, uninstall_mod, InstallRequest};
use dlssg_manager_lib::logs::inspect_game_log;
use dlssg_manager_lib::models::LogVerdict;
use dlssg_manager_lib::packages::import_package_zip;
use dlssg_manager_lib::system::probe_system_readiness;
use std::path::Path;
use tempfile::tempdir;

#[test]
fn real_system_probe_returns_valid_gpu_info() {
    let sys = probe_system_readiness();
    assert!(!sys.gpu_name.is_empty());
    println!(
        "Detected GPU: {} | Tier: {:?} | Driver: {:?} (>=580: {}) | HAGS: {:?}",
        sys.gpu_name, sys.gpu_tier, sys.driver_version, sys.driver_meets_floor, sys.hags
    );
}

#[test]
fn real_zip_import_and_full_lifecycle_if_present() {
    let Ok(zip_env) = std::env::var("FRAMESHIFT_TEST_ZIP") else {
        return;
    };
    let real_zip = Path::new(&zip_env);
    if !real_zip.is_file() {
        return;
    }

    let tmp = tempdir().unwrap();
    let pkgs_dir = tmp.path().join("packages");
    let backups_dir = tmp.path().join("backups");

    // 1. Import the real 157MB user archive (should skip old archive/ dir cleanly!)
    let (pkg, hashes) = import_package_zip(real_zip, &pkgs_dir).unwrap();
    assert_eq!(pkg.version, "0.4.3-bugfix2");
    assert_eq!(pkg.available_proxies.len(), 6);
    assert!(pkg.capabilities.has_xefg);
    assert!(!pkg.capabilities.has_sr);
    assert!(!pkg.capabilities.has_rr);
    assert!(!Path::new(&pkg.root_dir).join("archive").exists());

    // 2. Mock an Unreal Engine game directory with OptiScaler on version.dll to test auto-selection
    let game_root = tmp.path().join("TestGame");
    let exe_dir = game_root.join("Game").join("Binaries").join("Win64");
    std::fs::create_dir_all(&exe_dir).unwrap();
    let exe = exe_dir.join("TestGame-Win64-Shipping.exe");
    // Copy a real PE header (e.g., from extracted version.dll) as a valid x64 PE
    std::fs::copy(Path::new(&pkg.root_dir).join("version.dll"), &exe).unwrap();
    // Plant a foreign version.dll + OptiScaler.ini so analyzer MUST skip version.dll -> winmm.dll!
    std::fs::write(exe_dir.join("version.dll"), b"FOREIGN_OPTISCALER_VERSION").unwrap();
    std::fs::write(exe_dir.join("OptiScaler.ini"), b"[OptiScaler]").unwrap();

    let analysis_before = analyze_game(&game_root, &exe, Some(&pkg), &hashes);
    assert!(!analysis_before.installed);
    assert_eq!(analysis_before.recommendation.proxy_name, "winmm.dll");

    // 3. Install using auto-selected winmm.dll
    let cfg = preset_config(PresetKind::Recommended, &pkg.capabilities);
    let req = InstallRequest {
        game_id: "real-test".into(),
        game_name: "Real Test".into(),
        game_root: game_root.clone(),
        exe_path: exe.clone(),
        proxy_name: analysis_before.recommendation.proxy_name.clone(),
        config: cfg,
        confirm_anticheat: false,
        allow_backup_foreign: false,
        upgrade_gen_a_dlssg_path: None,
    };
    let manifest = install_mod(&req, &pkg, &backups_dir, &hashes).unwrap();
    assert!(exe_dir.join("winmm.dll").is_file());
    assert!(exe_dir.join("dlssg_sm86.ini").is_file());
    assert!(exe_dir.join(r"dlssg_sm86\backend\sm86_backend.dll").is_file());
    assert_eq!(
        std::fs::read(exe_dir.join("version.dll")).unwrap(),
        b"FOREIGN_OPTISCALER_VERSION"
    );

    // 4. Analyze after install -> recognized as InstalledCurrent on winmm.dll
    let analysis_after = analyze_game(&game_root, &exe, Some(&pkg), &hashes);
    assert!(analysis_after.installed);
    assert_eq!(analysis_after.installed_proxy.as_deref(), Some("winmm.dll"));

    // 5. Switch proxy to dbghelp.dll
    switch_proxy(
        &exe_dir,
        "winmm.dll",
        "dbghelp.dll",
        &pkg,
        &backups_dir,
        &hashes,
        false,
    )
    .unwrap();
    assert!(!exe_dir.join("winmm.dll").exists());
    assert!(exe_dir.join("dbghelp.dll").is_file());

    // 6. Write mock runtime log and verify log inspector
    std::fs::create_dir_all(exe_dir.join(r"dlssg_sm86\logs")).unwrap();
    std::fs::write(
        exe_dir.join(r"dlssg_sm86\logs\dlssg_sm86.log"),
        "2026-12-30 00:30:00.000  pid 777  TestGame-Win64-Shipping.exe  I  {\"event\":\"configuration\",\"enabled\":true,\"proxies\":{\"active\":\"dbghelp.dll\",\"standby\":[]}}\n2026-12-30 00:30:00.100  pid 777  TestGame-Win64-Shipping.exe  I  {\"event\":\"runtime_redirect\",\"selected_source\":\"bundled\"}\n2026-12-30 00:30:00.200  pid 777  TestGame-Win64-Shipping.exe  I  {\"event\":\"backend_install\",\"status\":0}\n2026-12-30 00:30:00.300  pid 777  TestGame-Win64-Shipping.exe  I  {\"event\":\"install\",\"active\":true}\n",
    )
    .unwrap();
    let diag = inspect_game_log(&exe);
    assert_eq!(diag.verdict, LogVerdict::Working);
    assert_eq!(diag.active_proxy.as_deref(), Some("dbghelp.dll"));

    // 7. Uninstall cleanly and verify foreign OptiScaler version.dll is untouched
    uninstall_mod(&exe_dir, &["dbghelp.dll".into()], &manifest.backups).unwrap();
    assert!(!exe_dir.join("dbghelp.dll").exists());
    assert!(!exe_dir.join("dlssg_sm86.ini").exists());
    assert!(!exe_dir.join("dlssg_sm86").exists());
    assert_eq!(
        std::fs::read(exe_dir.join("version.dll")).unwrap(),
        b"FOREIGN_OPTISCALER_VERSION"
    );
}

#[test]
fn real_silent_hill_2_analysis_detects_gen_a_if_installed() {
    let Ok(sh2_env) = std::env::var("FRAMESHIFT_TEST_SH2_DIR") else {
        return;
    };
    let sh2_root = Path::new(&sh2_env);
    let sh2_exe = sh2_root.join(r"SHProto\Binaries\Win64\SHProto-Win64-Shipping.exe");
    if !sh2_exe.is_file() {
        return;
    }
    let a = analyze_game(sh2_root, &sh2_exe, None, &std::collections::HashMap::new());
    println!(
        "SH2 analysis: api={:?} gen={:?} ver={:?} path={:?} proxy={}",
        a.graphics_api, a.dlssg_generation, a.dlssg_version, a.dlssg_path, a.recommendation.proxy_name
    );
    assert!(matches!(
        a.dlssg_generation,
        dlssg_manager_lib::models::DlssgGeneration::GenA
            | dlssg_manager_lib::models::DlssgGeneration::GenB
    ));
    assert!(a.dlssg_path.is_some());
    assert_eq!(a.recommendation.proxy_name, "version.dll");
}
