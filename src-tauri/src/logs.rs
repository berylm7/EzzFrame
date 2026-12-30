use crate::ini::parse_ini;
use crate::models::{LogDiagnostics, LogIssue, LogVerdict};
use std::path::{Path, PathBuf};

pub fn resolve_log_path(exe_dir: &Path) -> PathBuf {
    let ini_path = exe_dir.join("dlssg_sm86.ini");
    let mut log_dir = PathBuf::from(r"dlssg_sm86\logs");
    if let Ok(raw) = std::fs::read_to_string(&ini_path) {
        let (cfg, _) = parse_ini(&raw);
        let dir_str = cfg.logging_directory.trim();
        if !dir_str.is_empty() {
            log_dir = PathBuf::from(dir_str);
        }
    }
    let full_dir = if log_dir.is_absolute() {
        log_dir
    } else {
        exe_dir.join(log_dir)
    };
    full_dir.join("dlssg_sm86.log")
}

struct ParsedLine<'a> {
    pid: u32,
    exe: &'a str,
    json: serde_json::Value,
    raw: &'a str,
}

fn parse_line(line: &str) -> Option<ParsedLine<'_>> {
    // Expected format:
    // 2026-10-22 14:03:11.482  pid 12345  Cyberpunk 2077.exe  E  {"event":...}
    let json_start = line.find('{')?;
    let prefix = line[..json_start].trim();
    let json_str = line[json_start..].trim();
    let json: serde_json::Value = serde_json::from_str(json_str).ok()?;

    // Locate "pid <digits>" case-insensitively and capture the full EXE name (including spaces)
    let low_prefix = prefix.to_ascii_lowercase();
    let pid_pos = low_prefix.find("pid ")?;
    let after_pid_kw = prefix[pid_pos + 4..].trim_start();
    let pid_end = after_pid_kw.find(char::is_whitespace)?;
    let pid: u32 = after_pid_kw[..pid_end].parse().ok()?;

    let rest = after_pid_kw[pid_end..].trim();
    // Strip trailing single-letter log level token (I/W/E/D/T)
    let exe = match rest.rfind(char::is_whitespace) {
        Some(idx) => {
            let tail = rest[idx..].trim();
            if tail.len() == 1 && tail.chars().all(|c| c.is_ascii_alphabetic()) {
                rest[..idx].trim()
            } else {
                rest
            }
        }
        None => rest,
    };
    if exe.is_empty() {
        return None;
    }

    Some(ParsedLine {
        pid,
        exe,
        json,
        raw: line,
    })
}

pub fn parse_log_content(content: &str, exe_name: &str, log_path: &str) -> LogDiagnostics {
    let mut matching: Vec<ParsedLine<'_>> = Vec::new();
    for line in content.lines() {
        if let Some(pl) = parse_line(line) {
            if pl.exe.eq_ignore_ascii_case(exe_name) {
                matching.push(pl);
            }
        }
    }

    if matching.is_empty() {
        return LogDiagnostics {
            log_path: log_path.to_string(),
            exists: !content.is_empty(),
            verdict: if content.is_empty() {
                LogVerdict::NoLogYet
            } else {
                LogVerdict::ProxyNotLoaded
            },
            exe_name: exe_name.to_string(),
            session_pid: None,
            active_proxy: None,
            standby_proxies: Vec::new(),
            runtime_redirected: false,
            backend_ok: false,
            install_active: false,
            clean_exit: false,
            evaluates: None,
            issues: Vec::new(),
            recent_lines: content
                .lines()
                .rev()
                .take(30)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .map(String::from)
                .collect(),
        };
    }

    // Isolate the latest PID for this EXE
    let latest_pid = matching.last().unwrap().pid;
    let session_lines: Vec<&ParsedLine<'_>> =
        matching.iter().filter(|l| l.pid == latest_pid).collect();

    let mut active_proxy: Option<String> = None;
    let mut standby_proxies: Vec<String> = Vec::new();
    let mut runtime_redirected = false;
    let mut backend_ok = false;
    let mut install_active = false;
    let mut clean_exit = false;
    let mut evaluates: Option<u64> = None;
    let mut issues: Vec<LogIssue> = Vec::new();

    let mut has_env_block = false;
    let mut has_gen_a = false;
    let mut has_config_err = false;
    let mut has_backend_err = false;
    let mut has_crash = false;

    for l in &session_lines {
        let ev = l
            .json
            .get("event")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        match ev {
            "configuration" => {
                if let Some(proxies) = l.json.get("proxies") {
                    if let Some(a) = proxies.get("active").and_then(|v| v.as_str()) {
                        active_proxy = Some(a.to_string());
                    }
                    if let Some(arr) = proxies.get("standby").and_then(|v| v.as_array()) {
                        standby_proxies = arr
                            .iter()
                            .filter_map(|v| v.as_str().map(String::from))
                            .collect();
                    }
                }
            }
            "configuration_invalid" | "configuration_error" => {
                has_config_err = true;
                let detail = format!(
                    "{}.{} = {} ({})",
                    l.json.get("section").and_then(|v| v.as_str()).unwrap_or(""),
                    l.json.get("key").and_then(|v| v.as_str()).unwrap_or(""),
                    l.json.get("value").and_then(|v| v.as_str()).unwrap_or(""),
                    l.json.get("reason").and_then(|v| v.as_str()).unwrap_or("")
                );
                issues.push(LogIssue {
                    code: "config_invalid".into(),
                    severity: "error".into(),
                    detail,
                });
            }
            "runtime_redirect" => {
                runtime_redirected = true;
            }
            "backend_install" => {
                if l.json.get("status").and_then(|v| v.as_i64()) == Some(0) {
                    backend_ok = true;
                } else {
                    has_backend_err = true;
                }
            }
            "backend_unusable" | "bundled_runtime_unavailable" | "kernel_pack_missing" | "kernel_pack_rejected" => {
                has_backend_err = true;
                let remedy = l
                    .json
                    .get("remedy")
                    .and_then(|v| v.as_str())
                    .unwrap_or(ev)
                    .to_string();
                issues.push(LogIssue {
                    code: "backend_unusable".into(),
                    severity: "error".into(),
                    detail: remedy,
                });
            }
            "install" => {
                if l.json.get("active").and_then(|v| v.as_bool()) == Some(true) {
                    install_active = true;
                }
            }
            "fg_gate_hags_disabled" => {
                has_env_block = true;
                let remedy = l
                    .json
                    .get("remedy")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Enable Hardware-Accelerated GPU Scheduling")
                    .to_string();
                issues.push(LogIssue {
                    code: "hags_disabled".into(),
                    severity: "error".into(),
                    detail: remedy,
                });
            }
            "driver_below_floor" => {
                has_env_block = true;
                issues.push(LogIssue {
                    code: "driver_below_floor".into(),
                    severity: "error".into(),
                    detail: l.json.to_string(),
                });
            }
            "game_runtime_generation" => {
                if l.json
                    .get("generation")
                    .and_then(|v| v.as_str())
                    .map(|g| g.eq_ignore_ascii_case("A"))
                    .unwrap_or(false)
                {
                    has_gen_a = true;
                    issues.push(LogIssue {
                        code: "gen_a".into(),
                        severity: "error".into(),
                        detail: l
                            .json
                            .get("action")
                            .and_then(|v| v.as_str())
                            .unwrap_or("frame_generation_not_enabled")
                            .to_string(),
                    });
                }
            }
            "proxy_multiple" => {
                issues.push(LogIssue {
                    code: "proxy_multiple".into(),
                    severity: "warn".into(),
                    detail: l.json.to_string(),
                });
            }
            "foreign_fg_mod" => {
                let detail = format!(
                    "{} ({})",
                    l.json.get("module").and_then(|v| v.as_str()).unwrap_or(""),
                    l.json.get("kind").and_then(|v| v.as_str()).unwrap_or("")
                );
                issues.push(LogIssue {
                    code: "foreign_fg_mod".into(),
                    severity: "warn".into(),
                    detail,
                });
            }
            "fg_gate_crash" => {
                has_crash = true;
                let detail = format!(
                    "{} {} in {}",
                    l.json.get("code").and_then(|v| v.as_str()).unwrap_or(""),
                    l.json.get("name").and_then(|v| v.as_str()).unwrap_or(""),
                    l.json.get("module").and_then(|v| v.as_str()).unwrap_or("")
                );
                issues.push(LogIssue {
                    code: "crash".into(),
                    severity: "error".into(),
                    detail,
                });
            }
            "fg_gate_exit" => {
                clean_exit = l.json.get("clean").and_then(|v| v.as_bool()).unwrap_or(false);
                evaluates = l.json.get("evaluates").and_then(|v| v.as_u64());
            }
            _ => {}
        }
    }

    let verdict = if has_crash {
        LogVerdict::CrashDetected
    } else if has_env_block {
        LogVerdict::BlockedByEnvironment
    } else if has_gen_a {
        LogVerdict::BlockedByGameGenA
    } else if has_config_err {
        LogVerdict::ConfigError
    } else if has_backend_err {
        LogVerdict::BackendError
    } else if runtime_redirected && backend_ok && install_active {
        LogVerdict::Working
    } else if runtime_redirected {
        LogVerdict::Working
    } else {
        LogVerdict::ProxyNotLoaded
    };

    let recent_lines = session_lines
        .iter()
        .rev()
        .take(30)
        .map(|l| l.raw.to_string())
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();

    LogDiagnostics {
        log_path: log_path.to_string(),
        exists: true,
        verdict,
        exe_name: exe_name.to_string(),
        session_pid: Some(latest_pid),
        active_proxy,
        standby_proxies,
        runtime_redirected,
        backend_ok,
        install_active,
        clean_exit,
        evaluates,
        issues,
        recent_lines,
    }
}

pub fn inspect_game_log(exe_path: &Path) -> LogDiagnostics {
    let exe_dir = exe_path.parent().unwrap_or(Path::new("."));
    let exe_name = exe_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("game.exe");
    let log_path = resolve_log_path(exe_dir);
    let log_path_str = log_path.to_string_lossy().to_string();

    if !log_path.is_file() {
        return LogDiagnostics {
            log_path: log_path_str,
            exists: false,
            verdict: LogVerdict::NoLogYet,
            exe_name: exe_name.to_string(),
            session_pid: None,
            active_proxy: None,
            standby_proxies: Vec::new(),
            runtime_redirected: false,
            backend_ok: false,
            install_active: false,
            clean_exit: false,
            evaluates: None,
            issues: Vec::new(),
            recent_lines: Vec::new(),
        };
    }

    match std::fs::read_to_string(&log_path) {
        Ok(content) => parse_log_content(&content, exe_name, &log_path_str),
        Err(_) => LogDiagnostics {
            log_path: log_path_str,
            exists: true,
            verdict: LogVerdict::NoLogYet,
            exe_name: exe_name.to_string(),
            session_pid: None,
            active_proxy: None,
            standby_proxies: Vec::new(),
            runtime_redirected: false,
            backend_ok: false,
            install_active: false,
            clean_exit: false,
            evaluates: None,
            issues: Vec::new(),
            recent_lines: Vec::new(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::LogVerdict;
    use tempfile::tempdir;

    #[test]
    fn parses_healthy_session_and_ignores_truncated_trailing_line() {
        let log = concat!(
            "2026-12-29 14:03:10.100  pid 1234  Cyberpunk2077.exe  I  {\"event\":\"log_session\",\"exe\":\"Cyberpunk2077.exe\"}\n",
            "2026-12-29 14:03:10.200  pid 1234  Cyberpunk2077.exe  I  {\"event\":\"configuration\",\"enabled\":true,\"proxies\":{\"active\":\"version.dll\",\"standby\":[]}}\n",
            "2026-12-29 14:03:10.300  pid 1234  Cyberpunk2077.exe  I  {\"event\":\"runtime_redirect\",\"selected_source\":\"bundled\"}\n",
            "2026-12-29 14:03:10.400  pid 1234  Cyberpunk2077.exe  I  {\"event\":\"backend_install\",\"status\":0}\n",
            "2026-12-29 14:03:10.500  pid 1234  Cyberpunk2077.exe  I  {\"event\":\"install\",\"active\":true}\n",
            "2026-12-29 14:03:11.000  pid 1234  Cyberpunk2077.exe  I  {\"event\":\"truncated_mid_write\n"
        );
        let diag = parse_log_content(log, "Cyberpunk2077.exe", "test.log");
        assert_eq!(diag.verdict, LogVerdict::Working);
        assert_eq!(diag.active_proxy.as_deref(), Some("version.dll"));
        assert!(diag.runtime_redirected);
        assert!(diag.backend_ok);
        assert!(diag.install_active);
    }

    #[test]
    fn detects_hags_disabled_and_gen_a_refusal() {
        let hags_log = "2026-12-29 14:03:10.100  pid 55  Game.exe  E  {\"event\":\"fg_gate_hags_disabled\",\"remedy\":\"Turn on HAGS\"}\n";
        let d1 = parse_log_content(hags_log, "Game.exe", "hags.log");
        assert_eq!(d1.verdict, LogVerdict::BlockedByEnvironment);
        assert!(d1.issues.iter().any(|i| i.code == "hags_disabled"));

        let gen_a_log = "2026-12-29 14:03:10.100  pid 66  Witcher3.exe  E  {\"event\":\"game_runtime_generation\",\"generation\":\"A\",\"action\":\"frame_generation_not_enabled\"}\n";
        let d2 = parse_log_content(gen_a_log, "Witcher3.exe", "gena.log");
        assert_eq!(d2.verdict, LogVerdict::BlockedByGameGenA);
    }

    #[test]
    fn resolves_custom_logging_directory_from_ini() {
        let tmp = tempdir().unwrap();
        std::fs::write(
            tmp.path().join("dlssg_sm86.ini"),
            "[Logging]\r\nLevel=2\r\nDirectory=custom_logs\\out\r\n",
        )
        .unwrap();
        let resolved = resolve_log_path(tmp.path());
        assert_eq!(
            resolved,
            tmp.path().join("custom_logs").join("out").join("dlssg_sm86.log")
        );
    }
}
