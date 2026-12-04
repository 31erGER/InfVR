//! vLLM-Adapter gegen ein echtes vLLM in der Container-Umgebung Stufe 2 (DEV-005/AK2).
//! Aufruf: pwsh tools/test-vllm.ps1 (ohne Stufe 2 sind die Tests ignoriert).
#![cfg(target_os = "linux")]
// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::path::PathBuf;
use std::time::{Duration, Instant};

use deck_adapters::engines::{EngineAdapter, VllmAdapter};
use deck_adapters::prereq_check::check_recipe;
use deck_adapters::registry::InstallationStore;
use deck_core::prereq::{PrereqStatus, Recipe};
use deck_core::schema::{ParamSchema, SchemaSource};

const FIXTURE: &str = include_str!("fixtures/vllm-0.34.0-schema.json");

const SITECUSTOMIZE: &str = r#"import sys
class Block:
    def find_spec(self, name, path=None, target=None):
        if sys.orig_argv[1:2] == ["-c"] and name.endswith("cli_args"):
            raise ImportError("blockiert")
        return None
sys.meta_path.insert(0, Block())
"#;

fn vllm() -> PathBuf {
    std::env::var_os("VLLM_DECK_TEST_VLLM")
        .expect("VLLM_DECK_TEST_VLLM fehlt – nur in Stufe 2 ausführen")
        .into()
}

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("deck-vllm-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// ENG-006/AK1, AK3; DEV-005/AK2 (Registrieren): Typ, Version und Startbefehl in unter
/// 3 s, über das Programm in der virtuellen Umgebung.
#[test]
#[ignore = "braucht Stufe 2 (echtes vLLM)"]
fn eng_006_ak1_dev_005_ak2_registrieren() {
    let store = InstallationStore::new(temp("reg").join("i.toml"));
    let start = Instant::now();
    let inst = store.register(&VllmAdapter, &vllm(), "vLLM (CPU)").unwrap();
    assert!(
        start.elapsed() < Duration::from_secs(3),
        "{:?}",
        start.elapsed()
    );
    assert_eq!(inst.kind, "vllm");
    assert!(inst.detected_version.starts_with(char::is_numeric));
    assert!(!inst.fingerprint.is_empty());
}

/// ENG-006/AK2: Ein Python ohne vLLM wird mit Ursache abgewiesen.
#[test]
#[ignore = "braucht Stufe 2 (echtes vLLM)"]
fn eng_006_ak2_python_ohne_vllm() {
    use std::os::unix::fs::PermissionsExt;
    let dir = temp("novllm");
    let script = dir.join("vllm");
    std::fs::write(&script, "#!/usr/bin/python3\nprint('x')\n").unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let store = InstallationStore::new(dir.join("i.toml"));
    let err = store
        .register(&VllmAdapter, &script, "x")
        .unwrap_err()
        .to_string();
    assert!(err.contains("nicht installiert"), "{err}");
    assert!(store.list().unwrap().is_empty());
}

/// ENG-003/AK1; DEV-005/AK2 (Schema, Hauptweg); DEV-005/AK4: Bei der festgeschriebenen
/// Version entspricht das Ergebnis den festgehaltenen Daten.
#[test]
#[ignore = "braucht Stufe 2 (echtes vLLM)"]
fn eng_003_ak1_dev_005_ak2_ak4_hauptweg() {
    let store = InstallationStore::new(temp("intro").join("i.toml"));
    let inst = store.register(&VllmAdapter, &vllm(), "v").unwrap();
    let schema = VllmAdapter.read_schema(&inst).unwrap();
    assert_eq!(schema.source, SchemaSource::Introspection);
    assert!(schema.param_count() >= 300);
    if inst.detected_version == "0.34.0" {
        let fixture = ParamSchema::from_json(FIXTURE, SchemaSource::Introspection).unwrap();
        assert_eq!(schema, fixture);
    } else {
        eprintln!(
            "vLLM {}: Vergleich mit 0.34.0 übersprungen",
            inst.detected_version
        );
    }
}

/// ENG-003/AK2; DEV-005/AK2 (Weg über die Hilfeausgabe): Scheitert das strukturierte
/// Auslesen, kommt das Schema aus `--help=all` und ist gekennzeichnet.
#[test]
#[ignore = "braucht Stufe 2 (echtes vLLM)"]
fn eng_003_ak2_dev_005_ak2_ersatzweg() {
    let dir = temp("fallback");
    // Blockiert den Parser nur im Ermittlungsskript (python -c …), nicht in der Hilfe.
    std::fs::write(dir.join("sitecustomize.py"), SITECUSTOMIZE).unwrap();
    let store = InstallationStore::new(dir.join("i.toml"));
    let mut inst = store.register(&VllmAdapter, &vllm(), "v").unwrap();
    inst.default_env
        .insert("PYTHONPATH".into(), dir.display().to_string());
    let schema = VllmAdapter.read_schema(&inst).unwrap();
    assert_eq!(schema.source, SchemaSource::HelpOutputFallback);
    assert!(schema.param_count() >= 300);
}

/// ENG-015/AK2; DEV-005/AK2 (Voraussetzungsprüfung): Die Vorlage für vLLM prüft Python.
#[test]
#[ignore = "braucht Stufe 2 (echtes vLLM)"]
fn eng_015_ak2_dev_005_ak2_voraussetzungen() {
    let recipe = Recipe::from_toml(VllmAdapter.default_recipe().unwrap()).unwrap();
    let results = check_recipe(&recipe);
    let python = results.iter().find(|r| r.id == "python").unwrap();
    assert_ne!(python.status, PrereqStatus::Unverifiable);
    assert!(python.found.is_some(), "{python:?}");
}
