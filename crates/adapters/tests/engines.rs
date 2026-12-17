//! Adapter-Schnittstelle, Registrieren, Schema-Ermittlung und Zwischenspeicher gegen die
//! simulierte Engine (ENG-002 bis ENG-007, ENG-011).
#![cfg(target_os = "linux")]
// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use infvr_adapters::engines::{EngineAdapter, MockAdapter};
use infvr_adapters::registry::InstallationStore;
use infvr_adapters::schema_cache::SchemaCache;
use infvr_core::engine::plan_launch;
use infvr_core::schema::SchemaSource;
use infvr_core::settings::{LaunchSettings, ParamPath};
use serde_json::json;

fn mock_engine() -> PathBuf {
    std::env::current_exe()
        .unwrap()
        .ancestors()
        .map(|a| a.join("mock-engine"))
        .find(|p| p.is_file())
        .expect("mock-engine nicht gefunden – vorher `cargo build --workspace --bins`")
}

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("infvr-eng-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn calls(log: &Path) -> usize {
    std::fs::read_to_string(log)
        .map(|t| t.lines().count())
        .unwrap_or(0)
}

/// ENG-006/AK1, AK4: Typ, Version und Startbefehl werden in unter 3 s erkannt; eine
/// kompilierte Engine braucht keinen Python-Interpreter.
/// ENG-005/AK2: Bezeichnung, Pfad und Version werden geführt.
#[test]
fn eng_006_ak1_ak4_registrieren() {
    let dir = temp("register");
    let store = InstallationStore::new(dir.join("installations.toml"));
    let start = Instant::now();
    let inst = store
        .register(&MockAdapter, &mock_engine(), "Mock (CPU)")
        .unwrap();
    assert!(start.elapsed() < Duration::from_secs(3));
    assert_eq!(inst.kind, "mock");
    assert_eq!(inst.detected_version, "1.0.0");
    assert_eq!(inst.name, "Mock (CPU)");
    assert_eq!(inst.program, mock_engine().display().to_string());
    assert!(!inst.fingerprint.is_empty());
    assert_eq!(store.list().unwrap(), vec![inst]);
}

/// ENG-006/AK5: Zwei Installationen mit demselben Namen sind zu unterscheiden.
#[test]
fn eng_006_ak5_namen_eindeutig() {
    let dir = temp("register-names");
    let store = InstallationStore::new(dir.join("installations.toml"));
    let names: Vec<String> = (0..3)
        .map(|_| {
            store
                .register(&MockAdapter, &mock_engine(), "vllm")
                .unwrap()
                .name
        })
        .collect();
    assert_eq!(names, ["vllm", "vllm 2", "vllm 3"]);
    let listed: Vec<String> = store.list().unwrap().into_iter().map(|i| i.name).collect();
    assert_eq!(listed, names);
}

/// ENG-006/AK2: Scheitert die Erkennung, wird nichts gespeichert und die Ursache genannt.
#[test]
fn eng_006_ak2_diagnose_ohne_speichern() {
    let dir = temp("register-fail");
    let store = InstallationStore::new(dir.join("installations.toml"));
    let not_exec = dir.join("engine");
    std::fs::write(&not_exec, "#!/bin/sh\necho hi\n").unwrap();
    let wrong = dir.join("wrong");
    std::fs::write(&wrong, "#!/bin/sh\necho 'something else 9'\n").unwrap();
    std::fs::set_permissions(&wrong, std::fs::Permissions::from_mode(0o755)).unwrap();

    for (program, needle) in [
        (dir.join("fehlt"), "nicht gefunden"),
        (not_exec, "nicht ausführbar"),
        (wrong, "keine mock-engine"),
    ] {
        let err = store
            .register(&MockAdapter, &program, "x")
            .unwrap_err()
            .to_string();
        assert!(err.contains(needle), "{err}");
    }
    assert!(store.list().unwrap().is_empty());
}

/// ENG-006/AK3: Installationen in virtuellen Umgebungen, Paketmanager-Umgebungen und im
/// Systempfad werden gleich behandelt – maßgeblich ist allein das Programm.
#[test]
fn eng_006_ak3_ort_der_installation_egal() {
    let dir = temp("venv");
    std::fs::create_dir_all(dir.join(".venv/bin")).unwrap();
    let link = dir.join(".venv/bin/mock-engine");
    std::os::unix::fs::symlink(mock_engine(), &link).unwrap();
    let store = InstallationStore::new(dir.join("installations.toml"));
    let a = store.register(&MockAdapter, &link, "venv").unwrap();
    let b = store
        .register(&MockAdapter, &mock_engine(), "system")
        .unwrap();
    assert_eq!(a.detected_version, b.detected_version);
    assert_eq!(store.list().unwrap().len(), 2);
}

/// ENG-005/AK1, AK3: Ein Preset auf eine andere Installation umstellen; alle übrigen
/// Einstellungen bleiben, Standard-Umgebungsvariablen der Installation gelten.
#[test]
fn eng_005_ak1_ak3_installation_wechseln() {
    let dir = temp("switch");
    let store = InstallationStore::new(dir.join("installations.toml"));
    let a = store.register(&MockAdapter, &mock_engine(), "A").unwrap();
    let mut b = store
        .register(&MockAdapter, &mock_engine(), "B (ROCm)")
        .unwrap();
    b.program = "/opt/other/mock-engine".into();
    b.default_env
        .insert("HIP_VISIBLE_DEVICES".into(), "1".into());
    store.update(&b).unwrap();
    let b = store.get(b.id).unwrap().unwrap();

    let cache = SchemaCache::new(dir.join("cache"));
    let schema = cache.get(&MockAdapter, &a, false).unwrap().schema;
    let mut s = LaunchSettings {
        model_ref: Some("m".into()),
        ..LaunchSettings::default()
    };
    s.set(ParamPath::top("--port"), json!(8100));
    let pa = plan_launch(&s, &schema, &a, &MockAdapter.profile(), None, None).unwrap();
    let pb = plan_launch(&s, &schema, &b, &MockAdapter.profile(), None, None).unwrap();
    assert_eq!(pa.command.program, mock_engine().display().to_string());
    assert_eq!(pb.command.program, "/opt/other/mock-engine");
    assert_eq!(pa.command.args, pb.command.args);
    assert_eq!(
        pb.command
            .env
            .get("HIP_VISIBLE_DEVICES")
            .map(String::as_str),
        Some("1")
    );
}

/// ENG-003/AK1: Hauptweg ist das strukturierte Auslesen.
/// ENG-004/AK3: Der Adapter der simulierten Engine kam ohne Änderung der Kernlogik hinzu
/// (er lebt vollständig in infvr-adapters und liefert nur Daten und Ein-/Ausgabe).
#[test]
fn eng_003_ak1_hauptweg() {
    let dir = temp("primary");
    let store = InstallationStore::new(dir.join("i.toml"));
    let inst = store.register(&MockAdapter, &mock_engine(), "m").unwrap();
    let schema = MockAdapter.read_schema(&inst).unwrap();
    assert_eq!(schema.source, SchemaSource::Introspection);
    assert!(schema.find("", "--mock-precision").is_some());
}

/// ENG-003/AK2: Scheitert der Hauptweg, kommt das Schema aus der Hilfeausgabe und ist als
/// Ersatzweg gekennzeichnet. ENG-003/AK6: Scheitern beide, wird die Ursache genannt.
#[test]
fn eng_003_ak2_ak6_ersatzweg_und_ursache() {
    let dir = temp("fallback");
    let store = InstallationStore::new(dir.join("i.toml"));
    let mut inst = store.register(&MockAdapter, &mock_engine(), "m").unwrap();
    inst.default_env
        .insert("MOCK_BROKEN_INTROSPECTION".into(), "1".into());
    let schema = MockAdapter.read_schema(&inst).unwrap();
    assert_eq!(schema.source, SchemaSource::HelpOutputFallback);
    assert!(schema.find("", "--mock-precision").is_some());

    let script = dir.join("broken");
    std::fs::write(&script, "#!/bin/sh\necho 'mock-engine 1.0.0'\nexit 0\n").unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    inst.program = script.display().to_string();
    let err = MockAdapter.read_schema(&inst).unwrap_err().to_string();
    assert!(
        err.contains("strukturiert") && err.contains("Hilfeausgabe"),
        "{err}"
    );
}

/// ENG-011/AK1, AK3: Bei unveränderter Engine kommt das Schema in unter 50 ms aus dem
/// Zwischenspeicher, ohne Engine-Prozess. AK3: Ein beschädigter Eintrag wird verworfen.
#[test]
fn eng_011_ak1_ak3_zwischenspeicher() {
    let dir = temp("cache");
    let log = dir.join("calls.log");
    let store = InstallationStore::new(dir.join("i.toml"));
    let mut inst = store.register(&MockAdapter, &mock_engine(), "m").unwrap();
    inst.default_env
        .insert("MOCK_CALL_LOG".into(), log.display().to_string());
    let cache = SchemaCache::new(dir.join("cache"));

    let first = cache.get(&MockAdapter, &inst, false).unwrap();
    assert!(!first.from_cache);
    let before = calls(&log);
    let start = Instant::now();
    let second = cache.get(&MockAdapter, &inst, false).unwrap();
    let took = start.elapsed();
    // DIST-006/AK1: Messwert für den Bericht (tools/leistung.ps1)
    println!(
        "MESSUNG ENG-011/AK1 Schema aus dem Zwischenspeicher: {:.1} ms (Grenze 50 ms)",
        took.as_secs_f64() * 1000.0
    );
    assert!(took < Duration::from_millis(50), "{took:?}");
    assert!(second.from_cache);
    assert_eq!(calls(&log), before, "kein Engine-Prozess");
    assert_eq!(second.schema, first.schema);

    for entry in std::fs::read_dir(dir.join("cache")).unwrap().flatten() {
        std::fs::write(entry.path(), "{ kaputt").unwrap();
    }
    let third = cache.get(&MockAdapter, &inst, false).unwrap();
    assert!(!third.from_cache);
    assert_eq!(third.schema, first.schema);
}

/// ENG-007/AK1, AK2, AK4, AK5; ENG-011/AK2; ENG-002/AK1, AK3: Ändert sich die Engine bei
/// gleicher Version (anderer Flag-Satz zwischen zwei Starts), wird das ohne Zutun erkannt,
/// das Schema neu ermittelt und die Änderung ausgewiesen; das neue Flag ist einstellbar.
#[test]
fn eng_007_ak1_ak2_ak4_aenderung_ohne_neue_version() {
    let dir = temp("update");
    let schema_file = dir.join("schema.json");
    let base = std::process::Command::new(mock_engine())
        .arg("introspect")
        .output()
        .unwrap();
    std::fs::write(&schema_file, &base.stdout).unwrap();

    let store = InstallationStore::new(dir.join("i.toml"));
    let mut inst = store.register(&MockAdapter, &mock_engine(), "m").unwrap();
    inst.default_env
        .insert("MOCK_SCHEMA_FILE".into(), schema_file.display().to_string());
    let cache = SchemaCache::new(dir.join("cache"));
    let first = cache.get(&MockAdapter, &inst, false).unwrap();
    assert!(first.changes.is_none());

    let text = String::from_utf8(base.stdout).unwrap().replacen(
        "\"params\": [",
        "\"params\": [\n        {\"name\": \"--brand-new\", \"type\": \"integer\"},",
        1,
    );
    std::fs::write(&schema_file, text).unwrap();
    let second = cache.get(&MockAdapter, &inst, false).unwrap();
    assert!(!second.from_cache);
    let changes = second.changes.expect("Änderung wird ausgewiesen");
    assert_eq!(changes.old_version, "1.0.0");
    assert_eq!(changes.new_version, "1.0.0");
    assert_eq!(changes.diff.added, vec![ParamPath::top("--brand-new")]);
    assert!(
        second.schema.find("", "--brand-new").is_some(),
        "neues Flag einstellbar"
    );
}

/// ENG-007/AK3: „Nach neuen Parametern suchen" ermittelt das Schema sofort neu.
#[test]
fn eng_007_ak3_suche_erzwingt_neuermittlung() {
    let dir = temp("force");
    let log = dir.join("calls.log");
    let store = InstallationStore::new(dir.join("i.toml"));
    let mut inst = store.register(&MockAdapter, &mock_engine(), "m").unwrap();
    inst.default_env
        .insert("MOCK_CALL_LOG".into(), log.display().to_string());
    let cache = SchemaCache::new(dir.join("cache"));
    cache.get(&MockAdapter, &inst, false).unwrap();
    let before = calls(&log);
    let again = cache.get(&MockAdapter, &inst, true).unwrap();
    assert!(!again.from_cache);
    assert!(calls(&log) > before);
}
