//! llama.cpp (ENG-031) an der festgehaltenen Hilfeausgabe eines echten `llama-server` (1.2.0,
//! Image `ghcr.io/ggml-org/llama.cpp:server-vulkan-v1.2.0`). Läuft ohne llama.cpp.
// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::Duration;

use infvr_adapters::catalog::{existing_parts, known_files};
use infvr_adapters::engines::{DetectError, EngineAdapter, LlamaCppAdapter, parse_llama_help};
use infvr_adapters::run::{Captured, RunError};
use infvr_adapters::runner::Runner;
use infvr_core::overlay::{Overlay, UNCATEGORIZED_ID, group};
use infvr_core::schema::{ParamSchema, SchemaSource, ValueType};
use infvr_core::settings::{LaunchSettings, ParamPath};
use serde_json::{Value, json};

const HELP: &str = include_str!("fixtures/llama-server-1.2.0-help.txt");
const IMAGE: &str = "Image ghcr.io/ggml-org/llama.cpp:server-vulkan-v1.2.0";

fn schema() -> ParamSchema {
    parse_llama_help(HELP).unwrap()
}

fn type_of(name: &str) -> ValueType {
    let s = schema();
    let def = s.find("", name).unwrap_or_else(|| panic!("{name} fehlt"));
    def.value_type.clone()
}

fn default_of(name: &str) -> Option<Value> {
    schema().find("", name).unwrap().default.clone()
}

/// Simuliertes Programm oder Image: feste Antworten je Argument.
struct Fake {
    label: &'static str,
    local: bool,
    version: &'static str,
    help: String,
}

impl Runner for Fake {
    fn engine(
        &self,
        args: &[&str],
        _: &BTreeMap<String, String>,
        _: Duration,
    ) -> Result<Captured, RunError> {
        let (stdout, stderr) = match args {
            ["--help"] => (self.help.clone(), String::new()),
            ["--version"] => (String::new(), self.version.to_string()),
            other => panic!("unerwarteter Aufruf {other:?}"),
        };
        Ok(Captured {
            code: Some(0),
            stdout,
            stderr,
        })
    }

    fn tool(
        &self,
        program: &str,
        _: &[&str],
        _: &BTreeMap<String, String>,
        _: Duration,
    ) -> Result<Captured, RunError> {
        Err(RunError::NotFound(program.into()))
    }

    fn local_program(&self) -> Option<&Path> {
        self.local.then(|| Path::new("/opt/llama-server"))
    }

    fn describe(&self) -> String {
        self.label.into()
    }
}

const VERSION: &str =
    "version: 1.2.0-dev (build 13368, commit 7b923e60a)\nbuilt with GNU 15.2.0 for Linux x86_64\n";

fn fake(local: bool, version: &'static str, help: &str) -> Fake {
    Fake {
        label: if local { "/opt/llama-server" } else { IMAGE },
        local,
        version,
        help: help.into(),
    }
}

/// ENG-031/AK1, ENG-003/AK1: Jedes Argument der Hilfeausgabe ist ein Parameter, außer denen,
/// die nur etwas ausgeben, und den entfernten.
#[test]
fn eng_031_ak1_alle_argumente() {
    let s = schema();
    assert_eq!(s.source, SchemaSource::HelpOutput);
    let calls = HELP
        .lines()
        .filter(|l| l.starts_with('-') && !l.starts_with("-----"))
        .count();
    let removed = HELP.matches("the argument has been removed").count();
    let print_only = [
        "--help",
        "--version",
        "--cache-list",
        "--completion-bash",
        "--list-devices",
    ];
    assert_eq!(s.param_count(), calls - removed - print_only.len());
    for gone in print_only.iter().chain(&["--draft", "--draft-min"]) {
        assert!(s.find_spelling("", gone).is_none(), "{gone}");
    }
    // Hilfetext unverändert, auch wenn er erst auf der nächsten Zeile beginnt
    for p in &s.sections[0].params {
        assert!(!p.help.is_empty(), "{}", p.name);
        assert!(p.name.starts_with("--"), "{}", p.name);
    }
    let kv = s.find("", "--kv-offload").unwrap();
    assert!(kv.help.starts_with("whether to enable KV cache offloading"));
    assert!(kv.help.contains("LLAMA_ARG_KV_OFFLOAD"));
}

/// ENG-031/AK1: Namen, Typen und Vorgaben nach Spec v1.12 §8.
#[test]
fn eng_031_ak1_typen_und_vorgaben() {
    let s = schema();
    // der Name ist die letzte lange Schreibweise
    let layers = s.find("", "--n-gpu-layers").unwrap();
    assert_eq!(layers.aliases, ["-ngl", "--gpu-layers"]);
    assert_eq!(layers.value_type, ValueType::Any);
    assert_eq!(layers.default, Some(json!("auto")));

    assert_eq!(type_of("--port"), ValueType::Integer);
    assert_eq!(default_of("--port"), Some(json!(9931)));
    assert_eq!(default_of("--host"), Some(json!("127.0.0.1")));
    assert_eq!(type_of("--ctx-size"), ValueType::Integer);
    assert_eq!(default_of("--ctx-size"), Some(json!(0)));
    assert_eq!(default_of("--parallel"), Some(json!(-1)));
    assert_eq!(type_of("--temperature"), ValueType::Float);
    assert_eq!(default_of("--temperature"), Some(json!(0.8)));
    assert_eq!(type_of("--rope-scale"), ValueType::Any);
    assert_eq!(type_of("--moe-cache-cpu-share"), ValueType::Float);

    // Schalter mit und ohne Gegenstück
    let negation = |name: &str| match type_of(name) {
        ValueType::Bool { negation } => negation,
        other => panic!("{name}: {other:?}"),
    };
    assert_eq!(negation("--kv-offload").as_deref(), Some("--no-kv-offload"));
    assert_eq!(negation("--repack").as_deref(), Some("--no-repack"));
    assert_eq!(negation("--webui").as_deref(), Some("--no-webui"));
    assert_eq!(negation("--metrics"), None);
    assert_eq!(negation("--no-host"), None);
    assert_eq!(default_of("--metrics"), Some(json!(false)));
    assert_eq!(default_of("--warmup"), Some(json!(true)));
    // eine verneinte Kurzform darf nicht als „an“ gelesen werden
    assert!(s.find_spelling("", "-nkvo").is_none());

    // Auswahl in allen Schreibweisen
    let choices = |name: &str| match type_of(name) {
        ValueType::Enum { choices } => choices,
        other => panic!("{name}: {other:?}"),
    };
    assert_eq!(choices("--flash-attn"), ["on", "off", "auto"]);
    assert_eq!(default_of("--flash-attn"), Some(json!("auto")));
    assert_eq!(choices("--rope-scaling"), ["none", "linear", "yarn"]);
    assert_eq!(choices("--cpu-strict"), ["0", "1"]);
    let types = choices("--cache-type-k");
    assert_eq!(types.len(), 10);
    assert_eq!((types[0].as_str(), types[9].as_str()), ("f32", "q5_1"));
    assert_eq!(default_of("--cache-type-k"), Some(json!("f16")));
    assert_eq!(choices("--numa"), ["distribute", "isolate", "numactl"]);
    // die Vorgabe fehlt in der Aufzählung: kein abgeschlossener Satz von Werten
    assert_eq!(type_of("--reasoning-format"), ValueType::String);

    // Listen mit Komma bleiben Text, zwei Argumente eine Liste
    assert_eq!(type_of("--fit-target"), ValueType::String);
    assert_eq!(type_of("--alias"), ValueType::String);
    assert_eq!(
        type_of("--control-vector-layer-range"),
        ValueType::StringList
    );
    // „unused“ und „none“ sind keine Werte
    assert_eq!(default_of("--model-url"), None);
    assert_eq!(default_of("--api-key"), None);
}

/// RES-005: Eine fremde oder leere Ausgabe ist ein Fehler, kein Absturz.
#[test]
fn eng_031_ak1_unbrauchbare_ausgabe() {
    for text in [
        "",
        "usage: foo\n",
        "-----\n",
        "ä",
        "-",
        "--",
        "-ä,",
        "---- x",
    ] {
        let _ = parse_llama_help(text);
    }
    assert!(parse_llama_help("usage: foo [-h]\n").is_err());
}

/// ENG-031/AK1, ENG-006/AK1: Die Version steht auf der Fehlerausgabe; bei einem Image gilt
/// seine Marke. Andere Programme werden abgelehnt, auch die übrigen von llama.cpp.
#[test]
fn eng_031_ak1_erkennen() {
    let a = LlamaCppAdapter;
    let local = a.detect_in(&fake(true, VERSION, HELP)).unwrap();
    assert_eq!(local.version, "1.2.0-dev");
    let image = a.detect_in(&fake(false, VERSION, HELP)).unwrap();
    assert_eq!(image.version, "1.2.0");
    let other = a.detect_in(&fake(true, "version: 3\n", HELP));
    assert!(matches!(other, Err(DetectError::NotThisEngine { .. })));

    let env = BTreeMap::new();
    let same = a.read_schema_in(&fake(false, VERSION, HELP), &env).unwrap();
    assert_eq!(same, schema());
    let cli = HELP.replace("--port PORT ", "--part PART ");
    let e = a
        .read_schema_in(&fake(true, VERSION, &cli), &env)
        .unwrap_err()
        .to_string();
    assert!(e.contains("llama-server"), "{e}");
}

/// FLAG-012: Jeder Name der Zuordnungsdatei steht im Schema; was sie nicht nennt, bleibt
/// sichtbar.
#[test]
fn eng_031_ak1_zuordnung() {
    let s = schema();
    let overlay = Overlay::from_toml(LlamaCppAdapter.default_overlay().unwrap()).unwrap();
    let grouping = group(&s, Some(&overlay));
    let in_groups: usize = grouping.groups.iter().map(|g| g.params.len()).sum();
    assert_eq!(in_groups, s.param_count());
    let open = grouping.groups.iter().find(|g| g.id == UNCATEGORIZED_ID);
    assert!(open.is_some_and(|g| g.params.len() < in_groups));
    let text = LlamaCppAdapter.default_overlay().unwrap();
    for line in text.lines().filter(|l| l.starts_with("\"--")) {
        let name = line.split('"').nth(1).unwrap();
        assert!(s.find("", name).is_some(), "{name} gibt es nicht");
    }
}

fn hints(values: &[(&str, Value)]) -> Vec<String> {
    let mut s = LaunchSettings::default();
    for (name, value) in values {
        s.set(ParamPath::top(*name), value.clone());
    }
    LlamaCppAdapter.start_hints(&s)
}

/// ENG-031/AK3: Ein Hinweis nennt die Einstellung, mit der ein Teil auf der CPU rechnen kann;
/// mit „all“ gibt es keinen.
#[test]
fn eng_031_ak3_hinweis_bei_teilweiser_auslagerung() {
    let all = ("--n-gpu-layers", json!("all"));
    assert!(hints(std::slice::from_ref(&all)).is_empty());
    for (values, wanted) in [
        (vec![], "nicht auf „all“"),
        (vec![("--n-gpu-layers", json!("auto"))], "nicht auf „all“"),
        (vec![("--n-gpu-layers", json!(20))], "--n-gpu-layers 20"),
        (vec![("--n-gpu-layers", json!("20"))], "--n-gpu-layers 20"),
        (vec![("--n-gpu-layers", json!(0))], "ganze Modell"),
        (vec![all.clone(), ("--cpu-moe", json!(true))], "--cpu-moe"),
        (vec![all.clone(), ("--n-cpu-moe", json!(4))], "--n-cpu-moe"),
        (
            vec![all.clone(), ("--n-cpu-ffn", json!("4"))],
            "--n-cpu-ffn",
        ),
        (
            vec![all.clone(), ("--kv-offload", json!(false))],
            "--no-kv-offload",
        ),
        (
            vec![all.clone(), ("--device", json!("none"))],
            "ganze Modell",
        ),
    ] {
        let h = hints(&values);
        assert_eq!(h.len(), 1, "{values:?}: {h:?}");
        assert!(h[0].contains(wanted), "{values:?}: {h:?}");
    }
    assert!(hints(&[all, ("--n-cpu-moe", json!(0)), ("--cpu-moe", json!(false))]).is_empty());
}

/// ENG-031/AK4: Das Format ist dasselbe wie unter den verbreiteten Modelldateien, damit der
/// Katalog jedes Modell einmal zählt.
#[test]
fn eng_031_ak4_format_aus_der_datendatei() {
    let formats = LlamaCppAdapter.model_formats();
    let known = known_files().iter().find(|k| k.id == "gguf").unwrap();
    assert_eq!(formats, [known.model_format()]);
}

/// ENG-031/AK5: Zu einer Teildatei gehören die vorhandenen Teile im selben Ordner.
#[test]
fn eng_031_ak5_vorhandene_teile() {
    let dir = std::env::temp_dir().join(format!("infvr-teile-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for n in [
        "a-00001-of-00003.gguf",
        "a-00003-of-00003.gguf",
        "b-00002-of-00003.gguf",
        "klein.gguf",
    ] {
        std::fs::write(dir.join(n), b"").unwrap();
    }
    let parts: BTreeSet<String> = existing_parts(&dir.join("a-00001-of-00003.gguf"))
        .into_iter()
        .map(|p| p.rsplit('/').next().unwrap().to_string())
        .collect();
    assert_eq!(
        parts.iter().map(String::as_str).collect::<Vec<_>>(),
        ["a-00001-of-00003.gguf", "a-00003-of-00003.gguf"]
    );
    assert!(existing_parts(&dir.join("klein.gguf")).is_empty());
    std::fs::remove_dir_all(&dir).unwrap();
}
