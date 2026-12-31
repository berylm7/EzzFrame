use crate::models::{
    AppError, ArabicPatchManifest, GameEntry, InstallManifest, InstalledGameMod,
    MfgUnlockerManifest, MfgUnlockerPackageInfo, OptiScalerManifest, OptiScalerPackageInfo,
    PackageInfo, SaveFileManifest,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppState {
    pub language: String,
    pub active_package_id: Option<String>,
    pub packages: Vec<PackageInfo>,
    pub known_hashes: HashMap<String, String>,
    pub custom_scan_dirs: Vec<String>,
    pub manual_games: Vec<GameEntry>,
    pub exe_overrides: HashMap<String, String>,
    pub manifests: HashMap<String, InstallManifest>,
    #[serde(default)]
    pub last_engine_check_ts: u64,
    #[serde(default)]
    pub optiscaler_package: Option<OptiScalerPackageInfo>,
    #[serde(default)]
    pub optiscaler_manifests: HashMap<String, OptiScalerManifest>,
    #[serde(default)]
    pub last_optiscaler_check_ts: u64,
    #[serde(default)]
    pub arabic_manifests: HashMap<String, ArabicPatchManifest>,
    #[serde(default)]
    pub save_manifests: HashMap<String, SaveFileManifest>,
    #[serde(default)]
    pub mfg_unlocker_package: Option<MfgUnlockerPackageInfo>,
    #[serde(default)]
    pub mfg_unlocker_manifests: HashMap<String, MfgUnlockerManifest>,
    #[serde(default)]
    pub last_mfg_unlocker_check_ts: u64,
    #[serde(default)]
    pub game_mods: HashMap<String, Vec<InstalledGameMod>>,
    #[serde(default)]
    pub last_seen_app_version: Option<String>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            language: "ar".into(),
            active_package_id: None,
            packages: Vec::new(),
            known_hashes: HashMap::new(),
            custom_scan_dirs: Vec::new(),
            manual_games: Vec::new(),
            exe_overrides: HashMap::new(),
            manifests: HashMap::new(),
            last_engine_check_ts: 0,
            optiscaler_package: None,
            optiscaler_manifests: HashMap::new(),
            last_optiscaler_check_ts: 0,
            arabic_manifests: HashMap::new(),
            save_manifests: HashMap::new(),
            mfg_unlocker_package: None,
            mfg_unlocker_manifests: HashMap::new(),
            last_mfg_unlocker_check_ts: 0,
            game_mods: HashMap::new(),
            last_seen_app_version: None,
        }
    }
}

impl AppState {
    pub fn default_data_dir() -> PathBuf {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("DlssgSm86Manager")
    }

    pub fn load(path: &Path) -> Result<Self, AppError> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let raw = std::fs::read_to_string(path)?;
        let trimmed = raw.trim_start_matches('\u{FEFF}');
        if trimmed.trim().is_empty() {
            return Ok(Self::default());
        }
        Ok(serde_json::from_str(trimmed)?)
    }

    pub fn save(&self, path: &Path) -> Result<(), AppError> {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::{
            MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
        };

        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension("json.tmp");
        let serialized = serde_json::to_string_pretty(self)?;
        std::fs::write(&tmp, serialized)?;

        let src_w: Vec<u16> = tmp.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
        let dst_w: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
        let ok = unsafe {
            MoveFileExW(
                src_w.as_ptr(),
                dst_w.as_ptr(),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        };
        if ok == 0 {
            return Err(AppError::Io(std::io::Error::last_os_error()));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn state_round_trips_and_retains_known_hashes() {
        let tmp = tempdir().unwrap();
        let path = tmp.path().join("state.json");
        let mut st = AppState::default();
        st.language = "ar".into();
        st.known_hashes
            .insert("abc123".into(), "0.4.3-bugfix2/version.dll".into());
        st.save(&path).unwrap();

        let loaded = AppState::load(&path).unwrap();
        assert_eq!(loaded.language, "ar");
        assert_eq!(
            loaded.known_hashes.get("abc123").map(String::as_str),
            Some("0.4.3-bugfix2/version.dll")
        );
    }

    #[test]
    fn load_returns_default_when_missing() {
        let tmp = tempdir().unwrap();
        let path = tmp.path().join("missing_state.json");
        let loaded = AppState::load(&path).unwrap();
        assert_eq!(loaded.language, "ar");
        assert!(loaded.packages.is_empty());
    }
}
