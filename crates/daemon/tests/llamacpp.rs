//! llama.cpp im Dienst (ENG-031) gegen ein simuliertes `llama-server`: die festgehaltene
//! Hilfeausgabe von 1.2.0 und dahinter die simulierte Engine, lokal und im Container.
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
use std::time::{Duration, Instant};

use infvr_adapters::files::DataDirs;
use infvr_adapters::secrets::MemoryStore;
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
const HELP: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../adapters/tests/fixtures/llama-server-1.2.0-help.txt"
);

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

fn script(path: &Path, text: &str) {
    std::fs::write(path, text).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

struct Env {
    root: PathBuf,
    /// simuliertes `llama-server`
    program: PathBuf,
    docker: PathBuf,
    app: App,
}

impl Env {
    fn new(name: &str) -> Env {
        let root = std::env::temp_dir().join(format!("infvr-llama-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dri = root.join("dev/dri");
        std::fs::create_dir_all(&dri).unwrap();
        for n in ["renderD128", "card1"] {
            std::fs::write(dri.join(n), b"").unwrap();
        }
        std::fs::create_dir_all(root.join("sys/class/drm/renderD128/device/drm/card1")).unwrap();

        // wie das echte Programm: Version auf der Fehlerausgabe, `--flag=wert` abgelehnt, die
        // Namen aus `--alias` mit Komma
        let program = root.join("llama-server");
        script(
            &program,
            &format!(
                r#"#!/bin/sh
case "$1" in
  --help) exec cat '{HELP}' ;;
  --version) echo 'version: 1.2.0-dev (build 13368, commit 7b923e60a)' >&2
     echo 'built with GNU 15.2.0 for Linux x86_64' >&2; exit 0 ;;
esac
names=; before=
for a; do
  case "$a" in --*=*) echo "error: invalid argument: $a" >&2; exit 1 ;; esac
  [ "$before" = --alias ] && names=$(echo "$a" | tr , ' ')
  before=$a
done
echo "ARGS $*"
exec '{}' "$@" --served-model-name $names
"#,
                sibling("mock-engine").display()
            ),
        );
        let docker = root.join("docker");
        std::fs::create_dir_all(root.join("rt")).unwrap();
        script(
            &docker,
            &format!(
                "#!/bin/sh\nexport MOCK_CONTAINER_STATE='{}'\nexport MOCK_CONTAINER_ENGINE='{}'\nexport MOCK_PULL_DELAY_MS=0\nexec '{}' \"$@\"\n",
                root.join("rt").display(),
                program.display(),
                sibling("mock-container").display()
            ),
        );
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
            Box::new(MemoryStore::default()),
        );
        app.set_telemetry_source(infvr_adapters::telemetry::source_by_name("none").unwrap());
        app.set_system_env(SystemEnv {
            container: false,
            dev_root: root.join("dev"),
            model_root: root.join("eingehaengt"),
            mountinfo: root.join("mountinfo"),
            sys_root: root.join("sys"),
            osrelease: PathBuf::from("/nicht-vorhanden/osrelease"),
            container_programs: Vec::new(),
            terminal: Default::default(),
            docker_contexts_meta: root.join("docker-contexts"),
        });
        Env {
            root,
            program,
            docker,
            app,
        }
    }

    /// Modellordner mit einem einzelnen und einem dreiteiligen GGUF-Modell samt Begleitdatei
    async fn models(&self) -> PathBuf {
        let dir = self.root.join("modelle");
        std::fs::create_dir_all(dir.join("gross")).unwrap();
        for f in [
            "Klein-1B-Q4_K_M.gguf",
            "gross/Gross-70B-Q4_K_M-00001-of-00003.gguf",
            "gross/Gross-70B-Q4_K_M-00002-of-00003.gguf",
            "gross/Gross-70B-Q4_K_M-00003-of-00003.gguf",
            "gross/mmproj-Gross-70B-f16.gguf",
        ] {
            std::fs::write(dir.join(f), b"x").unwrap();
        }
        self.call(
            "settings.set",
            json!({ "key": "download_dir", "value": dir }),
        )
        .await
        .unwrap();
        dir
    }

    async fn call(&self, method: &str, p: Value) -> Result<Value, String> {
        self.app.dispatch(method, p).await.map_err(|e| e.message)
    }

    async fn register_local(&self) -> Uuid {
        let v = self
            .call(
                "engines.register",
                json!({ "program": self.program, "name": "llama.cpp", "kind": "llamacpp" }),
            )
            .await
            .unwrap();
        assert_eq!(v["installation"]["detected_version"], "1.2.0-dev");
        serde_json::from_value(v["installation"]["id"].clone()).unwrap()
    }

    async fn scan(&self) -> Value {
        self.call("catalog.scan", Value::Null).await.unwrap();
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            let list = self.call("catalog.list", Value::Null).await.unwrap();
            if list["scan"]["running"] == false {
                return list;
            }
            assert!(Instant::now() < deadline, "Einlesen endet nicht");
            tokio::time::sleep(Duration::from_millis(30)).await;
        }
    }

    /// Preset aus dem mitgelieferten Template
    async fn preset(&self, engine: Uuid, model: &Path) -> ServerPreset {
        let r = self
            .call(
                "templates.preset",
                json!({ "template": "llamacpp-gguf", "installation": engine, "model_path": model }),
            )
            .await
            .unwrap();
        assert_eq!(r["deviations"], json!([]), "{r}");
        let mut p: ServerPreset = serde_json::from_value(r["preset"].clone()).unwrap();
        p.settings.set(ParamPath::top("--port"), json!(free_port()));
        p
    }

    async fn line(&self, p: &ServerPreset) -> String {
        let v = self
            .call("command.preview", json!({ "preset": p, "reveal": false }))
            .await
            .unwrap();
        v["line"].as_str().unwrap().to_string()
    }

    async fn wait(&self, kind: StateKind) -> Snapshot {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            let v = self.call("status", Value::Null).await.unwrap();
            let s: Snapshot = serde_json::from_value(v).unwrap();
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

    async fn stop(&self) {
        self.call("stop", Value::Null).await.unwrap();
        self.wait(StateKind::Idle).await;
    }
}

impl Drop for Env {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// ENG-031/AK4, MDL-018/AK2: Mit einer Installation von llama.cpp sind die GGUF-Modelle aus
/// dem Modellordner verwendbar. Jedes zählt einmal, auch das geteilte, und das Format steht
/// nur einmal in der Aufstellung.
#[tokio::test]
async fn eng_031_ak4_gguf_aus_dem_modellordner() {
    let env = Env::new("katalog");
    let dir = env.models().await;
    let engine = env.register_local().await;
    let list = env.scan().await;
    let items = list["items"].as_array().unwrap();
    assert_eq!(items.len(), 2, "{list}");
    for i in items {
        assert_eq!(i["facts"]["formats"], json!(["gguf"]), "{i}");
        let e = i["engines"].as_array().unwrap();
        assert_eq!(e.len(), 1);
        assert_eq!(e[0]["engine_id"], engine.to_string());
        assert_eq!(e[0]["usable"], true, "{i}");
    }
    let r = env
        .call("folders.check", json!({ "path": dir, "create": false }))
        .await
        .unwrap();
    assert_eq!(r["found"], 2, "{r}");
    let gguf: Vec<&Value> = r["formats"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["title"] == "GGUF")
        .collect();
    assert_eq!(gguf.len(), 1, "{r}");
    assert_eq!(gguf[0]["count"], 2);
    assert_eq!(r["engines"][0]["usable"], 2);
    assert_eq!(r["engines"][0]["reads"], json!(["GGUF"]));
}

/// ENG-031/AK1, AK3, AK6, AK7: Das Preset aus dem mitgelieferten Template startet, wird
/// bereit und stoppt. Werte stehen als eigenes Argument, der Modellname hat weder Endung noch
/// Teilnummer, und ein Hinweis kommt erst, wenn ein Teil auf der CPU rechnen darf.
#[tokio::test]
async fn eng_031_ak1_ak3_ak6_ak7_start_und_stopp() {
    let env = Env::new("start");
    let dir = env.models().await;
    let engine = env.register_local().await;
    env.scan().await;
    let model = dir.join("gross/Gross-70B-Q4_K_M-00001-of-00003.gguf");
    let mut p = env.preset(engine, &model).await;
    assert_eq!(
        p.settings.model_ref.as_deref(),
        Some(model.display().to_string().as_str())
    );
    assert_eq!(p.aliases, ["gross-70b-q4-k-m"]);
    p.settings.set(ParamPath::top("--threads"), json!(-1));
    let line = env.line(&p).await;
    assert!(line.contains(" --threads -1"), "{line}");
    assert!(line.contains(" --n-gpu-layers all"), "{line}");
    assert!(
        line.contains(" --alias gross-70b-q4-k-m "),
        "ohne den Pfad des Modells: {line}"
    );

    let r = env
        .call("server.start", json!({ "preset": p }))
        .await
        .unwrap();
    let hint = |r: &Value| r["warnings"].to_string().contains("CPU");
    assert!(!hint(&r), "{r}");
    let snap = env.wait(StateKind::Ready).await;
    assert!(
        snap.lines.iter().any(|l| l.contains("ARGS --model")),
        "{}",
        snap.lines.join("\n")
    );
    env.stop().await;

    p.settings
        .set(ParamPath::top("--n-gpu-layers"), json!("20"));
    let r = env
        .call("server.start", json!({ "preset": p }))
        .await
        .unwrap();
    assert!(hint(&r), "Hinweis fehlt: {r}");
    env.wait(StateKind::Ready).await;
    env.stop().await;
}

/// UI-008/AK6: Die Serveransicht erfährt die verwendete Kontextlänge aus der Engine,
/// auch wenn `--ctx-size` ungesetzt ist (das Template setzt sie nicht): die simulierte
/// Engine meldet den `--fit`-Wert 8192 unter `/slots`, ein gesetzter Wert 65536.
#[tokio::test]
async fn ui_008_ak6_kontextlaenge_aus_der_engine() {
    let env = Env::new("kontext");
    let dir = env.models().await;
    let engine = env.register_local().await;
    env.scan().await;
    let model = dir.join("Klein-1B-Q4_K_M.gguf");
    let mut p = env.preset(engine, &model).await;
    assert!(
        p.settings.get(&ParamPath::top("--ctx-size")).is_none(),
        "{p:?}"
    );

    env.call("server.start", json!({ "preset": p }))
        .await
        .unwrap();
    env.wait(StateKind::Ready).await;
    let ctx = env.call("server.context", Value::Null).await.unwrap();
    assert_eq!(ctx["available"], true, "{ctx}");
    assert_eq!(ctx["min_tokens"], 8192, "{ctx}");
    assert_eq!(ctx["max_tokens"], 8192, "{ctx}");
    assert_eq!(ctx["slots"], 1, "{ctx}");
    assert_eq!(ctx["source"], "/slots", "{ctx}");
    env.stop().await;

    p.settings.set(ParamPath::top("--ctx-size"), json!(65_536));
    env.call("server.start", json!({ "preset": p }))
        .await
        .unwrap();
    env.wait(StateKind::Ready).await;
    let ctx = env.call("server.context", Value::Null).await.unwrap();
    assert_eq!(ctx["min_tokens"], 65_536, "{ctx}");
    env.stop().await;
}

/// `GET /v1/models` am Modell-Endpunkt nennt für das laufende Preset die effektive
/// Kontextlänge der Engine (GW-002/AK4): leerer `--ctx-size` (das Template setzt
/// ihn nicht) meldet den `--fit`-Wert 8192 unter Alias, festem Namen und `active`,
/// die Ausgabelänge wird daraus abgeleitet. Vor dem Start nennt der Eintrag nichts.
#[tokio::test]
async fn gw_002_ak4_effektive_kontextlaenge_am_modell_endpunkt() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    async fn models(port: u16) -> Value {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if let Ok(mut s) = tokio::net::TcpStream::connect(("127.0.0.1", port)).await {
                let _ = s
                    .write_all(
                        b"GET /v1/models HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n",
                    )
                    .await;
                let mut raw = Vec::new();
                let _ = s.read_to_end(&mut raw).await;
                if let Some(body) = String::from_utf8_lossy(&raw).split("\r\n\r\n").nth(1) {
                    return serde_json::from_str(body).unwrap();
                }
            }
            assert!(Instant::now() < deadline, "Modell-Endpunkt antwortet nicht");
            tokio::time::sleep(Duration::from_millis(30)).await;
        }
    }
    let by_id = |list: &Value, id: &str| {
        list["data"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["id"] == id)
            .cloned()
            .unwrap_or_else(|| panic!("{id} fehlt in {list}"))
    };

    let env = Env::new("gw-kontext");
    let dir = env.models().await;
    let engine = env.register_local().await;
    env.scan().await;
    let p = env.preset(engine, &dir.join("Klein-1B-Q4_K_M.gguf")).await;
    assert!(p.settings.get(&ParamPath::top("--ctx-size")).is_none());
    let alias = p.aliases.first().cloned().unwrap();
    env.call("presets.save", json!({ "preset": p }))
        .await
        .unwrap();
    let port = free_port();
    env.call(
        "settings.set",
        json!({ "key": "gateway_port", "value": port }),
    )
    .await
    .unwrap();
    env.call(
        "settings.set",
        json!({ "key": "gateway_enabled", "value": true }),
    )
    .await
    .unwrap();
    env.call(
        "gateway.set_target",
        json!({ "preset_id": p.id, "start": false }),
    )
    .await
    .unwrap();

    let m = by_id(&models(port).await, &alias);
    assert!(m.get("max_model_len").is_none(), "vor dem Start: {m}");

    env.call("server.start", json!({ "preset": p }))
        .await
        .unwrap();
    env.wait(StateKind::Ready).await;
    let list = models(port).await;
    for id in [&alias, "local-default", "active"] {
        let m = by_id(&list, id);
        assert_eq!(m["max_model_len"], 8192, "{id}: {m}");
        assert_eq!(m["context_length"], 8192, "{id}: {m}");
        assert_eq!(m["context_window"], 8192, "{id}: {m}");
        assert_eq!(m["contextWindow"], 8192, "{id}: {m}");
        assert_eq!(m["max_output_tokens"], 4096, "{id}: {m}");
    }
    // Nach dem Beenden bleibt die zuletzt gemeldete Länge für Alias und festen
    // Namen stehen (GW-002/AK4): Eine neue Pi-Sitzung, die vor dem nächsten
    // Start fragt, erhält die echte Grenze statt gar keiner.
    env.stop().await;
    let list = models(port).await;
    for id in [&alias, "local-default"] {
        let m = by_id(&list, id);
        assert_eq!(m["max_model_len"], 8192, "nach dem Stopp {id}: {m}");
        assert_eq!(m["context_length"], 8192, "nach dem Stopp {id}: {m}");
        assert_eq!(m["max_output_tokens"], 4096, "nach dem Stopp {id}: {m}");
    }
}

/// ENG-031/AK1, AK2, AK5: im Container mit dem mitgelieferten Rezept. Die Version ist die
/// Marke des Images, das Schema kommt aus dessen Hilfeausgabe, alle Teile des Modells sind
/// nur lesend eingehängt, Render- und Card-Gerät durchgereicht.
#[tokio::test]
async fn eng_031_ak1_ak2_ak5_im_container() {
    let env = Env::new("container");
    let dir = env.models().await;
    let image = "ghcr.io/ggml-org/llama.cpp:server-vulkan-v1.2.0";
    let pulled = std::process::Command::new(&env.docker)
        .args(["pull", image])
        .output()
        .unwrap();
    assert!(pulled.status.success(), "{pulled:?}");
    let v = env
        .call(
            "engines.register",
            json!({
                "image": image,
                "name": "llama.cpp",
                "kind": "llamacpp",
                "container_program": env.docker,
                "options": "vulkan",
            }),
        )
        .await
        .unwrap();
    assert_eq!(v["installation"]["detected_version"], "1.2.0", "{v}");
    let engine: Uuid = serde_json::from_value(v["installation"]["id"].clone()).unwrap();
    let s = env
        .call("engines.schema", json!({ "id": engine }))
        .await
        .unwrap();
    assert_eq!(s["schema"]["source"], "help_output");
    env.scan().await;

    let model = dir.join("gross/Gross-70B-Q4_K_M-00001-of-00003.gguf");
    let p = env.preset(engine, &model).await;
    let line = env.line(&p).await;
    for n in 1..=3 {
        let part = dir.join(format!("gross/Gross-70B-Q4_K_M-0000{n}-of-00003.gguf"));
        let mount = format!(" -v {0}:{0}:ro ", part.display());
        assert!(line.contains(&mount), "{mount} fehlt: {line}");
    }
    assert!(!line.contains("mmproj"), "{line}");
    for device in ["renderD128", "card1"] {
        let d = env.root.join("dev/dri").join(device);
        assert!(
            line.contains(&format!(" --device {} ", d.display())),
            "{device} fehlt: {line}"
        );
    }
    let port = p.settings.values[&ParamPath::top("--port")].clone();
    assert!(
        line.contains(&format!(" -p 127.0.0.1:{port}:8080 ")),
        "{line}"
    );
    env.call("server.start", json!({ "preset": p }))
        .await
        .unwrap();
    env.wait(StateKind::Ready).await;
    env.stop().await;
}

/// ENG-031/AK2, AK4: Der Einrichtungsassistent bietet llama.cpp an, Vulkan vor ROCm, beide im
/// Container; empfohlen bleibt insgesamt eine andere Engine (E-030, E-040).
#[tokio::test]
async fn eng_031_ak2_ak4_angebot_des_assistenten() {
    let env = Env::new("angebot");
    let r = env.call("setup.engines", Value::Null).await.unwrap();
    let ours: Vec<&Value> = r["options"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|o| o["kind"] == "llamacpp")
        .collect();
    let variants: Vec<&str> = ours
        .iter()
        .map(|o| o["variant"].as_str().unwrap())
        .collect();
    assert_eq!(variants, ["vulkan", "rocm"], "{r}");
    for o in ours {
        assert_eq!(o["engine"], "llama.cpp");
        assert_eq!(o["runtime"], "container");
        assert_ne!(o["recommended"], true, "{o}");
    }
}
