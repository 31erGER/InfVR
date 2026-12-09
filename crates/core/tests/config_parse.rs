//! Text der Konfigurationsdatei bearbeiten und zurück in die Einstellungen übernehmen
//! (FLAG-010/AK5).

// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use infvr_core::config_file::{build_config_yaml, parse_config_yaml};
use infvr_core::schema::{ParamDef, ParamSchema, SchemaSource, SectionDef, ValueType};
use infvr_core::secrets::{
    mask_placeholder, resolve_secrets, restore_secret_refs, route_secrets_via_env, secret_value,
};
use infvr_core::settings::{LaunchSettings, ParamPath};
use proptest::prelude::*;
use serde_json::json;

fn schema() -> ParamSchema {
    ParamSchema {
        source: SchemaSource::HelpOutput,
        sections: vec![
            SectionDef {
                key: String::new(),
                repeatable: false,
                params: vec![
                    ParamDef::new("cards", ValueType::Any),
                    ParamDef::new("defaults", ValueType::JsonObject),
                ],
            },
            SectionDef {
                key: "server".into(),
                repeatable: false,
                params: vec![
                    ParamDef::new("host", ValueType::String),
                    ParamDef::new("port", ValueType::Integer),
                    ParamDef::new("api-key", ValueType::String),
                    ParamDef::new("api-key-env", ValueType::String),
                    ParamDef::new("no-cors", ValueType::Bool { negation: None }),
                    ParamDef::new(
                        "log",
                        ValueType::Enum {
                            choices: vec!["info".into(), "debug".into()],
                        },
                    ),
                ],
            },
            SectionDef {
                key: "models".into(),
                repeatable: true,
                params: vec![
                    ParamDef::new("model", ValueType::String),
                    ParamDef::new("temp", ValueType::Float),
                    ParamDef::new("aliases", ValueType::StringList),
                    ParamDef::new("park", ValueType::Any),
                ],
            },
        ],
    }
}

/// FLAG-010/AK1, AK5: Bekannte Schlüssel landen in den Werten – auch in einfacher
/// Schreibweise ohne Anführungszeichen, mit Kommentaren und Leerzeilen.
#[test]
fn flag_010_ak1_ak5_bekannte_schluessel() {
    let text = "# von Hand\ncards: all\nserver:\n  host: 0.0.0.0\n  port: 8001\n\n  no-cors: true\n  log: debug\nmodels:\n  m:\n    model: '/m/x y.rad'\n    temp: 0.5\n    aliases: [\"a\", \"b\"]\n    park: {\"vram\": \"none\"}\n  \"n\":\n    park: unload\n";
    let s = parse_config_yaml(text, &schema()).unwrap();
    let mut want = LaunchSettings::default();
    want.set(ParamPath::top("cards"), json!("all"));
    want.set(ParamPath::section("server", "host"), json!("0.0.0.0"));
    want.set(ParamPath::section("server", "port"), json!(8001));
    want.set(ParamPath::section("server", "no-cors"), json!(true));
    want.set(ParamPath::section("server", "log"), json!("debug"));
    want.set(
        ParamPath::instance("models", "m", "model"),
        json!("/m/x y.rad"),
    );
    want.set(ParamPath::instance("models", "m", "temp"), json!(0.5));
    want.set(
        ParamPath::instance("models", "m", "aliases"),
        json!(["a", "b"]),
    );
    want.set(
        ParamPath::instance("models", "m", "park"),
        json!({"vram": "none"}),
    );
    want.set(ParamPath::instance("models", "n", "park"), json!("unload"));
    assert_eq!(s, want);
}

/// FLAG-010/AK3, AK5: Fehler nennen die Zeile; es entsteht kein Teilergebnis.
/// FLAG-010/AK5 anstelle von AK2: Unbekannte Schlüssel werden mit ihrer Zeile abgewiesen.
#[test]
fn flag_010_ak3_ak5_fehler_mit_zeile() {
    for (text, line, part) in [
        ("server:\n  prot: 1\n", 2, "server.prot"),
        ("nope: 1\n", 1, "nope"),
        ("server:\n  port: acht\n", 2, "Ganzzahl"),
        ("server:\n  no-cors: ja\n", 2, "Wahrheitswert"),
        ("server:\n  log: laut\n", 2, "info, debug"),
        ("models:\n  model: \"/x\"\n", 2, "models"),
        ("server:\n  m:\n    port: 1\n", 2, "server"),
        ("models:\n  m:\n    park: {vram: none}\n", 3, "JSON"),
        ("server:\n\tport: 1\n", 2, "Tabulator"),
        ("server:\n   port: 1\n", 2, "Einzug"),
        ("server:\n  - port\n", 2, "Schlüssel"),
        ("cards: \"offen\n", 1, "Anführungszeichen"),
    ] {
        let err = parse_config_yaml(text, &schema()).unwrap_err();
        assert_eq!(err.line, line, "{text:?}: {err}");
        let msg = err.to_string();
        assert!(msg.starts_with(&format!("Zeile {line}:")), "{msg}");
        assert!(msg.contains(part), "{text:?}: {msg}");
    }
}

/// FLAG-010/AK4, AK5 mit geheimen Werten: Der Text zeigt nur Platzhalter oder den Namen der
/// Umgebungsvariablen (ENG-012/AK4); eingelesen werden daraus wieder die Verweise.
#[test]
fn flag_010_ak5_geheime_verweise_bleiben() {
    let mut s = LaunchSettings::default();
    s.set(
        ParamPath::section("server", "api-key"),
        secret_value("radiance-key"),
    );
    s.set(
        ParamPath::section("server", "host"),
        secret_value("adresse"),
    );
    s.set(ParamPath::section("server", "port"), json!(8000));
    let routes = vec![(
        ParamPath::section("server", "api-key"),
        ParamPath::section("server", "api-key-env"),
    )];
    let routed = route_secrets_via_env(&s, &routes);
    let masked = resolve_secrets(&routed, &|n: &str| Some(mask_placeholder(n))).unwrap();
    let yaml = build_config_yaml(&masked, &schema()).unwrap();
    assert!(yaml.contains("INFVR_SECRET_RADIANCE_KEY"), "{yaml}");

    let mut back = parse_config_yaml(&yaml.replace("8000", "8001"), &schema()).unwrap();
    restore_secret_refs(&mut back, &s, &routes);
    let mut want = s.clone();
    want.set(ParamPath::section("server", "port"), json!(8001));
    assert_eq!(back.values, want.values);

    // von Hand geändert: dann gilt der neue Text
    let mut changed = parse_config_yaml(
        &yaml.replace("INFVR_SECRET_RADIANCE_KEY", "EIGENE_VARIABLE"),
        &schema(),
    )
    .unwrap();
    restore_secret_refs(&mut changed, &s, &routes);
    assert_eq!(
        changed.values[&ParamPath::section("server", "api-key-env")],
        json!("EIGENE_VARIABLE")
    );
    assert!(
        !changed
            .values
            .contains_key(&ParamPath::section("server", "api-key"))
    );
}

fn text() -> impl Strategy<Value = String> {
    proptest::string::string_regex("[a-zA-Z0-9 _./:#'\"$`\\\\{}\\[\\],äöü€-]{0,12}").unwrap()
}

fn instance() -> impl Strategy<Value = String> {
    prop_oneof![
        "[a-z][a-z0-9-]{0,6}".prop_map(String::from),
        Just("n".to_string()),
        Just("true".to_string()),
        Just("mit Leerzeichen".to_string()),
    ]
}

fn arb_settings() -> impl Strategy<Value = LaunchSettings> {
    (
        proptest::option::of(prop_oneof![
            text().prop_map(|t| json!(t)),
            proptest::collection::vec(0u8..8, 1..3).prop_map(|v| json!(v)),
        ]),
        proptest::option::of(text()),
        proptest::option::of(any::<i32>()),
        proptest::option::of(any::<bool>()),
        proptest::collection::btree_map(
            instance(),
            (
                proptest::option::of(text()),
                proptest::option::of(-1.0e6f64..1.0e6),
                proptest::option::of(proptest::collection::vec(text(), 1..3)),
            ),
            0..3,
        ),
    )
        .prop_map(|(cards, host, port, cors, models)| {
            let mut s = LaunchSettings::default();
            if let Some(v) = cards {
                s.set(ParamPath::top("cards"), v);
            }
            if let Some(v) = host {
                s.set(ParamPath::section("server", "host"), json!(v));
            }
            if let Some(v) = port {
                s.set(ParamPath::section("server", "port"), json!(v));
            }
            if let Some(v) = cors {
                s.set(ParamPath::section("server", "no-cors"), json!(v));
            }
            for (name, (model, temp, aliases)) in models {
                if let Some(v) = model {
                    s.set(ParamPath::instance("models", &name, "model"), json!(v));
                }
                if let Some(v) = temp {
                    s.set(ParamPath::instance("models", &name, "temp"), json!(v));
                }
                if let Some(v) = aliases {
                    s.set(ParamPath::instance("models", &name, "aliases"), json!(v));
                }
            }
            s
        })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    /// FLAG-010/AK4, AK5: Die aus gültigen Einstellungen erzeugte Datei ergibt, wieder
    /// eingelesen, dieselben Werte.
    #[test]
    fn flag_010_ak4_ak5_rundreise(s in arb_settings()) {
        let yaml = build_config_yaml(&s, &schema()).unwrap();
        let back = parse_config_yaml(&yaml, &schema()).unwrap();
        prop_assert_eq!(back.values, s.values, "{}", yaml);
    }

    /// RES-005/AK2 (Konfigurationsdatei): Beliebige Eingaben führen nie zu einem Absturz.
    #[test]
    fn res_005_ak2_beliebiger_dateitext(text in "\\PC{0,120}") {
        let _ = parse_config_yaml(&text, &schema());
    }
}
