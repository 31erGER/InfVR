//! Modellkatalog über den Dienst (MDL-003 bis MDL-016): aufnehmen, Quellen, eingebaute
//! Quellen, Einlesen, Presets, nicht gefundene Modelle, Ablage. Die Prüfdaten sind winzige
//! Modellbäume; jeder Test hat seinen eigenen Dienst mit eigenem Hugging-Face-Cache.
#![cfg(target_os = "linux")]
// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use infvr_adapters::catalog::tree_snapshot;
use infvr_core::preset::ServerPreset;
use infvr_core::settings::ParamPath;
use infvr_daemon::client::{Client, ClientError};
use infvr_daemon::paths::Paths;
use serde_json::{Value, json};
use uuid::Uuid;

const DAEMON: &str = env!("CARGO_BIN_EXE_infvr-daemon");

fn mock_engine() -> PathBuf {
    Path::new(DAEMON)
        .ancestors()
        .map(|a| a.join("mock-engine"))
        .find(|p| p.is_file())
        .expect("mock-engine nicht gefunden")
}

const CONFIG: &str = r#"{"architectures": ["Qwen3ForCausalLM"], "hidden_size": 64,
  "num_hidden_layers": 2, "num_attention_heads": 4, "vocab_size": 100,
  "max_position_embeddings": 32768, "torch_dtype": "bfloat16"}"#;

fn write(path: &Path, bytes: &[u8]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

fn model(dir: &Path) {
    write(&dir.join("config.json"), CONFIG.as_bytes());
    write(&dir.join("model.safetensors"), &[1; 100]);
}

struct Env {
    root: PathBuf,
    paths: Paths,
    pid: Option<u32>,
}

impl Env {
    fn new(name: &str) -> Env {
        let root =
            std::env::temp_dir().join(format!("infvr-katalog-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("hub")).unwrap();
        std::fs::create_dir_all(root.join("mockmodelle")).unwrap();
        Env {
            paths: Paths {
                runtime_dir: root.join("run"),
                state_dir: root.join("state"),
            },
            root,
            pid: None,
        }
    }

    fn models(&self) -> PathBuf {
        self.root.join("modelle")
    }

    async fn client(&mut self) -> Client {
        self.client_with(&[]).await
    }

    async fn client_with(&mut self, extra: &[String]) -> Client {
        let r = |p: &str| self.root.join(p).display().to_string();
        let args: Vec<String> = [
            "--idle-timeout-ms".into(),
            "3000".into(),
            "--config-dir".into(),
            r("config"),
            "--cache-dir".into(),
            r("cache"),
            "--data-dir".into(),
            r("data"),
            "--set-env".into(),
            format!("HF_HUB_CACHE={}", r("hub")),
            "--set-env".into(),
            format!("MOCK_MODEL_DIR={}", r("mockmodelle")),
        ]
        .into_iter()
        .chain(extra.iter().cloned())
        .collect::<Vec<String>>();
        let c = Client::connect_or_spawn_with(&self.paths, Path::new(DAEMON), &args)
            .await
            .unwrap();
        self.pid = Some(c.welcome.daemon_pid);
        c
    }
}

impl Drop for Env {
    fn drop(&mut self) {
        if let Some(pid) = self.pid {
            let _ = Command::new("kill").arg(pid.to_string()).status();
            let deadline = Instant::now() + Duration::from_secs(10);
            while Path::new(&format!("/proc/{pid}")).exists() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// Liest neu ein und wartet, bis das Einlesen fertig ist.
async fn scan(c: &mut Client) -> Value {
    let _: Value = c.call("catalog.scan", Value::Null).await.unwrap();
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let list: Value = c.call("catalog.list", Value::Null).await.unwrap();
        if list["scan"]["running"] == false {
            return list;
        }
        assert!(Instant::now() < deadline, "Einlesen endet nicht");
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
}

fn names(list: &Value) -> Vec<String> {
    let mut n: Vec<String> = list["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["name"].as_str().unwrap().to_string())
        .collect();
    n.sort();
    n
}

fn item<'a>(list: &'a Value, name: &str) -> &'a Value {
    list["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["name"] == name)
        .unwrap_or_else(|| panic!("{name} fehlt in {}", list["items"]))
}

async fn register_mock(c: &mut Client) -> Uuid {
    let v: Value = c
        .call(
            "engines.register",
            json!({ "program": mock_engine(), "name": "Mock" }),
        )
        .await
        .unwrap();
    serde_json::from_value(v["installation"]["id"].clone()).unwrap()
}

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

async fn save_preset(c: &mut Client, engine: Uuid, name: &str, model: &str) -> ServerPreset {
    let mut p = ServerPreset::new(Uuid::new_v4(), name, engine);
    p.settings.model_ref = Some(model.into());
    p.settings.set(ParamPath::top("--port"), json!(free_port()));
    let _: Value = c
        .call("presets.save", json!({ "preset": p }))
        .await
        .unwrap();
    // gespeicherter Stand mit Zuordnung
    let list: Value = c.call("presets.list", Value::Null).await.unwrap();
    let saved = list["groups"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|g| g["presets"].as_array().unwrap().iter())
        .find(|x| x["id"] == p.id.to_string())
        .unwrap()
        .clone();
    serde_json::from_value(saved).unwrap()
}

/// MDL-003/AK1, AK2, AK3, AK4, AK5, AK6: Vorschau des Erkannten, aufnehmen, sofort in der
/// Liste; derselbe Ort über eine Verknüpfung ergibt keinen zweiten Eintrag; ein fehlender
/// Pfad wird nicht aufgenommen; unbekanntes Format lässt sich aufnehmen.
/// MDL-015/AK1: Am Ort ändert sich nichts. MDL-016/AK1: Die Katalogdatei ist lesbar.
#[tokio::test]
async fn mdl_003_ak1_bis_ak6_einzeln_aufnehmen() {
    let mut env = Env::new("aufnehmen");
    let mut c = env.client().await;
    let qwen = env.models().join("qwen");
    model(&qwen);
    write(&env.models().join("unbekannt/notiz.txt"), b"?");
    std::os::unix::fs::symlink(env.models(), env.root.join("verknuepft")).unwrap();
    let before = tree_snapshot(&env.models());

    let probe: Value = c
        .call("catalog.probe", json!({ "path": qwen }))
        .await
        .unwrap();
    assert_eq!(probe["name"], "qwen");
    assert_eq!(probe["facts"]["formats"], json!(["hf-ordner"]));
    assert_eq!(probe["facts"]["size_bytes"], CONFIG.len() as u64 + 100);
    assert!(probe["existing"].is_null());

    let added: Value = c
        .call("catalog.add", json!({ "path": qwen }))
        .await
        .unwrap();
    let id = added["entry"]["id"].clone();
    let list: Value = c.call("catalog.list", Value::Null).await.unwrap();
    assert_eq!(item(&list, "qwen")["entry"]["id"], id, "sofort verwendbar");
    assert_eq!(item(&list, "qwen")["source"], "einzeln aufgenommen");

    let again: Value = c
        .call(
            "catalog.add",
            json!({ "path": env.root.join("verknuepft/qwen") }),
        )
        .await
        .unwrap();
    assert_eq!(again["entry"]["id"], id, "kein zweiter Eintrag");

    let err = c
        .call::<Value>("catalog.add", json!({ "path": env.models().join("fehlt") }))
        .await
        .unwrap_err();
    assert!(err.to_string().contains("existiert nicht"), "{err}");

    let unknown: Value = c
        .call(
            "catalog.add",
            json!({ "path": env.models().join("unbekannt") }),
        )
        .await
        .unwrap();
    assert_eq!(unknown["facts"]["formats"], json!([]));

    let file = std::fs::read_to_string(env.root.join("config/models.toml")).unwrap();
    assert!(
        file.contains(&format!("path = \"{}\"", qwen.display())),
        "{file}"
    );
    assert_eq!(tree_snapshot(&env.models()), before, "nur lesend");
}

/// MDL-004/AK1, AK2, AK3, AK4, AK5: Ordner als Quelle; neue und verschwundene Modelle nach dem
/// nächsten Einlesen; über zwei Quellen einmal; ausgeblendet bleibt ausgeblendet; beim
/// Entfernen der Quelle bleiben Einträge mit Presets als einzeln aufgenommene.
#[tokio::test]
async fn mdl_004_ak1_bis_ak5_quellen() {
    let mut env = Env::new("quellen");
    let mut c = env.client().await;
    let engine = register_mock(&mut c).await;
    model(&env.models().join("a"));
    model(&env.models().join("b"));
    let _: Value = c
        .call("catalog.sources.add", json!({ "path": env.models() }))
        .await
        .unwrap();
    let list = scan(&mut c).await;
    assert_eq!(names(&list), ["a", "b"]);
    assert_eq!(
        item(&list, "a")["source"],
        env.models().display().to_string()
    );

    model(&env.models().join("neu"));
    std::fs::remove_dir_all(env.models().join("b")).unwrap();
    let list = scan(&mut c).await;
    assert_eq!(names(&list), ["a", "neu"], "nach dem nächsten Einlesen");

    // zweite Quelle, die dasselbe enthält
    std::os::unix::fs::symlink(env.models(), env.root.join("zweite")).unwrap();
    let _: Value = c
        .call(
            "catalog.sources.add",
            json!({ "path": env.root.join("zweite") }),
        )
        .await
        .unwrap();
    let list = scan(&mut c).await;
    assert_eq!(names(&list), ["a", "neu"], "einmal je Ort");

    let neu = item(&list, "neu")["entry"]["id"].clone();
    let _: Value = c.call("catalog.hide", json!({ "id": neu })).await.unwrap();
    let list = scan(&mut c).await;
    assert_eq!(names(&list), ["a"], "ausgeblendet bleibt ausgeblendet");
    // die Liste nennt das Ausgeblendete, damit es sich wieder einblenden lässt
    let hidden = list["hidden"].as_array().unwrap();
    assert_eq!(hidden.len(), 1, "{list}");
    assert_eq!(hidden[0]["id"], neu);
    assert!(
        hidden[0]["location"].as_str().unwrap().ends_with("/neu"),
        "{list}"
    );
    let _: Value = c
        .call("catalog.unhide", json!({ "id": neu }))
        .await
        .unwrap();
    let list = scan(&mut c).await;
    assert_eq!(names(&list), ["a", "neu"]);
    assert_eq!(list["hidden"], json!([]));

    // Preset an „a“, dann beide Quellen entfernen
    save_preset(
        &mut c,
        engine,
        "P",
        &env.models().join("a").display().to_string(),
    )
    .await;
    let sources: Vec<Value> = list["sources"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["source"]["kind"] == "folder")
        .cloned()
        .collect();
    assert_eq!(sources.len(), 2);
    for s in sources {
        let _: Value = c
            .call("catalog.sources.remove", json!({ "id": s["source"]["id"] }))
            .await
            .unwrap();
    }
    let list = scan(&mut c).await;
    assert_eq!(names(&list), ["a"], "nur der Eintrag mit Preset bleibt");
    assert_eq!(item(&list, "a")["source"], "einzeln aufgenommen");
}

/// MDL-005/AK1, AK2, AK4: Hugging-Face-Cache und der Ort eines Adapters als eingebaute
/// Quellen, abschaltbar, nicht entfernbar. MDL-005/AK3: Übergabe als Bezeichner.
/// MDL-008/AK1: Das Format der simulierten Engine ist nur mit ihr verwendbar.
#[tokio::test]
async fn mdl_005_ak1_bis_ak4_eingebaute_quellen() {
    let mut env = Env::new("eingebaut");
    let mut c = env.client().await;
    let engine = register_mock(&mut c).await;
    let snap = env.root.join("hub/models--Qwen--Qwen3-8B/snapshots/abc");
    model(&snap);
    write(
        &env.root.join("hub/models--Qwen--Qwen3-8B/refs/main"),
        b"abc",
    );
    write(&env.root.join("mockmodelle/klein.mockmodel"), b"m");
    let list = scan(&mut c).await;
    assert_eq!(names(&list), ["Qwen/Qwen3-8B", "klein.mockmodel"]);
    let hub = item(&list, "Qwen/Qwen3-8B");
    assert_eq!(hub["source"], "Hugging-Face-Cache");
    assert_eq!(
        hub["entry"]["location"],
        json!({ "kind": "hub_id", "id": "Qwen/Qwen3-8B" })
    );
    let mock = item(&list, "klein.mockmodel");
    assert_eq!(mock["facts"]["formats"], json!(["mock-datei"]));
    assert_eq!(mock["engines"][0]["usable"], true);

    // Übergabe an die Engine: Bezeichner (MDL-005/AK3)
    let mut p = ServerPreset::new(Uuid::new_v4(), "Hub", engine);
    p.settings.model_entry = Some(serde_json::from_value(hub["entry"]["id"].clone()).unwrap());
    let preview: Value = c
        .call("command.preview", json!({ "preset": p }))
        .await
        .unwrap();
    assert!(
        preview["line"].as_str().unwrap().contains(" Qwen/Qwen3-8B"),
        "{preview}"
    );

    let hf = list["sources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["source"]["kind"] == "hf_cache")
        .unwrap()["source"]["id"]
        .clone();
    let err = c
        .call::<Value>("catalog.sources.remove", json!({ "id": hf }))
        .await
        .unwrap_err();
    assert!(err.to_string().contains("nicht entfernen"), "{err}");
    let _: Value = c
        .call(
            "catalog.sources.enable",
            json!({ "id": hf, "enabled": false }),
        )
        .await
        .unwrap();
    let list = scan(&mut c).await;
    assert_eq!(names(&list), ["klein.mockmodel"], "abgeschaltet");
    let adapter = list["sources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["source"]["kind"] == "adapter")
        .unwrap()["source"]["id"]
        .clone();
    let _: Value = c
        .call(
            "catalog.sources.enable",
            json!({ "id": adapter, "enabled": false }),
        )
        .await
        .unwrap();
    let list = scan(&mut c).await;
    assert!(names(&list).is_empty());
}

/// MDL-014/AK1, AK4: Ohne Oberfläche wird nicht eingelesen; das Öffnen zeigt sofort den
/// letzten Stand und liest im Hintergrund. MDL-014/AK3: Unveränderte Einträge werden
/// nicht neu ermittelt. MDL-014/AK5: 500 unveränderte Einträge in höchstens 2 s.
/// MDL-016/AK5: Ohne Zwischenspeicher gehen keine Eingaben verloren.
#[tokio::test]
async fn mdl_014_ak1_ak3_ak4_ak5_einlesen() {
    let mut env = Env::new("einlesen");
    let mut c = env.client().await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(
        !env.root.join("cache/models").exists(),
        "ohne Anfrage nichts eingelesen"
    );
    for i in 0..500 {
        model(&env.models().join(format!("m{i:03}")));
    }
    let _: Value = c
        .call("catalog.sources.add", json!({ "path": env.models() }))
        .await
        .unwrap();
    let first = scan(&mut c).await;
    assert_eq!(first["items"].as_array().unwrap().len(), 500);

    // AK3: Inhalt geändert, Größe und Zeitpunkt gleich → Angaben bleiben aus dem Speicher
    let cfg = env.models().join("m000/config.json");
    let mtime = std::fs::metadata(&cfg).unwrap().modified().unwrap();
    std::fs::write(&cfg, CONFIG.replace("Qwen3ForCausalLM", "AndersForCausalM")).unwrap();
    std::fs::File::options()
        .write(true)
        .open(&cfg)
        .unwrap()
        .set_modified(mtime)
        .unwrap();

    let started = Instant::now();
    let list = scan(&mut c).await;
    let took = started.elapsed();
    println!(
        "MESSUNG MDL-014/AK5 Einlesen von 500 unveränderten Einträgen: {:.0} ms (Grenze 2000 ms)",
        took.as_secs_f64() * 1000.0
    );
    assert!(took < Duration::from_secs(2), "{took:?}");
    assert_eq!(
        item(&list, "m000")["facts"]["architecture"],
        "Qwen3ForCausalLM",
        "unverändert: nicht neu ermittelt"
    );

    // AK1: Sofort der letzte Stand, Einlesen im Hintergrund
    let start = Instant::now();
    let now: Value = c.call("catalog.scan", Value::Null).await.unwrap();
    assert!(start.elapsed() < Duration::from_millis(500));
    assert_eq!(now["items"].as_array().unwrap().len(), 500);
    scan(&mut c).await;

    // MDL-016/AK5: Zwischenspeicher löschen
    let id = item(&list, "m001")["entry"]["id"].clone();
    let _: Value = c
        .call(
            "catalog.update",
            json!({ "id": id, "display_name": "Lieblingsmodell", "tags": ["test"] }),
        )
        .await
        .unwrap();
    std::fs::remove_dir_all(env.root.join("cache/models")).unwrap();
    let list = scan(&mut c).await;
    let fav = item(&list, "Lieblingsmodell");
    assert_eq!(fav["entry"]["tags"], json!(["test"]));
    assert_eq!(
        fav["facts"]["architecture"], "Qwen3ForCausalLM",
        "neu ermittelt"
    );
}

/// MDL-011/AK4, MDL-012/AK1, AK2, AK3, AK4, AK5: Zuordnung beim Speichern, Gruppierung mit
/// Anzeigenamen, Neuzuweisen wirkt auf alle Presets, Klartext in der Datei, alte Presets,
/// Hinweis vor dem Entfernen. MDL-009/AK1, AK3: Anzeigename, bleibt beim Neuzuweisen.
#[tokio::test]
async fn mdl_012_ak1_bis_ak5_presets() {
    let mut env = Env::new("presets");
    let mut c = env.client().await;
    let engine = register_mock(&mut c).await;
    let alt = env.models().join("alt/qwen");
    model(&alt);
    let added: Value = c.call("catalog.add", json!({ "path": alt })).await.unwrap();
    let id = added["entry"]["id"].clone();
    let _: Value = c
        .call(
            "catalog.update",
            json!({ "id": id, "display_name": "Qwen klein" }),
        )
        .await
        .unwrap();
    let p1 = save_preset(&mut c, engine, "Eins", &alt.display().to_string()).await;
    let p2 = save_preset(&mut c, engine, "Zwei", &alt.display().to_string()).await;
    assert_eq!(
        serde_json::to_value(p1.settings.model_entry).unwrap(),
        id,
        "zugeordnet"
    );

    // AK4: Preset aus der Zeit vor dem Katalog
    let old = format!(
        "format = 1\nid = \"{}\"\nname = \"Alt\"\nengine_id = \"{engine}\"\nschema_version_snapshot = \"\"\nupdated_at = \"\"\nmodel_ref = \"org/nicht-im-katalog\"\n",
        Uuid::new_v4()
    );
    write(
        &env.root
            .join(format!("config/presets/{}.toml", Uuid::new_v4())),
        old.as_bytes(),
    );

    let list: Value = c.call("presets.list", Value::Null).await.unwrap();
    let groups: Vec<&str> = list["groups"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g["model"].as_str().unwrap())
        .collect();
    assert_eq!(groups, ["Qwen klein", "org/nicht-im-katalog"]);
    assert_eq!(list["groups"][0]["presets"].as_array().unwrap().len(), 2);

    // AK2: Pfad neu zuweisen – Prüfung, dann übernehmen; alle Presets starten mit dem neuen
    let neu = env.models().join("neu/qwen");
    std::fs::create_dir_all(neu.parent().unwrap()).unwrap();
    std::fs::rename(&alt, &neu).unwrap();
    let check: Value = c
        .call("catalog.reassign", json!({ "id": id, "path": neu }))
        .await
        .unwrap();
    assert_eq!(check["applied"], false);
    assert_eq!(check["differences"], json!([]), "gleiches Format");
    let _: Value = c
        .call(
            "catalog.reassign",
            json!({ "id": id, "path": neu, "confirm": true }),
        )
        .await
        .unwrap();
    for p in [&p1, &p2] {
        let preview: Value = c
            .call("command.preview", json!({ "preset": p }))
            .await
            .unwrap();
        assert!(
            preview["line"]
                .as_str()
                .unwrap()
                .contains(&neu.display().to_string()),
            "{preview}"
        );
    }
    let list: Value = c.call("catalog.list", Value::Null).await.unwrap();
    assert_eq!(
        item(&list, "Qwen klein")["preset_count"],
        2,
        "Name und Presets bleiben"
    );

    // AK3: Datei enthält die Modellangabe im Klartext; ist die Zuordnung nicht auflösbar,
    // gilt sie.
    let file = std::fs::read_dir(env.root.join("config/presets"))
        .unwrap()
        .flatten()
        .map(|e| std::fs::read_to_string(e.path()).unwrap())
        .find(|t| t.contains("name = \"Eins\""))
        .unwrap();
    assert!(file.contains("model_ref = "), "{file}");
    assert!(file.contains("model_entry = "), "{file}");
    let mut lonely = p1.clone();
    lonely.settings.model_entry = Some(Uuid::new_v4());
    lonely.settings.model_ref = Some("/irgendwo/anders".into());
    let preview: Value = c
        .call("command.preview", json!({ "preset": lonely }))
        .await
        .unwrap();
    assert!(
        preview["line"]
            .as_str()
            .unwrap()
            .contains("/irgendwo/anders")
    );

    // AK5: Entfernen nennt die Presets, sie bleiben
    let check: Value = c.call("catalog.remove", json!({ "id": id })).await.unwrap();
    assert_eq!(check["presets"], json!(["Eins", "Zwei"]));
    assert_eq!(check["removed"], false);
    let _: Value = c
        .call("catalog.remove", json!({ "id": id, "confirm": true }))
        .await
        .unwrap();
    let list: Value = c.call("presets.list", Value::Null).await.unwrap();
    let count: usize = list["groups"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g["presets"].as_array().unwrap().len())
        .sum();
    assert_eq!(count, 3);
    assert!(
        neu.join("config.json").exists(),
        "Modelldateien bleiben (MDL-015/AK2)"
    );
}

/// MDL-013/AK1, AK2, AK3, AK4, AK5: nicht gefunden, wieder da, Abweichungen beim Neuzuweisen,
/// Warnung beim Start, kein selbsttätiges Entfernen.
#[tokio::test]
async fn mdl_013_ak1_bis_ak5_nicht_gefunden() {
    let mut env = Env::new("weg");
    let mut c = env.client().await;
    let engine = register_mock(&mut c).await;
    let qwen = env.models().join("qwen");
    model(&qwen);
    let added: Value = c
        .call("catalog.add", json!({ "path": qwen }))
        .await
        .unwrap();
    let id = added["entry"]["id"].clone();
    let preset = save_preset(&mut c, engine, "P", &qwen.display().to_string()).await;

    let parked = env.root.join("geparkt");
    std::fs::rename(&qwen, &parked).unwrap();
    let list = scan(&mut c).await;
    assert_eq!(item(&list, "qwen")["state"], "missing");
    assert_eq!(item(&list, "qwen")["preset_count"], 1, "Presets bleiben");

    // AK4: Warnung beim Start
    let started: Value = c
        .call("server.start", json!({ "preset": preset }))
        .await
        .unwrap();
    assert!(
        started["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w.as_str().unwrap().contains("nicht gefunden")),
        "{started}"
    );
    c.stop().await.unwrap();

    // AK2: wieder da
    std::fs::rename(&parked, &qwen).unwrap();
    let list = scan(&mut c).await;
    assert_eq!(item(&list, "qwen")["state"], "present");

    // AK3: Abweichung beim Neuzuweisen wird genannt
    write(&env.models().join("anders/klein.mockmodel"), b"m");
    let check: Value = c
        .call(
            "catalog.reassign",
            json!({ "id": id, "path": env.models().join("anders/klein.mockmodel") }),
        )
        .await
        .unwrap();
    assert!(
        check["differences"][0].as_str().unwrap().contains("Format"),
        "{check}"
    );

    // AK5: kein selbsttätiges Entfernen, auch nach mehrfachem Einlesen ohne Ort
    std::fs::remove_dir_all(&qwen).unwrap();
    scan(&mut c).await;
    let list = scan(&mut c).await;
    assert_eq!(item(&list, "qwen")["state"], "missing");
}

/// MDL-016/AK3, AK4: Änderungen außerhalb gelten beim nächsten Laden; eine beschädigte
/// Datei wird gemeldet, nicht überschrieben, und der Katalog läuft leer weiter.
/// MDL-016/AK6: Zwei Clients sehen denselben Stand.
#[tokio::test]
async fn mdl_016_ak3_ak4_ak6_ablage() {
    let mut env = Env::new("ablage");
    let mut c = env.client().await;
    let mut other = Client::connect(&env.paths).await.unwrap();
    let qwen = env.models().join("qwen");
    model(&qwen);
    let _: Value = c
        .call("catalog.add", json!({ "path": qwen }))
        .await
        .unwrap();
    let seen: Value = other.call("catalog.list", Value::Null).await.unwrap();
    assert_eq!(
        names(&seen),
        ["qwen"],
        "zweiter Client sieht denselben Stand"
    );

    let file = env.root.join("config/models.toml");
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, format!("{text}\n[[entries]]\nid = \"{}\"\nadded_at = \"\"\n[entries.origin]\nkind = \"manual\"\n[entries.location]\nkind = \"path\"\npath = \"{}\"\n", Uuid::new_v4(), env.models().join("von-hand").display())).unwrap();
    let list = scan(&mut c).await;
    assert_eq!(
        names(&list),
        ["qwen", "von-hand"],
        "Änderung von außen übernommen"
    );

    std::fs::write(&file, "format = 1\n[[entries]\nkaputt").unwrap();
    let list = scan(&mut c).await;
    assert!(
        list["file_error"].as_str().unwrap().contains("line"),
        "Stelle genannt: {list}"
    );
    assert!(names(&list).is_empty(), "leer weiter");
    let err = c
        .call::<Value>("catalog.add", json!({ "path": qwen }))
        .await
        .unwrap_err();
    assert!(matches!(err, ClientError::Remote(_)));
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        "format = 1\n[[entries]\nkaputt",
        "nicht überschrieben"
    );
}

/// MDL-014/AK2: Während des Einlesens kommt Fortschritt, die Oberfläche kann weiter
/// fragen, und der Abbruch beendet es. MDL-007/AK5: Die Liste erscheint, bevor die
/// Größen feststehen.
#[tokio::test]
async fn mdl_014_ak2_mdl_007_ak5_fortschritt_abbruch_groessen() {
    let mut env = Env::new("fortschritt");
    let mut c = env
        .client_with(&["--set-env".into(), "INFVR_CATALOG_DELAY_MS=40".into()])
        .await;
    for i in 0..3 {
        model(&env.models().join(format!("m{i}")));
    }
    // genug Ordner, dass der Abbruch auch unter Last vor dem Ende ankommt (200 × 40 ms)
    for i in 0..200 {
        std::fs::create_dir_all(env.models().join(format!("leer/{i}"))).unwrap();
    }
    let _: Value = c
        .call("catalog.sources.add", json!({ "path": env.models() }))
        .await
        .unwrap();
    c.attach().await.unwrap();
    // Abbruch während der Ordner durchsucht werden
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut progress = 0;
    while progress == 0 {
        if let Some(infvr_daemon::protocol::Event::CatalogProgress { scan }) =
            c.next_event(Duration::from_millis(500)).await
            && scan.running
        {
            progress += 1;
        }
        assert!(Instant::now() < deadline, "kein Fortschritt");
    }
    let started = Instant::now();
    let list: Value = c.call("catalog.list", Value::Null).await.unwrap();
    assert!(
        started.elapsed() < Duration::from_millis(300),
        "bedienbar während des Einlesens"
    );
    assert_eq!(list["scan"]["running"], true);
    let cancelled: Value = c.call("catalog.scan.cancel", Value::Null).await.unwrap();
    assert_eq!(cancelled, true);
    let deadline = Instant::now() + Duration::from_secs(10);
    let list = loop {
        let l: Value = c.call("catalog.list", Value::Null).await.unwrap();
        if l["scan"]["running"] == false {
            break l;
        }
        assert!(Instant::now() < deadline, "Abbruch wirkt nicht");
        tokio::time::sleep(Duration::from_millis(20)).await;
    };
    assert_eq!(list["scan"]["cancelled"], true, "{}", list["scan"]);
    assert!(
        list["scan"]["visited"].as_u64().unwrap() < 200,
        "{}",
        list["scan"]
    );

    // Ohne leere Ordner: Liste zuerst, Größen danach
    std::fs::remove_dir_all(env.models().join("leer")).unwrap();
    let _: Value = c.call("catalog.scan", Value::Null).await.unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let l: Value = c.call("catalog.list", Value::Null).await.unwrap();
        if l["items"].as_array().unwrap().len() == 3 {
            assert_eq!(l["scan"]["running"], true);
            assert!(
                l["items"][0]["facts"]["size_bytes"].is_null(),
                "Größe folgt"
            );
            break;
        }
        assert!(Instant::now() < deadline, "Liste erscheint nicht");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let list = scan(&mut c).await;
    assert!(list["items"][0]["facts"]["size_bytes"].as_u64().unwrap() > 0);
}

/// MDL-014/AK6: Einlesen bei laufendem Server beeinflusst ihn nicht.
/// MDL-017/AK2: Ohne Berechnung für die Engine steht „keine Schätzung möglich“ mit Grund.
#[tokio::test]
async fn mdl_014_ak6_mdl_017_ak2_server_und_schaetzung() {
    let mut env = Env::new("server");
    let mut c = env.client().await;
    let engine = register_mock(&mut c).await;
    model(&env.models().join("qwen"));
    let added: Value = c
        .call("catalog.add", json!({ "path": env.models().join("qwen") }))
        .await
        .unwrap();
    let preset = save_preset(
        &mut c,
        engine,
        "Läuft",
        &env.models().join("qwen").display().to_string(),
    )
    .await;
    let _: Value = c
        .call("server.start", json!({ "preset": preset }))
        .await
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    let pid = loop {
        let s = c.status().await.unwrap();
        if s.state.kind() == infvr_core::state::StateKind::Ready {
            break s.state.pid().unwrap();
        }
        assert!(Instant::now() < deadline);
        tokio::time::sleep(Duration::from_millis(30)).await;
    };
    let list = scan(&mut c).await;
    assert_eq!(
        item(&list, "qwen")["running"],
        true,
        "Eintrag des laufenden Servers"
    );
    let s = c.status().await.unwrap();
    assert_eq!(s.state.pid(), Some(pid), "Server unberührt");
    assert_eq!(s.state.kind(), infvr_core::state::StateKind::Ready);
    c.stop().await.unwrap();

    let estimate: Value = c
        .call(
            "catalog.estimate",
            json!({ "id": added["entry"]["id"], "engine_id": engine }),
        )
        .await
        .unwrap();
    assert!(estimate["estimate"].is_null());
    assert!(
        estimate["reason"]
            .as_str()
            .unwrap()
            .contains("keine Berechnung"),
        "{estimate}"
    );
}

/// MDL-018/AK1, AK2, AK5: Die Prüfung nennt Zustand, Zahl je Format und wie viele Modelle eine
/// Engine lesen kann; sie legt nur auf Wunsch an und übernimmt nichts. GGUF zählt, auch ohne
/// Engine dafür; Teile und Begleitdateien zählen nicht.
#[tokio::test]
async fn mdl_018_ak1_ak2_ak5_ordner_pruefen() {
    let mut env = Env::new("ordner");
    let dir = env.models();
    model(&dir.join("Qwen/Qwen3-8B"));
    for f in [
        "gguf/klein.gguf",
        "gguf/gross-00001-of-00003.gguf",
        "gguf/gross-00002-of-00003.gguf",
        "gguf/gross-00003-of-00003.gguf",
        "gguf/mmproj-klein-f16.gguf",
        "gguf/liesmich.txt",
    ] {
        write(&dir.join(f), b"x");
    }
    let mut c = env.client().await;
    let engine = register_mock(&mut c).await;
    let shown = dir.display().to_string();
    let check = |path: String, create: bool| json!({ "path": path, "create": create });

    let r: Value = c
        .call("folders.check", check(format!(" {shown}/ "), false))
        .await
        .unwrap();
    assert_eq!(r["path"], shown.as_str());
    assert_eq!((&r["state"], &r["writable"]), (&json!("ok"), &json!(true)));
    assert_eq!(r["found"], 3, "{r}");
    let count = |title: &str| {
        let f = r["formats"].as_array().unwrap();
        f.iter().find(|f| f["title"] == title).unwrap()["count"].clone()
    };
    assert_eq!(count("GGUF"), 2);
    assert_eq!(count("Hugging-Face-Ordner"), 1);
    assert_eq!(r["engines"][0]["engine_id"], engine.to_string());
    assert_eq!(r["engines"][0]["usable"], 1);
    assert_eq!(
        r["engines"][0]["reads"],
        json!(["Hugging-Face-Ordner", "Mock-Modelldatei"])
    );
    assert_eq!(r["incomplete"], false);

    // Gründe, aus denen ein Ordner nicht taugt
    for (path, state) in [
        (format!("{shown}/fehlt"), "missing"),
        (format!("{shown}/gguf/liesmich.txt"), "file"),
        (format!("{shown}/gguf/klein.gguf"), "model"),
        (format!("{shown}/Qwen/Qwen3-8B"), "model"),
    ] {
        let r: Value = c
            .call("folders.check", check(path.clone(), false))
            .await
            .unwrap();
        assert_eq!(r["state"], state, "{path}");
        assert_eq!(r["found"], 0);
    }
    assert!(!dir.join("fehlt").exists(), "nichts von selbst angelegt");
    let relative = c
        .call::<Value>("folders.check", check("ai/models".into(), false))
        .await;
    assert!(relative.unwrap_err().to_string().contains("vollständiger"));
    let r: Value = c
        .call("folders.check", check(format!("{shown}/neu/tief"), true))
        .await
        .unwrap();
    assert_eq!((&r["state"], &r["found"]), (&json!("ok"), &json!(0)));
    assert!(dir.join("neu/tief").is_dir());

    // Übernehmen ist die Einstellung; danach führt der Katalog alles daraus, auch GGUF
    let f: Value = c.call("folders.get", Value::Null).await.unwrap();
    assert_eq!(f["models_chosen"], false);
    let _: Value = c
        .call(
            "settings.set",
            json!({ "key": "download_dir", "value": shown }),
        )
        .await
        .unwrap();
    let list = scan(&mut c).await;
    assert_eq!(list["items"].as_array().unwrap().len(), 3, "{list}");
    let gguf = item(&list, "klein.gguf");
    assert_eq!(gguf["facts"]["formats"], json!(["gguf"]));
    assert_eq!(gguf["engines"][0]["usable"], false);
    assert_eq!(gguf["source"], shown.as_str());
}

/// MDL-018/AK3: Ein abweichender Ordner einer Engine-Art wird zusätzlich durchsucht.
#[tokio::test]
async fn mdl_018_ak3_abweichender_ordner() {
    let mut env = Env::new("abweichend");
    let (all, own) = (env.root.join("alle"), env.root.join("nur-mock"));
    model(&all.join("Gemeinsam"));
    model(&own.join("Eigenes"));
    let mut c = env.client().await;
    register_mock(&mut c).await;
    for (key, value) in [
        ("download_dir", json!(all)),
        ("engine_model_dirs", json!({ "mock": own })),
    ] {
        let _: Value = c
            .call("settings.set", json!({ "key": key, "value": value }))
            .await
            .unwrap();
    }
    let list = scan(&mut c).await;
    assert_eq!(names(&list), ["Eigenes", "Gemeinsam"]);
    let f: Value = c.call("folders.get", Value::Null).await.unwrap();
    assert_eq!(f["models"], json!(all));
    assert_eq!(f["engines"][0]["kind"], "mock");
    assert_eq!(f["engines"][0]["path"], json!(own));
}

/// CMD-005/AK5, AK6 und START-003/AK9: Vorschlag neben dem Modellordner, Umzug samt schon
/// dort liegender Presets, Ablehnung bei einem Konflikt, Meldung bei fehlendem Ordner.
#[tokio::test]
async fn cmd_005_ak5_ak6_start_003_ak9_ordner_der_templates() {
    let mut env = Env::new("templates");
    let models = env.root.join("ai/models");
    model(&models.join("M"));
    let mut c = env.client().await;
    let engine = register_mock(&mut c).await;
    let p = save_preset(
        &mut c,
        engine,
        "Eins",
        &models.join("M").display().to_string(),
    )
    .await;
    let set = |dir: &Path| json!({ "key": "template_dir", "value": dir });
    let file = format!("{}.toml", p.id);
    let old = env.root.join("config/presets");

    let f: Value = c.call("folders.get", Value::Null).await.unwrap();
    assert_eq!(
        f["templates_suggested"],
        Value::Null,
        "kein Modellordner gewählt"
    );
    let _: Value = c
        .call(
            "settings.set",
            json!({ "key": "download_dir", "value": models }),
        )
        .await
        .unwrap();
    let f: Value = c.call("folders.get", Value::Null).await.unwrap();
    let beside = env.root.join("ai/templates");
    assert_eq!(f["templates_suggested"], json!(beside));
    assert_eq!(f["template_count"], 1);
    assert!(!beside.exists(), "ein Vorschlag legt nichts an");

    // Umzug
    let _: Value = c.call("settings.set", set(&beside)).await.unwrap();
    assert!(beside.join(&file).is_file() && !old.join(&file).exists());
    let f: Value = c.call("folders.get", Value::Null).await.unwrap();
    assert_eq!(f["templates"], json!(beside));
    assert_eq!(f["templates_chosen"], true);
    let two = save_preset(
        &mut c,
        engine,
        "Zwei",
        &models.join("M").display().to_string(),
    )
    .await;
    assert!(beside.join(format!("{}.toml", two.id)).is_file());

    // derselbe Ordner über eine Verknüpfung: nichts geht verloren
    let link = env.root.join("verknuepft");
    std::os::unix::fs::symlink(&beside, &link).unwrap();
    let _: Value = c.call("settings.set", set(&link)).await.unwrap();
    assert!(beside.join(&file).is_file());

    // Konflikt: andere Fassung desselben Presets am Ziel
    let other = env.root.join("anders");
    let text = std::fs::read_to_string(beside.join(&file)).unwrap();
    write(
        &other.join("x.toml"),
        text.replace("Eins", "Eins, anders").as_bytes(),
    );
    let e = c
        .call::<Value>("settings.set", set(&other))
        .await
        .unwrap_err()
        .to_string();
    assert!(e.contains("Eins") && e.contains("Nichts"), "{e}");
    assert!(beside.join(&file).is_file());
    assert_eq!(std::fs::read_dir(&other).unwrap().count(), 1);
    let f: Value = c.call("folders.get", Value::Null).await.unwrap();
    assert_eq!(f["templates"], json!(link), "unverändert");

    // nicht erreichbar: melden, nichts anlegen, nichts speichern
    std::fs::remove_file(&link).unwrap();
    let list: Value = c.call("presets.list", Value::Null).await.unwrap();
    let error = list["errors"][0].as_str().unwrap();
    assert!(error.contains("nicht erreichbar"), "{error}");
    let mut lost = ServerPreset::new(Uuid::new_v4(), "Drei", engine);
    lost.settings.model_ref = Some("m".into());
    let saved = c
        .call::<Value>("presets.save", json!({ "preset": lost }))
        .await;
    assert!(saved.unwrap_err().to_string().contains("nicht erreichbar"));
    assert!(!link.exists());

    // zurück auf die Vorgabe nimmt die Presets wieder mit
    let _: Value = c.call("settings.set", set(&beside)).await.unwrap();
    let _: Value = c
        .call("settings.reset", json!({ "key": "template_dir" }))
        .await
        .unwrap();
    assert!(old.join(&file).is_file() && !beside.join(&file).exists());
}
