//! Simuliertes Download-Werkzeug für Tests ohne Netz (DL-003/AK8; Spec v1.10 §9).
//!
//! Verhält sich wie `hf download <repo> <datei> --local-dir <ziel>` oder
//! `git clone --depth 1 <url> <ziel>`: schreibt langsam eine Datei, zuerst als Teildatei unter
//! `.cache/huggingface/download/` (wie hf), am Ende an ihren Platz. Steuerung über die
//! Umgebung:
//!
//! - `MOCK_DL_BYTES`: Größe der Datei (Vorgabe 200 000)
//! - `MOCK_DL_STEP_MS`: Pause je Stück von 10 000 Bytes (Vorgabe 20)
//! - `MOCK_DL_MODE`: `ok` (Vorgabe), `fail` (bricht nach der Hälfte mit Fehler ab), `hang`
//!   (hängt nach der Hälfte), `token` (gibt `HF_TOKEN` aus, um das Verbergen zu prüfen)
//! - `MOCK_DL_LOG`: Datei, in die jeder Aufruf eine Zeile mit den Argumenten schreibt

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

fn env_u64(name: &str, default: u64) -> u64 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn write_slowly(part: &Path, done: &Path, total: u64, mode: &str) -> ExitCode {
    let step = Duration::from_millis(env_u64("MOCK_DL_STEP_MS", 20));
    if let Some(parent) = part.parent() {
        let _ = fs::create_dir_all(parent);
    }
    // fortsetzen, wo eine frühere Teildatei endete
    let mut written = fs::metadata(part).map(|m| m.len()).unwrap_or(0);
    if written > 0 {
        println!("Resuming download from {written} bytes");
    }
    let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(part) else {
        eprintln!("cannot open {}", part.display());
        return ExitCode::from(1);
    };
    while written < total {
        if written >= total / 2 {
            match mode {
                "fail" => {
                    eprintln!("Error: Connection refused while downloading");
                    return ExitCode::from(1);
                }
                "hang" => loop {
                    std::thread::sleep(Duration::from_secs(1));
                },
                _ => {}
            }
        }
        let n = (total - written).min(10_000);
        let chunk = vec![b'x'; usize::try_from(n).unwrap_or(10_000)];
        if file.write_all(&chunk).is_err() {
            return ExitCode::from(1);
        }
        written += n;
        print!("\rDownloading: {}%", written * 100 / total.max(1));
        let _ = std::io::stdout().flush();
        std::thread::sleep(step);
    }
    println!();
    if let Some(parent) = done.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if fs::rename(part, done).is_err() {
        return ExitCode::from(1);
    }
    println!("{}", done.display());
    ExitCode::SUCCESS
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Ok(log) = std::env::var("MOCK_DL_LOG") {
        if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(log) {
            let _ = writeln!(f, "{}", args.join(" "));
        }
    }
    let mode = std::env::var("MOCK_DL_MODE").unwrap_or_else(|_| "ok".into());
    if mode == "token" {
        println!(
            "using token {}",
            std::env::var("HF_TOKEN").unwrap_or_else(|_| "(keins)".into())
        );
    }
    let total = env_u64("MOCK_DL_BYTES", 200_000);
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["download", _repo, file, "--local-dir", target] => {
            let target = PathBuf::from(target);
            let part = target
                .join(".cache/huggingface/download")
                .join(format!("{file}.incomplete"));
            write_slowly(&part, &target.join(file), total, &mode)
        }
        ["clone", .., _url, target] => {
            let target = PathBuf::from(target);
            if target.exists() {
                eprintln!(
                    "fatal: destination path '{}' already exists",
                    target.display()
                );
                return ExitCode::from(128);
            }
            let part = target.join(".git/objects/pack/tmp_pack");
            let done = target.join(".git/objects/pack/pack-1.pack");
            write_slowly(&part, &done, total, &mode)
        }
        _ => {
            eprintln!("mock-download: unbekannter Aufruf {args:?}");
            ExitCode::from(2)
        }
    }
}
