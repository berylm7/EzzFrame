use crate::models::{AppError, AppUpdateInfo, PackageCapabilities, PackageInfo};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use zip::ZipArchive;

pub const GITHUB_LATEST_RELEASE_URL: &str =
    "https://api.github.com/repos/sdli1995/dlssg_for_sm86/releases/latest";

pub const APP_LATEST_RELEASE_URL: &str =
    "https://api.github.com/repos/berylm7/EzzFrame/releases/latest";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GithubReleaseInfo {
    pub tag: String,
    pub asset_name: String,
    pub download_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct RawGithubAsset {
    name: String,
    browser_download_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct RawGithubRelease {
    tag_name: String,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    assets: Vec<RawGithubAsset>,
}

fn percent_decode_filename(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex_str = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
            if let Ok(val) = u8::from_str_radix(hex_str, 16) {
                out.push(val);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

pub fn extract_tag_from_release_url(url: &str) -> Option<String> {
    let clean = url.split(['?', '#']).next().unwrap_or(url).trim_end_matches('/');
    let idx = clean.find("/releases/tag/")?;
    let tag = &clean[idx + "/releases/tag/".len()..];
    if tag.is_empty() {
        None
    } else {
        Some(percent_decode_filename(tag))
    }
}

fn parse_github_expanded_assets_html(html: &str, repo: &str) -> Vec<RawGithubAsset> {
    let mut assets = Vec::new();
    let mut seen = HashSet::new();
    let repo_prefix = format!("/{}/releases/download/", repo.to_ascii_lowercase());
    let html_low = html.to_ascii_lowercase();
    let mut cursor = 0;

    while let Some(pos) = html_low[cursor..].find("href=\"") {
        let start = cursor + pos + "href=\"".len();
        let Some(end_rel) = html[start..].find('"') else {
            break;
        };
        let href = &html[start..start + end_rel];
        cursor = start + end_rel + 1;

        let href_low = href.to_ascii_lowercase();
        let path_part = if let Some(stripped) = href_low.strip_prefix("https://github.com") {
            let offset = "https://github.com".len();
            if stripped.starts_with(&repo_prefix) {
                &href[offset..]
            } else {
                continue;
            }
        } else if href_low.starts_with(&repo_prefix) {
            href
        } else {
            continue;
        };

        let clean_path = path_part.split(['?', '#']).next().unwrap_or(path_part);
        let Some(raw_name) = clean_path.rsplit('/').next() else {
            continue;
        };
        if raw_name.is_empty() {
            continue;
        }
        let name = percent_decode_filename(raw_name);
        let download_url = format!("https://github.com{clean_path}");
        if seen.insert(download_url.to_ascii_lowercase()) {
            assets.push(RawGithubAsset {
                name,
                browser_download_url: download_url,
            });
        }
    }

    assets
}

/// Fetches the latest GitHub release JSON for `owner/repo`.
/// Uses `api.github.com` first, and automatically falls back to GitHub's public
/// `/releases/latest` redirect + `/releases/expanded_assets/<tag>` page when
/// unauthenticated API rate limits (HTTP 403) are hit.
pub fn fetch_github_latest_release_json(repo: &str) -> Result<String, AppError> {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(15))
        .build();

    let api_url = format!("https://api.github.com/repos/{repo}/releases/latest");
    if let Ok(resp) = agent
        .get(&api_url)
        .set("User-Agent", "EzzFrame/1.5")
        .set("Accept", "application/vnd.github+json")
        .call()
    {
        if let Ok(body) = resp.into_string() {
            if !body.trim().is_empty() {
                return Ok(body);
            }
        }
    }

    // Fallback: public GitHub web redirect (not subject to 60/hr REST API rate limit)
    let web_latest_url = format!("https://github.com/{repo}/releases/latest");
    let latest_resp = agent
        .get(&web_latest_url)
        .set("User-Agent", "EzzFrame/1.5")
        .call()
        .map_err(|e| AppError::Validation(format!("GitHub release lookup failed for {repo}: {e}")))?;

    let final_url = latest_resp.get_url().to_string();
    let tag_raw = final_url
        .split(['?', '#'])
        .next()
        .unwrap_or(&final_url)
        .trim_end_matches('/')
        .split("/releases/tag/")
        .nth(1)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            AppError::Validation(format!(
                "Could not determine latest release tag for {repo} from {final_url}"
            ))
        })?
        .to_string();
    let tag_name = percent_decode_filename(&tag_raw);

    let expanded_url = format!("https://github.com/{repo}/releases/expanded_assets/{tag_raw}");
    let expanded_html = agent
        .get(&expanded_url)
        .set("User-Agent", "EzzFrame/1.5")
        .call()
        .map_err(|e| {
            AppError::Validation(format!(
                "GitHub expanded assets lookup failed for {repo} ({tag_name}): {e}"
            ))
        })?
        .into_string()
        .map_err(|e| AppError::Validation(format!("Failed reading GitHub assets page: {e}")))?;

    let assets = parse_github_expanded_assets_html(&expanded_html, repo);
    let release = RawGithubRelease {
        tag_name,
        html_url: final_url,
        assets,
    };
    Ok(serde_json::to_string(&release)?)
}

pub fn normalize_release_tag(raw: &str) -> String {
    raw.trim()
        .trim_start_matches('v')
        .trim_start_matches('V')
        .to_string()
}

pub fn parse_github_release_json(raw: &str) -> Result<GithubReleaseInfo, AppError> {
    let parsed: RawGithubRelease = serde_json::from_str(raw)?;
    let tag = normalize_release_tag(&parsed.tag_name);
    if tag.is_empty() {
        return Err(AppError::Validation("Empty release tag from GitHub".into()));
    }
    let asset = parsed
        .assets
        .iter()
        .find(|a| {
            let low = a.name.to_ascii_lowercase();
            low.ends_with(".zip") && low.contains("x64")
        })
        .or_else(|| {
            parsed
                .assets
                .iter()
                .find(|a| a.name.to_ascii_lowercase().ends_with(".zip"))
        })
        .ok_or_else(|| {
            AppError::Validation("Latest GitHub release has no ZIP asset".into())
        })?;

    Ok(GithubReleaseInfo {
        tag,
        asset_name: asset.name.clone(),
        download_url: asset.browser_download_url.clone(),
    })
}

pub fn should_update_engine(current_version: Option<&str>, latest_tag: &str) -> bool {
    let target = normalize_release_tag(latest_tag);
    if target.is_empty() {
        return false;
    }
    match current_version {
        None => true,
        Some(cur) => !normalize_release_tag(cur).eq_ignore_ascii_case(&target),
    }
}

pub fn fetch_latest_github_release() -> Result<GithubReleaseInfo, AppError> {
    let body = fetch_github_latest_release_json("sdli1995/dlssg_for_sm86")?;
    parse_github_release_json(&body)
}

pub fn download_release_zip(url: &str, dest_path: &Path) -> Result<(), AppError> {
    if !url.trim().starts_with("https://") {
        return Err(AppError::Validation(
            "Download URL must use https://".into(),
        ));
    }
    if let Some(parent) = dest_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp_path = dest_path.with_extension("zip.part");
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(300))
        .build();
    let resp = agent
        .get(url)
        .set("User-Agent", "EzzFrame/1.4")
        .call()
        .map_err(|e| AppError::Validation(format!("Engine download failed: {e}")))?;
    let mut reader = resp.into_reader();
    let mut out = File::create(&tmp_path)?;
    let copy_res = std::io::copy(&mut reader, &mut out);
    drop(out);
    if let Err(e) = copy_res {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(AppError::Io(e));
    }
    if dest_path.exists() {
        let _ = std::fs::remove_file(dest_path);
    }
    std::fs::rename(&tmp_path, dest_path)?;
    Ok(())
}

pub fn parse_semver_tuple(raw: &str) -> (u32, u32, u32) {
    let clean = normalize_release_tag(raw);
    let main_part = clean.split('-').next().unwrap_or("");
    let mut nums = main_part.split('.').map(|s| s.parse::<u32>().unwrap_or(0));
    (
        nums.next().unwrap_or(0),
        nums.next().unwrap_or(0),
        nums.next().unwrap_or(0),
    )
}

pub fn is_newer_semver(current: &str, latest: &str) -> bool {
    parse_semver_tuple(latest) > parse_semver_tuple(current)
}

pub fn parse_app_update_json(raw: &str, current_version: &str) -> Result<AppUpdateInfo, AppError> {
    #[derive(Deserialize)]
    struct RawAppRelease {
        tag_name: String,
        #[serde(default)]
        html_url: String,
        #[serde(default)]
        assets: Vec<RawGithubAsset>,
    }
    let parsed: RawAppRelease = serde_json::from_str(raw)?;
    let latest = normalize_release_tag(&parsed.tag_name);
    let available = !latest.is_empty() && is_newer_semver(current_version, &latest);
    let download_url = parsed
        .assets
        .iter()
        .find(|a| {
            let low = a.name.to_ascii_lowercase();
            low.ends_with("-setup.exe") || low.ends_with(".exe")
        })
        .map(|a| a.browser_download_url.clone());

    Ok(AppUpdateInfo {
        available: available && download_url.is_some(),
        current_version: current_version.to_string(),
        latest_version: if latest.is_empty() { None } else { Some(latest) },
        download_url,
        release_url: if parsed.html_url.is_empty() {
            None
        } else {
            Some(parsed.html_url)
        },
    })
}

pub fn check_app_update(current_version: &str) -> AppUpdateInfo {
    let res = fetch_github_latest_release_json("berylm7/EzzFrame")
        .ok()
        .and_then(|body| parse_app_update_json(&body, current_version).ok());

    res.unwrap_or_else(|| AppUpdateInfo {
        available: false,
        current_version: current_version.to_string(),
        latest_version: None,
        download_url: None,
        release_url: None,
    })
}

pub fn sha256_file(path: &Path) -> Result<String, AppError> {
    let mut f = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode_upper(hasher.finalize()))
}

fn infer_version_from_name(name: &str) -> String {
    let stem = name
        .trim_end_matches(".zip")
        .trim_end_matches(".ZIP")
        .trim_end_matches("-x64");
    for prefix in ["dlssg_for_sm86-", "dlssg-release-", "dlssg_sm86-"] {
        if let Some(rest) = stem.strip_prefix(prefix) {
            if !rest.is_empty() {
                return rest.to_string();
            }
        }
    }
    stem.to_string()
}

fn safe_rel_path(raw: &str) -> Result<PathBuf, AppError> {
    let normalized = raw.replace('\\', "/");
    if normalized.starts_with('/') || normalized.contains(':') {
        return Err(AppError::Validation(format!(
            "Unsafe path in ZIP archive: {raw}"
        )));
    }
    let mut out = PathBuf::new();
    for comp in Path::new(&normalized).components() {
        match comp {
            Component::Normal(p) => out.push(p),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(AppError::Validation(format!(
                    "Path traversal detected in ZIP archive: {raw}"
                )));
            }
        }
    }
    Ok(out)
}

fn should_extract_rel(rel: &str) -> bool {
    let low = rel.to_ascii_lowercase();
    if low == "version.dll" || low == "dlssg_sm86.ini" || low == "manifest.json" {
        return true;
    }
    if low.starts_with("alternatives/") && low.ends_with(".dll") {
        return true;
    }
    if low.starts_with("dlssg_sm86/") && !low.ends_with('/') {
        return true;
    }
    false
}

pub fn import_package_zip(
    zip_path: &Path,
    packages_dir: &Path,
) -> Result<(PackageInfo, HashMap<String, String>), AppError> {
    let file = File::open(zip_path)?;
    let mut archive = ZipArchive::new(file)?;

    // First pass: check all entry names for zip-slip and detect root prefix
    let mut root_prefix: Option<String> = None;
    for i in 0..archive.len() {
        let entry = archive.by_index(i)?;
        let raw_name = entry.name().to_string();
        let _ = safe_rel_path(&raw_name)?;
        let norm = raw_name.replace('\\', "/");
        if norm.eq_ignore_ascii_case("dlssg_sm86/backend/sm86_backend.dll") {
            root_prefix = Some(String::new());
        } else if let Some(idx) = norm
            .to_ascii_lowercase()
            .find("/dlssg_sm86/backend/sm86_backend.dll")
        {
            let prefix = format!("{}/", &norm[..idx]);
            if !prefix.to_ascii_lowercase().contains("archive/") {
                root_prefix = Some(prefix);
            }
        }
    }

    let prefix = root_prefix.ok_or_else(|| {
        AppError::Validation(
            "Invalid dlssg_for_sm86 archive: missing dlssg_sm86/backend/sm86_backend.dll".into(),
        )
    })?;

    let zip_name = zip_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("dlssg_for_sm86");
    let version = infer_version_from_name(zip_name);
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let sanitized_ver: String = version
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' { c } else { '_' })
        .collect();
    let pkg_id = format!("{sanitized_ver}-{ts}");
    let dest_root = packages_dir.join(&pkg_id);
    std::fs::create_dir_all(&dest_root)?;

    // Second pass: extract only needed runtime/proxy files (skipping huge archive/ history)
    let extract_res: Result<(), AppError> = (|| {
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i)?;
            if entry.is_dir() {
                continue;
            }
            let norm = entry.name().replace('\\', "/");
            let rel = if prefix.is_empty() {
                norm.as_str()
            } else if let Some(stripped) = norm.strip_prefix(&prefix) {
                stripped
            } else {
                continue;
            };
            if !should_extract_rel(rel) {
                continue;
            }
            let safe_rel = safe_rel_path(rel)?;
            let out_path = dest_root.join(safe_rel);
            if let Some(parent) = out_path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut out_file = File::create(&out_path)?;
            std::io::copy(&mut entry, &mut out_file)?;
        }
        Ok(())
    })();

    if let Err(e) = extract_res {
        let _ = std::fs::remove_dir_all(&dest_root);
        return Err(e);
    }

    // Validate mandatory files
    let mandatory = [
        "version.dll",
        "dlssg_sm86.ini",
        r"dlssg_sm86\backend\sm86_backend.dll",
        r"dlssg_sm86\kernels\fg_kernels.dll",
        r"dlssg_sm86\runtime\nvngx_dlssg.dll",
    ];
    for req in mandatory {
        if !dest_root.join(req).is_file() {
            let _ = std::fs::remove_dir_all(&dest_root);
            return Err(AppError::Validation(format!(
                "Archive is missing required file: {req}"
            )));
        }
    }

    let capabilities = PackageCapabilities {
        has_xefg: dest_root.join(r"dlssg_sm86\xefg\xefg_kernels.dll").is_file(),
        has_sr: dest_root.join(r"dlssg_sm86\sr\nvngx_dlss.dll").is_file()
            && dest_root.join(r"dlssg_sm86\sr\sr_kernels.dll").is_file(),
        has_rr: dest_root.join(r"dlssg_sm86\rr\nvngx_dlssd.dll").is_file()
            && dest_root.join(r"dlssg_sm86\rr\rr_kernels.dll").is_file(),
    };

    let mut available_proxies = Vec::new();
    let mut proxy_hashes = HashMap::new();
    let mut known_hashes = HashMap::new();

    let v_hash = sha256_file(&dest_root.join("version.dll"))?;
    available_proxies.push("version.dll".into());
    proxy_hashes.insert("version.dll".into(), v_hash.clone());
    known_hashes.insert(v_hash, format!("{version}/version.dll"));

    for alt in [
        "winmm.dll",
        "dbghelp.dll",
        "dinput8.dll",
        "dxgi.dll",
        "d3d12.dll",
    ] {
        let p = dest_root.join("alternatives").join(alt);
        if p.is_file() {
            let h = sha256_file(&p)?;
            available_proxies.push(alt.to_string());
            proxy_hashes.insert(alt.to_string(), h.clone());
            known_hashes.insert(h, format!("{version}/{alt}"));
        }
    }

    let backend_hash = sha256_file(&dest_root.join(r"dlssg_sm86\backend\sm86_backend.dll"))?;

    let info = PackageInfo {
        id: pkg_id,
        label: format!("v{version}"),
        version,
        root_dir: dest_root.to_string_lossy().to_string(),
        source_zip: Some(zip_path.to_string_lossy().to_string()),
        imported_at: ts.to_string(),
        capabilities,
        available_proxies,
        proxy_hashes,
        backend_hash,
    };

    let meta_path = dest_root.join("package.json");
    std::fs::write(&meta_path, serde_json::to_string_pretty(&info)?)?;

    Ok((info, known_hashes))
}

pub fn detect_download_zips(search_dirs: &[PathBuf]) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for dir in search_dirs {
        if !dir.is_dir() {
            continue;
        }
        for entry in walkdir::WalkDir::new(dir)
            .max_depth(2)
            .into_iter()
            .flatten()
        {
            if !entry.file_type().is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if name.ends_with(".zip")
                && (name.contains("dlssg_for_sm86") || name.contains("dlssg-release"))
            {
                found.push(entry.into_path());
            }
        }
    }
    found.sort();
    found.dedup();
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::tempdir;
    use zip::write::SimpleFileOptions;

    fn build_mock_zip(path: &Path, prefix: &str, include_sr: bool, include_evil: bool) {
        let f = std::fs::File::create(path).unwrap();
        let mut w = zip::ZipWriter::new(f);
        let opts = SimpleFileOptions::default();

        let files = [
            "version.dll",
            "alternatives/winmm.dll",
            "alternatives/dxgi.dll",
            "dlssg_sm86.ini",
            "dlssg_sm86/backend/sm86_backend.dll",
            "dlssg_sm86/kernels/fg_kernels.dll",
            "dlssg_sm86/runtime/nvngx_dlssg.dll",
            "dlssg_sm86/xefg/xefg_kernels.dll",
            "archive/0.1.0/version.dll",
        ];
        for rel in files {
            w.start_file(format!("{prefix}{rel}"), opts).unwrap();
            w.write_all(format!("payload-{rel}").as_bytes()).unwrap();
        }
        if include_sr {
            for rel in ["dlssg_sm86/sr/nvngx_dlss.dll", "dlssg_sm86/sr/sr_kernels.dll"] {
                w.start_file(format!("{prefix}{rel}"), opts).unwrap();
                w.write_all(b"sr-data").unwrap();
            }
        }
        if include_evil {
            w.start_file("../evil.dll", opts).unwrap();
            w.write_all(b"boom").unwrap();
        }
        w.finish().unwrap();
    }

    #[test]
    fn imports_nested_tag_zip_skips_archive_and_records_hashes() {
        let tmp = tempdir().unwrap();
        let zip_path = tmp.path().join("dlssg_for_sm86-0.4.3-bugfix2.zip");
        let pkgs_dir = tmp.path().join("packages");
        build_mock_zip(&zip_path, "dlssg_for_sm86-0.4.3-bugfix2/", false, false);

        let (info, hashes) = import_package_zip(&zip_path, &pkgs_dir).unwrap();
        assert_eq!(info.version, "0.4.3-bugfix2");
        assert!(info.capabilities.has_xefg);
        assert!(!info.capabilities.has_sr);
        assert!(!info.capabilities.has_rr);
        assert!(info.available_proxies.contains(&"version.dll".to_string()));
        assert!(info.available_proxies.contains(&"winmm.dll".to_string()));
        assert!(!hashes.is_empty());
        assert!(!Path::new(&info.root_dir).join("archive").exists());
    }

    #[test]
    fn imports_flat_release_zip_and_detects_sr_pack() {
        let tmp = tempdir().unwrap();
        let zip_path = tmp.path().join("dlssg-release-0.4.3-bugfix2-x64.zip");
        let pkgs_dir = tmp.path().join("packages");
        build_mock_zip(&zip_path, "", true, false);

        let (info, _) = import_package_zip(&zip_path, &pkgs_dir).unwrap();
        assert!(info.capabilities.has_sr);
        assert!(!info.capabilities.has_rr);
    }

    #[test]
    fn rejects_zip_slip_traversal() {
        let tmp = tempdir().unwrap();
        let zip_path = tmp.path().join("bad.zip");
        let pkgs_dir = tmp.path().join("packages");
        build_mock_zip(&zip_path, "", false, true);

        let res = import_package_zip(&zip_path, &pkgs_dir);
        assert!(res.is_err());
        assert!(!tmp.path().join("evil.dll").exists());
    }

    #[test]
    fn parses_github_release_and_decides_update() {
        let raw = r#"{
            "tag_name": "v0.4.4",
            "assets": [
                { "name": "notes.txt", "browser_download_url": "https://example.com/notes.txt" },
                { "name": "dlssg-release-0.4.4-x64.zip", "browser_download_url": "https://example.com/dlssg-release-0.4.4-x64.zip" }
            ]
        }"#;
        let info = parse_github_release_json(raw).unwrap();
        assert_eq!(info.tag, "0.4.4");
        assert_eq!(info.asset_name, "dlssg-release-0.4.4-x64.zip");
        assert!(should_update_engine(Some("0.4.3-bugfix2"), &info.tag));
        assert!(!should_update_engine(Some("0.4.4"), &info.tag));
        assert!(should_update_engine(None, &info.tag));
    }

    #[test]
    fn compares_app_semver_and_parses_setup_asset() {
        assert!(is_newer_semver("1.0.0", "1.1.0"));
        assert!(is_newer_semver("1.2.0", "1.10.0"));
        assert!(!is_newer_semver("1.1.0", "1.1.0"));
        assert!(!is_newer_semver("1.2.0", "1.1.9"));

        let raw = r#"{
            "tag_name": "v1.2.0",
            "html_url": "https://github.com/berylm7/EzzFrame/releases/tag/v1.2.0",
            "assets": [
                { "name": "EzzFrame_1.2.0_x64-setup.exe", "browser_download_url": "https://github.com/berylm7/EzzFrame/releases/download/v1.2.0/EzzFrame_1.2.0_x64-setup.exe" }
            ]
        }"#;
        let info = parse_app_update_json(raw, "1.1.0").unwrap();
        assert!(info.available);
        assert_eq!(info.latest_version.as_deref(), Some("1.2.0"));
        assert!(info.download_url.unwrap().ends_with("-setup.exe"));
    }

    #[test]
    fn parses_github_web_release_fallback_html_and_tag() {
        assert_eq!(
            extract_tag_from_release_url("https://github.com/berylm7/EzzFrame/releases/tag/v1.5.1"),
            Some("v1.5.1".into())
        );
        assert_eq!(
            extract_tag_from_release_url("https://github.com/Tkachov/Overstrike/releases/tag/OS%2Fv1.9.1?foo=bar"),
            Some("OS/v1.9.1".into())
        );

        let html = r#"
            <ul>
              <li><a href="/berylm7/EzzFrame/releases/download/v1.5.1/EzzFrame_1.5.1_x64-setup.exe">setup</a></li>
              <li><a href="/berylm7/EzzFrame/releases/download/v1.5.1/EzzFrame_1.5.1_x64-setup.exe">dup</a></li>
              <li><a href="/other/repo/releases/download/v1.0.0/ignore.zip">ignore</a></li>
              <li><a href="/berylm7/EzzFrame/archive/refs/tags/v1.5.1.zip">source</a></li>
            </ul>
        "#;
        let assets = parse_github_expanded_assets_html(html, "berylm7/EzzFrame");
        assert_eq!(assets.len(), 1);
        assert_eq!(assets[0].name, "EzzFrame_1.5.1_x64-setup.exe");
        assert_eq!(
            assets[0].browser_download_url,
            "https://github.com/berylm7/EzzFrame/releases/download/v1.5.1/EzzFrame_1.5.1_x64-setup.exe"
        );
    }
}
