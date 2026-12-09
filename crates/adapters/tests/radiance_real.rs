//! Radiance-Adapter gegen ein echtes Radiance ohne GPU, außerhalb eines Containers
//! gestartet: der Inhalt des veröffentlichten Images mit dem Startskript der Vorlage.
//! Aufruf: `pwsh tools/werkzeug.ps1 test-radiance.sh` (sonst sind die Tests ignoriert).
#![cfg(target_os = "linux")]
// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use infvr_adapters::engines::{EngineAdapter, RadianceAdapter, parse_radiance_help};
use infvr_adapters::registry::InstallationStore;
use infvr_core::engine::plan_launch;
use infvr_core::prereq::Recipe;
use infvr_core::recipe::{PlanValues, plan};
use infvr_core::schema::ParamSchema;
use infvr_core::secrets::{resolve_secrets, route_secrets_via_env, secret_value};
use infvr_core::settings::{LaunchSettings, ParamPath};
use serde_json::json;

const FIXTURE: &str = include_str!("fixtures/radiance-2.7.0-help.txt");

fn version() -> String {
    std::env::var("INFVR_TEST_RADIANCE_VERSION").expect("INFVR_TEST_RADIANCE_VERSION fehlt")
}

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("infvr-radiance-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Richtet ein „bezogenes“ Radiance ein: der Inhalt des Images unter `root`, das
/// Startskript genau wie es der zweite Schritt der Vorlage (Variante vorgebaut) anlegt.
fn installed(name: &str) -> PathBuf {
    let root = std::env::var_os("INFVR_TEST_RADIANCE_ROOT")
        .expect("INFVR_TEST_RADIANCE_ROOT fehlt – nur über tools/test-radiance.sh ausführen");
    let dir = temp(name);
    std::os::unix::fs::symlink(&root, dir.join("root")).unwrap();
    let recipe = Recipe::from_toml(RadianceAdapter.default_recipe().unwrap()).unwrap();
    let planned = plan(
        &recipe,
        "vorgebaut",
        &dir.display().to_string(),
        false,
        &PlanValues {
            version: Some(version()),
            ..PlanValues::default()
        },
    )
    .unwrap();
    let step = &planned.steps[1];
    let out = Command::new(&step.program)
        .args(&step.args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "Schritt {:?}: {}",
        step.title,
        String::from_utf8_lossy(&out.stderr)
    );
    dir.join("radiance")
}

/// ENG-006/AK1, ENG-023/AK3, ENG-016/AK2: Das Startskript der Vorlage startet Radiance als
/// gewöhnlichen Prozess; der Adapter erkennt es samt Version.
#[test]
#[ignore = "braucht Radiance (tools/test-radiance.sh)"]
fn eng_006_ak1_eng_016_ak2_erkennen() {
    let program = installed("erkennen");
    let store = InstallationStore::new(temp("reg").join("i.toml"));
    let start = Instant::now();
    let inst = store
        .register(&RadianceAdapter, &program, "Radiance")
        .unwrap();
    assert!(
        start.elapsed() < Duration::from_secs(3),
        "{:?}",
        start.elapsed()
    );
    assert_eq!(inst.kind, "radiance");
    assert_eq!(inst.detected_version, version());
    // andere Programme sind kein Radiance
    assert!(RadianceAdapter.detect(Path::new("/bin/true")).is_err());
}

/// ENG-003/AK1, AK3: Das Schema stammt aus der Hilfeausgabe des Programms; für 2.7.0 ist es
/// dasselbe wie aus der festgehaltenen Ausgabe.
#[test]
#[ignore = "braucht Radiance (tools/test-radiance.sh)"]
fn eng_003_ak1_schema_vom_programm() {
    let program = installed("schema");
    let store = InstallationStore::new(temp("schema-reg").join("i.toml"));
    let inst = store
        .register(&RadianceAdapter, &program, "Radiance")
        .unwrap();
    let schema = RadianceAdapter.read_schema(&inst).unwrap();
    if version() == "2.7.0" {
        assert_eq!(schema, parse_radiance_help(FIXTURE).unwrap());
    }
    assert!(schema.param_count() > 200, "{}", schema.param_count());
    assert!(
        schema
            .sections
            .iter()
            .any(|s| s.key == "models" && s.repeatable)
    );
}

fn check(program: &Path, yaml: &str, env: &[(String, String)]) -> (bool, String) {
    let file = temp("check").join("server.yaml");
    std::fs::write(&file, yaml).unwrap();
    let out = Command::new(program)
        .args(["--config", &file.display().to_string(), "--check"])
        .envs(env.iter().cloned())
        .output()
        .unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (out.status.success(), text)
}

/// ENG-012/AK1, ENG-013/AK2, PROC-007/AK4: Eine Konfiguration aus dem Schema mit Werten
/// jedes Typs, zwei Modellen und einer Gruppe besteht die eigene Prüfung von Radiance.
/// ENG-012/AK4: Der API-Schlüssel steht nicht in der Datei, sondern erreicht Radiance über
/// die Umgebung. GW-013/AK2 (Vorgriff): `exclusive` und `park: unload` sind gültig.
#[test]
#[ignore = "braucht Radiance (tools/test-radiance.sh)"]
fn eng_012_ak1_ak4_konfiguration_besteht_die_pruefung() {
    let program = installed("pruefung");
    let store = InstallationStore::new(temp("pruef-reg").join("i.toml"));
    let inst = store
        .register(&RadianceAdapter, &program, "Radiance")
        .unwrap();
    let schema: ParamSchema = RadianceAdapter.read_schema(&inst).unwrap();
    let profile = RadianceAdapter.profile();

    let mut s = LaunchSettings::default();
    s.set(ParamPath::top("cards"), json!("all"));
    // plugin-options nicht: ohne GPU ist kein Plugin geladen, das Optionen anbietet
    // („'exl3i' is not a plugin that declares options“).
    s.set(ParamPath::top("defaults"), json!({"max-num-seqs": 4}));
    s.set(ParamPath::section("server", "port"), json!(8011));
    s.set(ParamPath::section("server", "host"), json!("127.0.0.1"));
    s.set(ParamPath::section("server", "log"), json!("debug"));
    s.set(ParamPath::section("server", "no-cors"), json!(true));
    s.set(ParamPath::section("server", "read-timeout"), json!("30"));
    s.set(
        ParamPath::section("server", "api-key"),
        secret_value("radiance-key"),
    );
    s.set(ParamPath::section("memory", "host-mib"), json!(1024));
    s.set(
        ParamPath::section("scheduler", "load-timeout"),
        json!("30s"),
    );
    s.set(ParamPath::section("scheduler", "warm-up"), json!(false));
    for (m, file) in [("m", "/tmp/t/x.rad"), ("n", "/tmp/t/y.rad")] {
        s.set(ParamPath::instance("models", m, "model"), json!(file));
        s.set(ParamPath::instance("models", m, "park"), json!("unload"));
    }
    s.set(ParamPath::instance("models", "m", "aliases"), json!(["a"]));
    s.set(ParamPath::instance("models", "m", "tp"), json!(1));
    s.set(ParamPath::instance("models", "m", "temp"), json!(0.7));
    s.set(
        ParamPath::instance("models", "m", "preload"),
        json!("false"),
    );
    s.set(ParamPath::instance("models", "m", "cards"), json!([0]));
    s.set(
        ParamPath::instance("models", "n", "park"),
        json!({"vram": "none", "ram": "allowed"}),
    );
    s.set(
        ParamPath::instance("models", "n", "chat-template-kwargs"),
        json!({"enable_thinking": false}),
    );
    s.set(
        ParamPath::instance("groups", "einzeln", "exclusive"),
        json!(["m", "n"]),
    );

    let routed = route_secrets_via_env(&s, &profile.secret_env_params);
    let lookup = |name: &str| (name == "radiance-key").then(|| "streng-geheim".to_string());
    let resolved = resolve_secrets(&routed, &lookup).unwrap();
    let launch = plan_launch(
        &resolved,
        &schema,
        &inst,
        &profile,
        Some("/run/infvr/server.yaml"),
        None,
    )
    .unwrap();
    let yaml = launch.config_file.unwrap();
    assert!(!yaml.contains("streng-geheim"), "{yaml}");
    let env: Vec<(String, String)> = launch.command.env.clone().into_iter().collect();
    assert!(
        env.iter().any(|(_, v)| v == "streng-geheim"),
        "Schlüssel in der Umgebung"
    );

    let (ok, text) = check(&program, &yaml, &env);
    assert!(ok, "--check lehnt ab:\n{yaml}\n{text}");
    assert!(text.contains("model m"), "{text}");

    // Gegenprobe: Ein Schlüssel, den das Schema nicht kennt, fällt bei Radiance durch.
    let (ok, text) = check(&program, &format!("{yaml}server:\n  prot: 1\n"), &env);
    assert!(!ok, "{text}");
}
