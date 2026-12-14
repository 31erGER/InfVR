//! `infvr-server` als eigenständiges Programm auf dem Rechner (DIST-019): Adresse beim Start,
//! eine Instanz je Datenverzeichnis, Benutzerdienst. Nur unter Linux.
#![cfg(target_os = "linux")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const SERVER: &str = env!("CARGO_BIN_EXE_infvr-server");

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

fn root(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("infvr-eigen-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    root
}

/// Aufruf mit eigenen Verzeichnissen; `run` wählt das Laufzeitverzeichnis.
fn server(root: &Path, run: &str, port: u16) -> Command {
    let mut cmd = Command::new(SERVER);
    cmd.args(["--listen", &format!("127.0.0.1:{port}")])
        .args(["--secret-store", "memory", "--telemetry", "none"])
        .arg("--config-dir")
        .arg(root.join("config"))
        .arg("--data-dir")
        .arg(root.join("data"))
        .arg("--cache-dir")
        .arg(root.join("cache"))
        .arg("--state-dir")
        .arg(root.join("state"))
        .arg("--runtime-dir")
        .arg(root.join(run))
        .env_remove("INFVR_ZUGANG")
        .stdin(Stdio::null());
    cmd
}

struct Started {
    child: Child,
    log: Arc<Mutex<String>>,
}

impl Drop for Started {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn start(mut cmd: Command) -> Started {
    let mut child = cmd
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let log = Arc::new(Mutex::new(String::new()));
    let sink = log.clone();
    let pipe = child.stderr.take().unwrap();
    std::thread::spawn(move || {
        for line in BufReader::new(pipe).lines().map_while(Result::ok) {
            let mut s = sink.lock().unwrap();
            s.push_str(&line);
            s.push('\n');
        }
    });
    Started { child, log }
}

fn wait_for(started: &Started, text: &str) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !started.log.lock().unwrap().contains(text) {
        assert!(
            Instant::now() < deadline,
            "„{text}“ fehlt: {}",
            started.log.lock().unwrap()
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

/// DIST-019/AK1, AK5: Der Start nennt die Adresse an 127.0.0.1; ein zweiter Start mit
/// demselben Datenverzeichnis startet keine zweite Instanz und nennt die Adresse der laufenden,
/// auch mit anderem Laufzeitverzeichnis und anderem Port. Nach dem Ende startet er wieder.
#[test]
fn dist_019_ak1_ak5_eine_instanz_je_datenverzeichnis() {
    let root = root("instanz");
    let port = free_port();
    let first = start(server(&root, "run", port));
    let address = format!("http://127.0.0.1:{port}");
    wait_for(&first, &format!("lauscht auf {address}"));

    let other = free_port();
    let begun = Instant::now();
    let out = server(&root, "run-2", other).output().unwrap();
    assert!(out.status.success(), "{}", text(&out));
    assert!(begun.elapsed() < Duration::from_secs(5));
    let said = text(&out);
    assert!(
        said.contains("läuft bereits") && said.contains(&address),
        "{said}"
    );
    assert!(!said.contains(&other.to_string()), "{said}");
    assert!(
        TcpListener::bind(("127.0.0.1", other)).is_ok(),
        "zweite Instanz lauscht"
    );

    drop(first);
    let again = start(server(&root, "run-2", other));
    wait_for(&again, &format!("lauscht auf http://127.0.0.1:{other}"));
    drop(again);
    let _ = std::fs::remove_dir_all(&root);
}

/// DIST-019/AK8: Liegt `daten/` neben dem Programm, gelten die Ordner dort; eine Variable
/// geht vor, das Laufzeitverzeichnis bleibt. Ohne `daten/` gilt XDG wie bisher.
#[test]
fn dist_019_ak8_daten_im_programmordner() {
    let root = root("programmordner");
    let folder = root.join("irgendwo/infvr-server");
    std::fs::create_dir_all(&folder).unwrap();
    let program = folder.join("infvr-server");
    std::fs::copy(SERVER, &program).unwrap();
    let dirs = |env: &[(&str, &str)]| {
        let mut cmd = Command::new(&program);
        cmd.arg("--dirs")
            .env("HOME", root.join("home"))
            .env("XDG_RUNTIME_DIR", root.join("run"));
        for var in [
            "INFVR_CONFIG_DIR",
            "INFVR_DATA_DIR",
            "INFVR_CACHE_DIR",
            "INFVR_STATE_DIR",
            "INFVR_RUNTIME_DIR",
            "XDG_CONFIG_HOME",
            "XDG_DATA_HOME",
            "XDG_CACHE_HOME",
            "XDG_STATE_HOME",
        ] {
            cmd.env_remove(var);
        }
        for (k, v) in env {
            cmd.env(k, v);
        }
        text(&cmd.output().unwrap())
    };
    let home = root.join("home");
    let before = dirs(&[]);
    assert!(
        before.contains(&format!(
            "INFVR_DATA_DIR={}",
            home.join(".local/share/infvr").display()
        )),
        "ohne daten/ gilt XDG: {before}"
    );
    std::fs::create_dir_all(folder.join("daten")).unwrap();
    let listed = dirs(&[]);
    for (var, name) in [
        ("INFVR_CONFIG_DIR", "konfiguration"),
        ("INFVR_DATA_DIR", "daten"),
        ("INFVR_CACHE_DIR", "zwischenspeicher"),
        ("INFVR_STATE_DIR", "protokolle"),
    ] {
        let expected = format!("{var}={}", folder.join(name).display());
        assert!(listed.contains(&expected), "fehlt {expected}: {listed}");
    }
    let run = format!("INFVR_RUNTIME_DIR={}", root.join("run/infvr").display());
    assert!(listed.contains(&run), "{listed}");
    let own = dirs(&[("INFVR_DATA_DIR", "/x/daten")]);
    assert!(
        own.contains("INFVR_DATA_DIR=/x/daten"),
        "Variable geht vor: {own}"
    );
    assert!(
        own.contains(&format!(
            "INFVR_CONFIG_DIR={}",
            folder.join("konfiguration").display()
        )),
        "{own}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// DIST-019/AK7: Ist die Adresse belegt, endet der Start mit Fehler und nennt Adresse,
/// Ursachen und Abhilfe statt nur des Fehlers des Betriebssystems.
#[test]
fn dist_019_ak7_belegte_adresse() {
    let root = root("belegt");
    let besetzt = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = besetzt.local_addr().unwrap().port();
    let out = server(&root, "run", port).output().unwrap();
    assert!(!out.status.success(), "{}", text(&out));
    let said = text(&out);
    for erwartet in [
        format!("127.0.0.1:{port} ist belegt"),
        "docker compose".into(),
        "ss -ltnp".into(),
        "--listen".into(),
    ] {
        assert!(said.contains(&erwartet), "fehlt „{erwartet}“: {said}");
    }
    drop(besetzt);
    let _ = std::fs::remove_dir_all(&root);
}

/// Ersatz für `systemctl`, der seine Aufrufe in eine Datei schreibt.
fn fake_systemctl(dir: &Path, exit: u8) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let log = dir.join("systemctl.log");
    let script = bin.join("systemctl");
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\necho \"$*\" >> '{}'\nexit {exit}\n",
            log.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    log
}

fn dienst(root: &Path, args: &[&str], path: &str) -> Output {
    Command::new(SERVER)
        .arg("dienst")
        .args(args)
        .env("HOME", root.join("home"))
        .env("XDG_CONFIG_HOME", root.join("xdg"))
        .env("PATH", path)
        .output()
        .unwrap()
}

/// DIST-019/AK3: Auf Befehl eine Dienstdatei des Benutzers anlegen und einschalten, auf Befehl
/// ausschalten und entfernen – im Konfigurationsverzeichnis des Benutzers, ohne
/// Administratorrechte; ohne `systemctl` bleibt die Datei mit einem Hinweis liegen.
#[test]
fn dist_019_ak3_benutzerdienst() {
    let root = root("dienst");
    let log = fake_systemctl(&root, 0);
    let path = format!("{}:/usr/bin:/bin", root.join("bin").display());
    let unit = root.join("xdg/systemd/user/infvr-server.service");

    let out = dienst(&root, &["einrichten", "--listen", "127.0.0.1:9123"], &path);
    assert!(out.status.success(), "{}", text(&out));
    let content = std::fs::read_to_string(&unit).unwrap();
    let exe = std::fs::canonicalize(SERVER).unwrap();
    assert!(
        content.contains(&format!(
            "ExecStart=\"{}\" \"--listen\" \"127.0.0.1:9123\"",
            exe.display()
        )),
        "{content}"
    );
    assert!(content.contains("WantedBy=default.target"), "{content}");
    let calls = std::fs::read_to_string(&log).unwrap();
    assert!(
        calls.contains("--user enable --now infvr-server.service"),
        "{calls}"
    );
    assert!(!calls.contains("sudo"));

    let out = dienst(&root, &["entfernen"], &path);
    assert!(out.status.success(), "{}", text(&out));
    assert!(!unit.exists());
    let calls = std::fs::read_to_string(&log).unwrap();
    assert!(
        calls.contains("--user disable --now infvr-server.service"),
        "{calls}"
    );

    // ohne systemctl: Datei angelegt, Hinweis, Exit-Code ungleich 0
    let empty = root.join("leer");
    std::fs::create_dir_all(&empty).unwrap();
    let out = dienst(&root, &["einrichten"], &empty.display().to_string());
    assert!(!out.status.success());
    assert!(unit.exists());
    assert!(
        text(&out).contains("systemctl --user enable --now"),
        "{}",
        text(&out)
    );
    let out = dienst(&root, &["entfernen"], &empty.display().to_string());
    assert!(out.status.success(), "{}", text(&out));
    assert!(!unit.exists());

    // unbekannter Unterbefehl
    let out = dienst(&root, &["anlegen"], &path);
    assert_eq!(out.status.code(), Some(2));
    let _ = std::fs::remove_dir_all(&root);
}

/// Einfache HTTP/1.1-Anfrage mit frei wählbarem Host; gibt Statuszeile und Körper zurück.
fn http(port: u16, method: &str, path: &str, host: &str, body: &str) -> (u16, String) {
    use std::io::{Read, Write};
    let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    write!(
        s,
        "{method} {path} HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut answer = String::new();
    s.read_to_string(&mut answer).unwrap();
    let status = answer
        .split_whitespace()
        .nth(1)
        .and_then(|c| c.parse().ok())
        .unwrap_or(0);
    let body = answer
        .split_once("\r\n\r\n")
        .map(|(_, b)| b.to_string())
        .unwrap_or_default();
    (status, body)
}

/// DIST-019/AK4: Für das eigenständige Programm gelten die Verzeichnisse aus den Variablen
/// (DIST-016/AK1) und der Schutz nach DIST-015/AK1; geheime Werte liegen ohne ausdrückliche
/// Wahl im Schlüsselbund des Betriebssystems.
#[test]
fn dist_019_ak4_schutz_konfiguration_schluesselbund() {
    let root = root("ak4");
    let port = free_port();
    let mut cmd = Command::new(SERVER);
    cmd.args(["--listen", &format!("127.0.0.1:{port}")])
        .args(["--telemetry", "none"])
        .env("INFVR_CONFIG_DIR", root.join("config"))
        .env("INFVR_DATA_DIR", root.join("data"))
        .env("INFVR_CACHE_DIR", root.join("cache"))
        .env("INFVR_STATE_DIR", root.join("state"))
        .env("INFVR_RUNTIME_DIR", root.join("run"))
        .env_remove("INFVR_SECRET_STORE")
        .env_remove("INFVR_ZUGANG")
        .stdin(Stdio::null());
    let started = start(cmd);
    wait_for(&started, &format!("lauscht auf http://127.0.0.1:{port}"));

    // DIST-016/AK1: Datenverzeichnis aus INFVR_DATA_DIR (dort liegt die Sperre der Instanz)
    let lock = std::fs::read_to_string(root.join("data").join("infvr-server.lock")).unwrap();
    assert_eq!(lock.trim(), format!("http://127.0.0.1:{port}"));

    // DIST-015/AK1: fremder Host wird abgewiesen, der eigene nicht
    let info = r#"{"method":"system.info","params":null}"#;
    let (status, _) = http(port, "POST", "/api/rpc", "infvr.example:80", info);
    assert_eq!(status, 403);
    let (status, body) = http(port, "POST", "/api/rpc", &format!("127.0.0.1:{port}"), info);
    assert_eq!(status, 200, "{body}");

    // Geheimnisse: Vorgabe ist der Schlüsselbund des Betriebssystems
    let value: serde_json::Value = serde_json::from_str(&body).unwrap();
    let info = value.get("Ok").unwrap_or(&value);
    assert_eq!(
        info["secret_store"], "Schlüsselbund des Betriebssystems",
        "{value}"
    );
    assert_eq!(info["mode"], "server", "{value}");
    drop(started);
    let _ = std::fs::remove_dir_all(&root);
}
