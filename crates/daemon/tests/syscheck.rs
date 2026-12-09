//! Systemprüfung des Dienstes (START-005): dieselbe Anwendungslogik, die Oberfläche und
//! Befehl aufrufen, gegen eine nachgebildete Umgebung.
#![cfg(target_os = "linux")]
// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use infvr_adapters::files::DataDirs;
use infvr_adapters::secrets::{EnvironmentStore, MemoryStore, SecretStore};
use infvr_adapters::syscheck::SystemEnv;
use infvr_core::syscheck::{CheckItem, CheckStatus, SystemReport};
use infvr_daemon::app::App;
use infvr_daemon::client::Client;
use infvr_daemon::paths::Paths;
use infvr_daemon::protocol::SystemInfo;
use infvr_daemon::supervisor::Supervisor;
use serde_json::{Value, json};

const DAEMON: &str = env!("CARGO_BIN_EXE_infvr-daemon");
const CTL: &str = env!("CARGO_BIN_EXE_infvr-ctl");

fn mock_engine() -> PathBuf {
    Path::new(DAEMON)
        .ancestors()
        .map(|a| a.join("mock-engine"))
        .find(|p| p.is_file())
        .expect("mock-engine nicht gefunden")
}

struct Env {
    root: PathBuf,
    dirs: DataDirs,
    paths: Paths,
}

impl Env {
    fn new(name: &str) -> Env {
        let root = std::env::temp_dir().join(format!("infvr-check-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        Env {
            dirs: DataDirs {
                config: root.join("config"),
                cache: root.join("cache"),
                data: root.join("data"),
            },
            paths: Paths {
                runtime_dir: root.join("run"),
                state_dir: root.join("state"),
            },
            root,
        }
    }

    /// Anwendungslogik im Prozess, ohne GPU.
    fn app(&self, secrets: Box<dyn SecretStore>) -> App {
        let app = App::with_secrets(
            self.dirs.clone(),
            self.paths.clone(),
            Supervisor::new(Default::default()),
            secrets,
        );
        app.set_telemetry_source(infvr_adapters::telemetry::source_by_name("none").unwrap());
        app.set_system_env(self.system(false));
        app
    }

    fn system(&self, container: bool) -> SystemEnv {
        SystemEnv {
            container,
            dev_root: self.root.join("dev"),
            model_root: self.root.join("modelle"),
            mountinfo: self.root.join("mountinfo"),
        }
    }
}

impl Drop for Env {
    fn drop(&mut self) {
        // gesperrte Ordner wieder freigeben, sonst lässt sich nicht aufräumen
        let _ = std::fs::set_permissions(
            self.root.join("gesperrt"),
            std::fs::Permissions::from_mode(0o755),
        );
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// Port 8000 belegt ein Test absichtlich; ein anderer vergleicht zwei Berichte, in denen der
/// Port vorkommt. Beide laufen deshalb nicht gleichzeitig.
static PORT_8000: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

async fn check(app: &App) -> SystemReport {
    let v = app.dispatch("system.check", Value::Null).await.unwrap();
    serde_json::from_value(v).unwrap()
}

fn area<'a>(r: &'a SystemReport, area: &str) -> Vec<&'a CheckItem> {
    r.items.iter().filter(|i| i.area == area).collect()
}

/// START-005/AK1: Zu jedem Bereich steht ein Ergebnis, bei jedem Mangel ein Satz zur
/// Abhilfe. START-005/AK5: ohne GPU, mit nicht beschreibbarem Verzeichnis und belegtem Port,
/// ermittelt mit den echten Sonden.
#[tokio::test]
async fn start_005_ak1_ak5_ohne_gpu_gesperrtes_verzeichnis_belegter_port() {
    let mut env = Env::new("mangel");
    let locked = env.root.join("gesperrt");
    std::fs::create_dir_all(&locked).unwrap();
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o555)).unwrap();
    env.dirs.data = locked.join("data");
    let app = env.app(Box::new(MemoryStore::default()));
    let registered = app
        .dispatch(
            "engines.register",
            json!({ "program": mock_engine(), "name": "Probe", "kind": "mock" }),
        )
        .await
        .unwrap();
    let _port_guard = PORT_8000.lock().await;
    let port: u16 = 8000;
    // Belegt ist der Port danach in jedem Fall: von diesem Test oder von jemand anderem.
    let _listener = std::net::TcpListener::bind(("127.0.0.1", port));

    let r = check(&app).await;
    for name in [
        "Betriebsart",
        "GPU",
        "Engines",
        "Verzeichnisse",
        "Ports",
        "Schlüsselbund",
    ] {
        assert!(
            !area(&r, name).is_empty(),
            "Bereich {name} fehlt\n{}",
            r.text
        );
    }
    for i in &r.items {
        if matches!(i.status, CheckStatus::Warning | CheckStatus::Error) {
            assert!(i.remedy.is_some(), "Mangel ohne Abhilfe: {i:?}");
        }
    }

    let gpu = area(&r, "GPU");
    assert_eq!(gpu[0].status, CheckStatus::Warning, "{}", r.text);
    assert!(gpu[0].detail.contains("keine GPU erkannt"));

    let engine = area(&r, "Engines");
    assert_eq!(engine[0].status, CheckStatus::Ok, "{}", r.text);
    assert!(engine[0].title.contains("Probe"));
    assert!(
        engine[0].detail.contains(
            registered["installation"]["detected_version"]
                .as_str()
                .unwrap()
        )
    );

    let data = area(&r, "Verzeichnisse")
        .into_iter()
        .find(|i| i.detail.contains(&locked.display().to_string()))
        .expect("Datenverzeichnis fehlt");
    assert_eq!(data.status, CheckStatus::Error, "{}", r.text);
    assert!(data.remedy.as_deref().unwrap().contains("INFVR_DATA_DIR"));
    let config = area(&r, "Verzeichnisse")
        .into_iter()
        .find(|i| i.detail.contains(&env.dirs.config.display().to_string()))
        .unwrap();
    assert_eq!(config.status, CheckStatus::Ok);

    let ports = area(&r, "Ports");
    let occupied = ports
        .iter()
        .find(|i| i.title.starts_with(&port.to_string()))
        .expect("Vorgabe-Port der registrierten Engine fehlt");
    assert_eq!(occupied.status, CheckStatus::Warning, "{}", r.text);
    assert!(occupied.detail.starts_with("belegt von"));

    assert!(r.has_errors());
    assert!(r.text.contains("Ergebnis: 1 Fehler"), "{}", r.text);
}

/// START-005/AK2: Im Container prüft sie, ob die GPU-Geräte durchgereicht und für den
/// Benutzer des Dienstes zugänglich sind; außerhalb spielt das keine Rolle.
#[tokio::test]
async fn start_005_ak2_geraete_im_container() {
    let env = Env::new("geraete");
    let app = env.app(Box::new(MemoryStore::default()));
    let dev = env.root.join("dev");
    std::fs::create_dir_all(dev.join("dri")).unwrap();

    // Container ohne durchgereichte Geräte (Profil cpu)
    app.set_system_env(env.system(true));
    let r = check(&app).await;
    assert!(area(&r, "Betriebsart")[0].detail.contains("im Container"));
    let none = r
        .items
        .iter()
        .find(|i| i.title == "Geräte im Container")
        .expect("Hinweis auf fehlende Geräte");
    assert_eq!(none.status, CheckStatus::Warning);

    // Geräte durchgereicht, eines davon für den Benutzer gesperrt
    std::fs::write(dev.join("kfd"), b"").unwrap();
    std::fs::write(dev.join("dri/renderD128"), b"").unwrap();
    std::fs::set_permissions(
        dev.join("dri/renderD128"),
        std::fs::Permissions::from_mode(0o000),
    )
    .unwrap();
    let r = check(&app).await;
    let find = |suffix: &str| {
        r.items
            .iter()
            .find(|i| i.title.ends_with(suffix))
            .unwrap_or_else(|| panic!("{suffix} fehlt\n{}", r.text))
    };
    assert_eq!(find("/kfd").status, CheckStatus::Ok);
    let render = find("/dri/renderD128");
    assert_eq!(render.status, CheckStatus::Error);
    assert!(render.detail.contains("nicht zugänglich"));
    assert!(render.remedy.is_some());

    // Dieselben Dateien außerhalb eines Containers: keine Geräteprüfung
    app.set_system_env(env.system(false));
    let r = check(&app).await;
    assert!(!r.items.iter().any(|i| i.title.ends_with("/kfd")));
    assert!(!r.text.contains("im Container"));
}

/// START-005/AK3: Der Bericht ist Text und enthält keine Geheimnisse, auch wenn welche
/// von außen mitgegeben und in der Oberfläche eingegeben wurden.
#[tokio::test]
async fn start_005_ak3_bericht_ohne_geheimnisse() {
    const TOKEN: &str = "hf_pruefung_93b1";
    const KEY: &str = "sk-pruefung-55e0";
    let env = Env::new("geheim");
    let store = EnvironmentStore::new(
        Box::new(|k| (k == "HF_TOKEN").then(|| TOKEN.to_string())),
        env.root.join("secrets"),
    );
    let app = env.app(Box::new(store));
    app.dispatch("secrets.set", json!({ "name": "api_key", "value": KEY }))
        .await
        .unwrap();

    let v = app.dispatch("system.check", Value::Null).await.unwrap();
    let raw = v.to_string();
    assert!(!raw.contains(TOKEN) && !raw.contains(KEY));
    let r: SystemReport = serde_json::from_value(v).unwrap();
    assert!(r.text.starts_with("InfVR "));
    for i in &r.items {
        assert!(r.text.contains(&i.title) && r.text.contains(&i.detail));
    }
    let store = area(&r, "Schlüsselbund");
    assert_eq!(store[0].status, CheckStatus::Info);
    assert!(store[0].detail.contains("nur bis zum Neustart"));
}

/// START-003/AK5: Die Oberfläche erfährt Betriebsart und eingehängte Modellordner.
#[tokio::test]
async fn start_003_ak5_auskunft_ueber_betriebsart_und_modellordner() {
    let env = Env::new("auskunft");
    let app = env.app(Box::new(MemoryStore::default()));
    let info: SystemInfo =
        serde_json::from_value(app.dispatch("system.info", Value::Null).await.unwrap()).unwrap();
    assert!(!info.container);
    assert!(info.model_mounts.is_empty());
    assert_eq!(info.version, env!("CARGO_PKG_VERSION"));
    assert!(
        !info.secrets_persistent,
        "Ablage im Speicher gilt als dauerhaft"
    );

    let models = env.root.join("modelle");
    std::fs::create_dir_all(models.join("llm")).unwrap();
    std::fs::write(models.join("llm/config.json"), b"{}").unwrap();
    std::fs::write(
        env.root.join("mountinfo"),
        format!(
            "1 0 0:1 / / rw - overlay overlay rw\n2 1 8:1 /a {} ro - ext4 /dev/sda1 rw\n",
            models.display()
        ),
    )
    .unwrap();
    app.set_system_env(env.system(true));
    let info: SystemInfo =
        serde_json::from_value(app.dispatch("system.info", Value::Null).await.unwrap()).unwrap();
    assert!(info.container);
    assert_eq!(info.model_root, models.display().to_string());
    assert_eq!(info.model_mounts.len(), 1);
    assert_eq!(info.model_mounts[0].path, models.display().to_string());
    assert!(!info.model_mounts[0].empty);
}

fn ctl(env: &Env, extra: &[&str]) -> std::process::Output {
    Command::new(CTL)
        .args([
            "--runtime-dir",
            &env.paths.runtime_dir.display().to_string(),
            "--state-dir",
            &env.paths.state_dir.display().to_string(),
        ])
        .args(extra)
        .env("INFVR_DAEMON", DAEMON)
        .output()
        .unwrap()
}

/// START-005/AK4: Der Befehl `infvr-ctl check` gibt denselben Bericht aus, den die
/// Oberfläche über die Schnittstelle erhält; bei einem Fehler endet er mit Exit-Code 1.
#[tokio::test]
async fn start_005_ak4_befehl_und_schnittstelle_liefern_dasselbe() {
    let _port_guard = PORT_8000.lock().await;
    for (name, broken) in [("gleich", false), ("fehler", true)] {
        let env = Env::new(name);
        let data = if broken {
            let locked = env.root.join("gesperrt");
            std::fs::create_dir_all(&locked).unwrap();
            std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o555)).unwrap();
            locked.join("data")
        } else {
            env.dirs.data.clone()
        };
        let args: Vec<String> = [
            "--idle-timeout-ms",
            "3000",
            "--secret-store",
            "memory",
            "--telemetry",
            "none",
            "--config-dir",
            &env.dirs.config.display().to_string(),
            "--cache-dir",
            &env.dirs.cache.display().to_string(),
            "--data-dir",
            &data.display().to_string(),
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let mut client = Client::connect_or_spawn_with(&env.paths, Path::new(DAEMON), &args)
            .await
            .unwrap();
        let pid = client.welcome.daemon_pid;
        let report: SystemReport = client.call("system.check", Value::Null).await.unwrap();
        assert_eq!(report.has_errors(), broken, "{}", report.text);

        let out = ctl(&env, &["check"]);
        assert_eq!(String::from_utf8_lossy(&out.stdout), report.text);
        assert_eq!(out.status.code(), Some(i32::from(broken)));

        drop(client);
        let _ = Command::new("kill").arg(pid.to_string()).status();
        let deadline = Instant::now() + Duration::from_secs(15);
        while Path::new(&format!("/proc/{pid}")).exists() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}
