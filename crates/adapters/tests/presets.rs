//! Presets als lokale Textdateien (CMD-001, CMD-002, CMD-004, CMD-005).
// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::path::PathBuf;

use infvr_adapters::preset_store::PresetStore;
use infvr_core::cmdline::{CliLayout, ModelArg, build_cli};
use infvr_core::preset::{ServerPreset, group_by_model};
use infvr_core::schema::{ParamDef, ParamSchema, SchemaSource, SectionDef, ValueType};
use infvr_core::settings::ParamPath;
use serde_json::json;
use uuid::Uuid;

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("infvr-presets-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn preset(name: &str, model: &str) -> ServerPreset {
    let mut p = ServerPreset::new(Uuid::new_v4(), name, Uuid::nil());
    p.settings.model_ref = Some(model.into());
    p.settings.set(ParamPath::top("--port"), json!(8001));
    p.settings
        .env
        .insert("HIP_VISIBLE_DEVICES".into(), "0".into());
    p.settings.raw_extra = vec!["--x=1".into()];
    p.schema_version_snapshot = "1.0.0".into();
    p
}

fn schema() -> ParamSchema {
    ParamSchema {
        source: SchemaSource::Introspection,
        sections: vec![SectionDef {
            key: String::new(),
            repeatable: false,
            params: vec![
                ParamDef::new("--port", ValueType::Integer),
                ParamDef::new("--host", ValueType::String),
            ],
        }],
    }
}

/// CMD-001/AK1, AK3; CMD-005/AK1: Datei mit Engine, Modell, gesetzten Flags, Umgebung,
/// Freitext, Schema-Stand und Zeitpunkt – lesbar und ohne nicht gesetzte Flags.
#[test]
fn cmd_001_ak1_ak3_cmd_005_ak1_inhalt_der_datei() {
    let dir = temp("content");
    let store = PresetStore::new(dir.clone());
    let p = preset("Qwen lang", "Qwen/Qwen3-8B");
    assert!(store.save(&p).unwrap());
    let text = std::fs::read_to_string(dir.join(format!("{}.toml", p.id))).unwrap();
    for needle in [
        "name = \"Qwen lang\"",
        "engine_id = ",
        "model_ref = \"Qwen/Qwen3-8B\"",
        "--port = 8001",
        "HIP_VISIBLE_DEVICES = \"0\"",
        "raw_extra = [\"--x=1\"]",
        "schema_version_snapshot = \"1.0.0\"",
        "updated_at = \"20",
    ] {
        assert!(text.contains(needle), "{needle} fehlt in:\n{text}");
    }
    assert!(
        !text.contains("--host"),
        "nicht gesetzte Flags werden nicht gespeichert"
    );
}

/// CMD-001/AK2: Ein gespeichertes Preset ergibt bei unveränderter Engine denselben Befehl.
#[test]
fn cmd_001_ak2_gleicher_befehl_nach_laden() {
    let dir = temp("roundtrip");
    let store = PresetStore::new(dir);
    let p = preset("a", "m");
    let layout = CliLayout {
        launcher: vec!["engine".into(), "serve".into()],
        model: ModelArg::Positional,
        separate_values: false,
    };
    let before = build_cli(&p.settings, &schema(), &layout)
        .unwrap()
        .to_shell_line();
    store.save(&p).unwrap();
    let loaded = store
        .list()
        .presets
        .into_iter()
        .find(|x| x.id == p.id)
        .unwrap();
    let after = build_cli(&loaded.settings, &schema(), &layout)
        .unwrap()
        .to_shell_line();
    assert_eq!(before, after);
}

/// CMD-005/AK2: Unverändertes erneutes Speichern ändert die Datei nicht.
#[test]
fn cmd_005_ak2_stabil_bei_unveraendertem_speichern() {
    let dir = temp("stable");
    let store = PresetStore::new(dir.clone());
    let p = preset("a", "m");
    store.save(&p).unwrap();
    let path = dir.join(format!("{}.toml", p.id));
    let first = std::fs::read_to_string(&path).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(1100));
    let reloaded = store.list().presets.remove(0);
    assert!(!store.save(&reloaded).unwrap(), "nichts zu schreiben");
    assert!(
        !store.save(&p).unwrap(),
        "auch ohne Zeitstempel unverändert"
    );
    assert_eq!(std::fs::read_to_string(&path).unwrap(), first);

    let mut changed = reloaded.clone();
    changed.settings.set(ParamPath::top("--port"), json!(9000));
    assert!(store.save(&changed).unwrap());
    assert_ne!(std::fs::read_to_string(&path).unwrap(), first);
}

/// CMD-005/AK3: Außerhalb geänderte oder hinzugefügte Dateien werden übernommen; eine
/// kaputte Datei wird gemeldet, ohne die übrigen zu verlieren (RES-005/AK2).
#[test]
fn cmd_005_ak3_externe_aenderungen() {
    let dir = temp("external");
    let store = PresetStore::new(dir.clone());
    let p = preset("a", "m");
    store.save(&p).unwrap();
    let mut other = preset("b", "m2");
    other.updated_at = "2026-12-04T10:00:00Z".into();
    std::fs::write(dir.join("handgeschrieben.toml"), other.to_toml().unwrap()).unwrap();
    std::fs::write(dir.join("kaputt.toml"), "name = ").unwrap();
    let path = dir.join(format!("{}.toml", p.id));
    let edited = std::fs::read_to_string(&path)
        .unwrap()
        .replace("--port = 8001", "--port = 8555");
    std::fs::write(&path, edited).unwrap();

    let listing = store.list();
    assert_eq!(listing.presets.len(), 2);
    let a = listing.presets.iter().find(|x| x.id == p.id).unwrap();
    assert_eq!(
        a.settings.get(&ParamPath::top("--port")),
        Some(&json!(8555))
    );
    assert_eq!(listing.errors.len(), 1);
    assert!(
        listing.errors[0].contains("kaputt.toml"),
        "{:?}",
        listing.errors
    );
}

/// CMD-002/AK1, AK2: Presets nach Modell gruppiert; je Modell mehrere.
#[test]
fn cmd_002_ak1_ak2_gruppiert_nach_modell() {
    let presets = vec![
        preset("kurz", "B/b"),
        preset("lang", "A/a"),
        preset("schnell", "B/b"),
    ];
    let groups = group_by_model(&presets);
    let shape: Vec<(String, Vec<String>)> = groups
        .iter()
        .map(|(m, ps)| (m.clone(), ps.iter().map(|p| p.name.clone()).collect()))
        .collect();
    assert_eq!(
        shape,
        vec![
            ("A/a".into(), vec!["lang".into()]),
            ("B/b".into(), vec!["kurz".into(), "schnell".into()]),
        ]
    );
}

/// CMD-004/AK1 (Kernlogik): Eine ungespeicherte Änderung ist erkennbar.
/// CMD-004/AK2: Änderungen an einer Kopie wirken nicht auf das Original.
#[test]
fn cmd_004_ak1_ak2_aenderung_und_kopie() {
    let dir = temp("copy");
    let store = PresetStore::new(dir);
    let original = preset("a", "m");
    store.save(&original).unwrap();
    let mut copy = original.duplicate(Uuid::new_v4(), "a (Kopie)");
    assert!(!copy.differs_from(&copy.clone()));
    copy.settings.set(ParamPath::top("--port"), json!(1));
    assert!(copy.differs_from(&original));
    store.save(&copy).unwrap();
    let listing = store.list();
    let o = listing
        .presets
        .iter()
        .find(|p| p.id == original.id)
        .unwrap();
    assert_eq!(
        o.settings.get(&ParamPath::top("--port")),
        Some(&json!(8001))
    );
    assert_eq!(listing.presets.len(), 2);
    assert!(store.delete(copy.id).unwrap());
    assert_eq!(store.list().presets.len(), 1);
}
