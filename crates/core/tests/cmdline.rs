//! Befehl aus Einstellungen bauen und wieder einlesen (FLAG-005, FLAG-008, FLAG-010/AK4).

// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::BTreeMap;

use infvr_core::cmdline::{
    CliLayout, CommandParseError, ModelArg, SegmentKind, build_cli, parse_cli,
};
use infvr_core::schema::{ParamDef, ParamSchema, SchemaSource, SectionDef, ValueType};
use infvr_core::settings::{LaunchSettings, ParamPath};
use infvr_core::shell;
use proptest::prelude::*;
use serde_json::{Value, json};

fn schema() -> ParamSchema {
    ParamSchema {
        source: SchemaSource::Introspection,
        sections: vec![SectionDef {
            key: String::new(),
            repeatable: false,
            params: vec![
                ParamDef::new("--port", ValueType::Integer).with_default(json!(8000)),
                ParamDef::new("--host", ValueType::String),
                ParamDef::new("--gpu-memory-utilization", ValueType::Float)
                    .with_default(json!(0.9)),
                ParamDef::new(
                    "--enable-prefix-caching",
                    ValueType::Bool {
                        negation: Some("--no-enable-prefix-caching".into()),
                    },
                ),
                ParamDef::new("--enforce-eager", ValueType::Bool { negation: None }),
                ParamDef::new(
                    "--dtype",
                    ValueType::Enum {
                        choices: vec!["auto".into(), "half".into(), "bfloat16".into()],
                    },
                ),
                ParamDef::new("--allowed-origins", ValueType::StringList),
                ParamDef::new("--override-generation-config", ValueType::JsonObject),
                ParamDef::new("--tensor-parallel-size", ValueType::Integer).with_aliases(&["-tp"]),
            ],
        }],
    }
}

fn layout() -> CliLayout {
    CliLayout {
        launcher: vec!["/opt/venv/bin/vllm".into(), "serve".into()],
        model: ModelArg::Positional,
        separate_values: false,
    }
}

fn p(name: &str) -> ParamPath {
    ParamPath::top(name)
}

fn settings_with(values: &[(&str, Value)]) -> LaunchSettings {
    let mut s = LaunchSettings {
        model_ref: Some("Qwen/Qwen3-8B".into()),
        ..LaunchSettings::default()
    };
    for (name, value) in values {
        s.set(p(name), value.clone());
    }
    s
}

/// FLAG-005/AK1: Ohne gesetztes Flag besteht der Befehl nur aus Startbefehl und Modell.
#[test]
fn flag_005_ak1_ohne_flags_nur_startbefehl_und_modell() {
    let cmd = build_cli(&settings_with(&[]), &schema(), &layout()).unwrap();
    assert_eq!(cmd.program, "/opt/venv/bin/vllm");
    assert_eq!(cmd.args, vec!["serve", "Qwen/Qwen3-8B"]);
    assert!(cmd.env.is_empty());
}

/// FLAG-005/AK2: Ein gesetztes Flag ist als geändert markiert.
#[test]
fn flag_005_ak2_gesetztes_flag_ist_geaendert() {
    let s = settings_with(&[("--port", json!(9000))]);
    assert!(s.is_changed(&p("--port")));
    assert!(!s.is_changed(&p("--host")));
    assert_eq!(s.changed().collect::<Vec<_>>(), vec![&p("--port")]);
}

/// FLAG-005/AK3: Ein zurückgesetztes Flag erscheint nicht mehr im Befehl.
#[test]
fn flag_005_ak3_zurueckgesetztes_flag_verschwindet() {
    let mut s = settings_with(&[("--port", json!(9000)), ("--dtype", json!("half"))]);
    let before = build_cli(&s, &schema(), &layout()).unwrap();
    assert!(before.args.contains(&"--port".to_string()));
    s.reset(&p("--port"));
    let after = build_cli(&s, &schema(), &layout()).unwrap();
    assert!(!after.args.contains(&"--port".to_string()));
    assert!(after.args.contains(&"--dtype".to_string()));
    assert!(!s.is_changed(&p("--port")));
}

/// FLAG-008/AK1: Freitext-Argumente stehen nach den Flags der Bedienelemente.
#[test]
fn flag_008_ak1_freitext_nach_den_flags() {
    let mut s = settings_with(&[("--port", json!(9000)), ("--enforce-eager", json!(true))]);
    s.raw_extra = vec![
        "--experimental-radiance-opt=2".into(),
        "--foo".into(),
        "bar baz".into(),
    ];
    let cmd = build_cli(&s, &schema(), &layout()).unwrap();
    let n = cmd.args.len();
    assert_eq!(
        &cmd.args[n - 3..],
        &["--experimental-radiance-opt=2", "--foo", "bar baz"]
    );
    let first_raw = cmd
        .args
        .iter()
        .position(|a| a == "--experimental-radiance-opt=2")
        .unwrap();
    let last_flag = cmd
        .args
        .iter()
        .rposition(|a| a == "--port" || a == "--enforce-eager")
        .unwrap();
    assert!(last_flag < first_raw);
}

/// FLAG-008/AK2: Freitext-Argumente sind in der Vorschau von bekannten Flags unterscheidbar
/// (die Oberfläche färbt nach dieser Einteilung).
#[test]
fn flag_008_ak2_freitext_in_vorschau_unterscheidbar() {
    let mut s = settings_with(&[("--port", json!(9000))]);
    s.env.insert("HIP_VISIBLE_DEVICES".into(), "0".into());
    s.raw_extra = vec!["--x=1".into()];
    let cmd = build_cli(&s, &schema(), &layout()).unwrap();
    let kinds: Vec<(SegmentKind, String)> = cmd
        .segments
        .iter()
        .map(|seg| (seg.kind, seg.text.clone()))
        .collect();
    assert_eq!(
        kinds,
        vec![
            (SegmentKind::Env, "HIP_VISIBLE_DEVICES=0".into()),
            (SegmentKind::Program, "/opt/venv/bin/vllm".into()),
            (SegmentKind::Program, "serve".into()),
            (SegmentKind::Model, "Qwen/Qwen3-8B".into()),
            (SegmentKind::Flag, "--port".into()),
            (SegmentKind::Value, "9000".into()),
            (SegmentKind::Raw, "--x=1".into()),
        ]
    );
}

/// FLAG-008/AK3: Wiederholt ein Freitext-Argument ein gesetztes Flag, wird das erkannt.
#[test]
fn flag_008_ak3_doppeltes_flag_wird_erkannt() {
    let mut s = settings_with(&[
        ("--port", json!(9000)),
        ("--tensor-parallel-size", json!(2)),
    ]);
    s.raw_extra = vec![
        "--port=1234".into(),
        "-tp".into(),
        "4".into(),
        "--other".into(),
    ];
    let dups = s.raw_duplicates(&schema());
    assert_eq!(dups, vec![p("--port"), p("--tensor-parallel-size")]);
}

/// FLAG-010/AK1, AK2 (Kernlogik): bekannte Flags landen in den Werten, unbekannte verlustfrei
/// in den Freitext-Argumenten.
#[test]
fn flag_010_ak1_ak2_bekannt_und_unbekannt() {
    let line = "/opt/venv/bin/vllm serve my-model --enable-prefix-caching --experimental-radiance-opt=2 -tp 2";
    let s = parse_cli(line, &schema(), &layout()).unwrap();
    assert_eq!(s.model_ref.as_deref(), Some("my-model"));
    assert_eq!(s.get(&p("--enable-prefix-caching")), Some(&json!(true)));
    assert_eq!(s.get(&p("--tensor-parallel-size")), Some(&json!(2)));
    assert_eq!(s.raw_extra, vec!["--experimental-radiance-opt=2"]);
}

/// FLAG-010/AK3 (Kernlogik): Eine ungültige Zeile liefert einen Fehler mit Position.
#[test]
fn flag_010_ak3_fehler_mit_position() {
    let line = "vllm serve m --host 'offen";
    let err = shell::split(line).unwrap_err();
    assert_eq!(err.position, 20);
    let err = parse_cli(line, &schema(), &layout()).unwrap_err();
    assert!(matches!(err, CommandParseError::Shell(_)));
    assert!(
        err.to_string().contains("21"),
        "Meldung nennt die Spalte: {err}"
    );
}

#[test]
fn shell_quote_posix() {
    assert_eq!(shell::quote("abc"), "abc");
    assert_eq!(shell::quote(""), "''");
    assert_eq!(shell::quote("a b"), "'a b'");
    assert_eq!(shell::quote("it's"), "'it'\\''s'");
    assert_eq!(shell::quote("$HOME"), "'$HOME'");
    assert_eq!(shell::quote("--x=1,2"), "--x=1,2");
    assert_eq!(
        shell::split(r#"a "b c" 'd e' f\ g "h\"i" '' x"y"z"#).unwrap(),
        vec!["a", "b c", "d e", "f g", "h\"i", "", "xyz"]
    );
}

#[test]
fn shell_split_weist_erweiterungen_ab() {
    for (line, pos) in [
        ("a $HOME", 2),
        ("a `b`", 2),
        ("a | b", 2),
        ("a; b", 1),
        ("a \"x$y\"", 4),
    ] {
        let err = shell::split(line).unwrap_err();
        assert_eq!(err.position, pos, "{line}");
    }
}

// --- FLAG-010/AK4: Rundreise mit generierten Einstellungen ---------------------------------

fn text() -> impl Strategy<Value = String> {
    // Beliebige Zeichen inklusive Leerzeichen, Anführungszeichen, $ und Unicode.
    proptest::string::string_regex("[a-zA-Z0-9 _./:'\"$`\\\\äöü€-]{1,12}").unwrap()
}

fn non_dash_text() -> impl Strategy<Value = String> {
    text().prop_filter("darf nicht mit - beginnen", |s| !s.starts_with('-'))
}

fn arb_settings() -> impl Strategy<Value = LaunchSettings> {
    (
        proptest::option::of(non_dash_text()),
        proptest::option::of(any::<i32>()),
        proptest::option::of(text()),
        proptest::option::of(-1.0e6f64..1.0e6),
        proptest::option::of(any::<bool>()),
        proptest::option::of(Just(true)),
        proptest::option::of(prop_oneof![Just("auto"), Just("half"), Just("bfloat16")]),
        proptest::option::of(proptest::collection::vec(non_dash_text(), 1..4)),
        proptest::option::of(proptest::collection::btree_map(
            "[a-z]{1,5}",
            any::<i16>(),
            0..3,
        )),
        proptest::collection::btree_map("[A-Z_][A-Z0-9_]{0,6}", text(), 0..3),
        proptest::collection::vec(
            prop_oneof![
                "--raw-[a-z]{1,6}".prop_map(String::from),
                "--raw-[a-z]{1,4}=[a-z0-9 ]{0,5}".prop_map(String::from),
            ],
            0..3,
        ),
    )
        .prop_map(
            |(model, port, host, gmu, prefix, eager, dtype, origins, generation, env, raw)| {
                let mut s = LaunchSettings {
                    model_ref: model,
                    env,
                    raw_extra: raw,
                    ..LaunchSettings::default()
                };
                if let Some(v) = port {
                    s.set(p("--port"), json!(v));
                }
                if let Some(v) = host {
                    s.set(p("--host"), json!(v));
                }
                if let Some(v) = gmu {
                    s.set(p("--gpu-memory-utilization"), json!(v));
                }
                if let Some(v) = prefix {
                    s.set(p("--enable-prefix-caching"), json!(v));
                }
                if let Some(v) = eager {
                    s.set(p("--enforce-eager"), json!(v));
                }
                if let Some(v) = dtype {
                    s.set(p("--dtype"), json!(v));
                }
                if let Some(v) = origins {
                    s.set(p("--allowed-origins"), json!(v));
                }
                if let Some(v) = generation {
                    s.set(p("--override-generation-config"), json!(v));
                }
                s
            },
        )
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    /// FLAG-010/AK4: Der aus gültigen Einstellungen erzeugte Befehl ergibt, wieder
    /// eingelesen, dieselben Einstellungen.
    /// FLAG-006/AK2 (Kernlogik): gleiche Einstellungen ergeben dieselbe Zeichenkette.
    #[test]
    fn flag_010_ak4_rundreise(s in arb_settings()) {
        let schema = schema();
        let layout = layout();
        let cmd = build_cli(&s, &schema, &layout).unwrap();
        let line = cmd.to_shell_line();
        prop_assert_eq!(&line, &build_cli(&s.clone(), &schema, &layout).unwrap().to_shell_line());
        let back = parse_cli(&line, &schema, &layout).unwrap();
        prop_assert_eq!(back, s);
    }

    /// RES-005/AK2 (Befehlszeile): Beliebige Eingaben führen nie zu einem Absturz.
    #[test]
    fn res_005_ak2_beliebige_befehlszeile(line in "\\PC{0,80}") {
        let _ = parse_cli(&line, &schema(), &layout());
    }
}

#[test]
fn env_wird_vorangestellt_und_maskiert_gequotet() {
    let mut s = settings_with(&[]);
    s.env = BTreeMap::from([("A".into(), "x y".into()), ("B".into(), "1".into())]);
    let cmd = build_cli(&s, &schema(), &layout()).unwrap();
    assert_eq!(
        cmd.to_shell_line(),
        "A='x y' B=1 /opt/venv/bin/vllm serve Qwen/Qwen3-8B"
    );
}

#[test]
fn werte_mit_bindestrich_werden_mit_gleichheitszeichen_uebergeben() {
    let s = settings_with(&[("--host", json!("-weird")), ("--port", json!(-1))]);
    let cmd = build_cli(&s, &schema(), &layout()).unwrap();
    assert!(cmd.args.contains(&"--host=-weird".to_string()));
    assert!(cmd.args.contains(&"--port=-1".to_string()));
}

#[test]
fn unpassende_werte_werden_abgewiesen() {
    for (name, value) in [
        ("--port", json!("abc")),
        ("--dtype", json!("float7")),
        ("--enforce-eager", json!(false)),
        ("--allowed-origins", json!([])),
        ("--override-generation-config", json!(1)),
        ("--unbekannt", json!(1)),
    ] {
        let s = settings_with(&[(name, value)]);
        assert!(build_cli(&s, &schema(), &layout()).is_err(), "{name}");
    }
}

/// ENG-003/AK3, FLAG-002/AK1: Der JSON-Typ nimmt Objekte und Listen (vLLM 0.34 liest z. B.
/// `--allowed-origins` mit `json.loads` als Liste).
#[test]
fn json_typ_nimmt_objekte_und_listen() {
    let s = settings_with(&[("--override-generation-config", json!(["a", "b"]))]);
    let cmd = build_cli(&s, &schema(), &layout()).unwrap();
    assert!(cmd.args.contains(&r#"["a","b"]"#.to_string()));
    let back = parse_cli(&cmd.to_shell_line(), &schema(), &layout()).unwrap();
    assert_eq!(
        back.get(&p("--override-generation-config")),
        Some(&json!(["a", "b"]))
    );
}

/// Aufrufform von `llama-server`: Modell über ein Flag, Werte nie mit `=` angehängt.
fn separate() -> CliLayout {
    CliLayout {
        launcher: vec!["/opt/llama-server".into()],
        model: ModelArg::Flag("--model".into()),
        separate_values: true,
    }
}

/// ENG-031/AK6: Negative Werte stehen als eigenes Argument, wo die Engine `--flag=wert`
/// ablehnt; beim Einlesen gelten beide Formen.
#[test]
fn eng_031_ak6_negative_werte_getrennt() {
    let mut s = LaunchSettings {
        model_ref: Some("/m/a.gguf".into()),
        ..LaunchSettings::default()
    };
    s.set(p("--port"), json!(-1));
    s.set(p("--host"), json!("-5"));
    s.set(p("--gpu-memory-utilization"), json!(-0.5));
    let cmd = build_cli(&s, &schema(), &separate()).unwrap();
    assert_eq!(
        cmd.args,
        [
            "--model",
            "/m/a.gguf",
            "--gpu-memory-utilization",
            "-0.5",
            "--host",
            "-5",
            "--port",
            "-1"
        ]
    );
    assert_eq!(
        parse_cli(&cmd.to_shell_line(), &schema(), &separate()).unwrap(),
        s
    );
    let attached = parse_cli(
        "/opt/llama-server --model /m/a.gguf --port=-1",
        &schema(),
        &separate(),
    )
    .unwrap();
    assert_eq!(attached.get(&p("--port")), Some(&json!(-1)));
    // ein folgendes Flag ist kein Wert
    assert!(matches!(
        parse_cli("/opt/llama-server --host --port 1", &schema(), &separate()),
        Err(CommandParseError::MissingValue { .. })
    ));
    // die übrigen Engines bleiben bei der angehängten Form
    let vllm = build_cli(
        &settings_with(&[("--port", json!(-1))]),
        &schema(),
        &layout(),
    )
    .unwrap();
    assert!(vllm.args.contains(&"--port=-1".to_string()));
}
