//! Baut die Oberfläche in `infvr-server` ein (DIST-012/AK2): erzeugt eine Liste aller
//! Dateien aus `frontend/dist` (oder `INFVR_UI_DIST`) mit `include_bytes!`. Fehlt der
//! Ordner, bleibt die Liste leer; das Programm sagt dann, dass keine Oberfläche eingebaut ist.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

fn collect(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(root, &path, out);
        } else if let Ok(rel) = path.strip_prefix(root) {
            let name = rel
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            out.push((name, path));
        }
    }
}

fn main() {
    println!("cargo:rerun-if-env-changed=INFVR_UI_DIST");
    let manifest = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap_or_default());
    let dist = std::env::var_os("INFVR_UI_DIST")
        .map(PathBuf::from)
        .unwrap_or_else(|| manifest.join("../../frontend/dist"));
    println!("cargo:rerun-if-changed={}", dist.display());

    let mut files = Vec::new();
    if dist.join("index.html").is_file() {
        collect(&dist, &dist, &mut files);
    }
    files.sort();

    let mut code = String::from(
        "pub static ASSETS: &[Asset] = &[
",
    );
    for (name, path) in &files {
        let _ = writeln!(
            code,
            "    Asset {{ path: {name:?}, bytes: include_bytes!({:?}) }},",
            path.display().to_string()
        );
    }
    code.push_str(
        "];
",
    );
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap_or_default()).join("ui_assets.rs");
    if let Err(e) = std::fs::write(&out, code) {
        println!("cargo:warning=ui_assets.rs: {e}");
    }
}
