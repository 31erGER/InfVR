//! Schema aus einer argparse-Hilfeausgabe (ENG-003/AK2, AK3, AK4, AK5).
// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use infvr_core::help_parser::parse_argparse_help;
use infvr_core::schema::{ParamSchema, SchemaSource, ValueType};
use proptest::prelude::*;
use serde_json::json;

const HELP: &str = include_str!("../../mock-engine/src/default_help.txt");
const INTROSPECTED: &str = include_str!("../../mock-engine/src/default_schema.json");

fn parsed() -> ParamSchema {
    parse_argparse_help(HELP, SchemaSource::HelpOutputFallback).unwrap()
}

/// ENG-003/AK2 (Kernlogik): Die Hilfeausgabe ergibt dieselben Flags wie das strukturierte
/// Auslesen; die Quelle ist als Ersatzweg gekennzeichnet.
#[test]
fn eng_003_ak2_hilfeausgabe_ergibt_dieselben_flags() {
    let help = parsed();
    let full = ParamSchema::from_json(INTROSPECTED, SchemaSource::Introspection).unwrap();
    let names = |s: &ParamSchema| {
        let mut v: Vec<String> = s.sections[0]
            .params
            .iter()
            .map(|p| p.name.clone())
            .collect();
        v.sort();
        v
    };
    assert_eq!(names(&help), names(&full));
    assert_eq!(help.source, SchemaSource::HelpOutputFallback);
    assert_eq!(help.sections.len(), 1);
    assert_eq!(help.sections[0].key, "");
}

/// ENG-003/AK3: Name, Aliasse, Werttyp, Standardwert, Beschreibung und „veraltet".
#[test]
fn eng_003_ak3_angaben_je_flag() {
    let s = parsed();
    let p = |n: &str| s.find("", n).unwrap().clone();

    assert_eq!(p("--port").value_type, ValueType::Integer);
    assert_eq!(p("--port").default, Some(json!(8000)));
    assert_eq!(p("--port").help, "Port des Servers.");
    assert_eq!(p("--host").value_type, ValueType::String);
    assert_eq!(p("--host").default, Some(json!("127.0.0.1")));
    assert_eq!(p("--host").help, "Adresse, an die der Server bindet.");
    assert_eq!(p("--mock-memory-fraction").value_type, ValueType::Float);
    assert_eq!(
        p("--mock-cache").value_type,
        ValueType::Bool {
            negation: Some("--no-mock-cache".into())
        }
    );
    assert_eq!(p("--mock-cache").default, None);
    assert_eq!(
        p("--mock-eager").value_type,
        ValueType::Bool { negation: None }
    );
    assert_eq!(p("--mock-eager").default, Some(json!(false)));
    assert_eq!(
        p("--mock-precision").value_type,
        ValueType::Enum {
            choices: vec!["auto".into(), "half".into(), "full".into()]
        }
    );
    assert_eq!(p("--mock-origins").value_type, ValueType::StringList);
    assert_eq!(p("--mock-parallel").aliases, vec!["-mp"]);
    assert!(p("--mock-legacy").deprecated);
    assert!(!p("--port").deprecated);
    assert!(s.find("", "--help").is_none() && s.find("", "-h").is_none());
}

/// ENG-003/AK4: Ein Flag, dessen Typ die Hilfe nicht verrät, wird als Text angeboten.
#[test]
fn eng_003_ak4_unklarer_typ_wird_text() {
    assert_eq!(
        parsed().find("", "--mock-overrides").unwrap().value_type,
        ValueType::String
    );
}

/// ENG-003/AK5: Eine Ausgabe ohne erkennbare Flags ist ungültig und führt zu einem Fehler.
#[test]
fn eng_003_ak5_ungueltige_hilfe_ist_fehler() {
    assert!(parse_argparse_help("", SchemaSource::HelpOutput).is_err());
    assert!(
        parse_argparse_help(
            "Traceback (most recent call last):\n  boom",
            SchemaSource::HelpOutput
        )
        .is_err()
    );
}

proptest! {
    /// RES-005/AK2 (Ergebnis der Schema-Ermittlung): beliebige Hilfetexte führen nie zum
    /// Absturz, und ein Ergebnis ist immer gültig.
    #[test]
    fn res_005_ak2_beliebige_hilfe(text in "(  -{1,2}[a-z-]{0,6}( [A-Z{},.\\[\\]]{0,8})?(, -{1,2}[a-z]{0,4})?( {2,}\\PC{0,20})?\n|\\PC{0,30}\n){0,12}") {
        if let Ok(schema) = parse_argparse_help(&text, SchemaSource::HelpOutput) {
            prop_assert!(schema.validate().is_ok());
        }
    }
}
