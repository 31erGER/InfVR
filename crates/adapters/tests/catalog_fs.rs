//! Modellkatalog auf dem Dateisystem: Erkennen, Angaben, Einlesen von Ordnern, Ortsschlüssel
//! (MDL-003, MDL-004, MDL-006, MDL-007, MDL-015). Die Prüfdaten sind winzige Modellbäume.
#![cfg(target_os = "linux")]
// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use infvr_adapters::catalog::{browse, location_key, probe, scan_folder, tree_snapshot};
use infvr_core::catalog::{
    EntryState, FormatMatcher, HF_FOLDER, ModelFormat, ModelLocation, READ_LIMIT_BYTES,
};

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("infvr-cat-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(path: &Path, bytes: &[u8]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

const CONFIG: &str = r#"{"architectures": ["Qwen3ForCausalLM"], "hidden_size": 64,
  "num_hidden_layers": 2, "num_attention_heads": 4, "vocab_size": 100,
  "max_position_embeddings": 32768, "torch_dtype": "bfloat16"}"#;

/// Winziges Modell im Hugging-Face-Format.
fn model(dir: &Path) {
    write(&dir.join("config.json"), CONFIG.as_bytes());
    write(&dir.join("model-00001-of-00002.safetensors"), &[1; 300]);
    write(&dir.join("model-00002-of-00002.safetensors"), &[2; 200]);
    write(&dir.join("tokenizer.json"), b"{}");
}

fn mock_format() -> ModelFormat {
    ModelFormat {
        id: "mock-datei".into(),
        title: "Mock-Modelldatei".into(),
        matcher: FormatMatcher::Extension(".mockmodel".into()),
    }
}

fn path(p: &Path) -> ModelLocation {
    ModelLocation::Path {
        path: p.display().to_string(),
    }
}

/// MDL-006/AK1, MDL-007/AK1: Ein Hugging-Face-Ordner mit seinen Angaben: Format, Größe,
/// Architektur, Kontextlänge, Datentyp, Zahl der Gewichtsdateien, letzte Änderung.
#[test]
fn mdl_007_ak1_angaben_eines_ordners() {
    let root = temp("facts");
    let dir = root.join("qwen");
    model(&dir);
    let p = probe(&path(&dir), None, &[], true);
    assert_eq!(p.state, EntryState::Present);
    let f = p.facts;
    assert_eq!(f.formats, [HF_FOLDER]);
    assert_eq!(f.size_bytes, Some(300 + 200 + 2 + CONFIG.len() as u64));
    assert_eq!(f.architecture.as_deref(), Some("Qwen3ForCausalLM"));
    assert_eq!(f.max_context, Some(32768));
    assert_eq!(f.dtype.as_deref(), Some("bfloat16"));
    assert_eq!(f.weight_files, Some(2));
    assert!(f.modified.as_deref().is_some_and(|m| m.ends_with('Z')));
    assert!(!f.fingerprint.is_empty());
    assert!(f.problems.is_empty(), "{:?}", f.problems);
    // Ohne Größe (Hintergrund, MDL-007/AK5) bleibt sie offen.
    assert_eq!(probe(&path(&dir), None, &[], false).facts.size_bytes, None);
}

/// MDL-006/AK3: Die Erkennung liest höchstens die festgelegte Menge, auch bei großen
/// Gewichten; gelesen werden nur Beschreibungsdateien.
#[test]
fn mdl_006_ak3_lesegrenze() {
    let root = temp("limit");
    let dir = root.join("gross");
    model(&dir);
    // 2 GiB große (dünn belegte) Gewichtsdatei
    let big = std::fs::File::create(dir.join("model-00003-of-00003.safetensors")).unwrap();
    big.set_len(2 << 30).unwrap();
    let p = probe(&path(&dir), None, &[], true);
    assert!(
        p.bytes_read <= READ_LIMIT_BYTES,
        "{} Bytes gelesen",
        p.bytes_read
    );
    assert!(
        p.bytes_read < 10_000,
        "nur config.json gelesen: {}",
        p.bytes_read
    );
    assert!(p.facts.size_bytes.unwrap() > 2 << 30);
    // Eine riesige config.json wird nicht gelesen, sondern als Hinweis gemeldet.
    let huge = root.join("riesig");
    write(&huge.join("model.safetensors"), b"x");
    let f = std::fs::File::create(huge.join("config.json")).unwrap();
    f.set_len(READ_LIMIT_BYTES + 1).unwrap();
    let p = probe(&path(&huge), None, &[], false);
    assert!(p.bytes_read <= READ_LIMIT_BYTES);
    assert!(
        p.facts.problems.iter().any(|x| x.contains("config.json")),
        "{:?}",
        p.facts.problems
    );
}

/// MDL-007/AK4: Fehlt oder ist die Beschreibungsdatei beschädigt, bleibt ein Hinweis.
/// MDL-003/AK5: Ein fehlender Ort ist „nicht gefunden“.
#[test]
fn mdl_007_ak4_beschaedigt_und_fehlend() {
    let root = temp("broken");
    let dir = root.join("kaputt");
    write(&dir.join("config.json"), b"{ kaputt");
    write(&dir.join("model.safetensors"), b"x");
    let p = probe(&path(&dir), None, &[], false);
    assert_eq!(p.state, EntryState::Present);
    assert!(
        p.facts.formats.is_empty(),
        "ohne gültige Konfiguration kein Format"
    );
    assert!(p.facts.problems.iter().any(|x| x.contains("config.json")));
    let missing = probe(&path(&root.join("gibt-es-nicht")), None, &[], false);
    assert_eq!(missing.state, EntryState::Missing);
}

/// MDL-004/AK1: Einlesen eines Modellordners bis zur Suchtiefe; ein erkanntes Modell wird
/// nicht weiter durchsucht; Dateien in Formaten der Adapter werden gefunden.
/// MDL-006/AK5: Teile eines Modells sind kein Modell.
#[test]
fn mdl_004_ak1_ordner_einlesen() {
    let root = temp("scan");
    model(&root.join("qwen"));
    model(&root.join("qwen/unterordner-im-modell"));
    model(&root.join("org/a/b/tief")); // Tiefe 4
    model(&root.join("org/a/b/c/zu-tief")); // Tiefe 5
    write(&root.join("nur-config/config.json"), CONFIG.as_bytes());
    write(&root.join("nur-gewichte/model.safetensors"), b"x");
    write(&root.join("dateien/klein.mockmodel"), b"m");
    let cancel = AtomicBool::new(false);
    let r = scan_folder(&root, 4, &[mock_format()], &cancel, &mut |_, _, _| {});
    let mut found: Vec<String> = r
        .found
        .iter()
        .map(|p| p.strip_prefix(&root).unwrap().display().to_string())
        .collect();
    found.sort();
    assert_eq!(found, ["dateien/klein.mockmodel", "org/a/b/tief", "qwen"]);
    assert!(r.skipped.is_empty(), "{:?}", r.skipped);
}

/// MDL-004/AK6: Nicht lesbare Ordner und Kreise in Verknüpfungen werden übersprungen,
/// das Einlesen endet und nennt sie.
#[test]
fn mdl_004_ak6_kreise_und_nicht_lesbares() {
    let root = temp("loops");
    model(&root.join("ok"));
    std::os::unix::fs::symlink(&root, root.join("kreis")).unwrap();
    let locked = root.join("gesperrt");
    std::fs::create_dir_all(&locked).unwrap();
    model(&locked.join("versteckt"));
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
    let cancel = AtomicBool::new(false);
    let r = scan_folder(&root, 6, &[], &cancel, &mut |_, _, _| {});
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(r.found.len(), 1, "{:?}", r.found);
    assert!(
        r.skipped.iter().any(|s| s.contains("gesperrt")),
        "{:?}",
        r.skipped
    );
    assert!(
        r.skipped.iter().any(|s| s.contains("kreis")),
        "{:?}",
        r.skipped
    );
}

/// MDL-003/AK4, MDL-004/AK3: Eine Verknüpfung zum selben Ort ergibt denselben Schlüssel;
/// ein Pfad in den Hugging-Face-Cache gehört zum Cache-Eintrag.
#[test]
fn mdl_003_ak4_gleicher_ort() {
    let root = temp("keys");
    model(&root.join("echt/qwen"));
    std::os::unix::fs::symlink(root.join("echt"), root.join("link")).unwrap();
    let a = location_key(&path(&root.join("echt/qwen")), None);
    let b = location_key(&path(&root.join("link/qwen")), None);
    assert_eq!(a, b);

    let hub = root.join("hub");
    let snap = hub.join("models--Qwen--Qwen3-8B/snapshots/abc");
    model(&snap);
    write(&hub.join("models--Qwen--Qwen3-8B/refs/main"), b"abc");
    let by_path = location_key(&path(&snap), Some(&hub));
    let by_id = location_key(
        &ModelLocation::HubId {
            id: "Qwen/Qwen3-8B".into(),
        },
        Some(&hub),
    );
    assert_eq!(by_path, by_id);
    assert_eq!(by_id, "hub:Qwen/Qwen3-8B");
    // Angaben eines Cache-Eintrags kommen aus dem aktuellen Snapshot.
    let p = probe(
        &ModelLocation::HubId {
            id: "Qwen/Qwen3-8B".into(),
        },
        Some(&hub),
        &[],
        false,
    );
    assert_eq!(p.facts.formats, [HF_FOLDER]);
}

/// MDL-015/AK1, AK4: Nach Erkennen, Angaben und Einlesen sind Inhalt, Namen und
/// Änderungszeiten aller Dateien unverändert; reine Leserechte genügen.
#[test]
fn mdl_015_ak1_ak4_nur_lesend() {
    let root = temp("readonly");
    model(&root.join("a/qwen"));
    model(&root.join("b"));
    write(&root.join("c/x.mockmodel"), b"m");
    for dir in ["a/qwen", "a", "b", "c", ""] {
        std::fs::set_permissions(root.join(dir), std::fs::Permissions::from_mode(0o555)).unwrap();
    }
    let before: BTreeMap<String, String> = tree_snapshot(&root);
    let cancel = AtomicBool::new(false);
    let r = scan_folder(&root, 4, &[mock_format()], &cancel, &mut |_, _, _| {});
    assert_eq!(r.found.len(), 3);
    for p in &r.found {
        probe(&path(p), None, &[mock_format()], true);
    }
    let after = tree_snapshot(&root);
    for dir in ["a/qwen", "a", "b", "c", ""] {
        std::fs::set_permissions(root.join(dir), std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    assert_eq!(before, after);
}

/// MDL-003/AK1: Ordner blättern, um einen Ort zu wählen (auch im Browser, ohne
/// Dateidialog des Systems).
#[test]
fn mdl_003_ak1_ordner_blaettern() {
    let root = temp("browse");
    model(&root.join("qwen"));
    std::fs::create_dir_all(root.join("leer")).unwrap();
    let view = browse(&root).unwrap();
    let dirs: Vec<&str> = view.dirs.iter().map(|d| d.name.as_str()).collect();
    assert_eq!(dirs, ["leer", "qwen"]);
    assert!(view.dirs[1].model, "als Modell erkannt");
    assert!(!view.dirs[0].model);
    assert_eq!(
        view.parent.as_deref(),
        root.parent().and_then(|p| p.to_str())
    );
    assert!(browse(&root.join("gibt-es-nicht")).is_err());
}
