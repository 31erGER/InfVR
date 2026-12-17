//! Fehlertoleranz gegenüber äußeren Eingaben (RES-005) sowie Schema- und Preset-Format.

// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use infvr_core::cmdline::{CliLayout, ModelArg, parse_cli};
use infvr_core::error::{InfvrError, InputSource};
use infvr_core::preset::ServerPreset;
use infvr_core::schema::{ParamSchema, SchemaSource, ValueType};
use infvr_core::settings::ParamPath;
use proptest::prelude::*;
use serde_json::json;

const SCHEMA: &str = r#"{
  "format": 1,
  "sections": [
    {
      "key": "",
      "repeatable": false,
      "params": [
        {"name": "--port", "aliases": ["-p"], "type": "integer", "default": 8000,
         "help": "Port des Servers.", "deprecated": false},
        {"name": "--dtype", "type": "enum", "choices": ["auto", "half"], "default": "auto"},
        {"name": "--enable-x", "type": "bool", "negation": "--no-enable-x"},
        {"name": "--old", "type": "string", "deprecated": true},
        {"name": "--mystery", "type": "quantum_superposition"}
      ]
    },
    {"key": "models", "repeatable": true, "params": [{"name": "path", "type": "string"}]}
  ]
}"#;

/// ENG-003/AK7: Das Schema ist gegliedert; Abschnitte können sich wiederholen.
#[test]
fn schema_aus_json() {
    let schema = ParamSchema::from_json(SCHEMA, SchemaSource::Introspection).unwrap();
    assert_eq!(schema.param_count(), 6);
    let port = schema.find("", "--port").unwrap();
    assert_eq!(port.aliases, vec!["-p"]);
    assert_eq!(port.default, Some(json!(8000)));
    assert_eq!(port.help, "Port des Servers.");
    assert!(schema.find("", "--old").unwrap().deprecated);
    assert!(schema.sections[1].repeatable);
    assert_eq!(
        schema.find("", "--enable-x").unwrap().value_type,
        ValueType::Bool {
            negation: Some("--no-enable-x".into())
        }
    );
}

/// ENG-003/AK4 (Kernlogik): Ein Flag mit unbekanntem Werttyp wird als Text angeboten.
#[test]
fn eng_003_ak4_unbekannter_typ_wird_text() {
    let schema = ParamSchema::from_json(SCHEMA, SchemaSource::Introspection).unwrap();
    assert_eq!(
        schema.find("", "--mystery").unwrap().value_type,
        ValueType::String
    );
}

/// RES-005/AK2 (Ergebnis der Schema-Ermittlung): beschädigte Schemata ergeben einen
/// typisierten Fehler mit Quelle und Ursache.
#[test]
fn res_005_ak2_kaputtes_schema() {
    let cases = [
        "",
        "{",
        "[]",
        r#"{"format": 99, "sections": []}"#,
        r#"{"format": 1}"#,
        r#"{"format": 1, "sections": [{"key": "", "repeatable": false, "params": [{"name": ""}]}]}"#,
        r#"{"format": 1, "sections": [{"key": "", "repeatable": false, "params": [{"name": "--a", "type": "string"}, {"name": "--a", "type": "string"}]}]}"#,
        r#"{"format": 1, "sections": [{"key": "", "repeatable": false, "params": [{"name": "--a b", "type": "string"}]}]}"#,
    ];
    for case in cases {
        let err = ParamSchema::from_json(case, SchemaSource::Introspection)
            .expect_err(&format!("muss abgewiesen werden: {case}"));
        let err = InfvrError::from(err);
        assert_eq!(
            err.input_source(),
            Some(InputSource::SchemaResult),
            "{case}"
        );
        assert!(!err.to_string().is_empty());
    }
}

/// RES-005/AK2 (Befehlszeile): typisierter Fehler mit Quelle und Ursache.
#[test]
fn res_005_ak2_kaputte_befehlszeile() {
    let schema = ParamSchema::from_json(SCHEMA, SchemaSource::Introspection).unwrap();
    let layout = CliLayout {
        launcher: vec!["vllm".into(), "serve".into()],
        model: ModelArg::Positional,
        separate_values: false,
    };
    for line in [
        "vllm serve \"x",
        "vllm serve m --port",
        "vllm serve m --port abc",
        "ganz-anders",
    ] {
        let err = InfvrError::from(parse_cli(line, &schema, &layout).expect_err(line));
        assert_eq!(err.input_source(), Some(InputSource::CommandLine), "{line}");
        assert!(!err.to_string().is_empty());
    }
}

fn sample_preset() -> ServerPreset {
    let mut preset = ServerPreset::new(
        "11111111-2222-3333-4444-555555555555".parse().unwrap(),
        "Qwen3 8B (lang)",
        "66666666-7777-8888-9999-aaaaaaaaaaaa".parse().unwrap(),
    );
    preset.settings.model_ref = Some("Qwen/Qwen3-8B".into());
    preset.settings.set(ParamPath::top("--port"), json!(8001));
    preset
        .settings
        .set(ParamPath::top("--dtype"), json!("half"));
    preset
        .settings
        .set(ParamPath::instance("models", "qwen", "path"), json!("/m/q"));
    preset
        .settings
        .env
        .insert("HIP_VISIBLE_DEVICES".into(), "0".into());
    preset.settings.raw_extra = vec!["--x=1".into()];
    preset.schema_version_snapshot = "0.11.0".into();
    preset.updated_at = "2026-12-04T10:00:00Z".into();
    preset
}

#[test]
fn preset_rundreise_toml() {
    let preset = sample_preset();
    let text = preset.to_toml().unwrap();
    assert!(
        text.contains(
            "
--port = 8001
"
        ),
        "lesbar: {text}"
    );
    assert!(text.contains("\"models[qwen].path\""), "{text}");
    let back = ServerPreset::from_toml(&text).unwrap();
    assert_eq!(back, preset);
    assert_eq!(back.to_toml().unwrap(), text, "stabile Reihenfolge");
}

/// RES-005/AK2 (Preset-Dateien): beschädigte Dateien ergeben einen typisierten Fehler.
#[test]
fn res_005_ak2_kaputte_preset_datei() {
    let good = sample_preset().to_toml().unwrap();
    let cases = [
        String::new(),
        "id = ".into(),
        good.replace("id = \"11111111", "id = \"zz111111"),
        good.replace(
            "
--port = 8001",
            "
\"\" = 8001",
        ),
        good.replace("\"models[qwen].path\"", "\"models[qwen.path\""),
        format!("{good}\n[[unerwartet]]\nx = 1\n"),
    ];
    for case in &cases {
        let err = InfvrError::from(ServerPreset::from_toml(case).expect_err(case));
        assert_eq!(err.input_source(), Some(InputSource::PresetFile), "{case}");
        assert!(!err.to_string().is_empty());
    }
}

proptest! {
    /// RES-005/AK2: beliebige Schema- und Preset-Texte führen nie zum Absturz.
    #[test]
    fn res_005_ak2_beliebige_texte(text in "\\PC{0,200}") {
        let _ = ParamSchema::from_json(&text, SchemaSource::HelpOutput);
        let _ = ServerPreset::from_toml(&text);
    }
}

#[test]
fn param_path_textform() {
    for (text, path) in [
        ("--port", ParamPath::top("--port")),
        ("server.port", ParamPath::section("server", "port")),
        (
            "models[qwen-3].path",
            ParamPath::instance("models", "qwen-3", "path"),
        ),
    ] {
        assert_eq!(path.to_string(), text);
        assert_eq!(text.parse::<ParamPath>().unwrap(), path);
    }
    for bad in ["", "models[x.path", "a.", ".b", "a[].b"] {
        assert!(bad.parse::<ParamPath>().is_err(), "{bad}");
    }
}

/// RES-005/AK1: Jede Fehlerart einer äußeren Eingabe trägt ihre Quelle; Fehler aus
/// GPU-Werten und Terminalausgabe folgen mit Telemetrie (Phase 3) bzw. sind nicht möglich,
/// weil die Ausgabe nur gepuffert und verlustfrei ersetzt wird (siehe output.rs).
#[test]
fn res_005_ak1_quellen_aeusserer_eingaben() {
    use infvr_core::overlay::Overlay;
    let schema_err =
        InfvrError::from(ParamSchema::from_json("{", SchemaSource::Introspection).unwrap_err());
    let preset_err = InfvrError::from(ServerPreset::from_toml("x").unwrap_err());
    let overlay_err = InfvrError::from(Overlay::from_toml("x").unwrap_err());
    let layout = CliLayout {
        launcher: vec!["a".into()],
        model: ModelArg::Positional,
        separate_values: false,
    };
    let schema = ParamSchema::from_json(SCHEMA, SchemaSource::Introspection).unwrap();
    let cmd_err = InfvrError::from(parse_cli("b", &schema, &layout).unwrap_err());
    assert_eq!(schema_err.input_source(), Some(InputSource::SchemaResult));
    assert_eq!(preset_err.input_source(), Some(InputSource::PresetFile));
    assert_eq!(overlay_err.input_source(), Some(InputSource::OverlayFile));
    assert_eq!(cmd_err.input_source(), Some(InputSource::CommandLine));
}
