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
            sys_root: PathBuf::from("/nicht-vorhanden/sys"),
            osrelease: PathBuf::from("/nicht-vorhanden/osrelease"),
            container_programs: Vec::new(),
            terminal: Default::default(),
            docker_contexts_meta: self.root.join("docker-contexts"),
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

/// Simulierte Container-Laufzeit hinter einem Startskript mit eigenem Zustand.
fn mock_runtime(root: &Path) -> (PathBuf, PathBuf) {
    let program = Path::new(DAEMON)
        .ancestors()
        .map(|a| a.join("mock-container"))
        .find(|p| p.is_file())
        .expect("mock-container nicht gefunden");
    let state = root.join("laufzeit");
    std::fs::create_dir_all(&state).unwrap();
    let wrapper = root.join("docker");
    std::fs::write(
        &wrapper,
        format!(
            "#!/bin/sh\nexport MOCK_CONTAINER_STATE='{}'\nexec '{}' \"$@\"\n",
            state.display(),
            program.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755)).unwrap();
    (wrapper, state)
}

/// START-007/AK1, AK3, AK4, AK5, AK6, AK8: Kernel, Bildschirme je GPU und freier Platz aus
/// hinterlegten Dateien, im kopierbaren Text; Voraussetzungen mit Schwere, Quelle und
/// Prüfstand, darunter ein Modulparameter.
#[tokio::test]
async fn start_007_ak1_ak3_ak4_ak5_ak6_ak8_tatsachen_des_rechners() {
    let env = Env::new("rechner");
    let app = env.app(Box::new(MemoryStore::default()));
    let drm = env.root.join("sys/class/drm");
    for (name, status) in [
        ("card0-DP-1", Some("connected\n")),
        ("card0-HDMI-A-1", Some("disconnected\n")),
        ("card1-DP-2", Some("disconnected\n")),
        ("card1", None),
        ("renderD128", None),
    ] {
        std::fs::create_dir_all(drm.join(name)).unwrap();
        if let Some(s) = status {
            std::fs::write(drm.join(name).join("status"), s).unwrap();
        }
    }
    std::fs::write(env.root.join("osrelease"), "7.0.3-12-generic\n").unwrap();
    let param = env.root.join("cwsr_enable");
    std::fs::write(&param, "0\n").unwrap();
    std::fs::create_dir_all(env.dirs.config.join("recipes")).unwrap();
    std::fs::write(
        env.dirs.config.join("recipes/mock.toml"),
        format!(
            r#"format = 1
engine = "mock"
title = "Simulierte Engine"

[[prerequisites]]
id = "cwsr"
title = "amdgpu: cwsr_enable"
kind = "file"
path = "{}"
expect = ["1", "Y"]
severity = "hint"
checked = false
source = "Steering-Brief vom 13.12.2026"
needed_for = ["start"]
"#,
            param.display()
        ),
    )
    .unwrap();
    let mut system = env.system(false);
    system.sys_root = env.root.join("sys");
    system.osrelease = env.root.join("osrelease");
    app.set_system_env(system);

    let r = check(&app).await;
    let find = |title: &str| {
        r.items
            .iter()
            .find(|i| i.title == title)
            .unwrap_or_else(|| panic!("{title} fehlt\n{}", r.text))
    };
    assert_eq!(find("Kernel").detail, "7.0.3-12-generic");
    assert_eq!(find("Bildschirm an card0").detail, "angeschlossen an DP-1");
    assert_eq!(
        find("Bildschirm an card1").detail,
        "kein Bildschirm angeschlossen"
    );
    let downloads = find("Freier Platz · Modellordner");
    assert!(downloads.detail.contains("/data/modelle: ") && downloads.detail.contains("frei"));
    assert!(
        find("Freier Platz · Datenverzeichnis")
            .detail
            .contains(" frei")
    );
    let cwsr = find("Simulierte Engine · amdgpu: cwsr_enable");
    for part in [
        "gefunden 0",
        "nötig für den Start",
        "Hinweis",
        "Angabe ungeprüft",
        "Quelle: Steering-Brief",
    ] {
        assert!(cwsr.detail.contains(part), "{part} fehlt: {}", cwsr.detail);
    }
    // AK6: alles im kopierbaren Text
    for part in [
        "Kernel: 7.0.3-12-generic",
        "card0: angeschlossen an DP-1",
        "gefunden 0",
    ] {
        assert!(r.text.contains(part), "{part} fehlt im Text\n{}", r.text);
    }
}

/// START-007/AK2, AK4, AK7: Laufzeit gefunden mit Version, Docker Desktop als Hinweis mit
/// Abhilfe, nicht erreichbar, nicht gefunden; freier Platz der Ablage der Laufzeit; Dienst im
/// Container.
#[tokio::test]
async fn start_007_ak2_ak4_ak7_container_laufzeit() {
    let env = Env::new("laufzeit");
    let app = env.app(Box::new(MemoryStore::default()));
    let (docker, state) = mock_runtime(&env.root);
    let docker_s = docker.display().to_string();
    let mut system = env.system(false);
    system.container_programs = vec![docker_s.clone(), "/nicht-vorhanden/podman".into()];
    app.set_system_env(system.clone());
    let title = format!("Container-Laufzeit {docker_s}");

    let r = check(&app).await;
    let find = |r: &SystemReport, title: &str| {
        r.items
            .iter()
            .find(|i| i.title == title)
            .cloned()
            .unwrap_or_else(|| panic!("{title} fehlt\n{}", r.text))
    };
    let rt = find(&r, &title);
    assert_eq!(rt.status, CheckStatus::Ok);
    assert!(rt.detail.contains("Version 29.1.3") && rt.detail.contains("ohne Administratorrechte"));
    let root = find(&r, &format!("Freier Platz · Ablage von {docker_s}"));
    assert!(
        root.detail.contains("laufzeit/root") && root.detail.contains(" frei"),
        "{}",
        root.detail
    );
    let podman = find(&r, "Container-Laufzeit /nicht-vorhanden/podman");
    assert_eq!(podman.status, CheckStatus::Info);
    assert!(podman.detail.contains("nicht gefunden"));
    assert!(!r.items.iter().any(|i| i.title == "Engines im Container"));

    std::fs::write(state.join("os"), "Docker Desktop\n").unwrap();
    let rt = find(&check(&app).await, &title);
    // E-044: ohne installierte Container-Engine ein Hinweis, mit Abhilfe bei erreichbarem Kontext default
    assert_eq!(rt.status, CheckStatus::Info);
    assert!(rt.detail.contains("virtuelle Maschine"));
    assert!(rt.remedy.unwrap().contains("Docker Desktop"));
    assert_eq!(
        rt.fix.as_ref().map(|f| f.prereq.as_str()),
        Some("docker-engine")
    );

    // Kontext default mit fehlenden Rechten → Gruppe docker & wechseln
    std::fs::write(state.join("default-denied"), "").unwrap();
    let rt = find(&check(&app).await, &title);
    assert_eq!(
        rt.fix.as_ref().map(|f| f.prereq.as_str()),
        Some("docker-engine-gruppe")
    );
    std::fs::remove_file(state.join("default-denied")).unwrap();

    // Kontext default nicht gestartet → Docker starten statt Wechsel-Knopf
    std::fs::write(state.join("default-unavailable"), "").unwrap();
    let rt = find(&check(&app).await, &title);
    assert_eq!(
        rt.fix.as_ref().map(|f| f.prereq.as_str()),
        Some("docker-starten")
    );
    std::fs::remove_file(state.join("default-unavailable")).unwrap();
    std::fs::remove_file(state.join("os")).unwrap();

    std::fs::write(state.join("unavailable"), "").unwrap();
    let rt = find(&check(&app).await, &title);
    assert_eq!(rt.status, CheckStatus::Warning);
    assert!(rt.detail.contains("nicht erreichbar"));
    assert!(rt.remedy.is_some());
    std::fs::remove_file(state.join("unavailable")).unwrap();

    system.container = true;
    app.set_system_env(system);
    let r = check(&app).await;
    let inside = find(&r, "Engines im Container");
    assert!(
        inside
            .remedy
            .unwrap()
            .contains("Server-Modus ohne Container")
    );
}

/// START-008/AK2, AK3, AK4 und AK5: Knopf mit dem Befehl der Distribution; `system.fix` öffnet ein
/// Terminal mit dem Befehl aus dem Rezept, nie aus der Anfrage; erfüllt, ohne Befehl, ohne
/// Bildschirm oder im Container wird abgelehnt bzw. gesperrt.
#[tokio::test]
async fn start_008_ak2_ak3_ak4_ak5_installieren_im_terminal() {
    let env = Env::new("installieren");
    let app = env.app(Box::new(MemoryStore::default()));
    let marker = env.root.join("installiert");
    let command = format!("touch {}", marker.display());
    std::fs::create_dir_all(env.dirs.config.join("recipes")).unwrap();
    std::fs::write(
        env.dirs.config.join("recipes/mock.toml"),
        format!(
            r#"format = 1
engine = "mock"
title = "Simulierte Engine"

[[prerequisites]]
id = "werkzeug"
title = "Werkzeug"
check = ["/nicht-vorhanden/werkzeug", "--version"]
needed_for = ["start"]

[prerequisites.hints]
debian = "{command}"
ubuntu = "{command}"
default = "Werkzeug installieren: https://example.org"

[[prerequisites]]
id = "nur-text"
title = "Nur Text"
check = ["/nicht-vorhanden/text", "--version"]
needed_for = ["start"]

[prerequisites.hints]
default = "von Hand installieren"

[[prerequisites]]
id = "da"
title = "Vorhanden"
check = ["sh", "-c", "echo 1.0"]
"#
        ),
    )
    .unwrap();
    // simuliertes Terminal: ruft wie `x-terminal-emulator -e` auf, ohne Bildschirm
    let terminal = env.root.join("terminal");
    let log = env.root.join("terminal.log");
    // Stub-Programme für docker/sudo, damit der Test weder Host-Docker noch sudo berührt.
    let stub_bin = env.root.join("stub-bin");
    std::fs::create_dir_all(&stub_bin).unwrap();
    for tool in ["docker", "sudo"] {
        let p = stub_bin.join(tool);
        std::fs::write(&p, "#!/bin/sh\nexit 0\n").unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    std::fs::write(
        &terminal,
        format!(
            "#!/bin/sh\n[ \"$1\" = -e ] && shift\nexport PATH='{}:'$PATH\nexec \"$@\" </dev/null >{} 2>&1\n",
            stub_bin.display(),
            log.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&terminal, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut system = env.system(false);
    system.terminal.display = Some(":0".into());
    system.terminal.program = Some(terminal.display().to_string());
    app.set_system_env(system.clone());
    // E-044: Mangel (Error) gilt für installierte Engines; mock zuerst registrieren.
    let mock_engine = Path::new(DAEMON)
        .ancestors()
        .map(|a| a.join("mock-engine"))
        .find(|p| p.is_file())
        .expect("mock-engine nicht gefunden");
    app.dispatch(
        "engines.register",
        json!({ "name": "Mock", "program": mock_engine.display().to_string() }),
    )
    .await
    .unwrap();

    // AK2: Knopf mit dem Befehl, nur wo einer für die Distribution hinterlegt ist
    let r = check(&app).await;
    let item = |r: &SystemReport, title: &str| {
        r.items
            .iter()
            .find(|i| i.title == format!("Simulierte Engine · {title}"))
            .cloned()
            .unwrap_or_else(|| panic!("{title} fehlt\n{}", r.text))
    };
    let tool = item(&r, "Werkzeug");
    assert_eq!(tool.status, CheckStatus::Error, "START-008/AK1");
    let fix = tool.fix.clone().unwrap();
    assert_eq!(fix.command, command);
    assert_eq!(fix.engine, "mock");
    assert!(fix.unavailable.is_none(), "{fix:?}");
    assert!(item(&r, "Nur Text").fix.is_none());

    // AK3: Terminal führt den Befehl aus und wartet auf eine Taste
    let call = |prereq: &str| {
        let app = app.clone();
        let prereq = prereq.to_string();
        async move {
            app.dispatch("system.fix", json!({ "engine": "mock", "prereq": prereq }))
                .await
        }
    };
    let opened = call("werkzeug").await.unwrap();
    assert_eq!(opened["command"], command.as_str());
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !(marker.exists()
        && std::fs::read_to_string(&log)
            .unwrap_or_default()
            .contains("Drücke eine beliebige Taste, um das Terminal zu schließen"))
    {
        assert!(std::time::Instant::now() < deadline, "Terminal lief nicht");
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    let shown = std::fs::read_to_string(&log).unwrap();
    assert!(
        shown.contains(&command) && shown.contains("Fertig."),
        "{shown}"
    );

    // AK4: nur Befehle aus dem Rezept; erfüllt oder ohne Befehl abgelehnt
    for (prereq, expected) in [
        ("da", "bereits erfüllt"),
        ("nur-text", "kein Installationsbefehl"),
        ("unbekannt", "unbekannte Voraussetzung"),
    ] {
        let e = call(prereq).await.unwrap_err();
        assert!(e.message.contains(expected), "{prereq}: {}", e.message);
    }
    // ein mitgeschickter Befehl wird nicht beachtet: ausgeführt wird der aus dem Rezept
    std::fs::remove_file(&marker).unwrap();
    let foreign = app
        .dispatch(
            "system.fix",
            json!({ "engine": "mock", "prereq": "werkzeug", "command": "false" }),
        )
        .await
        .unwrap();
    assert_eq!(foreign["command"], command.as_str());

    // AK5: ohne Bildschirm oder im Container gesperrt, mit Grund
    let mut headless = system.clone();
    headless.terminal.display = None;
    app.set_system_env(headless);
    let r = check(&app).await;
    let reason = item(&r, "Werkzeug").fix.unwrap().unavailable.unwrap();
    assert!(reason.contains("kein Bildschirm"), "{reason}");
    assert!(
        call("werkzeug")
            .await
            .unwrap_err()
            .message
            .contains("kein Bildschirm")
    );
    let mut boxed = system.clone();
    boxed.container = true;
    app.set_system_env(boxed);
    let r = check(&app).await;
    assert!(
        item(&r, "Werkzeug")
            .fix
            .unwrap()
            .unavailable
            .unwrap()
            .contains("Container")
    );
}

/// START-008/AK9 und AK4: Abhilfen der Rechnerprüfung öffnen ein Terminal mit dem Befehl, den
/// die Prüfung in diesem Moment anbietet; was sie nicht anbietet, lehnt der Dienst ab.
#[tokio::test]
async fn start_008_ak9_ak4_abhilfe_der_rechnerpruefung() {
    let env = Env::new("abhilfe-rechner");
    let app = env.app(Box::new(MemoryStore::default()));
    let (docker, state) = mock_runtime(&env.root);
    let terminal = env.root.join("terminal");
    let log = env.root.join("terminal.log");
    // Stub-Programme für docker/sudo, damit der Test weder Host-Docker noch sudo berührt.
    let stub_bin = env.root.join("stub-bin");
    std::fs::create_dir_all(&stub_bin).unwrap();
    for tool in ["docker", "sudo"] {
        let p = stub_bin.join(tool);
        std::fs::write(&p, "#!/bin/sh\nexit 0\n").unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    std::fs::write(
        &terminal,
        format!(
            "#!/bin/sh\n[ \"$1\" = -e ] && shift\nexport PATH='{}:'$PATH\nexec \"$@\" </dev/null >{} 2>&1\n",
            stub_bin.display(),
            log.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&terminal, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut system = env.system(false);
    system.container_programs = vec![docker.display().to_string()];
    system.terminal.display = Some(":0".into());
    system.terminal.program = Some(terminal.display().to_string());
    app.set_system_env(system);
    let call = |prereq: &str| {
        let app = app.clone();
        let prereq = prereq.to_string();
        async move {
            app.dispatch(
                "system.fix",
                json!({ "engine": "rechner", "prereq": prereq }),
            )
            .await
        }
    };
    let fixes = |r: SystemReport| -> Vec<(String, String)> {
        r.items
            .into_iter()
            .filter_map(|i| i.fix)
            .filter(|f| f.engine == "rechner")
            .map(|f| (f.prereq, f.label))
            .collect()
    };

    // Docker läuft normal: nichts angeboten, also abgelehnt
    assert!(fixes(check(&app).await).is_empty());
    let e = call("docker-engine").await.unwrap_err();
    assert!(e.message.contains("gerade nicht an"), "{}", e.message);

    for (file, prereq, label) in [
        ("os", "docker-engine", "Zur Docker Engine wechseln"),
        ("denied", "docker-gruppe", "Zur Gruppe docker hinzufügen"),
        ("unavailable", "docker-starten", "Docker starten"),
    ] {
        let path = state.join(file);
        std::fs::write(&path, "Docker Desktop\n").unwrap();
        assert_eq!(
            fixes(check(&app).await),
            vec![(prereq.to_string(), label.to_string())]
        );
        let _ = std::fs::remove_file(&log);
        let opened = call(prereq).await.unwrap();
        let command = opened["command"].as_str().unwrap().to_string();
        assert!(command.contains("docker"), "{command}");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while !std::fs::read_to_string(&log)
            .unwrap_or_default()
            .contains("Drücke eine beliebige Taste")
        {
            assert!(std::time::Instant::now() < deadline, "Terminal lief nicht");
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        assert!(std::fs::read_to_string(&log).unwrap().contains(&command));
        std::fs::remove_file(&path).unwrap();
    }
}

/// ENG-014/AK2, ENG-032/AK3, E-044: Die Installationsvorschau einer Container-Variante prüft
/// die Container-Laufzeit und bietet den Wechsel von Docker Desktop an; der Start des Bezugs
/// lehnt Docker Desktop ab, statt das Image in die virtuelle Maschine zu laden.
#[tokio::test]
async fn eng_014_ak2_container_install_sperrt_docker_desktop() {
    let env = Env::new("docker_install_sperre");
    let app = env.app(Box::new(MemoryStore::default()));
    let (docker, state) = mock_runtime(&env.root);
    let mut system = env.system(false);
    system.container_programs = vec![docker.display().to_string()];
    app.set_system_env(system);

    std::fs::write(state.join("os"), "Docker Desktop\n").unwrap();
    let preview = app
        .dispatch(
            "engines.install.preview",
            json!({ "kind": "radiance", "variant": "docker" }),
        )
        .await
        .unwrap();
    let checks = preview["checks"].as_array().unwrap();
    assert!(
        checks
            .iter()
            .any(|c| c["status"] == "error" && c["fix"]["prereq"] == "docker-engine"),
        "Docker Desktop muss in der Vorschau blockieren: {checks:?}"
    );

    let err = app
        .dispatch(
            "engines.install",
            json!({ "kind": "radiance", "variant": "docker", "version": "2.10.1" }),
        )
        .await
        .unwrap_err();
    assert!(
        err.message.contains("Docker Desktop"),
        "Bezug darf unter Docker Desktop nicht starten: {}",
        err.message
    );

    // Ohne Docker Desktop (native Docker Engine) blockiert die Vorschau nicht mehr.
    std::fs::remove_file(state.join("os")).unwrap();
    let preview = app
        .dispatch(
            "engines.install.preview",
            json!({ "kind": "radiance", "variant": "docker" }),
        )
        .await
        .unwrap();
    let checks = preview
        .get("checks")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    assert!(
        checks.iter().all(|c| c["status"] != "error"),
        "native Docker Engine darf nicht blockieren: {checks:?}"
    );
}
