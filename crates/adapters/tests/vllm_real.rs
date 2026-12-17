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

use infvr_adapters::engines::{EngineAdapter, VllmAdapter};
use infvr_adapters::prereq_check::check_recipe;
use infvr_adapters::registry::InstallationStore;
use infvr_core::prereq::{PrereqStatus, Recipe};
use infvr_core::schema::{ParamSchema, SchemaSource};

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
    std::env::var_os("INFVR_TEST_VLLM")
        .expect("INFVR_TEST_VLLM fehlt – nur in Stufe 2 ausführen")
        .into()
}

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("infvr-vllm-{}-{name}", std::process::id()));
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

const COMPARE: &str = r#"
import json, os, sys
sys.argv = ["vllm", "serve", "--help=all"]
from vllm.utils.argparse_utils import FlexibleArgumentParser
from vllm.entrypoints.common.cli_args import make_arg_parser
parser = make_arg_parser(FlexibleArgumentParser(prog="vllm serve"))
def norm(ns):
    d = vars(ns)
    if d.get("model_tag"):
        d["model"] = d["model_tag"]
    d.pop("model_tag", None)
    return {k: repr(v) for k, v in d.items()}
a = norm(parser.parse_args(json.loads(os.environ["INFVR_CLI"])))
b = norm(parser.parse_args(["--config", os.environ["INFVR_CFG"]]))
diff = {k: (a.get(k), b.get(k)) for k in set(a) | set(b) if a.get(k) != b.get(k)}
print("@@DIFF@@" + json.dumps(diff))
"#;

/// CMD-007/AK1: Mit der exportierten Konfigurationsdatei gelten für den Parser von vLLM
/// dieselben Parameter wie beim Start aus dem Preset.
#[test]
#[ignore = "braucht Stufe 2 (echtes vLLM)"]
fn cmd_007_ak1_konfigurationsdatei_gleichwertig() {
    use infvr_core::cmdline::{CliLayout, ModelArg, build_cli};
    use infvr_core::export::export_engine_config;
    use infvr_core::settings::{LaunchSettings, ParamPath};
    use serde_json::json;

    let schema = ParamSchema::from_json(FIXTURE, SchemaSource::Introspection).unwrap();
    let mut s = LaunchSettings {
        model_ref: Some("Qwen/Qwen3-0.6B".into()),
        ..LaunchSettings::default()
    };
    s.set(ParamPath::top("--port"), json!(8011));
    s.set(ParamPath::top("--max-num-seqs"), json!(8));
    s.set(ParamPath::top("--enable-prefix-caching"), json!(false));
    s.set(ParamPath::top("--enforce-eager"), json!(true));
    s.set(ParamPath::top("--dtype"), json!("half"));
    s.set(ParamPath::top("--allowed-origins"), json!(["a", "b c"]));
    s.set(
        ParamPath::top("--override-generation-config"),
        json!({"temperature": 0.5}),
    );
    let cmd = build_cli(
        &s,
        &schema,
        &CliLayout {
            launcher: vec!["vllm".into(), "serve".into()],
            model: ModelArg::Positional,
            separate_values: false,
        },
    )
    .unwrap();
    let export = export_engine_config("x", &s, &schema, Some("model")).unwrap();
    let dir = temp("config-export");
    let file = dir.join("x.yaml");
    std::fs::write(&file, &export.files[0].content).unwrap();

    let interpreter = infvr_adapters::engines::interpreter_of(&vllm()).unwrap();
    let mut env = std::collections::BTreeMap::new();
    env.insert(
        "INFVR_CLI".to_string(),
        serde_json::to_string(&cmd.args[1..]).unwrap(),
    );
    env.insert("INFVR_CFG".to_string(), file.display().to_string());
    let mut args: Vec<&str> = interpreter[1..].iter().map(String::as_str).collect();
    args.extend(["-c", COMPARE]);
    let out = infvr_adapters::run::run_capture(
        std::path::Path::new(&interpreter[0]),
        &args,
        &env,
        Duration::from_secs(300),
    )
    .unwrap();
    let diff = out
        .stdout
        .lines()
        .find_map(|l| l.strip_prefix("@@DIFF@@"))
        .unwrap_or_else(|| panic!("{}", out.stderr));
    assert_eq!(diff, "{}", "Unterschiede zwischen Kommandozeile und Datei");
}
