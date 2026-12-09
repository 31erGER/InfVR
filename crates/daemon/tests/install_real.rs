//! Echter Bezug von vLLM nach der mitgelieferten Vorlage (ENG-014/AK4, AK5, AK6), dazu
//! Suche nach Updates, Aktualisierung und Zurückgehen (ENG-018 bis ENG-022), nur in der
//! Container-Umgebung Stufe 2 mit uv und Netzzugang: `pwsh tools/test-vllm.ps1 bezug`.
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

use infvr_core::preset::ServerPreset;
use infvr_core::settings::ParamPath;
use infvr_daemon::client::Client;
use infvr_daemon::paths::Paths;
use infvr_daemon::protocol::{Event, JobState};
use serde_json::{Value, json};

const DAEMON: &str = env!("CARGO_BIN_EXE_infvr-daemon");

/// Version, die zuerst bezogen wird; sie muss älter sein als die neueste.
const OLDER: &str = "0.34.0";

async fn finish(c: &mut Client, started: Instant) -> (JobState, String) {
    let mut output = String::new();
    let state = loop {
        assert!(
            started.elapsed() < Duration::from_secs(45 * 60),
            "Auftrag endet nicht"
        );
        match c.next_event(Duration::from_secs(5)).await {
            Some(Event::JobOutput { text }) => output.push_str(&text),
            Some(Event::Job { job: Some(job) }) if !job.running() => break job.state,
            _ => {}
        }
    };
    let tail: String = output
        .lines()
        .rev()
        .take(40)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect::<Vec<_>>()
        .join("\n");
    (state, tail)
}

/// ENG-014/AK4, AK5, AK6: Die Vorlage bezieht vLLM (Variante CPU) in ein eigenes
/// Verzeichnis; danach ist die Installation geprüft, registriert, ihr Schema ermittelbar,
/// und sie lässt sich vollständig entfernen. ENG-022/AK2: Bezogen wird eine bestimmte
/// Version. ENG-018/AK1, AK2: Die Suche nach der Vorlage findet eine neuere. ENG-008,
/// ENG-022/AK1: Die Aktualisierung bezieht die neueste. ENG-021/AK1, AK2: Die Vorversion
/// bleibt und ist wieder wählbar.
#[tokio::test]
#[ignore = "lädt vLLM aus dem Netz; nur über tools/test-vllm.ps1 bezug"]
async fn eng_014_echter_bezug_von_vllm() {
    let root = std::env::temp_dir().join(format!("infvr-real-install-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let paths = Paths {
        runtime_dir: root.join("run"),
        state_dir: root.join("state"),
    };
    let args: Vec<String> = [
        "--idle-timeout-ms",
        "60000",
        "--config-dir",
        &root.join("config").display().to_string(),
        "--cache-dir",
        &root.join("cache").display().to_string(),
        "--data-dir",
        &root.join("data").display().to_string(),
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    let mut c = Client::connect_or_spawn_with(&paths, Path::new(DAEMON), &args)
        .await
        .unwrap();
    let daemon = c.welcome.daemon_pid;
    c.attach().await.unwrap();

    let started = Instant::now();
    let _: Value = c
        .call(
            "engines.install",
            json!({ "kind": "vllm", "variant": "cpu", "version": OLDER }),
        )
        .await
        .unwrap();
    let (state, tail) = finish(&mut c, started).await;
    let JobState::Succeeded { installation_id } = state else {
        panic!("Bezug gescheitert: {state:?}\n{tail}");
    };
    println!("PAKET Bezug in {:.0} s", started.elapsed().as_secs_f64());

    let list: Value = c.call("engines.list", Value::Null).await.unwrap();
    let inst = &list[0];
    assert_eq!(inst["id"], installation_id.as_str());
    assert_eq!(inst["origin"]["variant"], "cpu");
    assert_eq!(inst["default_env"]["VLLM_TARGET_DEVICE"], "cpu");
    let dir = PathBuf::from(inst["origin"]["dir"].as_str().unwrap());
    assert!(dir.starts_with(root.join("data/engines")));
    assert!(
        dir.join("python").is_dir(),
        "Python von uv liegt im Verzeichnis"
    );
    println!(
        "PAKET vLLM {} bezogen nach {}",
        inst["detected_version"].as_str().unwrap(),
        dir.display()
    );

    let schema: Value = c
        .call(
            "engines.schema",
            json!({ "id": installation_id, "refresh": false }),
        )
        .await
        .unwrap();
    let params: usize = schema["schema"]["sections"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["params"].as_array().map_or(0, Vec::len))
        .sum();
    assert!(params > 200, "nur {params} Parameter");
    assert!(
        schema["schema"]["sections"][0]["params"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["name"] == "--max-model-len")
    );

    // ENG-022/AK2: genau die angegebene Version
    assert_eq!(inst["detected_version"], OLDER);

    // ENG-018/AK1, AK2: Suche nach den Angaben der Vorlage
    let found: Value = c.call("engines.updates.check", Value::Null).await.unwrap();
    let update = &found[0];
    assert!(update["error"].is_null(), "Suche gescheitert: {update}");
    assert_eq!(update["installed"], OLDER);
    assert_eq!(update["update_available"], true, "{update}");
    let newest = update["available"].as_str().unwrap().to_string();
    println!("PAKET Suche: installiert {OLDER}, verfügbar {newest}");

    // ENG-008, ENG-022/AK1: Aktualisierung auf die neueste Version
    let started = Instant::now();
    let _: Value = c
        .call("engines.upgrade", json!({ "id": installation_id }))
        .await
        .unwrap();
    let (state, tail) = finish(&mut c, started).await;
    assert!(
        matches!(state, JobState::Succeeded { .. }),
        "Aktualisierung gescheitert: {state:?}\n{tail}"
    );
    let list: Value = c.call("engines.list", Value::Null).await.unwrap();
    let updated = &list[0];
    assert_eq!(updated["id"], installation_id.as_str());
    assert_eq!(updated["detected_version"], newest.as_str());
    // ENG-021/AK1: Vorversion mit Nummer und Platzbedarf
    let previous = &updated["origin"]["previous"];
    assert_eq!(previous["version"], OLDER);
    assert!(previous["size_bytes"].as_u64().unwrap() > 100_000_000);
    assert!(dir.exists(), "die Vorversion bleibt vorhanden");
    println!(
        "PAKET Aktualisierung auf {newest} in {:.0} s, Vorversion {OLDER} belegt {} MB",
        started.elapsed().as_secs_f64(),
        previous["size_bytes"].as_u64().unwrap() / 1_000_000
    );
    let found: Value = c.call("engines.updates.list", Value::Null).await.unwrap();
    assert_eq!(found[0]["update_available"], false, "{found}");

    // ENG-021/AK2: zurück zur Vorversion
    let back: Value = c
        .call("engines.rollback", json!({ "id": installation_id }))
        .await
        .unwrap();
    assert_eq!(back["detected_version"], OLDER);
    assert_eq!(back["origin"]["previous"]["version"], newest.as_str());
    let new_dir = PathBuf::from(back["origin"]["previous"]["dir"].as_str().unwrap());
    println!("PAKET Zurück zu {OLDER}, {newest} bleibt vorgehalten");

    let removed: Value = c
        .call("engines.remove", json!({ "id": installation_id }))
        .await
        .unwrap();
    assert_eq!(removed, true);
    assert!(!dir.exists(), "vollständig entfernt");
    assert!(
        !new_dir.exists(),
        "auch die vorgehaltene Version ist entfernt"
    );

    let _ = Command::new("kill").arg(daemon.to_string()).status();
    std::thread::sleep(Duration::from_millis(500));
    let _ = std::fs::remove_dir_all(&root);
}

/// ENG-023/AK1, AK2 und AK4: Radiance wird nach der Vorlage (Variante vorgebaut, neueste
/// Version) bezogen und registriert, sein Schema ist ermittelt, ein Preset ist damit
/// anlegbar und ergibt eine Konfigurationsdatei, die Suche nach Updates läuft nach den
/// Angaben der Vorlage, und Entfernen ist vollständig.
#[tokio::test]
#[ignore = "lädt Radiance aus dem Netz; nur über tools/test-radiance.sh bezug"]
async fn eng_023_echter_bezug_von_radiance() {
    let root = std::env::temp_dir().join(format!("infvr-real-radiance-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let paths = Paths {
        runtime_dir: root.join("run"),
        state_dir: root.join("state"),
    };
    let args: Vec<String> = [
        "--idle-timeout-ms",
        "60000",
        "--config-dir",
        &root.join("config").display().to_string(),
        "--cache-dir",
        &root.join("cache").display().to_string(),
        "--data-dir",
        &root.join("data").display().to_string(),
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    let mut c = Client::connect_or_spawn_with(&paths, Path::new(DAEMON), &args)
        .await
        .unwrap();
    let daemon = c.welcome.daemon_pid;
    c.attach().await.unwrap();

    let started = Instant::now();
    let _: Value = c
        .call(
            "engines.install",
            json!({ "kind": "radiance", "variant": "vorgebaut" }),
        )
        .await
        .unwrap();
    let (state, tail) = finish(&mut c, started).await;
    let JobState::Succeeded { installation_id } = state else {
        panic!("Bezug gescheitert: {state:?}\n{tail}");
    };
    let list: Value = c.call("engines.list", Value::Null).await.unwrap();
    let inst = &list[0];
    let version = inst["detected_version"].as_str().unwrap().to_string();
    assert!(version.starts_with(char::is_numeric), "{inst}");
    let dir = PathBuf::from(inst["origin"]["dir"].as_str().unwrap());
    println!(
        "PAKET Radiance {version} bezogen in {:.0} s nach {}",
        started.elapsed().as_secs_f64(),
        dir.display()
    );

    let schema: Value = c
        .call(
            "engines.schema",
            json!({ "id": installation_id, "refresh": false }),
        )
        .await
        .unwrap();
    let models = schema["schema"]["sections"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["key"] == "models")
        .cloned()
        .unwrap();
    assert_eq!(models["repeatable"], true);
    println!(
        "PAKET Schema: {} Schlüssel je Modell",
        models["params"].as_array().unwrap().len()
    );

    // ENG-023/AK2: ein Preset damit anlegen; die Vorschau zeigt die Konfigurationsdatei
    let mut preset = ServerPreset::new(
        uuid::Uuid::new_v4(),
        "Radiance",
        installation_id.parse().unwrap(),
    );
    preset
        .settings
        .set(ParamPath::section("server", "port"), json!(8123));
    preset.settings.set(
        ParamPath::instance("models", "m", "model"),
        json!("/modelle/m.rad"),
    );
    let _: Value = c
        .call("presets.save", json!({ "preset": preset }))
        .await
        .unwrap();
    let preview: Value = c
        .call("command.preview", json!({ "preset": preset }))
        .await
        .unwrap();
    let file = preview["config_file"].as_str().unwrap();
    assert!(file.contains("port: 8123"), "{file}");
    assert!(file.contains("model: \"/modelle/m.rad\""), "{file}");
    assert!(
        preview["line"].as_str().unwrap().contains("--config"),
        "{preview}"
    );

    let found: Value = c.call("engines.updates.check", Value::Null).await.unwrap();
    assert!(found[0]["error"].is_null(), "{found}");
    assert_eq!(found[0]["available"], version.as_str(), "neueste bezogen");
    assert_eq!(found[0]["update_available"], false);

    let removed: Value = c
        .call("engines.remove", json!({ "id": installation_id }))
        .await
        .unwrap();
    assert_eq!(removed, true);
    assert!(!dir.exists(), "vollständig entfernt");

    let _ = Command::new("kill").arg(daemon.to_string()).status();
    std::thread::sleep(Duration::from_millis(500));
    let _ = std::fs::remove_dir_all(&root);
}
