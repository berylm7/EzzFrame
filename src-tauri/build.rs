use std::path::{Path, PathBuf};

fn find_webview2_loader_x64(dir: &Path, depth: usize) -> Option<PathBuf> {
    if depth == 0 {
        return None;
    }
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            if path
                .file_name()
                .and_then(|s| s.to_str())
                .map(|s| s.eq_ignore_ascii_case("WebView2Loader.dll"))
                .unwrap_or(false)
                && path
                    .parent()
                    .and_then(|p| p.file_name())
                    .and_then(|s| s.to_str())
                    .map(|s| s.eq_ignore_ascii_case("x64"))
                    .unwrap_or(false)
            {
                return Some(path);
            }
        } else if path.is_dir() {
            if let Some(found) = find_webview2_loader_x64(&path, depth - 1) {
                return Some(found);
            }
        }
    }
    None
}

fn find_webview2_in_cargo_registry() -> Option<PathBuf> {
    let cargo_home = std::env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("USERPROFILE")
                .or_else(|| std::env::var_os("HOME"))
                .map(|h| PathBuf::from(h).join(".cargo"))
        })?;
    let registry_src = cargo_home.join("registry").join("src");
    let indices = std::fs::read_dir(registry_src).ok()?;
    let mut candidates: Vec<PathBuf> = Vec::new();
    for idx in indices.flatten() {
        if !idx.path().is_dir() {
            continue;
        }
        if let Ok(crates) = std::fs::read_dir(idx.path()) {
            for krate in crates.flatten() {
                let name = krate.file_name().to_string_lossy().to_ascii_lowercase();
                if name.starts_with("webview2-com-sys-") {
                    let dll = krate.path().join("x64").join("WebView2Loader.dll");
                    if dll.is_file() {
                        candidates.push(dll);
                    }
                }
            }
        }
    }
    candidates.sort();
    candidates.pop()
}

fn ensure_webview2_resource() {
    let manifest_dir = match std::env::var_os("CARGO_MANIFEST_DIR") {
        Some(d) => PathBuf::from(d),
        None => return,
    };
    let dest = manifest_dir.join("resources").join("WebView2Loader.dll");
    if dest.is_file() {
        return;
    }

    let source = find_webview2_in_cargo_registry().or_else(|| {
        let out_dir = PathBuf::from(std::env::var_os("OUT_DIR")?);
        let mut cur = out_dir.as_path();
        let mut build_dir = None;
        while let Some(parent) = cur.parent() {
            if cur
                .file_name()
                .and_then(|s| s.to_str())
                .map(|s| s.eq_ignore_ascii_case("build"))
                .unwrap_or(false)
            {
                build_dir = Some(cur.to_path_buf());
                break;
            }
            cur = parent;
        }
        let build_dir = build_dir?;
        build_dir
            .parent()
            .map(|p| p.join("WebView2Loader.dll"))
            .filter(|p| p.is_file())
            .or_else(|| find_webview2_loader_x64(&build_dir, 4))
    });

    if let Some(src) = source {
        if let Some(parent) = dest.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::copy(src, dest);
    }
}

fn main() {
    ensure_webview2_resource();
    tauri_build::build()
}
