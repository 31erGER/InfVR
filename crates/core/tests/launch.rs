//! Startplan aus Einstellungen, Installation und Adapterprofil
//! (ENG-004/AK2, ENG-009, ENG-012/AK1, PROC-002/AK5, PROC-009/AK1).
// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::BTreeMap;

use infvr_core::cmdline::ModelArg;
use infvr_core::engine::{
    AdapterProfile, Delivery, EngineInstallation, InstallOrigin, plan_launch,
};
use infvr_core::schema::{ParamDef, ParamSchema, SchemaSource, SectionDef, ValueType};
use infvr_core::settings::{LaunchSettings, ParamPath};
use serde_json::json;

fn cli_profile() -> AdapterProfile {
    AdapterProfile {
        model_names: Default::default(),
        own_model_switching: false,
        kind: "test".into(),
        title: "Test-Engine".into(),
        launcher_args: vec!["serve".into()],
        delivery: Delivery::Cli {
            model: ModelArg::Positional,
            separate_values: false,
        },
        health_path: "/health".into(),
        default_stop_grace_ms: 12_000,
        default_env: BTreeMap::from([("A".into(), "adapter".into())]),
        host_param: Some(ParamPath::top("--host")),
        port_param: Some(ParamPath::top("--port")),
        default_host: "127.0.0.1".into(),
        default_port: 9999,
        check_args: vec![],
        config_export: None,
        secret_env_params: vec![],
    }
}

fn install() -> EngineInstallation {
    EngineInstallation {
        id: "11111111-2222-3333-4444-555555555555".parse().unwrap(),
        name: "Test (ROCm)".into(),
        kind: "test".into(),
        program: "/opt/test/bin/engine".into(),
        detected_version: "1.0".into(),
        fingerprint: "f".into(),
        default_env: BTreeMap::from([
            ("A".into(), "install".into()),
            ("B".into(), "install".into()),
        ]),
        origin: InstallOrigin::External,
        runtime: Default::default(),
        container: None,
    }
}

fn schema() -> ParamSchema {
    ParamSchema {
        source: SchemaSource::Introspection,
        sections: vec![SectionDef {
            key: String::new(),
            repeatable: false,
            params: vec![
                ParamDef::new("--host", ValueType::String),
                ParamDef::new("--port", ValueType::Integer).with_default(json!(8000)),
            ],
        }],
    }
}

/// ENG-009/AK1, AK2: Variablen von Adapter, Installation und Preset; das Preset gewinnt,
/// und alle erscheinen vor dem Befehl in der Vorschau.
#[test]
fn eng_009_ak1_ak2_umgebung_ueberschreibt_in_reihenfolge() {
    let mut s = LaunchSettings {
        model_ref: Some("m".into()),
        ..LaunchSettings::default()
    };
    s.env.insert("B".into(), "preset".into());
    s.env.insert("C".into(), "preset".into());
    let plan = plan_launch(&s, &schema(), &install(), &cli_profile(), None, None).unwrap();
    assert_eq!(
        plan.command.env,
        BTreeMap::from([
            ("A".into(), "install".into()),
            ("B".into(), "preset".into()),
            ("C".into(), "preset".into()),
        ])
    );
    assert_eq!(
        plan.command.to_shell_line(),
        "A=install B=preset C=preset /opt/test/bin/engine serve m"
    );
}

/// PROC-009/AK1: Adresse aus den wirksamen Werten für Host und Port; ohne gesetzten Wert
/// gilt der Standard des Schemas. Die Bereitschaftsprüfung geht an die Loopback-Adresse.
#[test]
fn proc_009_ak1_adresse_aus_wirksamen_werten() {
    let mut s = LaunchSettings::default();
    let plan = plan_launch(&s, &schema(), &install(), &cli_profile(), None, None).unwrap();
    assert_eq!(plan.endpoint_url, "http://127.0.0.1:8000");
    assert_eq!(plan.health_url, "http://127.0.0.1:8000/health");

    s.set(ParamPath::top("--host"), json!("0.0.0.0"));
    s.set(ParamPath::top("--port"), json!(8123));
    let plan = plan_launch(&s, &schema(), &install(), &cli_profile(), None, None).unwrap();
    assert_eq!(plan.endpoint_url, "http://0.0.0.0:8123");
    assert_eq!(plan.health_url, "http://127.0.0.1:8123/health");

    let mut no_default = schema();
    no_default.sections[0].params[1].default = None;
    let plan = plan_launch(
        &LaunchSettings::default(),
        &no_default,
        &install(),
        &cli_profile(),
        None,
        None,
    )
    .unwrap();
    assert_eq!(plan.endpoint_url, "http://127.0.0.1:9999");
}

/// PROC-002/AK5: Die Frist stammt aus dem Adapter, sofern der Benutzer sie nicht ändert.
#[test]
fn proc_002_ak5_frist_aus_dem_adapter() {
    let s = LaunchSettings::default();
    let plan = plan_launch(&s, &schema(), &install(), &cli_profile(), None, None).unwrap();
    assert_eq!(plan.stop_grace_ms, 12_000);
    let plan = plan_launch(&s, &schema(), &install(), &cli_profile(), None, Some(3_000)).unwrap();
    assert_eq!(plan.stop_grace_ms, 3_000);
}

/// ENG-012/AK1 und ENG-004/AK2: Bei Übergabe per Datei enthält der Plan deren Inhalt, und
/// der Befehl verweist auf den angegebenen Ort.
#[test]
fn eng_012_ak1_plan_mit_konfigurationsdatei() {
    let mut profile = cli_profile();
    profile.launcher_args = vec![];
    profile.delivery = Delivery::ConfigFile {
        flag: "--config".into(),
    };
    profile.host_param = Some(ParamPath::section("server", "host"));
    profile.port_param = Some(ParamPath::section("server", "port"));
    let schema = ParamSchema {
        source: SchemaSource::HelpOutput,
        sections: vec![SectionDef {
            key: "server".into(),
            repeatable: false,
            params: vec![
                ParamDef::new("host", ValueType::String),
                ParamDef::new("port", ValueType::Integer),
            ],
        }],
    };
    let mut s = LaunchSettings::default();
    s.set(ParamPath::section("server", "port"), json!(7000));
    let plan = plan_launch(
        &s,
        &schema,
        &install(),
        &profile,
        Some("/run/infvr/server.yaml"),
        None,
    )
    .unwrap();
    assert_eq!(plan.config_file.as_deref(), Some("server:\n  port: 7000\n"));
    assert_eq!(
        plan.command.args,
        vec!["--config", "/run/infvr/server.yaml"]
    );
    assert_eq!(plan.endpoint_url, "http://127.0.0.1:7000");
    assert!(
        plan_launch(&s, &schema, &install(), &profile, None, None).is_err(),
        "Ort der Datei fehlt"
    );
}

/// ENG-004/AK4: Das Produkt setzt keine Flag-Namen voraus – fehlen Host und Port im Schema,
/// gelten die Vorgaben des Adapters, und der Start bleibt möglich.
#[test]
fn eng_004_ak4_keine_flag_namen_vorausgesetzt() {
    let empty = ParamSchema {
        source: SchemaSource::HelpOutput,
        sections: vec![],
    };
    let plan = plan_launch(
        &LaunchSettings::default(),
        &empty,
        &install(),
        &cli_profile(),
        None,
        None,
    )
    .unwrap();
    assert_eq!(plan.endpoint_url, "http://127.0.0.1:9999");
    assert_eq!(plan.command.args, vec!["serve"]);
}

/// FLAG-007/AK1, AK2: Ein Pfad wird so übergeben, wie es der Adapter vorsieht
/// (Positionsargument), ein Bezeichner unverändert.
#[test]
fn flag_007_ak1_ak2_modellangabe() {
    for model in [
        "/modelle/Qwen 3 (lokal)/",
        "Qwen/Qwen3-8B",
        "org/name:rev@main",
    ] {
        let s = LaunchSettings {
            model_ref: Some(model.into()),
            ..LaunchSettings::default()
        };
        let plan = plan_launch(&s, &schema(), &install(), &cli_profile(), None, None).unwrap();
        assert_eq!(
            plan.command.args,
            vec!["serve".to_string(), model.to_string()]
        );
    }
}
