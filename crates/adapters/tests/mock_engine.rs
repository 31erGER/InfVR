//! Die simulierte Engine bildet die geforderten Fälle steuerbar nach (DEV-003/AK3).
//! Nur unter Linux; ausgeführt in der Container-Umgebung Stufe 1.
#![cfg(target_os = "linux")]
// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::net::TcpListener;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use infvr_adapters::health::probe;
use infvr_adapters::process::{spawn_in_pty, terminate_group};
use infvr_core::cmdline::{CliLayout, ModelArg, build_cli};
use infvr_core::config_file::{ConfigFileLayout, build_config_command, build_config_yaml};
use infvr_core::schema::{ParamDef, ParamSchema, SchemaSource, SectionDef, ValueType};
use infvr_core::settings::{LaunchSettings, ParamPath};
use serde_json::json;

fn mock_engine() -> PathBuf {
    let exe = std::env::current_exe().unwrap();
    exe.ancestors()
        .map(|a| a.join("mock-engine"))
        .find(|p| p.is_file())
        .expect("mock-engine nicht gefunden – vorher `cargo build --workspace --bins`")
}

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("infvr-mock-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// DEV-003/AK3: gültiges Schema (Standard und aus Datei) und beschädigtes Schema.
#[test]
fn dev_003_ak3_schema_gueltig_und_beschaedigt() {
    let out = Command::new(mock_engine())
        .arg("introspect")
        .output()
        .unwrap();
    assert!(out.status.success());
    let schema = ParamSchema::from_json(
        &String::from_utf8_lossy(&out.stdout),
        SchemaSource::Introspection,
    )
    .unwrap();
    assert!(schema.param_count() >= 8);

    // Ein geänderter Flag-Satz zwischen zwei Aufrufen (Grundlage für ENG-002/AK3).
    let file = temp("schema").join("schema.json");
    std::fs::write(
        &file,
        r#"{"format":1,"sections":[{"key":"","repeatable":false,"params":[{"name":"--neu","type":"integer"}]}]}"#,
    )
    .unwrap();
    let out = Command::new(mock_engine())
        .arg("introspect")
        .env("MOCK_SCHEMA_FILE", &file)
        .output()
        .unwrap();
    let changed = ParamSchema::from_json(
        &String::from_utf8_lossy(&out.stdout),
        SchemaSource::Introspection,
    )
    .unwrap();
    assert!(changed.find("", "--neu").is_some());

    let out = Command::new(mock_engine())
        .args(["introspect", "--simulate-broken-introspection"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(
        ParamSchema::from_json(
            &String::from_utf8_lossy(&out.stdout),
            SchemaSource::Introspection
        )
        .is_err()
    );
}

/// DEV-003/AK3: Version ist steuerbar (Engine-Update simulieren).
#[test]
fn dev_003_ak3_version_steuerbar() {
    let out = Command::new(mock_engine())
        .arg("--version")
        .env("MOCK_VERSION", "2.5.0")
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8_lossy(&out.stdout).trim(),
        "mock-engine 2.5.0"
    );
}

/// DEV-003/AK3: Parameterübergabe per Kommandozeile, aus der Kernlogik gebaut.
#[tokio::test]
async fn dev_003_ak3_uebergabe_per_kommandozeile() {
    let schema = ParamSchema::from_json(
        &String::from_utf8_lossy(
            &Command::new(mock_engine())
                .arg("introspect")
                .output()
                .unwrap()
                .stdout,
        ),
        SchemaSource::Introspection,
    )
    .unwrap();
    let port = free_port();
    let mut settings = LaunchSettings {
        model_ref: Some("org/model".into()),
        ..LaunchSettings::default()
    };
    settings.set(ParamPath::top("--port"), json!(port));
    settings.set(ParamPath::top("--mock-cache"), json!(false));
    let layout = CliLayout {
        launcher: vec![mock_engine().display().to_string(), "serve".into()],
        model: ModelArg::Positional,
        separate_values: false,
    };
    let cmd = build_cli(&settings, &schema, &layout).unwrap();
    let proc = spawn_in_pty(&cmd).unwrap();
    let url = format!("http://127.0.0.1:{port}/health");
    let mut ok = false;
    for _ in 0..100 {
        if probe(&url, Duration::from_millis(500)).await.ok() == Some(200) {
            ok = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
    assert!(ok, "Engine lauscht auf dem übergebenen Port");
    terminate_group(proc.pid, Duration::from_secs(5), || {})
        .await
        .unwrap();
}

fn config_schema() -> ParamSchema {
    ParamSchema {
        source: SchemaSource::HelpOutput,
        sections: vec![
            SectionDef {
                key: "server".into(),
                repeatable: false,
                params: vec![
                    ParamDef::new("host", ValueType::String),
                    ParamDef::new("port", ValueType::Integer),
                ],
            },
            SectionDef {
                key: "models".into(),
                repeatable: true,
                params: vec![ParamDef::new("path", ValueType::String)],
            },
        ],
    }
}

/// DEV-003/AK3: Parameterübergabe per Konfigurationsdatei und eigener Prüfaufruf.
#[tokio::test]
async fn dev_003_ak3_uebergabe_per_konfigurationsdatei_und_pruefung() {
    let port = free_port();
    let mut settings = LaunchSettings::default();
    settings.set(ParamPath::section("server", "host"), json!("127.0.0.1"));
    settings.set(ParamPath::section("server", "port"), json!(port));
    settings.set(ParamPath::instance("models", "a", "path"), json!("/m/a"));
    let yaml = build_config_yaml(&settings, &config_schema()).unwrap();
    let file = temp("config").join("infvr.yaml");
    std::fs::write(&file, &yaml).unwrap();
    let layout = ConfigFileLayout {
        launcher: vec![mock_engine().display().to_string()],
        config_flag: "--config".into(),
    };
    let path = file.display().to_string();

    let check = Command::new(mock_engine())
        .args(["--config", &path, "--check"])
        .output()
        .unwrap();
    assert!(check.status.success(), "{check:?}");
    let bad = temp("config").join("bad.yaml");
    std::fs::write(&bad, "models: {}\n").unwrap();
    let check = Command::new(mock_engine())
        .args(["--config", &bad.display().to_string(), "--check"])
        .output()
        .unwrap();
    assert_eq!(check.status.code(), Some(3));

    let cmd = build_config_command(&settings, &layout, &path).unwrap();
    let proc = spawn_in_pty(&cmd).unwrap();
    let url = format!("http://127.0.0.1:{port}/health");
    let mut ok = false;
    for _ in 0..100 {
        if probe(&url, Duration::from_millis(500)).await.ok() == Some(200) {
            ok = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
    assert!(ok, "Engine liest den Port aus der Konfigurationsdatei");
    terminate_group(proc.pid, Duration::from_secs(5), || {})
        .await
        .unwrap();
}
