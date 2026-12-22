//! Engines im Container gegen die simulierte Container-Laufzeit (ENG-025, ENG-026/AK4, AK7,
//! ENG-027; Spec v1.10 §2). Kein Test braucht Docker (ENG-025/AK7).
#![cfg(target_os = "linux")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{Duration, Instant};

use infvr_adapters::files::DataDirs;
use infvr_adapters::secrets::{MemoryStore, SecretStore};
use infvr_adapters::syscheck::SystemEnv;
use infvr_core::preset::ServerPreset;
use infvr_core::settings::ParamPath;
use infvr_core::state::StateKind;
use infvr_daemon::app::App;
use infvr_daemon::paths::Paths;
use infvr_daemon::protocol::Snapshot;
use infvr_daemon::supervisor::Supervisor;
use serde_json::{Value, json};
use uuid::Uuid;

const DAEMON: &str = env!("CARGO_BIN_EXE_infvr-daemon");

fn sibling(name: &str) -> PathBuf {
    Path::new(DAEMON)
        .ancestors()
        .map(|a| a.join(name))
        .find(|p| p.is_file())
        .unwrap_or_else(|| panic!("{name} nicht gefunden"))
}

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

struct Env {
    root: PathBuf,
    /// Zustand der simulierten Laufzeit
    rt: PathBuf,
    /// Aufrufprogramm der Laufzeit für diesen Test
    docker: PathBuf,
    app: App,
    children: Vec<Child>,
}

impl Env {
    fn new(name: &str) -> Env {
        let root = std::env::temp_dir().join(format!("infvr-ctr-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let rt = root.join("rt");
        std::fs::create_dir_all(&rt).unwrap();
        std::fs::create_dir_all(root.join("dev/dri")).unwrap();
        std::fs::write(root.join("dev/dri/renderD128"), b"").unwrap();
        let docker = root.join("docker");
        std::fs::write(
            &docker,
            format!(
                "#!/bin/sh\nexport MOCK_CONTAINER_STATE='{}'\nexport MOCK_CONTAINER_ENGINE='{}'\nexport MOCK_PULL_DELAY_MS=0\nexec '{}' \"$@\"\n",
                rt.display(),
                sibling("mock-engine").display(),
                sibling("mock-container").display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&docker, std::fs::Permissions::from_mode(0o755)).unwrap();
        let secrets = MemoryStore::default();
        secrets.set("hf", "hf_geheimer_wert").unwrap();
        let app = App::with_secrets(
            DataDirs {
                config: root.join("config"),
                cache: root.join("cache"),
                data: root.join("data"),
            },
            Paths {
                runtime_dir: root.join("run"),
                state_dir: root.join("state"),
            },
            Supervisor::new(Default::default()),
            Box::new(secrets),
        );
        app.set_telemetry_source(infvr_adapters::telemetry::source_by_name("none").unwrap());
        app.set_system_env(SystemEnv {
            container: false,
            dev_root: root.join("dev"),
            model_root: root.join("modelle"),
            mountinfo: root.join("mountinfo"),
            sys_root: PathBuf::from("/nicht-vorhanden/sys"),
            osrelease: PathBuf::from("/nicht-vorhanden/osrelease"),
            container_programs: Vec::new(),
            terminal: Default::default(),
            docker_contexts_meta: root.join("docker-contexts"),
        });
        Env {
            root,
            rt,
            docker,
            app,
            children: Vec::new(),
        }
    }

    fn docker(&self, args: &[&str]) -> std::process::Output {
        Command::new(&self.docker).args(args).output().unwrap()
    }

    fn pull(&self, image: &str) {
        let out = self.docker(&["pull", image]);
        assert!(out.status.success(), "{out:?}");
    }

    /// Zweiter Endpunkt („default“) mit eigenem Zustand; der aktive Endpunkt heißt
    /// `active` (ENG-033). Der Wrapper kennt dann beide Zustände.
    fn two_endpoints(&mut self, active: &str) {
        let default_rt = self.root.join("rt-default");
        std::fs::create_dir_all(&default_rt).unwrap();
        std::fs::write(self.rt.join("active"), active).unwrap();
        std::fs::write(
            &self.docker,
            format!(
                "#!/bin/sh\nexport MOCK_CONTAINER_STATE='{}'\nexport MOCK_CONTAINER_STATE_DEFAULT='{}'\nexport MOCK_CONTAINER_ENGINE='{}'\nexport MOCK_PULL_DELAY_MS=0\nexec '{}' \"$@\"\n",
                self.rt.display(),
                default_rt.display(),
                sibling("mock-engine").display(),
                sibling("mock-container").display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&self.docker, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// Pullt ein Image direkt in den genannten Zustandsordner
    fn pull_into(&self, state: &Path, image: &str) {
        let out = Command::new(sibling("mock-container"))
            .env("MOCK_CONTAINER_STATE", state)
            .env("MOCK_CONTAINER_ENGINE", sibling("mock-engine"))
            .env("MOCK_PULL_DELAY_MS", "0")
            .args(["pull", image])
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{:?}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    /// Aufrufe, die im Zustand des Endpunkts „default“ vermerkt sind (ENG-033)
    fn default_calls(&self) -> Vec<Vec<String>> {
        std::fs::read_to_string(self.root.join("rt-default/calls.log"))
            .unwrap_or_default()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    /// Container im Zustand des Endpunkts „default"
    fn default_running(&self, name: &str) -> bool {
        self.root.join("rt-default/containers").join(name).exists()
    }

    /// Vermerkte Aufrufe beider Endpunkte leeren (nur für die Tests, ENG-033)
    fn clear_calls(&self) {
        let _ = std::fs::write(self.rt.join("calls.log"), "");
        let _ = std::fs::write(self.root.join("rt-default/calls.log"), "");
    }

    /// Alle Aufrufe der Laufzeit bisher
    fn calls(&self) -> Vec<Vec<String>> {
        std::fs::read_to_string(self.rt.join("calls.log"))
            .unwrap_or_default()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    fn running(&self, name: &str) -> bool {
        self.rt.join("containers").join(name).exists()
    }

    /// Container, den ein früherer Lauf hinterlassen hat: ein schlafender Prozess
    fn fake_container(&mut self, name: &str, label: &str) -> u32 {
        let child = Command::new("sleep")
            .arg("300")
            .process_group(0)
            .spawn()
            .unwrap();
        let pid = child.id();
        std::fs::create_dir_all(self.rt.join("containers")).unwrap();
        std::fs::write(
            self.rt.join("containers").join(name),
            format!("{pid}\n{label}\n"),
        )
        .unwrap();
        self.children.push(child);
        pid
    }

    async fn call(&self, method: &str, p: Value) -> Result<Value, String> {
        self.app.dispatch(method, p).await.map_err(|e| e.message)
    }

    async fn register(&self, image: &str, options: &str) -> Result<Value, String> {
        self.call(
            "engines.register",
            json!({
                "image": image,
                "name": "Mock im Container",
                "kind": "mock",
                "container_program": self.docker,
                "options": options,
            }),
        )
        .await
    }

    async fn status(&self) -> Snapshot {
        serde_json::from_value(self.call("status", Value::Null).await.unwrap()).unwrap()
    }

    async fn wait(&self, kind: StateKind) -> Snapshot {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            let s = self.status().await;
            if s.state.kind() == kind {
                return s;
            }
            assert!(
                Instant::now() < deadline,
                "Zustand {kind:?} nicht erreicht: {:?}\n{}",
                s.state,
                s.lines.join("\n")
            );
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }
}

impl Drop for Env {
    fn drop(&mut self) {
        for c in &mut self.children {
            let _ = c.kill();
            let _ = c.wait();
        }
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

trait GroupExt {
    fn process_group(&mut self, pgid: i32) -> &mut Self;
}
impl GroupExt for Command {
    fn process_group(&mut self, pgid: i32) -> &mut Self {
        std::os::unix::process::CommandExt::process_group(self, pgid)
    }
}

fn alive(pid: u32) -> bool {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
    // Zombies zählen nicht
    !stat.is_empty() && !stat.contains(") Z ")
}

fn preset(engine: Uuid, port: u16) -> ServerPreset {
    let mut p = ServerPreset::new(Uuid::new_v4(), "Container", engine);
    p.settings.model_ref = Some("org/model".into());
    p.settings.set(ParamPath::top("--port"), json!(port));
    p
}

fn id_of(v: &Value) -> Uuid {
    serde_json::from_value(v["installation"]["id"].clone()).unwrap()
}

/// Containername aus der Vorschau (`--name infvr-engine-<Kennung>`)
fn name_in(line: &str) -> String {
    line.split_whitespace()
        .skip_while(|w| *w != "--name")
        .nth(1)
        .unwrap()
        .to_string()
}

async fn preview(env: &Env, p: &ServerPreset, reveal: bool) -> String {
    env.call("command.preview", json!({ "preset": p, "reveal": reveal }))
        .await
        .unwrap()["line"]
        .as_str()
        .unwrap()
        .to_string()
}

/// ENG-025/AK1, ENG-027/AK1: Ein vorhandenes Image wird als Installation mit Laufzeit
/// „Container“ registriert; die Version stammt aus einem kurzlebigen Container ohne Netz.
/// ENG-025/AK2, AK3, AK5: Start, Bereitschaft, Ausgabe und Stopp wie lokal; der Port nur an
/// der Adresse des Presets; nach dem Stopp ist der Container beendet und entfernt.
#[tokio::test]
async fn eng_025_ak1_ak2_ak3_ak5_start_und_stopp_im_container() {
    let env = Env::new("start");
    env.pull("example/mock:1");
    let v = env.register("example/mock:1", "").await.unwrap();
    let inst = &v["installation"];
    assert_eq!(inst["runtime"], "container");
    assert_eq!(inst["container"]["image"], "example/mock:1");
    // ENG-028/AK4: Kennung in der Registry, mit dem Namen des Images
    assert!(
        inst["container"]["digest"]
            .as_str()
            .unwrap()
            .starts_with("example/mock@sha256:")
    );
    assert_eq!(
        inst["container"]["program"].as_str().unwrap(),
        env.docker.display().to_string()
    );
    assert!(inst["detected_version"].as_str().unwrap().len() > 2);
    let digest = inst["container"]["digest"].as_str().unwrap().to_string();
    let probe = env
        .calls()
        .into_iter()
        .find(|c| c.last().map(String::as_str) == Some("--version"))
        .expect("Versionsabfrage im Container");
    assert_eq!(
        probe,
        [
            "run",
            "--rm",
            "--pull",
            "never",
            "--network",
            "none",
            &digest,
            "--version"
        ]
    );

    let port = free_port();
    let p = preset(id_of(&v), port);
    let line = preview(&env, &p, false).await;
    assert!(
        line.starts_with(&format!(
            "{} run --rm --pull never --name infvr-engine-",
            env.docker.display()
        )),
        "{line}"
    );
    assert!(
        line.contains(&format!(" -p 127.0.0.1:{port}:{port} ")),
        "{line}"
    );
    let name = name_in(&line);

    env.call("server.start", json!({ "preset": p }))
        .await
        .unwrap();
    let snap = env.wait(StateKind::Ready).await;
    assert!(env.running(&name));
    // ENG-025/AK2: die Ausgabe des Containers ist die Terminalausgabe
    assert!(
        snap.lines
            .iter()
            .any(|l| l.contains("mock-engine") && l.contains("startet")),
        "{}",
        snap.lines.join("\n")
    );
    // ENG-025/AK5: erreichbar an der Adresse des Presets
    let health = std::net::TcpStream::connect(("127.0.0.1", port));
    assert!(health.is_ok());

    env.call("stop", Value::Null).await.unwrap();
    env.wait(StateKind::Idle).await;
    assert!(
        !env.running(&name),
        "Container nach dem Stopp noch vorhanden"
    );
    assert!(
        env.calls()
            .iter()
            .any(|c| c.len() == 4 && c[0] == "stop" && c[1] == "-t" && c[3] == name),
        "{:?}",
        env.calls()
    );
}

/// ENG-025/AK4: Verbliebene Container mit der Marke des Dienstes entfernt er beim Start.
/// ENG-025/AK6: Ein Container gleichen Namens aus einem früheren Lauf geht vor dem Start.
#[tokio::test]
async fn eng_025_ak4_ak6_reste_und_gleichnamiger_container() {
    let mut env = Env::new("reste");
    env.pull("example/mock:1");
    let v = env.register("example/mock:1", "").await.unwrap();
    let port = free_port();
    let p = preset(id_of(&v), port);
    let name = name_in(&preview(&env, &p, false).await);
    let service = name.trim_start_matches("infvr-engine-").to_string();

    let ours = env.fake_container("alt-1", &format!("infvr.dienst={service}"));
    let foreign = env.fake_container("fremd", "infvr.dienst=anderer-dienst");
    let removed = env.app.remove_container_leftovers().await;
    assert_eq!(removed, ["alt-1"]);
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(!alive(ours), "Rest des Dienstes läuft noch");
    assert!(alive(foreign), "fremder Container wurde angetastet");

    let stale = env.fake_container(&name, "irgendwas");
    env.call("server.start", json!({ "preset": p }))
        .await
        .unwrap();
    env.wait(StateKind::Ready).await;
    assert!(
        !alive(stale),
        "gleichnamiger Container wurde nicht entfernt"
    );
    let rm = env
        .calls()
        .iter()
        .position(|c| c == &["rm", "-f", name.as_str()])
        .expect("rm -f vor dem Start");
    let run = env
        .calls()
        .iter()
        .rposition(|c| c.first().map(String::as_str) == Some("run") && c.contains(&name))
        .unwrap();
    assert!(rm < run);
    env.call("stop", Value::Null).await.unwrap();
    env.wait(StateKind::Idle).await;
}

/// ENG-027/AK2: Schema unter der Kennung des Image-Inhalts zwischengespeichert; ein anderes
/// Image führt zu einer neuen Ermittlung. ENG-027/AK3: Fehlt das Image, nennt die Meldung den
/// Bezug; geladen wird nichts von selbst.
#[tokio::test]
async fn eng_027_ak2_ak3_schema_aus_dem_image() {
    let env = Env::new("schema");
    let e = env.register("example/fehlt:1", "").await.unwrap_err();
    assert!(e.contains("nicht vorhanden") && e.contains("laden"), "{e}");
    assert!(!env.calls().iter().any(|c| c[0] == "pull"));

    env.pull("example/mock:1");
    let v = env.register("example/mock:1", "").await.unwrap();
    let id = id_of(&v);
    let introspections = |env: &Env| {
        env.calls()
            .iter()
            .filter(|c| c[0] == "run" && c.contains(&"introspect".to_string()))
            .count()
    };
    let s = env
        .call("engines.schema", json!({ "id": id }))
        .await
        .unwrap();
    assert!(!s["schema"]["sections"].as_array().unwrap().is_empty());
    let first = introspections(&env);
    assert_eq!(first, 1, "{:?}", env.calls());
    env.call("engines.schema", json!({ "id": id }))
        .await
        .unwrap();
    assert_eq!(introspections(&env), 1, "zweite Abfrage ohne Container");

    // anderes Image unter derselben Marke: erst nach der Aktualisierung der Installation
    env.pull("example/mock:1");
    env.call("engines.schema", json!({ "id": id }))
        .await
        .unwrap();
    assert_eq!(introspections(&env), 1, "die Installation behält ihr Image");
    let info = env.docker(&["image", "inspect", "example/mock:1"]);
    let new_id = serde_json::from_slice::<Value>(&info.stdout).unwrap()[0]["Id"].clone();
    let mut inst = v["installation"].clone();
    assert_ne!(inst["container"]["digest"], new_id);
    inst["container"]["digest"] = new_id.clone();
    env.call("engines.update", json!({ "installation": inst }))
        .await
        .unwrap();
    env.call("engines.schema", json!({ "id": id }))
        .await
        .unwrap();
    assert_eq!(introspections(&env), 2);
    let last = env
        .calls()
        .into_iter()
        .rfind(|c| c.contains(&"introspect".to_string()))
        .unwrap();
    assert!(
        last.contains(&new_id.as_str().unwrap().to_string()),
        "{last:?}"
    );
}

/// ENG-025/AK8: Ist die Laufzeit nicht erreichbar, nennt die Prüfung vor dem Start das mit
/// Hinweis. ENG-026/AK7: Eine fehlende Gerätedatei verhindert den Start mit Abhilfe.
/// ENG-026/AK4: Die Vorschau zeigt den Befehl der Laufzeit; ein Geheimnis nur mit Namen.
#[tokio::test]
async fn eng_025_ak8_eng_026_ak4_ak7_pruefung_und_vorschau() {
    let env = Env::new("pruefung");
    let fehlt = env.root.join("dev/fehlt");
    std::fs::create_dir_all(env.root.join("config/recipes")).unwrap();
    std::fs::write(
        env.root.join("config/recipes/mock.toml"),
        format!(
            r#"format = 1
engine = "mock"
title = "Simulierte Engine"

[[variants]]
id = "geraete"
title = "Mit Geräten"
runtime = "container"
source = "Test"
checked = "Test, 13.12.2026"

[variants.container]
image = "example/mock:1"
devices = ["{{render}}", "{fehlt}"]
group_add = ["{{gid:{{render}}}}"]
needs_space = [{{ path = "{cache}", bytes = 45000000000, why = "Gewichte beim ersten Start" }}]
"#,
            fehlt = fehlt.display(),
            cache = env.root.join("cache").display()
        ),
    )
    .unwrap();
    env.pull("example/mock:1");
    let v = env.register("example/mock:1", "geraete").await.unwrap();
    let mut p = preset(id_of(&v), free_port());
    p.settings.secret_env.insert("HF_TOKEN".into(), "hf".into());

    // ENG-026/AK4
    for reveal in [false, true] {
        let line = preview(&env, &p, reveal).await;
        assert!(line.contains(" -e HF_TOKEN "), "{line}");
        assert!(!line.contains("hf_geheimer_wert"), "{line}");
        assert!(
            line.contains(&format!(
                " --device {} --device {} --group-add ",
                env.root.join("dev/dri/renderD128").display(),
                fehlt.display()
            )),
            "{line}"
        );
    }

    // ENG-026/AK7
    let e = env
        .call("server.start", json!({ "preset": p }))
        .await
        .unwrap_err();
    assert!(e.contains("Gerätedatei") && e.contains("fehlt"), "{e}");
    assert!(
        !env.calls()
            .iter()
            .any(|c| c[0] == "run" && c.contains(&"--name".to_string()))
    );
    env.call("acknowledge", Value::Null).await.ok();

    // ENG-029/AK6: Platzbedarf laut Rezept und freier Platz
    std::fs::write(&fehlt, b"").unwrap();
    let r = env
        .call("server.start", json!({ "preset": p }))
        .await
        .unwrap();
    let warnings = r["warnings"].as_array().unwrap();
    assert!(
        warnings.iter().any(|w| w
            .as_str()
            .unwrap()
            .contains("Platzbedarf laut Rezept 45.0 GB")
            && w.as_str().unwrap().contains("frei: ")),
        "{warnings:?}"
    );
    env.wait(StateKind::Ready).await;
    env.call("stop", Value::Null).await.unwrap();
    env.wait(StateKind::Idle).await;

    // ENG-025/AK8
    std::fs::write(env.rt.join("unavailable"), b"").unwrap();
    let e = env
        .call("server.start", json!({ "preset": p }))
        .await
        .unwrap_err();
    assert!(e.contains("nicht erreichbar"), "{e}");
    assert!(
        e.contains("installiert und ändert die Container-Laufzeit nicht"),
        "{e}"
    );
}

/// ENG-025/AK4: Endet der Dienst unerwartet (SIGKILL), endet der Container innerhalb der
/// Frist nach PROC-008; der Wächter entfernt ihn.
#[tokio::test]
async fn eng_025_ak4_dienst_endet_unerwartet() {
    use infvr_daemon::client::Client;
    let env = Env::new("kill");
    env.pull("example/mock:1");
    let paths = Paths {
        runtime_dir: env.root.join("drun"),
        state_dir: env.root.join("dstate"),
    };
    let args: Vec<String> = [
        "--idle-timeout-ms",
        "500",
        "--config-dir",
        &env.root.join("dconfig").display().to_string(),
        "--cache-dir",
        &env.root.join("dcache").display().to_string(),
        "--data-dir",
        &env.root.join("ddata").display().to_string(),
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    let mut c = Client::connect_or_spawn_with(&paths, Path::new(DAEMON), &args)
        .await
        .unwrap();
    let daemon = c.welcome.daemon_pid;
    let v: Value = c
        .call(
            "engines.register",
            json!({
                "image": "example/mock:1",
                "name": "Mock",
                "kind": "mock",
                "container_program": env.docker,
            }),
        )
        .await
        .unwrap();
    let mut p = preset(id_of(&v), free_port());
    p.settings.set(ParamPath::top("--port"), json!(free_port()));
    let line: Value = c
        .call("command.preview", json!({ "preset": p }))
        .await
        .unwrap();
    let name = name_in(line["line"].as_str().unwrap());
    let _: Value = c
        .call("server.start", json!({ "preset": p }))
        .await
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(20);
    while c.status().await.unwrap().state.kind() != StateKind::Ready {
        assert!(Instant::now() < deadline, "nicht bereit");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(env.running(&name));
    drop(c);
    Command::new("kill")
        .args(["-9", &daemon.to_string()])
        .status()
        .unwrap();
    // Frist der simulierten Engine 10 s (PROC-002), dazu Spielraum
    let deadline = Instant::now() + Duration::from_secs(20);
    while env.running(&name) {
        assert!(
            Instant::now() < deadline,
            "Container läuft nach dem Ende des Dienstes weiter"
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// ENG-029/AK1: Nach dem Registrieren des Images ist Paiton ohne weitere Angaben startbar.
/// ENG-029/AK3: Ohne auswertbare Hilfe gilt die Parameterliste des Rezepts mit Vermerk.
/// ENG-029/AK4: Freitext-Argumente verhindern den Start nicht.
#[tokio::test]
async fn eng_029_ak1_ak3_ak4_paiton_mit_simuliertem_image() {
    let env = Env::new("paiton");
    // Rezept wie mitgeliefert, nur ohne /dev/kfd, das es im Testcontainer nicht gibt
    let shipped = infvr_adapters::engines::by_kind("paiton")
        .unwrap()
        .default_recipe()
        .unwrap()
        .replace(
            r#"devices = ["/dev/kfd", "{render}"]"#,
            r#"devices = ["{render}"]"#,
        )
        .replace(
            r#"group_add = ["{gid:/dev/kfd}", "{gid:{render}}"]"#,
            r#"group_add = ["{gid:{render}}"]"#,
        );
    std::fs::create_dir_all(env.root.join("config/recipes")).unwrap();
    std::fs::write(env.root.join("config/recipes/paiton.toml"), shipped).unwrap();
    env.pull("example/paiton:qwen4-test");
    let v = env
        .call(
            "engines.register",
            json!({
                "image": "example/paiton:qwen4-test",
                "name": "Paiton",
                "kind": "paiton",
                "container_program": env.docker,
                "options": "qwen4-35b",
            }),
        )
        .await
        .unwrap();
    let inst = &v["installation"];
    assert_eq!(inst["kind"], "paiton");
    assert_eq!(inst["detected_version"], "qwen4-test");
    let cache = inst["container"]["inputs"]["cache"].as_str().unwrap();
    assert!(
        cache.ends_with("/paiton-models/qwen4-35b") && !cache.contains("{home}"),
        "{cache}"
    );

    let s = env
        .call("engines.schema", json!({ "id": id_of(&v) }))
        .await
        .unwrap();
    assert_eq!(s["schema"]["source"], "recipe");
    let text = s["schema"].to_string();
    assert!(
        text.contains("aus dem Rezept, nicht aus der Engine ermittelt"),
        "{text}"
    );

    let mut p = ServerPreset::new(Uuid::new_v4(), "Paiton", id_of(&v));
    p.settings.set(ParamPath::top("--weights"), json!("4bit"));
    p.settings.raw_extra = vec!["--gibt-es-in-keiner-liste".into()];
    let line = preview(&env, &p, false).await;
    assert!(line.contains(" -p 127.0.0.1:8000:8000 "), "{line}");
    assert!(
        line.ends_with("--weights 4bit --gibt-es-in-keiner-liste"),
        "{line}"
    );
    let r = env
        .call("server.start", json!({ "preset": p }))
        .await
        .unwrap();
    assert!(
        r["warnings"]
            .to_string()
            .contains("Platzbedarf laut Rezept")
    );
    env.wait(StateKind::Ready).await;
    env.call("stop", Value::Null).await.unwrap();
    env.wait(StateKind::Idle).await;
}

/// ENG-030/AK6: Voraussetzungen „für den Start“ prüft die Prüfung vor dem Start; „blockiert“
/// verweigert mit Abhilfe, „Hinweis“ meldet nur.
#[tokio::test]
async fn eng_030_ak6_voraussetzungen_vor_dem_start() {
    let env = Env::new("voraus");
    let param = env.root.join("cwsr_enable");
    std::fs::write(&param, "0\n").unwrap();
    let recipe = |severity: &str| {
        format!(
            r#"format = 1
engine = "mock"
title = "Simulierte Engine"

[[prerequisites]]
id = "cwsr"
title = "Modulparameter cwsr_enable"
kind = "file"
path = "{}"
expect = ["1", "Y"]
severity = "{severity}"
source = "Test"
needed_for = ["start"]

[prerequisites.hints]
default = "Modulparameter setzen und neu starten."
"#,
            param.display()
        )
    };
    std::fs::create_dir_all(env.root.join("config/recipes")).unwrap();
    std::fs::write(env.root.join("config/recipes/mock.toml"), recipe("block")).unwrap();
    env.pull("example/mock:1");
    let v = env.register("example/mock:1", "").await.unwrap();
    let p = preset(id_of(&v), free_port());
    let e = env
        .call("server.start", json!({ "preset": p }))
        .await
        .unwrap_err();
    assert!(
        e.contains("cwsr_enable") && e.contains("Modulparameter setzen"),
        "{e}"
    );
    env.call("acknowledge", Value::Null).await.ok();

    std::fs::write(env.root.join("config/recipes/mock.toml"), recipe("hint")).unwrap();
    let r = env
        .call("server.start", json!({ "preset": p }))
        .await
        .unwrap();
    assert!(r["warnings"].to_string().contains("cwsr_enable"), "{r}");
    env.wait(StateKind::Ready).await;
    env.call("stop", Value::Null).await.unwrap();
    env.wait(StateKind::Idle).await;
}

/// ENG-033/AK2, AK5: Das Image liegt nur auf dem Endpunkt „default“, während die Laufzeit
/// den Kontext „desktop“ aktiv hat. Registrierung, Start, Stopp und Entfernen laufen auf
/// „default“, ohne dass sich der aktive Kontext ändert; Start und Registrierung nennen
/// den Endpunkt.
#[tokio::test]
async fn eng_033_ak2_ak5_image_nur_auf_anderem_endpunkt() {
    let mut env = Env::new("fallback");
    env.two_endpoints("desktop");
    env.pull_into(&env.root.join("rt-default"), "example/mock:1");

    let v = env.register("example/mock:1", "").await.unwrap();
    assert!(
        v["notice"].as_str().is_some_and(|n| n.contains("default")),
        "{v}"
    );
    let port = free_port();
    let p = preset(id_of(&v), port);

    let result = env
        .call("server.start", json!({ "preset": p }))
        .await
        .unwrap();
    let warnings = result["warnings"].as_array().unwrap();
    assert!(
        warnings
            .iter()
            .any(|w| w.as_str().is_some_and(|w| w.contains("default"))),
        "{warnings:?}"
    );
    env.wait(StateKind::Ready).await;

    // Der Startbefehl trug den Endpunkt (nicht der Prüfaufruf der Registrierung, der kein
    // `--name` trägt)
    let dcalls = env.default_calls();
    let run = dcalls
        .iter()
        .find(|c| {
            body(c).first().map(String::as_str) == Some("run") && c.iter().any(|a| a == "--name")
        })
        .cloned()
        .expect("run auf dem Endpunkt „default“");
    assert_eq!(
        &run[0..2],
        &["--context".to_string(), "default".to_string()],
        "{run:?}"
    );
    let name = name_in(&run[2..].join(" "));
    assert!(env.default_running(&name), "Container läuft auf „default“");

    // Der aktive Endpunkt wurde nicht zum Starten benutzt und nicht verändert
    assert!(
        env.calls()
            .iter()
            .all(|c| c.first().map(String::as_str) != Some("run")),
        "{:?}",
        env.calls()
    );
    let active = env.docker(&["context", "show"]);
    assert_eq!(String::from_utf8_lossy(&active.stdout).trim(), "desktop");

    // Stopp und Entfernen nutzen denselben Endpunkt
    env.call("stop", Value::Null).await.unwrap();
    env.wait(StateKind::Idle).await;
    let calls = env.default_calls();
    assert!(
        calls
            .iter()
            .any(|c| body(c).first().map(String::as_str) == Some("stop")),
        "{calls:?}"
    );
    assert!(
        calls.iter().any(|c| body(c) == ["rm", "-f", name.as_str()]),
        "{calls:?}"
    );
    assert!(!env.default_running(&name));
}

/// Entfernt das Präfix `--context <name>` aus einem vermerkten Aufruf: mock-container
/// vermerkt die rohen Argumente, Aufrufe ohne Endpunkt beginnen direkt mit dem Befehl
/// (ENG-033).
fn body(c: &[String]) -> &[String] {
    match c.first().map(String::as_str) {
        Some("--context") if c.len() > 2 => &c[2..],
        _ => c,
    }
}

/// ENG-033/AK1: Kontexte aus den Meta-Dateien werden entdeckt; das Image liegt auf einem
/// entdeckten Kontext, nicht auf „default“.
#[tokio::test]
async fn eng_033_ak1_kontexte_aus_den_meta() {
    let mut env = Env::new("meta");
    env.two_endpoints("desktop");
    let other_rt = env.root.join("rt-other");
    std::fs::create_dir_all(&other_rt).unwrap();
    // Wrapper ergänzt um den zweiten Kandidaten
    std::fs::write(
        &env.docker,
        format!(
            "#!/bin/sh\nexport MOCK_CONTAINER_STATE='{}'\nexport MOCK_CONTAINER_STATE_DEFAULT='{}'\nexport MOCK_CONTAINER_STATE_OTHER='{}'\nexport MOCK_CONTAINER_ENGINE='{}'\nexport MOCK_PULL_DELAY_MS=0\nexec '{}' \"$@\"\n",
            env.rt.display(),
            env.root.join("rt-default").display(),
            other_rt.display(),
            sibling("mock-engine").display(),
            sibling("mock-container").display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&env.docker, std::fs::Permissions::from_mode(0o755)).unwrap();
    let meta = env.root.join("docker-contexts");
    for ctx in ["default", "desktop", "other"] {
        let dir = meta.join(ctx);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("meta.json"),
            format!(
                r#"{{"Name":"{ctx}","Metadata":{{}},"Endpoints":{{"docker":{{"Host":"unix:///socket/{ctx}"}}}}}}"#
            ),
        )
        .unwrap();
    }
    env.pull_into(&other_rt, "example/mock:1");

    let v = env.register("example/mock:1", "").await.unwrap();
    assert!(
        v["notice"].as_str().is_some_and(|n| n.contains("other")),
        "{v}"
    );
    let p = preset(id_of(&v), free_port());
    let r = env
        .call("server.start", json!({ "preset": p }))
        .await
        .unwrap();
    assert!(r["warnings"].to_string().contains("other"), "{r}");
    env.wait(StateKind::Ready).await;
    env.call("stop", Value::Null).await.unwrap();
    env.wait(StateKind::Idle).await;
}

/// ENG-033/AK3: Ist das Image auf keinem Endpunkt vorhanden, verweigert der Start mit der
/// gewohnten Meldung; geladen wird nichts.
#[tokio::test]
async fn eng_033_ak3_image_uberall_fehlend() {
    let mut env = Env::new("nowhere");
    env.two_endpoints("desktop");
    env.pull_into(&env.root.join("rt-default"), "example/mock:1");
    let v = env.register("example/mock:1", "").await.unwrap();
    // danach verschwindet das Image vom einzigen Endpunkt, auf dem es liegt
    env.docker(&["--context", "default", "image", "rm", "example/mock:1"]);
    env.clear_calls();
    let p = preset(id_of(&v), free_port());
    let e = env
        .call("server.start", json!({ "preset": p }))
        .await
        .unwrap_err();
    assert!(e.contains("nicht vorhanden") && e.contains("laden"), "{e}");
    // Der eigentliche Start trägt `--name`; die Prüfaufrufe der Schema-Ermittlung nicht
    let base = env.calls();
    let other = env.default_calls();
    let started = base
        .iter()
        .chain(other.iter())
        .any(|c| c.iter().any(|a| a == "--name"));
    assert!(
        !started,
        "es wurde nichts gestartet: {:?} {:?}",
        base, other
    );
}

/// ENG-033/AK4: Liegt das Image im aktiven Endpunkt, bleibt alles wie bisher – es wird
/// kein Endpunkt abgefragt und keiner in die Befehlszeile geschrieben.
#[tokio::test]
async fn eng_033_ak4_kein_endpunkt_wenn_image_da() {
    let mut env = Env::new("aktuell");
    env.two_endpoints("desktop");
    env.pull("example/mock:1");
    let v = env.register("example/mock:1", "").await.unwrap();
    assert!(v["notice"].is_null(), "{v}");
    let p = preset(id_of(&v), free_port());
    env.call("server.start", json!({ "preset": p }))
        .await
        .unwrap();
    env.wait(StateKind::Ready).await;
    let calls = env.calls();
    let run = calls
        .iter()
        .find(|c| c.first().map(String::as_str) == Some("run"))
        .cloned()
        .expect("run im aktiven Endpunkt");
    assert!(!run.iter().any(|a| a == "--context"), "{run:?}");
    // Es wurde kein anderer Endpunkt abgefragt
    assert!(
        env.default_calls()
            .iter()
            .all(|c| !c.iter().any(|a| a == "inspect" || a == "pull")),
        "Kein Endpunkt sollte abgefragt werden, {:?}",
        env.default_calls()
    );
    env.call("stop", Value::Null).await.unwrap();
    env.wait(StateKind::Idle).await;
}

/// ENG-033/AK1: Andere Laufzeitprogramme als `docker` haben keine Kandidatenendpunkte;
/// ohne das Image im aktiven Endpunkt scheitert die Registrierung.
#[tokio::test]
async fn eng_033_ak1_andere_laufzeit_ohne_kandidaten() {
    let mut env = Env::new("podman");
    env.two_endpoints("desktop");
    env.pull_into(&env.root.join("rt-default"), "example/mock:1");
    // dieselbe simulierte Laufzeit, aber als `podman` benannt
    let podman = env.root.join("podman");
    std::fs::copy(&env.docker, &podman).unwrap();
    std::fs::set_permissions(&podman, std::fs::Permissions::from_mode(0o755)).unwrap();
    let e = env
        .call(
            "engines.register",
            json!({
                "image": "example/mock:1",
                "name": "Mock im Container",
                "kind": "mock",
                "container_program": podman.display().to_string(),
                "options": ""
            }),
        )
        .await
        .unwrap_err();
    assert!(e.contains("nicht vorhanden") && e.contains("laden"), "{e}");
}

/// ENG-033/AK6: Reste früherer Läufe werden auch von anderen Endpunkten entfernt.
#[tokio::test]
async fn eng_033_ak6_reste_auf_anderem_endpunkt() {
    let mut env = Env::new("reste-ctx");
    env.two_endpoints("desktop");
    env.pull_into(&env.root.join("rt-default"), "example/mock:1");
    let v = env.register("example/mock:1", "").await.unwrap();
    let p = preset(id_of(&v), free_port());
    let name = name_in(&preview(&env, &p, false).await);
    let service = name.trim_start_matches("infvr-engine-").to_string();

    // Rest auf dem Endpunkt „default“ mit der Marke dieses Dienstes
    let child = Command::new("sleep")
        .arg("300")
        .process_group(0)
        .spawn()
        .unwrap();
    let pid = child.id();
    let dir = env.root.join("rt-default/containers");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(&name), format!("{pid}\ninfvr.dienst={service}\n")).unwrap();
    env.children.push(child);

    let removed = env.app.remove_container_leftovers().await;
    assert!(removed.iter().any(|n| n == &name), "{removed:?}");
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(5);
    while env.default_running(&name) && tokio::time::Instant::now() < deadline {
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert!(!env.default_running(&name), "Rest läuft noch");
}
