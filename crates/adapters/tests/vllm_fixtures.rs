//! Schema, Hilfeausgabe und Zuordnungsdatei gegen festgehaltene Daten einer echten
//! vLLM-Installation (0.34.0, erhoben in Stufe 2). Läuft ohne vLLM.
// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use infvr_adapters::engines::{EngineAdapter, VllmAdapter};
use infvr_core::help_parser::parse_argparse_help;
use infvr_core::overlay::{Overlay, UNCATEGORIZED_ID, group};
use infvr_core::schema::{ParamSchema, SchemaSource, ValueType};
use serde_json::json;

const SCHEMA: &str = include_str!("fixtures/vllm-0.34.0-schema.json");
const HELP: &str = include_str!("fixtures/vllm-0.34.0-help-all.txt");

fn schema() -> ParamSchema {
    ParamSchema::from_json(SCHEMA, SchemaSource::Introspection).unwrap()
}

/// ENG-003/AK3 an echten Daten: Name, Aliasse, Typ, Standard, Beschreibung je Flag.
#[test]
fn eng_003_ak3_echtes_vllm_schema() {
    let s = schema();
    assert_eq!(s.param_count(), 327);
    let port = s.find("", "--port").unwrap();
    assert_eq!(port.value_type, ValueType::Integer);
    assert_eq!(port.default, Some(json!(8000)));
    assert!(!port.help.is_empty());
    assert_eq!(
        s.find("", "--enable-prefix-caching").unwrap().value_type,
        ValueType::Bool {
            negation: Some("--disable-prefix-caching".into())
        }
    );
    assert!(matches!(
        s.find("", "--dtype").unwrap().value_type,
        ValueType::Enum { .. }
    ));
    assert_eq!(
        s.find("", "--override-generation-config")
            .unwrap()
            .value_type,
        ValueType::JsonObject
    );
}

/// ENG-003/AK2 an echten Daten: Der Ersatzweg über `--help=all` findet dieselben Flags.
#[test]
fn eng_003_ak2_ersatzweg_mit_echter_hilfe() {
    let full = schema();
    let help = parse_argparse_help(HELP, SchemaSource::HelpOutputFallback).unwrap();
    assert!(help.param_count() >= 320, "{}", help.param_count());
    for p in &help.sections[0].params {
        assert!(
            full.find("", &p.name).is_some(),
            "{} fehlt im Schema",
            p.name
        );
    }
    assert_eq!(
        help.find("", "--enable-prefix-caching").unwrap().value_type,
        ValueType::Bool {
            negation: Some("--disable-prefix-caching".into())
        }
    );
    assert_eq!(
        help.find("", "--dtype").unwrap().value_type,
        full.find("", "--dtype").unwrap().value_type
    );
    assert_eq!(help.find("", "--port").unwrap().default, Some(json!(8000)));
}

/// FLAG-012/AK1, AK4 an echten Daten: Jeder Eintrag der mitgelieferten Zuordnungsdatei
/// kommt im Schema vor; alles andere bleibt unter „Nicht zugeordnet" bedienbar.
#[test]
fn flag_012_ak1_ak4_zuordnung_passt_zu_vllm() {
    let s = schema();
    let overlay = Overlay::from_toml(VllmAdapter.default_overlay().unwrap()).unwrap();
    let grouping = group(&s, Some(&overlay));
    assert!(grouping.warnings.is_empty(), "{:?}", grouping.warnings);
    let total: usize = grouping.groups.iter().map(|g| g.params.len()).sum();
    assert_eq!(total, s.param_count());
    assert_eq!(grouping.groups[0].title, "Wesentliches");
    assert_eq!(grouping.groups[0].params[0].name, "--host");
    assert_eq!(grouping.groups.last().unwrap().id, UNCATEGORIZED_ID);
}
