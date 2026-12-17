//! Sprache der Oberfläche (UI-010): Was der Benutzer liest, kommt ohne interne Kennungen und
//! ohne den Begriff „Preset" aus. Geprüft werden die Texte der Oberfläche, die Meldungen im
//! Programm und die mitgelieferten Datendateien; Kommentare zählen nicht.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::string_slice
)]

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use regex_lite::Regex;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn files(dir: &Path, ends: &[&str], out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let path = e.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.is_dir() {
            if !["generated", "test", "tests", "fixtures", "node_modules"].contains(&name.as_str())
            {
                files(&path, ends, out);
            }
        } else if ends.iter().any(|e| name.ends_with(e)) && !name.ends_with(".test.ts") {
            out.push(path);
        }
    }
}

/// Zeichenketten eines Rust-Quelltexts ohne die in Kommentaren.
fn rust_strings(text: &str) -> Vec<&str> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let rest = &b[i..];
        if rest.starts_with(b"//") {
            i += text[i..].find('\n').unwrap_or(rest.len());
        } else if rest.starts_with(b"/*") {
            i += text[i..].find("*/").map_or(rest.len(), |n| n + 2);
        } else if b[i] == b'r'
            && (i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_'))
        {
            let hashes = rest[1..].iter().take_while(|c| **c == b'#').count();
            if rest.get(1 + hashes) == Some(&b'"') {
                let start = i + hashes + 2;
                let end = format!("\"{}", "#".repeat(hashes));
                let len = text[start..].find(&end).unwrap();
                out.push(&text[start..start + len]);
                i = start + len + end.len();
            } else {
                i += 1;
            }
        } else if b[i] == b'"' {
            let start = i + 1;
            i = start;
            while b[i] != b'"' {
                i += if b[i] == b'\\' { 2 } else { 1 };
            }
            out.push(&text[start..i]);
            i += 1;
        } else if b[i] == b'\'' {
            // Zeichen wie '"'; eine Lebensdauer ('a) hat kein schließendes Zeichen
            let mut chars = text[i + 1..].char_indices();
            let (_, first) = chars.next().unwrap();
            let close = if first == '\\' {
                text[i + 3..].find('\'').map(|n| i + 3 + n)
            } else {
                chars
                    .next()
                    .filter(|(_, c)| *c == '\'')
                    .map(|(n, _)| i + 1 + n)
            };
            i = close.map_or(i + 1, |c| c + 1);
        } else {
            i += 1;
        }
    }
    out
}

/// Text ohne Kommentare von Svelte und TypeScript; Stilangaben sind kein Text.
fn ui_text(text: &str) -> String {
    let mut text = text.to_owned();
    for p in [
        r"(?s)<style>.*?</style>",
        r"(?s)<!--.*?-->",
        r"(?s)/\*.*?\*/",
        r"(?m)(^|[\s;{}(,])//.*$",
    ] {
        text = Regex::new(p).unwrap().replace_all(&text, "$1").into_owned();
    }
    text
}

/// Sichtbare Texte als (Fundort, Text).
fn visible() -> &'static [(String, String)] {
    static TEXTS: OnceLock<Vec<(String, String)>> = OnceLock::new();
    TEXTS.get_or_init(collect)
}

fn collect() -> Vec<(String, String)> {
    let root = root();
    let mut out = Vec::new();
    let mut add = |path: &Path, text: String| {
        let at = path.strip_prefix(&root).unwrap().display().to_string();
        out.push((at, text));
    };
    let mut ui = Vec::new();
    files(&root.join("frontend/src"), &[".svelte", ".ts"], &mut ui);
    for p in &ui {
        add(p, ui_text(&std::fs::read_to_string(p).unwrap()));
    }
    let mut rust = Vec::new();
    for e in std::fs::read_dir(root.join("crates")).unwrap() {
        let path = e.unwrap().path();
        // die simulierte Engine gehört nicht zur ausgelieferten App
        if path.join("src").is_dir() && !path.ends_with("mock-engine") {
            files(&path.join("src"), &[".rs"], &mut rust);
        }
    }
    for p in &rust {
        let text = std::fs::read_to_string(p).unwrap();
        // Tests am Ende einer Quelldatei zählen nicht
        let text = text.split("#[cfg(test)]\nmod ").next().unwrap().to_owned();
        add(p, rust_strings(&text).join("\n"));
    }
    let mut data = Vec::new();
    files(&root.join("crates/adapters/assets"), &[".toml"], &mut data);
    let comment = Regex::new(r"(?m)^\s*#.*$|\s+#\s.*$").unwrap();
    for p in &data {
        let text = std::fs::read_to_string(p).unwrap();
        add(p, comment.replace_all(&text, "").into_owned());
    }
    assert!(
        ui.len() > 20 && rust.len() > 50 && data.len() > 8,
        "Quellen nicht gefunden: {} {} {}",
        ui.len(),
        rust.len(),
        data.len()
    );
    out
}

fn findings(pattern: &str) -> Vec<String> {
    let re = Regex::new(pattern).unwrap();
    let mut out = Vec::new();
    for (at, text) in visible() {
        for m in re.find_iter(text) {
            let line = text[..m.start()].rfind('\n').map_or(0, |n| n + 1);
            let end = text[m.start()..]
                .find('\n')
                .map_or(text.len(), |n| m.start() + n);
            let line = text[line..end].trim();
            out.push(format!("{at}: {line}"));
        }
    }
    out
}

/// UI-010/AK1: Oberfläche und Meldungen sagen „Template", nie „Preset".
#[test]
fn ui_010_ak1_template_statt_preset() {
    let found = findings(r"\bPresets?\b");
    assert!(found.is_empty(), "{}", found.join("\n"));
    // Gegenprobe: Die Suche erreicht Oberfläche und Meldungen wirklich.
    let used = findings(r"\bTemplates?\b");
    for end in [".svelte:", ".rs:"] {
        assert!(used.iter().any(|f| f.contains(end)), "nichts in {end}");
    }
}

/// UI-010/AK2: Kein sichtbarer Text nennt ein Requirement, eine Entscheidung, einen Abschnitt
/// der Spec oder den Brief.
#[test]
fn ui_010_ak2_keine_internen_kennungen() {
    let found = findings(
        r"\b(?:ENG|CMD|GW|UI|DL|MDL|FLAG|PROC|TERM|START|DIST|DEV|RES|SMOKE|CTL|NET|SEC|GPU|E)-\d{3}\b|\bSpec v\d|\bBriefs?\b|Steering",
    );
    assert!(found.is_empty(), "{}", found.join("\n"));
}
