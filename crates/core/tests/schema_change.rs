//! Schema-Vergleich nach Engine-Update (ENG-007/AK4, AK5) und Prüfung von Presets gegen das
//! aktuelle Schema (FLAG-009, ENG-007/AK6, ENG-002/AK2).
// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use infvr_core::cmdline::{CliLayout, ModelArg, build_cli};
use infvr_core::migration::{Deviation, DeviationKind, Resolution, check_settings, resolve};
use infvr_core::schema::{ParamDef, ParamSchema, SchemaSource, SectionDef, ValueType};
use infvr_core::schema_diff::diff;
use infvr_core::settings::{LaunchSettings, ParamPath};
use serde_json::json;

fn cli_schema(params: Vec<ParamDef>) -> ParamSchema {
    ParamSchema {
        source: SchemaSource::Introspection,
        sections: vec![SectionDef {
            key: String::new(),
            repeatable: false,
            params,
        }],
    }
}

fn old_schema() -> ParamSchema {
    cli_schema(vec![
        ParamDef::new("--port", ValueType::Integer).with_default(json!(8000)),
        ParamDef::new("--old-flag", ValueType::String),
        ParamDef::new("--swap-space", ValueType::Integer).with_help("Swap in GiB."),
        ParamDef::new("--mode", ValueType::String),
        ParamDef::new("--max-len", ValueType::Integer),
        ParamDef::new(
            "--eager",
            ValueType::Bool {
                negation: Some("--no-eager".into()),
            },
        ),
    ])
}

fn new_schema() -> ParamSchema {
    cli_schema(vec![
        ParamDef::new("--port", ValueType::Integer).with_default(json!(8001)),
        ParamDef::new("--swap-space", ValueType::Integer).with_help("Swap in GiB (veraltet)."),
        ParamDef::new(
            "--mode",
            ValueType::Enum {
                choices: vec!["fast".into(), "safe".into()],
            },
        ),
        ParamDef::new("--max-model-len", ValueType::Integer).with_aliases(&["--max-len"]),
        ParamDef::new(
            "--eager",
            ValueType::Bool {
                negation: Some("--no-eager".into()),
            },
        ),
        ParamDef::new("--brand-new", ValueType::Float),
    ])
}

/// ENG-007/AK4: Hinzugekommene, entfallene und in Typ, Standardwert oder Beschreibung
/// geänderte Flags werden ausgewiesen. ENG-007/AK5: Neue Flags sind erkennbar.
#[test]
fn eng_007_ak4_ak5_aenderungen_am_schema() {
    let d = diff(&old_schema(), &new_schema());
    let keys = |v: &Vec<ParamPath>| v.iter().map(ToString::to_string).collect::<Vec<_>>();
    assert_eq!(keys(&d.added), vec!["--max-model-len", "--brand-new"]);
    assert_eq!(keys(&d.removed), vec!["--old-flag", "--max-len"]);
    let changed: Vec<(String, bool, bool, bool)> = d
        .changed
        .iter()
        .map(|c| {
            (
                c.path.to_string(),
                c.type_changed,
                c.default_changed,
                c.help_changed,
            )
        })
        .collect();
    assert_eq!(
        changed,
        vec![
            ("--port".into(), false, true, false),
            ("--swap-space".into(), false, false, true),
            ("--mode".into(), true, false, false),
        ]
    );
    assert!(!d.is_empty());
    assert!(diff(&old_schema(), &old_schema()).is_empty());
}

fn preset() -> LaunchSettings {
    let mut s = LaunchSettings {
        model_ref: Some("m".into()),
        ..LaunchSettings::default()
    };
    s.set(ParamPath::top("--port"), json!(9000));
    s.set(ParamPath::top("--old-flag"), json!("x y"));
    s.set(ParamPath::top("--mode"), json!("turbo"));
    s.set(ParamPath::top("--max-len"), json!(4096));
    s.set(ParamPath::top("--eager"), json!(false));
    s
}

/// FLAG-009/AK1, AK5: entfernte, umbenannte und im Typ geänderte Flags werden erkannt.
#[test]
fn flag_009_ak1_ak5_abweichungen_erkannt() {
    let deviations = check_settings(&preset(), &new_schema());
    assert_eq!(
        deviations,
        vec![
            Deviation {
                path: ParamPath::top("--max-len"),
                kind: DeviationKind::Renamed {
                    to: ParamPath::top("--max-model-len")
                },
            },
            Deviation {
                path: ParamPath::top("--mode"),
                kind: DeviationKind::InvalidValue {
                    reason: "einer von fast, safe".into()
                },
            },
            Deviation {
                path: ParamPath::top("--old-flag"),
                kind: DeviationKind::Removed,
            },
        ]
    );
    assert!(check_settings(&preset(), &old_schema()).is_empty());
}

/// FLAG-009/AK2: Je Flag „Entfernen" und „In Freitext-Argumente verschieben"; ein
/// umbenanntes Flag lässt sich zusätzlich übernehmen.
#[test]
fn flag_009_ak2_aufloesung_je_flag() {
    let mut s = preset();
    resolve(&mut s, &ParamPath::top("--old-flag"), Resolution::MoveToRaw).unwrap();
    assert!(!s.is_changed(&ParamPath::top("--old-flag")));
    assert_eq!(s.raw_extra, vec!["--old-flag=x y"]);

    resolve(&mut s, &ParamPath::top("--mode"), Resolution::Remove).unwrap();
    assert!(!s.is_changed(&ParamPath::top("--mode")));

    resolve(
        &mut s,
        &ParamPath::top("--max-len"),
        Resolution::Rename {
            to: ParamPath::top("--max-model-len"),
        },
    )
    .unwrap();
    assert_eq!(
        s.get(&ParamPath::top("--max-model-len")),
        Some(&json!(4096))
    );
    assert!(check_settings(&s, &new_schema()).is_empty());

    let mut flags = LaunchSettings::default();
    flags.set(ParamPath::top("--gone-bool"), json!(true));
    flags.set(ParamPath::top("--gone-list"), json!(["a", "b"]));
    flags.set(ParamPath::top("--gone-obj"), json!({"k": 1}));
    for name in ["--gone-bool", "--gone-list", "--gone-obj"] {
        resolve(&mut flags, &ParamPath::top(name), Resolution::MoveToRaw).unwrap();
    }
    assert_eq!(
        flags.raw_extra,
        vec![
            "--gone-bool",
            "--gone-list",
            "a",
            "b",
            "--gone-obj={\"k\":1}"
        ]
    );
}

/// FLAG-009/AK3, AK4, ENG-007/AK6: Ohne Entscheidung geht nichts verloren, und der Befehl
/// wird nicht stillschweigend verändert – er lässt sich gar nicht erst bauen.
#[test]
fn flag_009_ak3_ak4_nichts_geht_still_verloren() {
    let s = preset();
    let before = s.clone();
    let deviations = check_settings(&s, &new_schema());
    assert!(!deviations.is_empty());
    assert_eq!(s, before, "Prüfen verändert nichts");
    let layout = CliLayout {
        launcher: vec!["vllm".into(), "serve".into()],
        model: ModelArg::Positional,
        separate_values: false,
    };
    assert!(build_cli(&s, &new_schema(), &layout).is_err());
}

/// ENG-002/AK2: Ein entferntes oder im Typ geändertes Flag wird entsprechend angeboten.
#[test]
fn eng_002_ak2_schema_bestimmt_das_angebot() {
    let schema = new_schema();
    assert!(schema.find("", "--old-flag").is_none());
    assert!(matches!(
        schema.find("", "--mode").unwrap().value_type,
        ValueType::Enum { .. }
    ));
}

#[test]
fn konfigurationsdatei_abschnitte_werden_geprueft() {
    let schema = ParamSchema {
        source: SchemaSource::HelpOutput,
        sections: vec![SectionDef {
            key: "models".into(),
            repeatable: true,
            params: vec![ParamDef::new("path", ValueType::String)],
        }],
    };
    let mut s = LaunchSettings::default();
    s.set(ParamPath::instance("models", "a", "path"), json!("/x"));
    s.set(ParamPath::instance("models", "a", "weg"), json!(1));
    s.set(ParamPath::section("models", "path"), json!("/y"));
    let kinds: Vec<_> = check_settings(&s, &schema)
        .into_iter()
        .map(|d| (d.path.to_string(), d.kind))
        .collect();
    assert_eq!(
        kinds,
        vec![
            ("models.path".to_string(), DeviationKind::Removed),
            ("models[a].weg".to_string(), DeviationKind::Removed),
        ]
    );
    let mut s2 = s.clone();
    assert!(
        resolve(
            &mut s2,
            &ParamPath::instance("models", "a", "weg"),
            Resolution::MoveToRaw
        )
        .is_err()
    );
}
