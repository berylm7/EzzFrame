use crate::models::{AppError, DownloadProgressEvent};
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

pub const APP_USER_AGENT: &str = concat!(
    "EzzFrame/",
    env!("CARGO_PKG_VERSION"),
    " (Windows NT 10.0; Win64; x64)"
);

static PART_SEQ: AtomicU64 = AtomicU64::new(1);

/// Reads Windows per-user Internet Settings proxy configuration from the Registry
/// (`HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings`), returning
/// a proxy URI suitable for `ureq::Proxy::new` when `ProxyEnable == 1`.
pub fn detect_windows_system_proxy() -> Option<String> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let key = hkcu
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Internet Settings")
        .ok()?;
    let enabled: u32 = key.get_value("ProxyEnable").unwrap_or(0);
    if enabled == 0 {
        return None;
    }
    let raw: String = key.get_value("ProxyServer").ok()?;
    parse_windows_proxy_server(&raw)
}

/// Parses Windows `ProxyServer` registry strings into a normalized proxy URL.
/// Handles both single-entry (`127.0.0.1:7890`, `http://127.0.0.1:7890`) and
/// protocol-mapped (`http=127.0.0.1:7890;https=127.0.0.1:7890;socks=127.0.0.1:7891`).
pub fn parse_windows_proxy_server(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    if trimmed.contains('=') {
        let mut https_val: Option<&str> = None;
        let mut http_val: Option<&str> = None;
        let mut socks_val: Option<&str> = None;

        for part in trimmed.split(';') {
            let p = part.trim();
            if let Some((scheme, addr)) = p.split_once('=') {
                let addr = addr.trim();
                if addr.is_empty() {
                    continue;
                }
                match scheme.trim().to_ascii_lowercase().as_str() {
                    "https" => https_val = Some(addr),
                    "http" => http_val = Some(addr),
                    "socks" | "socks5" | "socks4" => socks_val = Some(addr),
                    _ => {}
                }
            }
        }

        if let Some(a) = https_val.or(http_val) {
            return Some(normalize_proxy_url(a, "http"));
        }
        if let Some(a) = socks_val {
            return Some(normalize_proxy_url(a, "socks5"));
        }
        return None;
    }

    Some(normalize_proxy_url(trimmed, "http"))
}

fn normalize_proxy_url(addr: &str, default_scheme: &str) -> String {
    let a = addr.trim();
    if a.contains("://") {
        a.to_string()
    } else {
        format!("{default_scheme}://{a}")
    }
}

/// Builds a resilient `ureq::Agent` configured with:
/// - Windows native TLS (SChannel) via Cargo feature `native-tls` so Windows root certs
///   (including antivirus HTTPS inspection CAs) work seamlessly.
/// - Per-phase timeouts (`timeout_connect` + `timeout_read` + `timeout_write`) instead of
///   a flat total timeout so slow-but-active connections never abort mid-download, while
///   stalled connections fail quickly and trigger retries.
/// - Automatic proxy detection from environment variables and Windows System Proxy.
pub fn build_agent(connect_secs: u64, read_secs: u64) -> ureq::Agent {
    let mut builder = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(connect_secs))
        .timeout_read(Duration::from_secs(read_secs))
        .timeout_write(Duration::from_secs(20))
        .user_agent(APP_USER_AGENT)
        .try_proxy_from_env(true);

    // ureq v2 requires explicitly attaching native-tls::TlsConnector when rustls (`tls`) is disabled.
    // On Windows this uses SChannel + the Windows Certificate Store (supporting antivirus HTTPS CAs).
    if let Ok(tls) = native_tls::TlsConnector::new() {
        builder = builder.tls_connector(std::sync::Arc::new(tls));
    }

    // Only apply Windows Registry proxy if no explicit env proxy is set
    let has_env_proxy = ["HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy", "ALL_PROXY", "all_proxy"]
        .iter()
        .any(|k| std::env::var(k).map(|v| !v.trim().is_empty()).unwrap_or(false));

    if !has_env_proxy {
        if let Some(proxy_url) = detect_windows_system_proxy() {
            if let Ok(proxy) = ureq::Proxy::new(&proxy_url) {
                builder = builder.proxy(proxy);
            }
        }
    }

    builder.build()
}

/// Clears the Windows read-only attribute on an existing file before overwriting it.
pub fn clear_readonly_if_needed(path: &Path) {
    if let Ok(meta) = std::fs::metadata(path) {
        let mut perms = meta.permissions();
        if perms.readonly() {
            perms.set_readonly(false);
            let _ = std::fs::set_permissions(path, perms);
        }
    }
}

/// Atomically replaces `dst` with `src` on Windows using `MoveFileExW`.
pub fn replace_file_atomic(src: &Path, dst: &Path) -> Result<(), AppError> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{
        MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
    };

    clear_readonly_if_needed(dst);
    let src_w: Vec<u16> = src
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let dst_w: Vec<u16> = dst
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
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

fn is_retryable_ureq_error(err: &ureq::Error) -> bool {
    match err {
        ureq::Error::Transport(_) => true,
        ureq::Error::Status(code, _) => matches!(*code, 408 | 425 | 429 | 500 | 502 | 503 | 504),
    }
}

/// Resolves the final redirected URL (e.g. GitHub `/releases/latest` -> `/releases/tag/vX.Y.Z`)
/// using a lightweight HEAD request first (avoiding downloading a large HTML body), with GET fallback.
pub fn resolve_redirect_url_with_retry(url: &str, max_attempts: u32) -> Result<String, AppError> {
    let attempts = max_attempts.max(1);
    let agent = build_agent(15, 20);
    let mut last_err = String::new();

    for attempt in 1..=attempts {
        if attempt > 1 {
            std::thread::sleep(Duration::from_millis(900 * u64::from(attempt - 1)));
        }
        match agent.head(url).call() {
            Ok(resp) => return Ok(resp.get_url().to_string()),
            Err(ureq::Error::Status(405 | 501, _)) => {
                // Server doesn't allow HEAD; fall back to GET
                let (_, final_url) = get_text_with_retry(url, &[], 1)?;
                return Ok(final_url);
            }
            Err(e) => {
                let retryable = is_retryable_ureq_error(&e);
                last_err = e.to_string();
                if !retryable {
                    break;
                }
            }
        }
    }

    // Fallback to GET once if HEAD failed transiently
    if let Ok((_, final_url)) = get_text_with_retry(url, &[], 1) {
        return Ok(final_url);
    }
    Err(AppError::Validation(last_err))
}

/// Performs a GET request returning the body string with automatic retries on transient errors.
pub fn get_text_with_retry(
    url: &str,
    extra_headers: &[(&str, &str)],
    max_attempts: u32,
) -> Result<(String, String), AppError> {
    let attempts = max_attempts.max(1);
    let agent = build_agent(15, 25);
    let mut last_err = String::new();

    for attempt in 1..=attempts {
        if attempt > 1 {
            std::thread::sleep(Duration::from_millis(900 * u64::from(attempt - 1)));
        }
        let mut req = agent.get(url);
        for (k, v) in extra_headers {
            req = req.set(k, v);
        }
        match req.call() {
            Ok(resp) => {
                let final_url = resp.get_url().to_string();
                match resp.into_string() {
                    Ok(body) => return Ok((body, final_url)),
                    Err(e) => {
                        last_err = format!("Failed reading response body: {e}");
                    }
                }
            }
            Err(e) => {
                let retryable = is_retryable_ureq_error(&e);
                last_err = e.to_string();
                if !retryable {
                    break;
                }
            }
        }
    }

    Err(AppError::Validation(last_err))
}

/// Downloads an HTTPS file to `dest_path` using chunked streaming with:
/// - Unique temporary `.part` path (immune to concurrent filename collisions)
/// - Automatic retry with backoff on transient errors (up to `max_attempts`)
/// - Per-read timeout (30s) so slow connections stay alive while dead sockets recover quickly
/// - Live throttled progress events (`DownloadProgressEvent`) with bytes, percent, and smoothed speed
pub fn download_file_with_progress(
    url: &str,
    dest_path: &Path,
    task_id: &str,
    label: &str,
    expected_total_bytes: Option<u64>,
    max_attempts: u32,
    mut on_progress: Option<&mut dyn FnMut(DownloadProgressEvent)>,
) -> Result<(), AppError> {
    if !url.trim().starts_with("https://") {
        return Err(AppError::Validation(
            "Download URL must use https://".into(),
        ));
    }
    if let Some(parent) = dest_path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let attempts = max_attempts.max(1);
    let agent = build_agent(15, 30);
    let seq = PART_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let leaf = dest_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("download.bin");
    let tmp_path = dest_path.with_file_name(format!("{leaf}.{pid}_{seq}.part"));

    let mut last_err: Option<AppError> = None;

    for attempt in 1..=attempts {
        if attempt > 1 {
            if let Some(cb) = on_progress.as_deref_mut() {
                cb(DownloadProgressEvent {
                    task_id: task_id.to_string(),
                    label: label.to_string(),
                    stage: "retrying".into(),
                    downloaded_bytes: 0,
                    total_bytes: expected_total_bytes.filter(|&v| v > 0),
                    percent: None,
                    speed_bps: 0,
                    attempt,
                    max_attempts: attempts,
                    detail: None,
                });
            }
            std::thread::sleep(Duration::from_millis(1500 * u64::from(attempt - 1)));
        } else if let Some(cb) = on_progress.as_deref_mut() {
            cb(DownloadProgressEvent {
                task_id: task_id.to_string(),
                label: label.to_string(),
                stage: "connecting".into(),
                downloaded_bytes: 0,
                total_bytes: expected_total_bytes.filter(|&v| v > 0),
                percent: None,
                speed_bps: 0,
                attempt,
                max_attempts: attempts,
                detail: None,
            });
        }

        let resp = match agent
            .get(url)
            .set("Accept", "*/*")
            .call()
        {
            Ok(r) => r,
            Err(e) => {
                let retryable = is_retryable_ureq_error(&e);
                last_err = Some(AppError::Validation(format!("Download failed: {e}")));
                if !retryable {
                    break;
                }
                continue;
            }
        };

        // Guard against captive portals / ISP block pages / Cloudflare HTML challenges
        // returning HTTP 200 text/html when a binary archive or executable is expected.
        let ext_low = dest_path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let expects_binary = matches!(
            ext_low.as_str(),
            "zip" | "7z" | "rar" | "exe" | "dll" | "pak"
        );
        if expects_binary {
            let ct = resp
                .header("Content-Type")
                .unwrap_or("")
                .to_ascii_lowercase();
            if ct.contains("text/html") {
                last_err = Some(AppError::Validation(
                    "Server returned an HTML page instead of the expected binary file (possible network block or Cloudflare challenge)".into(),
                ));
                continue;
            }
        }

        let header_total = resp
            .header("Content-Length")
            .and_then(|s| s.trim().parse::<u64>().ok())
            .filter(|&n| n > 0);
        let total_bytes = header_total.or_else(|| expected_total_bytes.filter(|&v| v > 0));

        let mut reader = resp.into_reader();
        let mut out = File::create(&tmp_path)?;
        let mut buf = [0u8; 32 * 1024];
        let mut downloaded: u64 = 0;

        let started_at = Instant::now();
        let mut last_emit = Instant::now();
        let mut window_start = Instant::now();
        let mut window_bytes: u64 = 0;
        let mut smoothed_bps: f64 = 0.0;

        if let Some(cb) = on_progress.as_deref_mut() {
            cb(DownloadProgressEvent {
                task_id: task_id.to_string(),
                label: label.to_string(),
                stage: "downloading".into(),
                downloaded_bytes: 0,
                total_bytes,
                percent: total_bytes.map(|_| 0.0),
                speed_bps: 0,
                attempt,
                max_attempts: attempts,
                detail: None,
            });
        }

        let mut stream_err: Option<std::io::Error> = None;
        loop {
            match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    if let Err(e) = out.write_all(&buf[..n]) {
                        stream_err = Some(e);
                        break;
                    }
                    downloaded += n as u64;
                    window_bytes += n as u64;

                    let win_secs = window_start.elapsed().as_secs_f64();
                    if win_secs >= 0.35 {
                        let inst_bps = (window_bytes as f64) / win_secs;
                        if smoothed_bps <= 0.0 {
                            smoothed_bps = inst_bps;
                        } else {
                            smoothed_bps = smoothed_bps * 0.65 + inst_bps * 0.35;
                        }
                        window_start = Instant::now();
                        window_bytes = 0;
                    }

                    if last_emit.elapsed() >= Duration::from_millis(120) {
                        let effective_bps = if smoothed_bps > 0.0 {
                            smoothed_bps as u64
                        } else {
                            let secs = started_at.elapsed().as_secs_f64().max(0.05);
                            ((downloaded as f64) / secs) as u64
                        };
                        let percent = total_bytes.map(|tot| {
                            ((downloaded as f64 / tot as f64) * 100.0).clamp(0.0, 100.0)
                        });
                        if let Some(cb) = on_progress.as_deref_mut() {
                            cb(DownloadProgressEvent {
                                task_id: task_id.to_string(),
                                label: label.to_string(),
                                stage: "downloading".into(),
                                downloaded_bytes: downloaded,
                                total_bytes,
                                percent,
                                speed_bps: effective_bps,
                                attempt,
                                max_attempts: attempts,
                                detail: None,
                            });
                        }
                        last_emit = Instant::now();
                    }
                }
                Err(e) => {
                    stream_err = Some(e);
                    break;
                }
            }
        }

        let _ = out.flush();
        drop(out);

        if let Some(e) = stream_err {
            let _ = std::fs::remove_file(&tmp_path);
            last_err = Some(AppError::Validation(format!(
                "Download interrupted after {} KB: {e}",
                downloaded / 1024
            )));
            continue;
        }

        // Reject truncated downloads when Content-Length was known
        if let Some(expected_len) = header_total {
            if downloaded < expected_len {
                let _ = std::fs::remove_file(&tmp_path);
                last_err = Some(AppError::Validation(format!(
                    "Incomplete download ({downloaded} of {expected_len} bytes received)"
                )));
                continue;
            }
        }

        // Emit final 100% downloading event before atomic rename
        let final_bps = if smoothed_bps > 0.0 {
            smoothed_bps as u64
        } else {
            let secs = started_at.elapsed().as_secs_f64().max(0.05);
            ((downloaded as f64) / secs) as u64
        };
        if let Some(cb) = on_progress.as_deref_mut() {
            cb(DownloadProgressEvent {
                task_id: task_id.to_string(),
                label: label.to_string(),
                stage: "downloading".into(),
                downloaded_bytes: downloaded,
                total_bytes: total_bytes.or(Some(downloaded)),
                percent: Some(100.0),
                speed_bps: final_bps,
                attempt,
                max_attempts: attempts,
                detail: None,
            });
        }

        if let Err(e) = replace_file_atomic(&tmp_path, dest_path) {
            let _ = std::fs::remove_file(&tmp_path);
            return Err(e);
        }
        return Ok(());
    }

    let _ = std::fs::remove_file(&tmp_path);
    Err(last_err.unwrap_or_else(|| AppError::Validation("Download failed".into())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_windows_proxy_formats() {
        assert_eq!(
            parse_windows_proxy_server("127.0.0.1:7890"),
            Some("http://127.0.0.1:7890".into())
        );
        assert_eq!(
            parse_windows_proxy_server("http=127.0.0.1:8080;https=127.0.0.1:8443"),
            Some("http://127.0.0.1:8443".into())
        );
        assert_eq!(
            parse_windows_proxy_server("socks=127.0.0.1:10808"),
            Some("socks5://127.0.0.1:10808".into())
        );
        assert_eq!(parse_windows_proxy_server("   "), None);
    }

    #[test]
    fn native_tls_connector_and_agent_initialize_cleanly() {
        let tls = native_tls::TlsConnector::new();
        assert!(tls.is_ok(), "Windows native-tls (SChannel) must initialize");
        let _agent = build_agent(5, 5);
    }

    #[test]
    fn rejects_non_https_download_urls() {
        let tmp = tempfile::tempdir().unwrap();
        let res = download_file_with_progress(
            "http://example.com/file.zip",
            &tmp.path().join("file.zip"),
            "test",
            "Test",
            None,
            1,
            None,
        );
        assert!(res.is_err());
    }
}
