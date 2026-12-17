//! Geheime Werte: Verweise statt Klartext, Maskieren, Auflösen (FLAG-011, MDL-002).
// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::BTreeMap;

use infvr_core::cmdline::{CliLayout, ModelArg, build_cli};
use infvr_core::preset::ServerPreset;
use infvr_core::schema::{ParamDef, ParamSchema, SchemaSource, SectionDef, ValueType};
use infvr_core::secrets::{
    Masker, mask_placeholder, referenced_secrets, resolve_secrets, secret_ref, secret_value,
    valid_secret_name,
};
use infvr_core::settings::{LaunchSettings, ParamPath};
use serde_json::json;
use uuid::Uuid;

fn schema() -> ParamSchema {
    ParamSchema {
        source: SchemaSource::Introspection,
        sections: vec![SectionDef {
            key: String::new(),
            repeatable: false,
            params: vec![
                ParamDef::new("--api-key", ValueType::String),
                ParamDef::new("--port", ValueType::Integer),
            ],
        }],
    }
}

fn settings() -> LaunchSettings {
    let mut s = LaunchSettings {
        model_ref: Some("m".into()),
        ..LaunchSettings::default()
    };
    s.set(ParamPath::top("--api-key"), secret_value("api_key"));
    s.set(ParamPath::top("--port"), json!(8000));
    s.env.insert("PLAIN".into(), "x".into());
    s.secret_env.insert("HF_TOKEN".into(), "hf_token".into());
    s
}

fn layout() -> CliLayout {
    CliLayout {
        launcher: vec!["vllm".into(), "serve".into()],
        model: ModelArg::Positional,
        separate_values: false,
    }
}

/// FLAG-011/AK3, CMD-005/AK4, MDL-002/AK1: Preset-Dateien enthalten nur Verweise.
#[test]
fn flag_011_ak3_preset_datei_ohne_klartext() {
    let mut p = ServerPreset::new(Uuid::nil(), "p", Uuid::nil());
    p.settings = settings();
    let text = p.to_toml().unwrap();
    assert!(
        text.contains("api_key") && text.contains("hf_token"),
        "{text}"
    );
    assert!(!text.contains("sk-geheim") && !text.contains("hf_echt"));
    assert_eq!(ServerPreset::from_toml(&text).unwrap(), p);
    assert_eq!(
        referenced_secrets(&p.settings)
            .into_iter()
            .collect::<Vec<_>>(),
        vec!["api_key", "hf_token"]
    );
}

/// FLAG-011/AK1: In der Vorschau erscheint ein geheimer Wert maskiert.
#[test]
fn flag_011_ak1_vorschau_maskiert() {
    let masked = resolve_secrets(&settings(), &|name| Some(mask_placeholder(name))).unwrap();
    let line = build_cli(&masked, &schema(), &layout())
        .unwrap()
        .to_shell_line();
    assert!(line.contains("‹geheim:api_key›"), "{line}");
    assert!(line.contains("HF_TOKEN='‹geheim:hf_token›'"), "{line}");
    assert!(
        line.starts_with("HF_TOKEN="),
        "Umgebung vor dem Befehl: {line}"
    );
}

/// MDL-002/AK2: Beim Start enthält die Umgebung das Token; FLAG-011/AK2: nur bei
/// ausdrücklicher Auflösung erscheinen Klartexte.
#[test]
fn mdl_002_ak2_aufloesen_fuer_den_start() {
    let store = BTreeMap::from([
        ("api_key".to_string(), "sk-geheim".to_string()),
        ("hf_token".to_string(), "hf_echt".to_string()),
    ]);
    let real = resolve_secrets(&settings(), &|n| store.get(n).cloned()).unwrap();
    assert_eq!(
        real.get(&ParamPath::top("--api-key")),
        Some(&json!("sk-geheim"))
    );
    assert_eq!(
        real.env.get("HF_TOKEN").map(String::as_str),
        Some("hf_echt")
    );
    assert!(real.secret_env.is_empty());
    let cmd = build_cli(&real, &schema(), &layout()).unwrap();
    assert!(cmd.args.contains(&"sk-geheim".to_string()));

    let err = resolve_secrets(&settings(), &|_| None).unwrap_err();
    assert!(err.to_string().contains("api_key"), "{err}");
}

/// FLAG-011/AK3, TERM-005/AK3: Protokolle maskieren geheime Werte, auch über Stückgrenzen.
#[test]
fn term_005_ak3_protokoll_maskiert() {
    let mut m = Masker::new(vec!["sk-geheim".into(), "hf_echt".into()]);
    let mut out = Vec::new();
    for chunk in [&b"Key: sk-ge"[..], b"heim\nToken hf_", b"echt ok\nRest"] {
        out.extend(m.feed(chunk));
    }
    out.extend(m.finish());
    let text = String::from_utf8(out).unwrap();
    assert_eq!(text, "Key: ‹geheim›\nToken ‹geheim› ok\nRest");
    assert!(Masker::new(vec![]).feed(b"a\n").eq(b"a\n"));
}

#[test]
fn verweise_und_namen() {
    assert_eq!(secret_ref(&secret_value("x")), Some("x"));
    assert_eq!(secret_ref(&json!({"$secret": 1})), None);
    assert_eq!(secret_ref(&json!("x")), None);
    assert!(valid_secret_name("hf_token-2"));
    assert!(!valid_secret_name("Leer zeichen") && !valid_secret_name(""));
}

/// Ein Verweis auf einen geheimen Wert ist keine Abweichung vom Schema (FLAG-009).
#[test]
fn verweis_ist_keine_abweichung() {
    assert!(infvr_core::migration::check_settings(&settings(), &schema()).is_empty());
}
