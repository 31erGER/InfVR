//! Parameterübergabe per Konfigurationsdatei in der Kernlogik (ENG-012, ENG-013/AK4).

// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use infvr_core::config_file::{ConfigFileLayout, build_config_command, build_config_yaml};
use infvr_core::schema::{ParamDef, ParamSchema, SchemaSource, SectionDef, ValueType};
use infvr_core::secrets::{resolve_secrets, route_secrets_via_env, secret_value};
use infvr_core::settings::{LaunchSettings, ParamPath};
use serde_json::json;

fn schema() -> ParamSchema {
    ParamSchema {
        source: SchemaSource::HelpOutput,
        sections: vec![
            SectionDef {
                key: String::new(),
                repeatable: false,
                params: vec![ParamDef::new("log-level", ValueType::String)],
            },
            SectionDef {
                key: "server".into(),
                repeatable: false,
                params: vec![
                    ParamDef::new("host", ValueType::String),
                    ParamDef::new("port", ValueType::Integer),
                    ParamDef::new("api-key-env", ValueType::String),
                ],
            },
            SectionDef {
                key: "models".into(),
                repeatable: true,
                params: vec![
                    ParamDef::new("path", ValueType::String),
                    ParamDef::new("max-model-len", ValueType::Integer),
                    ParamDef::new("enable-thinking", ValueType::Bool { negation: None }),
                    ParamDef::new("stop", ValueType::StringList),
                    ParamDef::new("extra", ValueType::JsonObject),
                ],
            },
        ],
    }
}

fn settings() -> LaunchSettings {
    let mut s = LaunchSettings::default();
    s.set(ParamPath::section("server", "port"), json!(8000));
    s.set(ParamPath::section("server", "host"), json!("0.0.0.0"));
    s.set(
        ParamPath::instance("models", "qwen", "path"),
        json!("/m/q \"x\""),
    );
    s.set(
        ParamPath::instance("models", "qwen", "max-model-len"),
        json!(32768),
    );
    s.set(
        ParamPath::instance("models", "qwen", "enable-thinking"),
        json!(false),
    );
    s.set(
        ParamPath::instance("models", "llama", "path"),
        json!("/m/l"),
    );
    s.set(
        ParamPath::instance("models", "llama", "stop"),
        json!(["</s>", "x"]),
    );
    s.set(
        ParamPath::instance("models", "llama", "extra"),
        json!({"b": 1, "a": [true]}),
    );
    s.set(ParamPath::top("log-level"), json!("info"));
    s
}

/// ENG-012/AK1 (Kernlogik): Die Datei enthält genau die gesetzten Parameter in der
/// Gliederung der Engine; der Startbefehl verweist auf sie.
/// ENG-013/AK2 (Kernlogik): alle Exemplare eines wiederholbaren Abschnitts sind enthalten.
#[test]
fn eng_012_ak1_datei_mit_gliederung() {
    let yaml = build_config_yaml(&settings(), &schema()).unwrap();
    assert_eq!(
        yaml,
        concat!(
            "log-level: \"info\"\n",
            "models:\n",
            "  llama:\n",
            "    extra: {\"a\": [true], \"b\": 1}\n",
            "    path: \"/m/l\"\n",
            "    stop: [\"</s>\", \"x\"]\n",
            "  qwen:\n",
            "    enable-thinking: false\n",
            "    max-model-len: 32768\n",
            "    path: \"/m/q \\\"x\\\"\"\n",
            "server:\n",
            "  host: \"0.0.0.0\"\n",
            "  port: 8000\n",
        )
    );

    let layout = ConfigFileLayout {
        launcher: vec!["/opt/radiance/bin/radiance".into()],
        config_flag: "--config".into(),
    };
    let mut s = settings();
    s.raw_extra = vec!["--verbose".into()];
    let cmd = build_config_command(&s, &layout, "/run/infvr/a b.yaml").unwrap();
    assert_eq!(cmd.program, "/opt/radiance/bin/radiance");
    assert_eq!(
        cmd.args,
        vec!["--config", "/run/infvr/a b.yaml", "--verbose"]
    );
    assert_eq!(
        cmd.to_shell_line(),
        "/opt/radiance/bin/radiance --config '/run/infvr/a b.yaml' --verbose"
    );
}

/// ENG-012/AK2: Gleiche Einstellungen ergeben denselben Inhalt.
#[test]
fn eng_012_ak2_deterministisch() {
    let a = build_config_yaml(&settings(), &schema()).unwrap();
    let mut reordered = LaunchSettings::default();
    let mut entries: Vec<_> = settings().values.into_iter().collect();
    entries.reverse();
    for (k, v) in entries {
        reordered.set(k, v);
    }
    assert_eq!(a, build_config_yaml(&reordered, &schema()).unwrap());
}

/// ENG-013/AK4: Die Kernlogik kennt keinen Sonderfall für Modelle – ein beliebig benannter
/// wiederholbarer Abschnitt wird genauso behandelt.
#[test]
fn eng_013_ak4_kein_sonderfall_fuer_modelle() {
    let mut schema = schema();
    schema.sections[2].key = "adapters".into();
    let mut s = LaunchSettings::default();
    s.set(
        ParamPath::instance("adapters", "lora-1", "path"),
        json!("/l"),
    );
    assert_eq!(
        build_config_yaml(&s, &schema).unwrap(),
        "adapters:\n  lora-1:\n    path: \"/l\"\n"
    );
}

#[test]
fn unbekannte_oder_unpassende_parameter_werden_abgewiesen() {
    for (path, value) in [
        (ParamPath::section("server", "nope"), json!(1)),
        (ParamPath::section("server", "port"), json!("x")),
        (ParamPath::instance("server", "a", "port"), json!(1)),
        (ParamPath::section("models", "path"), json!("/x")),
    ] {
        let mut s = LaunchSettings::default();
        s.set(path.clone(), value);
        assert!(build_config_yaml(&s, &schema()).is_err(), "{path}");
    }
}

/// ENG-003/AK3, ENG-012/AK5: Parameter, deren Wert die Engine in mehreren Formen annimmt
/// (Radiance: `cards: all | [N, ...]`, `park: ram|disk|unload | {…}`), haben den Werttyp
/// „beliebig“; jeder JSON-Wert außer `null` wird unverändert in die Datei geschrieben.
#[test]
fn eng_012_ak5_werte_in_mehreren_formen() {
    let schema = ParamSchema {
        source: SchemaSource::HelpOutput,
        sections: vec![
            SectionDef {
                key: String::new(),
                repeatable: false,
                params: vec![ParamDef::new("cards", ValueType::Any)],
            },
            SectionDef {
                key: "models".into(),
                repeatable: true,
                params: vec![ParamDef::new("park", ValueType::Any)],
            },
        ],
    };
    let mut s = LaunchSettings::default();
    s.set(ParamPath::top("cards"), json!("all"));
    s.set(ParamPath::instance("models", "a", "park"), json!("unload"));
    s.set(
        ParamPath::instance("models", "b", "park"),
        json!({"vram": "none", "ram": "allowed"}),
    );
    assert_eq!(
        build_config_yaml(&s, &schema).unwrap(),
        concat!(
            "cards: \"all\"\n",
            "models:\n",
            "  a:\n",
            "    park: \"unload\"\n",
            "  b:\n",
            "    park: {\"ram\": \"allowed\", \"vram\": \"none\"}\n",
        )
    );
    s.set(ParamPath::top("cards"), json!([0, 2]));
    assert!(
        build_config_yaml(&s, &schema)
            .unwrap()
            .starts_with("cards: [0, 2]\n")
    );
    s.set(ParamPath::top("cards"), json!(1.5));
    assert!(build_config_yaml(&s, &schema).is_ok());
    s.set(ParamPath::top("cards"), serde_json::Value::Null);
    assert!(
        build_config_yaml(&s, &schema).is_err(),
        "null ist kein Wert"
    );
}

/// ENG-012/AK4: Erlaubt die Engine für einen geheimen Wert den Verweis auf eine
/// Umgebungsvariable, steht in der Datei nur der Name der Variablen; der Wert erreicht die
/// Engine über die Umgebung. Welcher Schlüssel welchen Verweis hat, sagt der Adapter.
#[test]
fn eng_012_ak4_geheimes_ueber_die_umgebung() {
    let mut s = LaunchSettings::default();
    s.set(ParamPath::section("server", "port"), json!(8000));
    s.set(
        ParamPath::section("server", "host"),
        secret_value("api-schluessel"),
    );
    let routes = vec![(
        ParamPath::section("server", "host"),
        ParamPath::section("server", "api-key-env"),
    )];
    let routed = route_secrets_via_env(&s, &routes);
    assert!(
        !routed
            .values
            .contains_key(&ParamPath::section("server", "host"))
    );
    let var = routed.values[&ParamPath::section("server", "api-key-env")]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(var, "INFVR_SECRET_API_SCHLUESSEL");
    assert_eq!(routed.secret_env[&var], "api-schluessel");

    let lookup = |name: &str| (name == "api-schluessel").then(|| "streng-geheim".to_string());
    let resolved = resolve_secrets(&routed, &lookup).unwrap();
    let yaml = build_config_yaml(&resolved, &schema()).unwrap();
    assert!(!yaml.contains("streng-geheim"), "{yaml}");
    assert!(
        yaml.contains("api-key-env: \"INFVR_SECRET_API_SCHLUESSEL\""),
        "{yaml}"
    );
    assert_eq!(resolved.env[&var], "streng-geheim");

    // ohne Verweis der Engine bleibt der Wert, wie er ist (dann eben im Klartext)
    let plain = route_secrets_via_env(&s, &[]);
    assert_eq!(plain, s);
    // Klartext wird nicht umgeleitet
    let mut t = LaunchSettings::default();
    t.set(ParamPath::section("server", "host"), json!("offen"));
    assert_eq!(route_secrets_via_env(&t, &routes), t);
}
