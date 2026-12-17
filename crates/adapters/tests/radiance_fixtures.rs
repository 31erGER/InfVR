//! Schema aus der Hilfeausgabe von Radiance, an festgehaltenen Daten einer echten
//! Installation (2.7.0, Image `stilldeadcode/radiance:2.7.0`). Läuft ohne Radiance; gegen
//! das echte Programm prüft `tools/test-radiance.sh`.
// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use infvr_adapters::engines::{EngineAdapter, RadianceAdapter, parse_radiance_help};
use infvr_core::config_file::build_config_yaml;
use infvr_core::engine::Delivery;
use infvr_core::prereq::Recipe;
use infvr_core::schema::{ParamSchema, SchemaSource, ValueType};
use infvr_core::settings::{LaunchSettings, ParamPath};
use serde_json::json;

const HELP: &str = include_str!("fixtures/radiance-2.7.0-help.txt");

fn schema() -> ParamSchema {
    parse_radiance_help(HELP).unwrap()
}

fn type_of(s: &ParamSchema, section: &str, name: &str) -> ValueType {
    s.find(section, name)
        .unwrap_or_else(|| panic!("{section}.{name} fehlt"))
        .value_type
        .clone()
}

/// ENG-003/AK1, AK3: Für Radiance ist die Hilfeausgabe der Hauptweg; sie liefert jeden
/// Schlüssel mit Typ und Beschreibung in der Gliederung der Datei.
#[test]
fn eng_003_ak1_ak3_schema_aus_der_hilfeausgabe() {
    let s = schema();
    assert_eq!(s.source, SchemaSource::HelpOutput);
    let keys: Vec<&str> = s.sections.iter().map(|x| x.key.as_str()).collect();
    assert_eq!(
        keys,
        vec!["", "server", "memory", "scheduler", "models", "groups"]
    );
    let count = |key: &str| {
        s.sections
            .iter()
            .find(|x| x.key == key)
            .unwrap()
            .params
            .len()
    };
    // jede Schlüsselzeile der Hilfeausgabe, ohne die abgeschnittene im Abschnitt server
    assert_eq!(count("server"), 20);
    assert_eq!(count("memory"), 7);
    assert_eq!(count("scheduler"), 7);
    assert_eq!(count("models"), 185);
    assert_eq!(count(""), 3, "cards, plugin-options, defaults");
    assert_eq!(count("groups"), 2);

    // Typen
    assert_eq!(type_of(&s, "server", "port"), ValueType::Integer);
    assert_eq!(type_of(&s, "server", "host"), ValueType::String);
    assert_eq!(
        type_of(&s, "server", "log"),
        ValueType::Enum {
            choices: vec!["info".into(), "debug".into(), "trace".into()]
        }
    );
    assert_eq!(
        type_of(&s, "server", "no-cors"),
        ValueType::Bool { negation: None }
    );
    assert_eq!(
        type_of(&s, "server", "debug-accept-reference-kernels"),
        ValueType::Bool { negation: None },
        "Typ und Beschreibung nur durch ein Leerzeichen getrennt"
    );
    assert_eq!(type_of(&s, "models", "temp"), ValueType::Float);
    assert_eq!(type_of(&s, "models", "tp"), ValueType::Integer);
    assert_eq!(type_of(&s, "models", "aliases"), ValueType::StringList);
    assert_eq!(
        type_of(&s, "models", "preload"),
        ValueType::Enum {
            choices: vec!["auto".into(), "true".into(), "false".into()]
        }
    );
    // mehrere Formen: Text oder Liste, Wort oder Objekt
    assert_eq!(type_of(&s, "", "cards"), ValueType::Any);
    assert_eq!(type_of(&s, "models", "cards"), ValueType::Any);
    assert_eq!(type_of(&s, "models", "flex"), ValueType::Any);
    assert_eq!(type_of(&s, "models", "park"), ValueType::Any);
    assert_eq!(type_of(&s, "models", "plugin-options"), ValueType::Any);
    assert_eq!(
        type_of(&s, "models", "chat-template-kwargs"),
        ValueType::Any
    );
    // frei benannte Einträge ohne beschriebene Schlüssel
    assert_eq!(type_of(&s, "", "plugin-options"), ValueType::JsonObject);
    assert_eq!(type_of(&s, "", "defaults"), ValueType::JsonObject);
    // mehrdeutige Kürzel bleiben Text (S: Sekunden oder Text, MODE, DURATION)
    assert_eq!(type_of(&s, "server", "read-timeout"), ValueType::String);
    assert_eq!(type_of(&s, "models", "tp-wire"), ValueType::String);
    assert_eq!(type_of(&s, "scheduler", "load-timeout"), ValueType::String);

    // Beschreibung samt Fortsetzungszeilen, unverändert (FLAG-004/AK1)
    let dir = s.find("server", "download-dir").unwrap();
    assert!(
        dir.help
            .contains("where a repo id is fetched to; default $XDG_CACHE_HOME/radiance/hf"),
        "{}",
        dir.help
    );
    // Die Fortsetzung der abgeschnittenen Zeile gehört nicht zum Schlüssel davor.
    let allow = s.find("server", "allow-host").unwrap();
    assert!(allow.help.ends_with("repeatable"), "{}", allow.help);
    assert!(
        s.sections
            .iter()
            .flat_map(|x| &x.params)
            .all(|p| !p.name.contains("DO_NOT_USE"))
    );
    assert!(s.find("", "x-").is_none());
}

/// ENG-013/AK4, ENG-003/AK7: Wiederholbar ist, was die Hilfeausgabe als frei benannten
/// Eintrag beschreibt (`models: NAME:`, `groups: NAME: {…}`).
#[test]
fn eng_013_wiederholbare_abschnitte_aus_der_hilfe() {
    let s = schema();
    let repeatable: Vec<&str> = s
        .sections
        .iter()
        .filter(|x| x.repeatable)
        .map(|x| x.key.as_str())
        .collect();
    assert_eq!(repeatable, vec!["models", "groups"]);
    assert_eq!(type_of(&s, "groups", "together"), ValueType::StringList);
    assert_eq!(type_of(&s, "groups", "exclusive"), ValueType::StringList);
}

/// ENG-003/AK4: Unvollständige oder fremde Hilfeausgaben führen nicht zu einem
/// erfundenen Schema.
#[test]
fn eng_003_ak4_unlesbare_hilfe() {
    assert!(parse_radiance_help("").is_err());
    assert!(parse_radiance_help("usage: radiance --config FILE\n").is_err());
    let small = "intro\nserver:\n  port: N    listen port\n  odd line without key\n";
    let s = parse_radiance_help(small).unwrap();
    assert_eq!(s.param_count(), 1);
}

/// ENG-012/AK1, ENG-013/AK2: Eine Konfiguration aus dem Schema hat die Gliederung der
/// Datei von Radiance (am echten Programm mit `--check` geprüft: tools/test-radiance.sh).
#[test]
fn eng_012_ak1_konfiguration_fuer_radiance() {
    let s = schema();
    let mut set = LaunchSettings::default();
    set.set(ParamPath::top("cards"), json!("all"));
    set.set(ParamPath::section("server", "port"), json!(8011));
    set.set(ParamPath::section("server", "host"), json!("127.0.0.1"));
    set.set(
        ParamPath::instance("models", "m", "model"),
        json!("/m/x.rad"),
    );
    set.set(ParamPath::instance("models", "m", "tp"), json!(1));
    set.set(ParamPath::instance("models", "m", "park"), json!("unload"));
    set.set(
        ParamPath::instance("groups", "eins", "exclusive"),
        json!(["m", "n"]),
    );
    assert_eq!(
        build_config_yaml(&set, &s).unwrap(),
        concat!(
            "cards: \"all\"\n",
            "groups:\n",
            "  eins:\n",
            "    exclusive: [\"m\", \"n\"]\n",
            "models:\n",
            "  m:\n",
            "    model: \"/m/x.rad\"\n",
            "    park: \"unload\"\n",
            "    tp: 1\n",
            "server:\n",
            "  host: \"127.0.0.1\"\n",
            "  port: 8011\n",
        )
    );
}

/// ENG-004, ENG-012/AK1, ENG-012/AK4: Profil des Adapters – Datei per `--config`, eigene
/// Prüfung mit `--check`, Adresse aus `server`, API-Schlüssel über `api-key-env`.
#[test]
fn eng_004_eng_012_ak4_profil() {
    let p = RadianceAdapter.profile();
    assert_eq!(p.kind, "radiance");
    assert_eq!(
        p.delivery,
        Delivery::ConfigFile {
            flag: "--config".into()
        }
    );
    assert_eq!(p.check_args, vec!["--check"]);
    assert_eq!(p.host_param, Some(ParamPath::section("server", "host")));
    assert_eq!(p.port_param, Some(ParamPath::section("server", "port")));
    assert_eq!(
        (p.default_host.as_str(), p.default_port),
        ("127.0.0.1", 8000)
    );
    assert_eq!(p.health_path, "/health");
    assert!(p.default_stop_grace_ms > 30_000, "länger als drain-timeout");
    assert_eq!(
        p.secret_env_params,
        vec![(
            ParamPath::section("server", "api-key"),
            ParamPath::section("server", "api-key-env")
        )]
    );
    let s = schema();
    for (a, b) in &p.secret_env_params {
        assert!(s.find(&a.section, &a.name).is_some());
        assert!(s.find(&b.section, &b.name).is_some());
    }
}

/// ENG-023/AK1, AK4, AK5: Die Vorlage bietet Radiance in Docker, vorgebaut und aus dem Quellcode an;
/// jede Variante nennt ihre Quelle und wie die neueste Version ermittelt wird.
/// ENG-016/AK1: Der Bau aus dem Quellcode zeigt die GPU-Familie vor dem Bau als Eingabe
/// mit Vorschlag.
#[test]
fn eng_023_ak1_ak4_ak5_eng_016_ak1_vorlage() {
    let recipe = Recipe::from_toml(RadianceAdapter.default_recipe().unwrap()).unwrap();
    assert_eq!(recipe.engine, "radiance");
    let ids: Vec<&str> = recipe.variants.iter().map(|v| v.id.as_str()).collect();
    assert_eq!(ids, vec!["docker", "vorgebaut", "quellcode"]);
    for v in &recipe.variants {
        assert!(!v.source.is_empty(), "{}", v.id);
        assert!(v.latest.is_some(), "{}", v.id);
        assert!(v.takes_version(), "{}", v.id);
    }
    let build = &recipe.variants[2];
    let gpu = build.inputs.iter().find(|i| i.id == "gpu").unwrap();
    assert!(!gpu.detect.is_empty(), "Vorschlag aus der Erkennung");
    let plan = infvr_core::recipe::plan(
        &recipe,
        "quellcode",
        "/ziel",
        false,
        &infvr_core::recipe::PlanValues {
            version: Some("2.7.0".into()),
            inputs: [("gpu".to_string(), "gfx1201".to_string())].into(),
        },
    )
    .unwrap();
    assert!(
        plan.steps.iter().any(|s| s.line.contains("gfx1201")),
        "{plan:?}"
    );
    assert!(plan.steps.iter().any(|s| s.line.contains("v2.7.0")));
}

/// GW-013/AK1, AK2, AK3: Radiance wechselt Modelle selbst. Namen sind die Einträge unter
/// `models` mit ihren `aliases`; „Nur ein Modell gleichzeitig“ liefert der Adapter als
/// Gruppe `exclusive` und `park: unload` je Modell, beide am Schema von 2.7.0 belegt.
#[test]
fn gw_013_ak1_ak2_ak3_eigener_modellwechsel() {
    use infvr_core::config_file::{ConfigParseError, parse_config_yaml};
    use infvr_core::gateway::ModelNames;
    let profile = RadianceAdapter.profile();
    assert!(profile.own_model_switching);
    assert_eq!(
        profile.model_names,
        ModelNames::Instances {
            section: "models".into(),
            aliases: Some("aliases".into()),
            model: Some("model".into()),
        }
    );
    let s = schema();
    assert_eq!(type_of(&s, "models", "aliases"), ValueType::StringList);
    assert_eq!(type_of(&s, "groups", "exclusive"), ValueType::StringList);
    assert!(s.find("models", "park").is_some());
    assert!(HELP.contains("park: ram|disk|unload"));
    assert!(HELP.contains("{exclusive: [A, B, ...]}       never resident at the same time"));

    let mut settings = LaunchSettings::default();
    let v = &mut settings.values;
    v.insert(
        ParamPath::instance("models", "qwen", "model"),
        json!("/m/q.rad"),
    );
    v.insert(
        ParamPath::instance("models", "glm", "model"),
        json!("/m/g.rad"),
    );
    v.insert(ParamPath::instance("models", "glm", "park"), json!("ram"));
    // ein virtueller Eintrag ohne Modelldatei lädt nichts und gehört nicht in die Gruppe
    v.insert(
        ParamPath::instance("models", "alle", "pool"),
        json!(["qwen", "glm"]),
    );
    let extra = RadianceAdapter.single_model_values(&settings);
    assert_eq!(
        extra.get(&ParamPath::instance("groups", "infvr", "exclusive")),
        Some(&json!(["glm", "qwen"]))
    );
    assert_eq!(
        extra.get(&ParamPath::instance("models", "glm", "park")),
        Some(&json!("unload"))
    );
    assert_eq!(
        extra.get(&ParamPath::instance("models", "qwen", "park")),
        Some(&json!("unload"))
    );
    assert!(!extra.keys().any(|p| p.instance.as_deref() == Some("alle")));
    // die erzeugte Konfiguration ist für das Schema gültig
    let mut all = settings.clone();
    all.values.extend(extra);
    let yaml = build_config_yaml(&all, &s).unwrap();
    let parsed: Result<LaunchSettings, ConfigParseError> = parse_config_yaml(&yaml, &s);
    assert!(parsed.is_ok(), "{yaml}\n{parsed:?}");
    assert!(yaml.contains("exclusive"), "{yaml}");
    // ein einzelnes Modell braucht keine Gruppe
    let mut one = LaunchSettings::default();
    one.values.insert(
        ParamPath::instance("models", "qwen", "model"),
        json!("/m/q.rad"),
    );
    assert!(RadianceAdapter.single_model_values(&one).is_empty());
}

/// ENG-032/AK6: Radiance nennt seine Version nicht; im Container steht die der Marke des
/// Images an der Installation. Eine Marke ohne Version bleibt leer.
#[test]
fn eng_032_ak6_version_aus_der_marke() {
    use infvr_adapters::run::{Captured, RunError};
    use infvr_adapters::runner::Runner;
    use std::collections::BTreeMap;
    use std::path::Path;
    use std::time::Duration;

    struct Image(&'static str);
    impl Runner for Image {
        fn engine(
            &self,
            args: &[&str],
            _env: &BTreeMap<String, String>,
            _timeout: Duration,
        ) -> Result<Captured, RunError> {
            let help = args == ["--help"];
            Ok(Captured {
                code: Some(if help { 0 } else { 2 }),
                stdout: if help { HELP.into() } else { String::new() },
                stderr: String::new(),
            })
        }
        fn tool(
            &self,
            program: &str,
            _args: &[&str],
            _env: &BTreeMap<String, String>,
            _timeout: Duration,
        ) -> Result<Captured, RunError> {
            Err(RunError::NotFound(program.into()))
        }
        fn local_program(&self) -> Option<&Path> {
            None
        }
        fn describe(&self) -> String {
            self.0.into()
        }
    }
    for (image, version) in [
        ("stilldeadcode/radiance:2.10.1", "2.10.1"),
        ("stilldeadcode/radiance:latest", ""),
        ("registry.example:5000/radiance", ""),
    ] {
        let found = RadianceAdapter.detect_in(&Image(image)).unwrap();
        assert_eq!(found.version, version, "{image}");
    }
}
