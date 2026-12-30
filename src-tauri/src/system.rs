use crate::models::{GpuFamily, GpuTier, HagsStatus, SystemReadiness};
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
    if !up.contains("RTX") {
        return GpuTier::Unsupported;
    }
    // Workstation Ada cards (e.g. "NVIDIA RTX 5000 Ada Generation") must classify as Ada, not Blackwell
    if up.contains("ADA") {
        return GpuTier::Rtx40Ada;
    }
    // Check RTX 50xx (Blackwell) / 40xx (Ada) / 30xx (Ampere) / 20xx (Turing)
    if up.contains("RTX 50")
        || up.contains("RTX 5000")
        || up.contains("RTX PRO 5000")
        || up.contains("RTX PRO 6000")
    {
        return GpuTier::Rtx50Blackwell;
    }
    if up.contains("RTX 40") || up.contains("RTX 4000") {
        return GpuTier::Rtx40Ada;
    }
    if up.contains("RTX 30") || up.contains("RTX A") {
        return GpuTier::Rtx30Sm86;
    }
    if up.contains("RTX 20") {
        return GpuTier::Rtx20Sm75;
    }
    GpuTier::Unsupported
}

pub fn classify_gpu_family(name: &str) -> GpuFamily {
    let up = name.to_uppercase();
    if up.contains("NVIDIA") || up.contains("RTX") || up.contains("GTX") {
        if up.contains("RTX") {
            return GpuFamily::NvidiaRtx;
        }
        if up.contains("GTX 16") || up.contains("GTX16") {
            return GpuFamily::NvidiaGtx16;
        }
        if up.contains("GTX") || up.contains("GEFORCE") {
            return GpuFamily::NvidiaGtx;
        }
    }
    if up.contains("AMD") || up.contains("RADEON") || up.contains("RX ") {
        if up.contains("RX 9") || up.contains("W9") {
            return GpuFamily::AmdRdna4;
        }
        if up.contains("RX 7") || up.contains("W7") {
            return GpuFamily::AmdRdna3;
        }
        if up.contains("RX 6") || up.contains("W6") {
            return GpuFamily::AmdRdna2;
        }
        if up.contains("RX 5300")
            || up.contains("RX 5500")
            || up.contains("RX 5600")
            || up.contains("RX 5700")
            || up.contains("W5500")
            || up.contains("W5700")
        {
            return GpuFamily::AmdRdna1;
        }
        return GpuFamily::AmdOther;
    }
    if up.contains("INTEL") && up.contains("ARC") {
        return GpuFamily::IntelArc;
    }
    GpuFamily::Unknown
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
    let mut best_gpu: Option<(String, GpuTier, GpuFamily, Option<String>, Option<f32>)> = None;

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
                let family = classify_gpu_family(&desc);
                let parsed_ver = if matches!(
                    family,
                    GpuFamily::NvidiaRtx | GpuFamily::NvidiaGtx16 | GpuFamily::NvidiaGtx
                ) {
                    raw_ver.as_deref().and_then(parse_wddm_nvidia_driver)
                } else {
                    None
                };
                let priority = |f: &GpuFamily, t: &GpuTier| match (f, t) {
                    (GpuFamily::NvidiaRtx, GpuTier::Rtx50Blackwell) => 11,
                    (GpuFamily::NvidiaRtx, GpuTier::Rtx40Ada) => 10,
                    (GpuFamily::NvidiaRtx, GpuTier::Rtx30Sm86) => 9,
                    (GpuFamily::NvidiaRtx, GpuTier::Rtx20Sm75) => 8,
                    (GpuFamily::AmdRdna4, _) => 7,
                    (GpuFamily::AmdRdna3, _) => 6,
                    (GpuFamily::AmdRdna2, _) => 5,
                    (GpuFamily::AmdRdna1, _) => 4,
                    (GpuFamily::IntelArc, _) => 4,
                    (GpuFamily::NvidiaGtx16, _) => 4,
                    (GpuFamily::NvidiaGtx, _) => 3,
                    (GpuFamily::AmdOther, _) => 2,
                    _ => 1,
                };
                let replace = match &best_gpu {
                    None => true,
                    Some((_, prev_tier, prev_fam, _, _)) => {
                        priority(&family, &tier) > priority(prev_fam, prev_tier)
                    }
                };
                if replace {
                    best_gpu = Some((desc, tier, family, raw_ver, parsed_ver));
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

    let (gpu_name, gpu_tier, gpu_family, driver_version_raw, driver_version) =
        best_gpu.unwrap_or_else(|| {
            (
                "Unknown GPU".to_string(),
                GpuTier::Unsupported,
                GpuFamily::Unknown,
                None,
                None,
            )
        });

    let driver_meets_floor = driver_version.map(|v| v >= 580.0).unwrap_or(false);

    SystemReadiness {
        gpu_name,
        gpu_tier,
        gpu_family,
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
        assert_eq!(classify_gpu("NVIDIA GeForce RTX 4090"), GpuTier::Rtx40Ada);
        assert_eq!(classify_gpu("NVIDIA GeForce RTX 4060 Ti"), GpuTier::Rtx40Ada);
        assert_eq!(classify_gpu("NVIDIA RTX 5000 Ada Generation"), GpuTier::Rtx40Ada);
        assert_eq!(classify_gpu("NVIDIA GeForce RTX 5070"), GpuTier::Rtx50Blackwell);
        assert_eq!(classify_gpu("NVIDIA GeForce RTX 5090"), GpuTier::Rtx50Blackwell);
        assert_eq!(classify_gpu("NVIDIA GeForce GTX 1660 Super"), GpuTier::Unsupported);
        assert_eq!(classify_gpu("AMD Radeon RX 7900 XTX"), GpuTier::Unsupported);

        assert_eq!(classify_gpu_family("AMD Radeon RX 9070 XT"), GpuFamily::AmdRdna4);
        assert_eq!(classify_gpu_family("AMD Radeon RX 7800 XT"), GpuFamily::AmdRdna3);
        assert_eq!(classify_gpu_family("AMD Radeon RX 6700 XT"), GpuFamily::AmdRdna2);
        assert_eq!(classify_gpu_family("AMD Radeon RX 5700 XT"), GpuFamily::AmdRdna1);
        assert_eq!(classify_gpu_family("AMD Radeon RX 5600 XT"), GpuFamily::AmdRdna1);
        assert_eq!(classify_gpu_family("Radeon RX 580 Series"), GpuFamily::AmdOther);
        assert_eq!(classify_gpu_family("Radeon RX 570 Series"), GpuFamily::AmdOther);
        assert_eq!(classify_gpu_family("AMD Radeon(TM) Graphics"), GpuFamily::AmdOther);
        assert_eq!(classify_gpu_family("Intel(R) Arc(TM) B580 Graphics"), GpuFamily::IntelArc);
        assert_eq!(classify_gpu_family("NVIDIA GeForce GTX 1660 Super"), GpuFamily::NvidiaGtx16);
        assert_eq!(classify_gpu_family("NVIDIA GeForce GTX 1650"), GpuFamily::NvidiaGtx16);
        assert_eq!(classify_gpu_family("NVIDIA GeForce GTX 1080 Ti"), GpuFamily::NvidiaGtx);
        assert_eq!(classify_gpu_family("NVIDIA GeForce GTX 1060 6GB"), GpuFamily::NvidiaGtx);
        assert_eq!(classify_gpu_family("NVIDIA GeForce RTX 3070 Ti"), GpuFamily::NvidiaRtx);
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
