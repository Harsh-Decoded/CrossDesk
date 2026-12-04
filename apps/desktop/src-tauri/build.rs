use std::fs;
use std::path::Path;

fn main() {
    ensure_service_placeholder();
    tauri_build::build();
}

/// `tauri.windows.conf.json` bundles `crossdesk-service.exe`. Plain `cargo build` and
/// `cargo test` do not build it, so an empty file stands in until `pnpm tauri build`
/// (which runs `scripts/build-service.mjs` first) copies the real one over it.
fn ensure_service_placeholder() {
    let target = std::env::var("TARGET").unwrap_or_default();
    if !target.contains("windows") {
        return;
    }
    let path = Path::new("binaries").join(format!("crossdesk-service-{target}.exe"));
    if !path.exists() {
        let _ = fs::create_dir_all("binaries");
        let _ = fs::write(&path, b"");
    }
}
