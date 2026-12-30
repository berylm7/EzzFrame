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

fn ensure_webview2_resource() {
    let manifest_dir = match std::env::var_os("CARGO_MANIFEST_DIR") {
        Some(d) => PathBuf::from(d),
        None => return,
    };
    let dest = manifest_dir.join("resources").join("WebView2Loader.dll");
    if dest.is_file() {
        return;
    }
    let out_dir = match std::env::var_os("OUT_DIR") {
        Some(d) => PathBuf::from(d),
        None => return,
    };
    // Walk up from OUT_DIR until we reach the profile's `build` directory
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
    let Some(build_dir) = build_dir else {
        return;
    };
    // Also check profile root (e.g. target/release/WebView2Loader.dll)
    let source = build_dir
        .parent()
        .map(|p| p.join("WebView2Loader.dll"))
        .filter(|p| p.is_file())
        .or_else(|| find_webview2_loader_x64(&build_dir, 4));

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
