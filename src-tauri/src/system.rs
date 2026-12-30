use crate::models::{GpuTier, HagsStatus, SystemReadiness};
use winreg::enums::HKEY_LOCAL_MACHINE;
use winreg::RegKey;

/// Converts Windows WDDM NVIDIA driver version (e.g. "32.0.16.2147") into public driver version (621.47).
pub fn parse_wddm_nvidia_driver(raw: &str) -> Option<f32> {
    let parts: Vec<&str> = raw.trim().split('.').collect();
    if parts.len() != 4 {
        return None;
    }
    let third: u32 = parts[2].parse().ok()?;
    let fourth_str = parts[3];
    if fourth_str.len() < 4 {
        return None;
    }
    let fourth: u32 = fourth_str.parse().ok()?;
    let last_digit_of_third = third % 10;
    let combined = last_digit_of_third * 10000 + (fourth % 10000);
    let major = combined / 100;
    let minor = combined % 100;
    Some(major as f32 + (minor as f32) / 100.0)
}

pub fn classify_gpu(name: &str) -> GpuTier {
    let up = name.to_uppercase();
    if !up.contains("NVIDIA") && !up.contains("RTX") {
        return GpuTier::Unsupported;
    }
    if !up.contains("RTX") {
        return GpuTier::Unsupported;
    }
    // Check RTX 50xx / 40xx / 30xx / 20xx
    if up.contains("RTX 50") || up.contains("RTX 40") || up.contains("RTX 4000") || up.contains("RTX 5000") {
        return GpuTier::Rtx4050;
    }
    if up.contains("RTX 30") || up.contains("RTX A") {
        return GpuTier::Rtx30Sm86;
    }
    if up.contains("RTX 20") {
        return GpuTier::Rtx20Sm75;
    }
    GpuTier::Unsupported
}

pub fn parse_hags_reg_value(val: Option<u32>) -> HagsStatus {
    match val {
        Some(2) => HagsStatus::Enabled,
        Some(1) => HagsStatus::Disabled,
        _ => HagsStatus::Unknown,
    }
}

pub fn resolve_hags_status(reg_val: Option<u32>, windows_build: Option<u32>) -> HagsStatus {
    match reg_val {
        Some(2) => HagsStatus::Enabled,
        Some(1) => HagsStatus::Disabled,
        // On Windows 11 (build >= 22000), HAGS defaults to Enabled when HwSchMode is not overridden.
        None if windows_build.map(|b| b >= 22000).unwrap_or(false) => HagsStatus::Enabled,
        _ => HagsStatus::Unknown,
    }
}

pub fn probe_system_readiness() -> SystemReadiness {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let mut best_gpu: Option<(String, GpuTier, Option<String>, Option<f32>)> = None;

    if let Ok(class_key) = hklm.open_subkey(
        r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}",
    ) {
        for sub_name in class_key.enum_keys().flatten() {
            if sub_name.len() != 4 || !sub_name.chars().all(|c| c.is_ascii_digit()) {
                continue;
            }
            if let Ok(sub) = class_key.open_subkey(&sub_name) {
                let desc: String = sub.get_value("DriverDesc").unwrap_or_default();
                if desc.is_empty() {
                    continue;
                }
                let raw_ver: Option<String> = sub.get_value("DriverVersion").ok();
                let tier = classify_gpu(&desc);
                let parsed_ver = raw_ver.as_deref().and_then(parse_wddm_nvidia_driver);
                let priority = |t: &GpuTier| match t {
                    GpuTier::Rtx30Sm86 => 4,
                    GpuTier::Rtx20Sm75 => 3,
                    GpuTier::Rtx4050 => 2,
                    GpuTier::Unsupported => 1,
                };
                let replace = match &best_gpu {
                    None => true,
                    Some((_, prev_tier, _, _)) => priority(&tier) > priority(prev_tier),
                };
                if replace {
                    best_gpu = Some((desc, tier, raw_ver, parsed_ver));
                }
            }
        }
    }

    let hags_val: Option<u32> = hklm
        .open_subkey(r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers")
        .ok()
        .and_then(|k| k.get_value("HwSchMode").ok());
    let win_build: Option<u32> = hklm
        .open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion")
        .ok()
        .and_then(|k| k.get_value::<String, _>("CurrentBuildNumber").ok())
        .and_then(|s| s.parse::<u32>().ok());
    let hags = resolve_hags_status(hags_val, win_build);

    let (gpu_name, gpu_tier, driver_version_raw, driver_version) = best_gpu.unwrap_or_else(|| {
        (
            "Unknown GPU".to_string(),
            GpuTier::Unsupported,
            None,
            None,
        )
    });

    let driver_meets_floor = driver_version.map(|v| v >= 580.0).unwrap_or(false);

    SystemReadiness {
        gpu_name,
        gpu_tier,
        driver_version,
        driver_version_raw,
        driver_meets_floor,
        hags,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_wddm_nvidia_driver_versions() {
        assert_eq!(parse_wddm_nvidia_driver("32.0.16.2147"), Some(621.47));
        assert_eq!(parse_wddm_nvidia_driver("32.0.15.8010"), Some(580.10));
        assert_eq!(parse_wddm_nvidia_driver("31.0.15.6636"), Some(566.36));
        assert_eq!(parse_wddm_nvidia_driver("invalid"), None);
    }

    #[test]
    fn classifies_nvidia_gpu_tiers() {
        assert_eq!(classify_gpu("NVIDIA GeForce RTX 3070 Ti"), GpuTier::Rtx30Sm86);
        assert_eq!(classify_gpu("NVIDIA GeForce RTX 3060 Laptop GPU"), GpuTier::Rtx30Sm86);
        assert_eq!(classify_gpu("NVIDIA GeForce RTX 2080 Ti"), GpuTier::Rtx20Sm75);
        assert_eq!(classify_gpu("NVIDIA GeForce RTX 4090"), GpuTier::Rtx4050);
        assert_eq!(classify_gpu("NVIDIA GeForce RTX 5070"), GpuTier::Rtx4050);
        assert_eq!(classify_gpu("NVIDIA GeForce GTX 1660 Super"), GpuTier::Unsupported);
        assert_eq!(classify_gpu("AMD Radeon RX 7900 XTX"), GpuTier::Unsupported);
    }

    #[test]
    fn maps_hags_registry_values() {
        assert_eq!(parse_hags_reg_value(Some(2)), HagsStatus::Enabled);
        assert_eq!(parse_hags_reg_value(Some(1)), HagsStatus::Disabled);
        assert_eq!(parse_hags_reg_value(None), HagsStatus::Unknown);
        assert_eq!(resolve_hags_status(None, Some(22631)), HagsStatus::Enabled);
        assert_eq!(resolve_hags_status(Some(1), Some(22631)), HagsStatus::Disabled);
        assert_eq!(resolve_hags_status(None, Some(19045)), HagsStatus::Unknown);
    }
}
