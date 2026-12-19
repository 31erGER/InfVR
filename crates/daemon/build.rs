//! Ermittelt die Bau-Revision (Git-Kurz-Commit) für `system.info` (DIST-022/AK2).
//!
//! Vorrang hat `INFVR_BUILD_COMMIT` (etwa im Container-Bau ohne `.git`), sonst liest das
//! Skript den Stand direkt aus Git. Ohne Git bleibt der Wert leer; der Bau scheitert nie.

use std::path::PathBuf;
use std::process::Command;

fn git_commit(repo: &PathBuf) -> Option<String> {
    let out = Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .current_dir(repo)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let sha = String::from_utf8(out.stdout).ok()?.trim().to_string();
    if sha.is_empty() {
        return None;
    }
    let dirty = Command::new("git")
        .args(["status", "--porcelain", "--untracked-files=no"])
        .current_dir(repo)
        .output()
        .ok()
        .is_some_and(|o| o.status.success() && !o.stdout.is_empty());
    Some(if dirty { format!("{sha}-dirty") } else { sha })
}

fn main() {
    println!("cargo:rerun-if-env-changed=INFVR_BUILD_COMMIT");
    let manifest = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap_or_default());
    let repo = manifest.join("../..");
    let git_dir = repo.join(".git");
    let head = git_dir.join("HEAD");
    if head.is_file() {
        println!("cargo:rerun-if-changed={}", head.display());
        if let Ok(content) = std::fs::read_to_string(&head)
            && let Some(rel) = content.trim().strip_prefix("ref: ")
        {
            let ref_path = git_dir.join(rel.trim());
            if ref_path.is_file() {
                println!("cargo:rerun-if-changed={}", ref_path.display());
            }
        }
    }

    let from_env = std::env::var("INFVR_BUILD_COMMIT")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let commit = from_env.or_else(|| git_commit(&repo)).unwrap_or_default();
    println!("cargo:rustc-env=INFVR_BUILD_COMMIT={commit}");
}
