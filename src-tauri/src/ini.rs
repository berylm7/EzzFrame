use crate::models::{IniConfig, PackageCapabilities};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PresetKind {
    Recommended,
    MaxPerformance,
    Xess4x,
}

pub fn preset_config(kind: PresetKind, caps: &PackageCapabilities) -> IniConfig {
    let mut cfg = IniConfig::default();
    match kind {
        PresetKind::Recommended => {
            cfg.engine = "DLSS".into();
            cfg.max_generated_frames = 1;
            cfg.dlssg_optimized = 1;
            cfg.dlssg_mode = "Quality".into();
            cfg.dlssg_preset = "C".into();
            cfg.sr_mode = "Off".into();
            cfg.rr_mode = "Off".into();
        }
        PresetKind::MaxPerformance => {
            cfg.engine = "DLSS".into();
            cfg.max_generated_frames = 3;
            cfg.dlssg_optimized = 2;
            cfg.dlssg_mode = "Performance".into();
            cfg.dlssg_preset = "C".into();
            cfg.sr_mode = if caps.has_sr {
                "Auto-PERF".into()
            } else {
                "Off".into()
            };
            cfg.rr_mode = if caps.has_rr {
                "Performance".into()
            } else {
                "Off".into()
            };
        }
        PresetKind::Xess4x => {
            cfg.engine = "XeSS".into();
            cfg.max_generated_frames = 3;
            cfg.xefg_mode = "Quality".into();
            cfg.xefg_flow_resolution = "CoarseAt4K".into();
            cfg.xefg_use_hudless = "Auto".into();
            cfg.sr_mode = "Off".into();
            cfg.rr_mode = "Off".into();
        }
    }
    cfg
}

fn is_valid_key_name(raw: &str) -> bool {
    let s = raw.trim();
    if s.is_empty() || s == "0" {
        return true;
    }
    let up = s.to_uppercase();
    if matches!(
        up.as_str(),
        "INSERT" | "DELETE" | "HOME" | "END" | "PAGEUP" | "PAGEDOWN" | "PAUSE" | "SCROLLLOCK"
    ) {
        return true;
    }
    if up.starts_with('F') {
        if let Ok(n) = up[1..].parse::<u8>() {
            return (1..=24).contains(&n);
        }
    }
    if s.len() == 1 && s.chars().all(|c| c.is_ascii_alphanumeric()) {
        return true;
    }
    if let Some(hex) = up.strip_prefix("0X") {
        return u16::from_str_radix(hex, 16).is_ok();
    }
    s.parse::<u16>().is_ok()
}

fn canonical_choice(value: &str, allowed: &[&str]) -> Option<String> {
    let v = value.trim();
    for &a in allowed {
        if v.eq_ignore_ascii_case(a) {
            return Some(a.to_string());
        }
    }
    None
}

pub fn validate_and_sanitize(
    cfg: &IniConfig,
    caps: &PackageCapabilities,
) -> Result<IniConfig, Vec<String>> {
    let mut out = cfg.clone();
    let mut errors = Vec::new();

    match canonical_choice(&out.engine, &["DLSS", "XeSS"]) {
        Some(e) => out.engine = e,
        None => errors.push(format!("Invalid [FrameGeneration] Engine: {}", out.engine)),
    }

    if out.max_generated_frames > 5 {
        errors.push("MaxGeneratedFrames must be 0..=5".into());
    }
    if out.engine == "XeSS" {
        if !caps.has_xefg {
            errors.push("Active package does not include XeSS-FG (xefg_kernels.dll)".into());
        }
        if out.max_generated_frames > 3 {
            errors.push("XeSS-FG supports at most 4X (MaxGeneratedFrames <= 3)".into());
        }
    }

    if out.dlssg_optimized > 3 {
        errors.push("[DLSSG] Optimized must be 0..=3".into());
    }
    match canonical_choice(&out.dlssg_mode, &["Quality", "Performance"]) {
        Some(m) => out.dlssg_mode = m,
        None => errors.push(format!("Invalid [DLSSG] Mode: {}", out.dlssg_mode)),
    }
    match canonical_choice(&out.dlssg_preset, &["A", "B", "C"]) {
        Some(p) => out.dlssg_preset = p,
        None => errors.push(format!("Invalid [DLSSG] Preset: {}", out.dlssg_preset)),
    }

    match canonical_choice(&out.xefg_mode, &["Quality", "Performance"]) {
        Some(m) => out.xefg_mode = m,
        None => errors.push(format!("Invalid [XeSSFG] Mode: {}", out.xefg_mode)),
    }
    match canonical_choice(
        &out.xefg_flow_resolution,
        &["Coarse", "Middle", "Fine", "CoarseAt4K"],
    ) {
        Some(f) => out.xefg_flow_resolution = f,
        None => errors.push(format!(
            "Invalid [XeSSFG] FlowResolution: {}",
            out.xefg_flow_resolution
        )),
    }
    match canonical_choice(&out.xefg_use_hudless, &["Auto", "0", "1"]) {
        Some(h) => out.xefg_use_hudless = h,
        None => errors.push(format!(
            "Invalid [XeSSFG] UseHudless: {}",
            out.xefg_use_hudless
        )),
    }

    let sr_allowed = [
        "Off",
        "Auto-PERF",
        "Auto-INT8",
        "M-PERF",
        "L-PERF",
        "M-INT8",
        "L-INT8",
        "M-FP16",
        "L-FP16",
    ];
    match canonical_choice(&out.sr_mode, &sr_allowed) {
        Some(m) => out.sr_mode = if caps.has_sr { m } else { "Off".into() },
        None => errors.push(format!("Invalid [SuperResolution] Mode: {}", out.sr_mode)),
    }

    match canonical_choice(&out.rr_mode, &["Off", "Performance", "Mixed"]) {
        Some(m) => out.rr_mode = if caps.has_rr { m } else { "Off".into() },
        None => errors.push(format!("Invalid [RayReconstruction] Mode: {}", out.rr_mode)),
    }

    match canonical_choice(&out.runtime_mode, &["Bundled", "External", "Pinned"]) {
        Some(m) => out.runtime_mode = m,
        None => out.runtime_mode = "Bundled".into(),
    }

    if out.logging_level > 3 {
        errors.push("[Logging] Level must be 0..=3".into());
    }
    out.logging_directory = out
        .logging_directory
        .replace(['\r', '\n'], "")
        .trim()
        .to_string();
    if out.logging_directory.is_empty() {
        out.logging_directory = r"dlssg_sm86\logs".into();
    }
    for kvs in out.extra_keys.values_mut() {
        for v in kvs.values_mut() {
            *v = v.replace(['\r', '\n'], "");
        }
    }
    if !(1..=8).contains(&out.marker_scale) {
        out.marker_scale = 3;
    }
    if let Some(ref k) = out.toggle_official_key {
        let trimmed = k.trim();
        if trimmed.is_empty() || trimmed == "0" {
            out.toggle_official_key = None;
        } else if !is_valid_key_name(trimmed) {
            errors.push(format!("Invalid ToggleOfficialKey: {trimmed}"));
        } else {
            out.toggle_official_key = Some(trimmed.to_string());
        }
    }

    match canonical_choice(&out.spoof_arch_to_game, &["Auto", "0", "1"]) {
        Some(v) => out.spoof_arch_to_game = v,
        None => out.spoof_arch_to_game = "Auto".into(),
    }
    match canonical_choice(&out.spoof_arch_value, &["Auto", "Ada", "Blackwell"]) {
        Some(v) => out.spoof_arch_value = v,
        None => out.spoof_arch_value = "Auto".into(),
    }

    if errors.is_empty() {
        Ok(out)
    } else {
        Err(errors)
    }
}

pub fn parse_ini(raw: &str) -> (IniConfig, Vec<String>) {
    let mut cfg = IniConfig::default();
    let mut notices = Vec::new();
    let mut section = String::new();
    let mut has_new_dlssg_optimized = false;
    let mut has_new_dlssg_preset = false;
    let mut legacy_optimized: Option<u8> = None;
    let mut legacy_preset: Option<String> = None;

    let clean = raw.trim_start_matches('\u{FEFF}');
    for line in clean.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with(';') || trimmed.starts_with('#') {
            continue;
        }
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            section = trimmed[1..trimmed.len() - 1].trim().to_string();
            continue;
        }
        let Some((k_raw, v_raw)) = trimmed.split_once('=') else {
            continue;
        };
        let key = k_raw.trim();
        // Strip inline ; comment if present
        let val = v_raw.split(';').next().unwrap_or("").trim();
        if key.is_empty() {
            continue;
        }

        let sec_low = section.to_ascii_lowercase();
        let key_low = key.to_ascii_lowercase();

        match (sec_low.as_str(), key_low.as_str()) {
            ("general", "enabled") => {
                cfg.enabled = val != "0" && !val.eq_ignore_ascii_case("false");
            }
            ("framegeneration", "engine") => {
                if let Some(c) = canonical_choice(val, &["DLSS", "XeSS"]) {
                    cfg.engine = c;
                }
            }
            ("framegeneration", "maxgeneratedframes") => {
                if let Ok(n) = val.parse::<u8>() {
                    cfg.max_generated_frames = n.min(5);
                }
            }
            ("framegeneration", "optimized") => {
                if let Ok(n) = val.parse::<u8>() {
                    legacy_optimized = Some(n.min(3));
                    notices.push("Migrated legacy [FrameGeneration] Optimized -> [DLSSG] Optimized".into());
                }
            }
            ("dlssg", "optimized") => {
                if let Ok(n) = val.parse::<u8>() {
                    cfg.dlssg_optimized = n.min(3);
                    has_new_dlssg_optimized = true;
                }
            }
            ("dlssg", "mode") => {
                if let Some(c) = canonical_choice(val, &["Quality", "Performance"]) {
                    cfg.dlssg_mode = c;
                }
            }
            ("dlssg", "preset") => {
                if val.eq_ignore_ascii_case("Auto") {
                    cfg.dlssg_preset = "A".into();
                    notices.push("Migrated deprecated [DLSSG] Preset=Auto -> A".into());
                } else if let Some(c) = canonical_choice(val, &["A", "B", "C"]) {
                    cfg.dlssg_preset = c;
                }
                has_new_dlssg_preset = true;
            }
            ("xessfg", "mode") => {
                if let Some(c) = canonical_choice(val, &["Quality", "Performance"]) {
                    cfg.xefg_mode = c;
                }
            }
            ("xessfg", "flowresolution") => {
                if let Some(c) =
                    canonical_choice(val, &["Coarse", "Middle", "Fine", "CoarseAt4K"])
                {
                    cfg.xefg_flow_resolution = c;
                }
            }
            ("xessfg", "usehudless") => {
                if let Some(c) = canonical_choice(val, &["Auto", "0", "1"]) {
                    cfg.xefg_use_hudless = c;
                }
            }
            ("xessfg", "model") | ("xessfg", "runner") => {
                notices.push(format!("Dropped removed [XeSSFG] {key}"));
            }
            ("superresolution", "mode") => {
                if let Some(c) = canonical_choice(
                    val,
                    &[
                        "Off",
                        "Auto-PERF",
                        "Auto-INT8",
                        "M-PERF",
                        "L-PERF",
                        "M-INT8",
                        "L-INT8",
                        "M-FP16",
                        "L-FP16",
                    ],
                ) {
                    cfg.sr_mode = c;
                }
            }
            ("rayreconstruction", "mode") => {
                if let Some(c) = canonical_choice(val, &["Off", "Performance", "Mixed"]) {
                    cfg.rr_mode = c;
                }
            }
            ("runtime", "mode") => {
                if val.eq_ignore_ascii_case("Auto") {
                    cfg.runtime_mode = "Bundled".into();
                    notices.push("Migrated deprecated [Runtime] Mode=Auto -> Bundled".into());
                } else if let Some(c) = canonical_choice(val, &["Bundled", "External", "Pinned"]) {
                    cfg.runtime_mode = c;
                }
            }
            ("runtime", "cachedirectory") => {
                notices.push("Dropped removed [Runtime] CacheDirectory".into());
            }
            ("logging", "level") => {
                if let Ok(n) = val.parse::<u8>() {
                    cfg.logging_level = n.min(3);
                }
            }
            ("logging", "directory") => {
                if !val.is_empty() {
                    cfg.logging_directory = val.to_string();
                }
            }
            ("logging", "frametiming") => {
                cfg.frame_timing = val == "1" || val.eq_ignore_ascii_case("true");
            }
            ("debug", "debughud") => {
                cfg.debug_hud = val == "1" || val.eq_ignore_ascii_case("true");
            }
            ("debug", "toggleofficialkey") => {
                if !val.is_empty() && val != "0" {
                    cfg.toggle_official_key = Some(val.to_string());
                }
            }
            ("debug", "markerscale") => {
                if let Ok(n) = val.parse::<u8>() {
                    cfg.marker_scale = n.clamp(1, 8);
                }
            }
            ("compatibility", "optimizedkernels") => {
                if let Ok(n) = val.parse::<u8>() {
                    legacy_optimized = Some(n.min(3));
                    notices.push("Migrated legacy [Compatibility] OptimizedKernels -> [DLSSG] Optimized".into());
                }
            }
            ("compatibility", "preset") => {
                if let Some(c) = canonical_choice(val, &["A", "B", "C"]) {
                    legacy_preset = Some(c);
                    notices.push("Migrated legacy [Compatibility] Preset -> [DLSSG] Preset".into());
                }
            }
            ("compatibility", "spoofarchtogame") => {
                if let Some(c) = canonical_choice(val, &["Auto", "0", "1"]) {
                    cfg.spoof_arch_to_game = c;
                }
            }
            ("compatibility", "spoofarchvalue") => {
                if let Some(c) = canonical_choice(val, &["Auto", "Ada", "Blackwell"]) {
                    cfg.spoof_arch_value = c;
                }
            }
            _ => {
                if !section.is_empty() && !val.is_empty() {
                    cfg.extra_keys
                        .entry(section.clone())
                        .or_default()
                        .insert(key.to_string(), val.to_string());
                }
            }
        }
    }

    if !has_new_dlssg_optimized {
        if let Some(opt) = legacy_optimized {
            cfg.dlssg_optimized = opt;
        }
    }
    if !has_new_dlssg_preset {
        if let Some(p) = legacy_preset {
            cfg.dlssg_preset = p;
        }
    }

    (cfg, notices)
}

pub fn serialize_ini(cfg: &IniConfig) -> String {
    let mut lines: Vec<String> = Vec::new();
    lines.push("; Generated by DLSSG SM86 Manager".into());
    lines.push(String::new());

    // Helper to look up preserved extra keys for a section case-insensitively
    let extra_for = |target_sec: &str| -> Vec<(&String, &String)> {
        cfg.extra_keys
            .iter()
            .filter(|(s, _)| s.eq_ignore_ascii_case(target_sec))
            .flat_map(|(_, kvs)| kvs.iter())
            .collect()
    };

    lines.push("[General]".into());
    lines.push(format!("Enabled={}", if cfg.enabled { 1 } else { 0 }));
    for (k, v) in extra_for("General") {
        lines.push(format!("{k}={v}"));
    }
    lines.push(String::new());

    lines.push("[FrameGeneration]".into());
    lines.push(format!("Engine={}", cfg.engine));
    lines.push(format!("MaxGeneratedFrames={}", cfg.max_generated_frames));
    for (k, v) in extra_for("FrameGeneration") {
        lines.push(format!("{k}={v}"));
    }
    lines.push(String::new());

    lines.push("[DLSSG]".into());
    lines.push(format!("Optimized={}", cfg.dlssg_optimized));
    lines.push(format!("Mode={}", cfg.dlssg_mode));
    lines.push(format!("Preset={}", cfg.dlssg_preset));
    for (k, v) in extra_for("DLSSG") {
        lines.push(format!("{k}={v}"));
    }
    lines.push(String::new());

    lines.push("[XeSSFG]".into());
    lines.push(format!("Mode={}", cfg.xefg_mode));
    lines.push(format!("FlowResolution={}", cfg.xefg_flow_resolution));
    lines.push(format!("UseHudless={}", cfg.xefg_use_hudless));
    for (k, v) in extra_for("XeSSFG") {
        lines.push(format!("{k}={v}"));
    }
    lines.push(String::new());

    lines.push("[SuperResolution]".into());
    lines.push(format!("Mode={}", cfg.sr_mode));
    for (k, v) in extra_for("SuperResolution") {
        lines.push(format!("{k}={v}"));
    }
    lines.push(String::new());

    lines.push("[RayReconstruction]".into());
    lines.push(format!("Mode={}", cfg.rr_mode));
    for (k, v) in extra_for("RayReconstruction") {
        lines.push(format!("{k}={v}"));
    }
    lines.push(String::new());

    lines.push("[Runtime]".into());
    lines.push(format!("Mode={}", cfg.runtime_mode));
    for (k, v) in extra_for("Runtime") {
        lines.push(format!("{k}={v}"));
    }
    lines.push(String::new());

    lines.push("[Logging]".into());
    lines.push(format!("Level={}", cfg.logging_level));
    lines.push(format!("Directory={}", cfg.logging_directory));
    if cfg.frame_timing {
        lines.push("FrameTiming=1".into());
    }
    for (k, v) in extra_for("Logging") {
        lines.push(format!("{k}={v}"));
    }
    lines.push(String::new());

    let debug_extras = extra_for("Debug");
    let has_debug = cfg.debug_hud || cfg.toggle_official_key.is_some() || !debug_extras.is_empty();
    if has_debug {
        lines.push("[Debug]".into());
        if cfg.debug_hud {
            lines.push("DebugHud=1".into());
            lines.push(format!("MarkerScale={}", cfg.marker_scale));
        }
        if let Some(ref key) = cfg.toggle_official_key {
            lines.push(format!("ToggleOfficialKey={key}"));
        }
        for (k, v) in debug_extras {
            lines.push(format!("{k}={v}"));
        }
        lines.push(String::new());
    }

    let compat_extras = extra_for("Compatibility");
    let has_compat = cfg.spoof_arch_to_game != "Auto"
        || cfg.spoof_arch_value != "Auto"
        || !compat_extras.is_empty();
    if has_compat {
        lines.push("[Compatibility]".into());
        if cfg.spoof_arch_to_game != "Auto" {
            lines.push(format!("SpoofArchToGame={}", cfg.spoof_arch_to_game));
        }
        if cfg.spoof_arch_value != "Auto" {
            lines.push(format!("SpoofArchValue={}", cfg.spoof_arch_value));
        }
        for (k, v) in compat_extras {
            lines.push(format!("{k}={v}"));
        }
        lines.push(String::new());
    }

    // Preserve any other custom sections/keys
    let known_emitted = [
        "General",
        "FrameGeneration",
        "DLSSG",
        "XeSSFG",
        "SuperResolution",
        "RayReconstruction",
        "Runtime",
        "Logging",
        "Debug",
        "Compatibility",
    ];
    for (sec, kvs) in &cfg.extra_keys {
        if known_emitted.iter().any(|s| s.eq_ignore_ascii_case(sec)) || kvs.is_empty() {
            continue;
        }
        lines.push(format!("[{sec}]"));
        for (k, v) in kvs {
            lines.push(format!("{k}={v}"));
        }
        lines.push(String::new());
    }

    // Append any preserved extra keys in standard sections via BTreeMap check (already handled above for non-Debug/Compat)
    lines.join("\r\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_xess_above_4x_and_xess_without_pack() {
        let caps_with = PackageCapabilities {
            has_xefg: true,
            has_sr: false,
            has_rr: false,
        };
        let mut cfg = IniConfig::default();
        cfg.engine = "XeSS".into();
        cfg.max_generated_frames = 5;
        assert!(validate_and_sanitize(&cfg, &caps_with).is_err());

        cfg.max_generated_frames = 3;
        let caps_without = PackageCapabilities {
            has_xefg: false,
            has_sr: false,
            has_rr: false,
        };
        assert!(validate_and_sanitize(&cfg, &caps_without).is_err());
    }

    #[test]
    fn disables_sr_and_rr_when_package_lacks_packs() {
        let caps = PackageCapabilities {
            has_xefg: true,
            has_sr: false,
            has_rr: false,
        };
        let mut cfg = IniConfig::default();
        cfg.sr_mode = "Auto-PERF".into();
        cfg.rr_mode = "Performance".into();
        let clean = validate_and_sanitize(&cfg, &caps).unwrap();
        assert_eq!(clean.sr_mode, "Off");
        assert_eq!(clean.rr_mode, "Off");
    }

    #[test]
    fn parses_bom_migrates_legacy_03x_keys_and_preserves_custom_keys() {
        let raw = "\u{FEFF}; header comment\r\n[General]\r\nEnabled=1\r\n[FrameGeneration]\r\nOptimized=2\r\nMaxGeneratedFrames=3\r\n[Compatibility]\r\nPreset=C\r\nCustomFutureKey=42\r\n";
        let (cfg, notices) = parse_ini(raw);
        assert!(cfg.enabled);
        assert_eq!(cfg.dlssg_optimized, 2);
        assert_eq!(cfg.dlssg_preset, "C");
        assert!(!notices.is_empty());

        let out = serialize_ini(&cfg);
        assert!(out.contains("Enabled=1"));
        assert!(out.contains("[DLSSG]\r\nOptimized=2"));
        assert!(out.contains("Preset=C"));
        assert!(!out.contains("[FrameGeneration]\r\nOptimized="));
        assert!(out.contains("CustomFutureKey=42"));
    }

    #[test]
    fn presets_adapt_to_package_capabilities() {
        let no_sr_rr = PackageCapabilities {
            has_xefg: true,
            has_sr: false,
            has_rr: false,
        };
        let full = PackageCapabilities {
            has_xefg: true,
            has_sr: true,
            has_rr: true,
        };
        let p_no = preset_config(PresetKind::MaxPerformance, &no_sr_rr);
        assert_eq!(p_no.sr_mode, "Off");
        assert_eq!(p_no.rr_mode, "Off");
        assert_eq!(p_no.dlssg_preset, "C");

        let p_full = preset_config(PresetKind::MaxPerformance, &full);
        assert_eq!(p_full.sr_mode, "Auto-PERF");
        assert_eq!(p_full.rr_mode, "Performance");

        let p_rec = preset_config(PresetKind::Recommended, &no_sr_rr);
        assert_eq!(p_rec.engine, "DLSS");
        assert_eq!(p_rec.max_generated_frames, 1);
        assert_eq!(p_rec.dlssg_optimized, 1);
        assert_eq!(p_rec.dlssg_preset, "C");

        let p_xess = preset_config(PresetKind::Xess4x, &no_sr_rr);
        assert_eq!(p_xess.engine, "XeSS");
        assert_eq!(p_xess.max_generated_frames, 3);
        assert_eq!(p_xess.xefg_flow_resolution, "CoarseAt4K");
    }
}
