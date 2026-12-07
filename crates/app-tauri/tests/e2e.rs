//! Ende-zu-Ende-Prüfung der gebauten Desktop-App (nur im Paketbau, `tools/package.ps1`):
//! Paketinhalt, echtes Fenster unter Xvfb mit Fenstermanager, Dienst, Ports und Speicher.
//!
//! Erwartet `VLLM_DECK_TEST_DEB`, `VLLM_DECK_TEST_APPIMAGE` und eine Bildschirmsitzung
//! (`DISPLAY`) mit Fenstermanager; `wmctrl -c` schließt das Fenster wie der Benutzer.
#![cfg(target_os = "linux")]
// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::{BTreeSet, HashSet};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use deck_core::preset::ServerPreset;
use deck_core::settings::ParamPath;
use deck_core::state::StateKind;
use deck_daemon::client::Client;
use deck_daemon::paths::Paths;
use serde_json::{Value, json};
use uuid::Uuid;

const WAIT: Duration = Duration::from_secs(30);

fn env_path(name: &str) -> PathBuf {
    std::env::var_os(name)
        .unwrap_or_else(|| panic!("{name} fehlt – nur über tools/package.ps1 ausführen"))
        .into()
}

fn run(cmd: &mut Command) -> String {
    let out = cmd.output().unwrap();
    assert!(
        out.status.success(),
        "{cmd:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn built(name: &str) -> PathBuf {
    std::env::current_exe()
        .unwrap()
        .ancestors()
        .map(|a| a.join(name))
        .find(|p| p.is_file())
        .unwrap_or_else(|| panic!("{name} fehlt"))
}

/// Inhalt des .deb, einmal je Testlauf ausgepackt.
fn deb_root() -> PathBuf {
    let root = std::env::temp_dir().join(format!("deck-deb-{}", std::process::id()));
    if !root.join("usr/bin/vllm-deck").is_file() {
        std::fs::create_dir_all(&root).unwrap();
        run(Command::new("dpkg-deb")
            .arg("-x")
            .arg(env_path("VLLM_DECK_TEST_DEB"))
            .arg(&root));
    }
    root
}

/// Eigene Benutzerumgebung je Test: Laufzeit-, Daten-, Konfigurations- und Cache-Ort.
struct Session {
    root: PathBuf,
}

impl Session {
    fn new(name: &str) -> Session {
        let root = std::env::temp_dir().join(format!("deck-e2e-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for d in ["home", "run", "data", "config", "cache", "state"] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        std::fs::set_permissions(root.join("run"), std::fs::Permissions::from_mode(0o700)).unwrap();
        Session { root }
    }

    fn paths(&self) -> Paths {
        Paths {
            runtime_dir: self.root.join("run/vllm-deck"),
            state_dir: self.root.join("state/vllm-deck"),
        }
    }

    fn command(&self, program: &Path) -> Command {
        let mut cmd = Command::new(program);
        for (var, dir) in [
            ("HOME", "home"),
            ("XDG_RUNTIME_DIR", "run"),
            ("XDG_DATA_HOME", "data"),
            ("XDG_CONFIG_HOME", "config"),
            ("XDG_CACHE_HOME", "cache"),
            ("XDG_STATE_HOME", "state"),
        ] {
            cmd.env(var, self.root.join(dir));
        }
        cmd.stdin(Stdio::null()).stdout(Stdio::null());
        cmd
    }

    fn start(&self, program: &Path) -> App {
        self.start_cmd(self.command(program))
    }

    /// Startet einen vorbereiteten Befehl (z. B. unter strace) und wartet, bis die
    /// Oberfläche geladen ist; die Dauer bis dahin steht in `App::startup`.
    fn start_cmd(&self, mut cmd: Command) -> App {
        let stderr = self.root.join(format!(
            "app-{}.log",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let started = Instant::now();
        let child = cmd
            .stderr(std::fs::File::create(&stderr).unwrap())
            .spawn()
            .unwrap();
        let mut app = App {
            child,
            stderr,
            startup: Duration::ZERO,
        };
        app.wait_log("Oberfläche geladen");
        app.startup = started.elapsed();
        app
    }

    async fn client(&self) -> Client {
        Client::connect(&self.paths()).await.unwrap()
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let pattern = self.root.display().to_string();
        let _ = Command::new("pkill").args(["-f", &pattern]).status();
        std::thread::sleep(Duration::from_millis(300));
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

struct App {
    child: Child,
    stderr: PathBuf,
    /// vom Start bis zur geladenen Oberfläche
    startup: Duration,
}

impl App {
    fn pid(&self) -> u32 {
        self.child.id()
    }

    fn log(&self) -> String {
        std::fs::read_to_string(&self.stderr).unwrap_or_default()
    }

    fn wait_log(&self, needle: &str) {
        let deadline = Instant::now() + WAIT;
        while !self.log().contains(needle) {
            assert!(
                Instant::now() < deadline,
                "„{needle}“ fehlt; Ausgabe der App:\n{}",
                self.log()
            );
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// Fenster der App (X11-Kennung) über die Prozess-ID.
    fn window(&self) -> String {
        let deadline = Instant::now() + WAIT;
        loop {
            let out = Command::new("xdotool")
                .args([
                    "search",
                    "--onlyvisible",
                    "--pid",
                    &self.pid().to_string(),
                    "--name",
                    "vllm-deck",
                ])
                .output()
                .unwrap();
            let id = String::from_utf8_lossy(&out.stdout)
                .lines()
                .next()
                .map(str::to_string);
            if let Some(id) = id {
                return id;
            }
            assert!(
                Instant::now() < deadline,
                "kein Fenster; Ausgabe:\n{}",
                self.log()
            );
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// Schließt das Fenster wie der Benutzer (Fenstermanager, WM_DELETE_WINDOW).
    fn close_window(&self) {
        run(Command::new("wmctrl").args(["-i", "-c", &self.window()]));
    }

    fn wait_exit(&mut self, timeout: Duration) -> Option<std::process::ExitStatus> {
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                return Some(status);
            }
            if Instant::now() >= deadline {
                return None;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

impl Drop for App {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn alive(pid: u32) -> bool {
    Path::new(&format!("/proc/{pid}")).exists()
}

/// Der Prozess und alle seine Nachkommen (Web-Ansicht: eigene WebKit-Prozesse).
fn tree(root: u32) -> Vec<u32> {
    let mut parents: Vec<(u32, u32)> = Vec::new();
    for entry in std::fs::read_dir("/proc").unwrap().flatten() {
        let Ok(pid) = entry.file_name().to_string_lossy().parse::<u32>() else {
            continue;
        };
        let Ok(stat) = std::fs::read_to_string(format!("/proc/{pid}/stat")) else {
            continue;
        };
        // Feld 4 nach dem Programmnamen in Klammern
        if let Some(rest) = stat.rsplit_once(')').map(|(_, r)| r.to_string()) {
            if let Some(ppid) = rest.split_whitespace().nth(1).and_then(|p| p.parse().ok()) {
                parents.push((pid, ppid));
            }
        }
    }
    let mut all = vec![root];
    let mut i = 0;
    while i < all.len() {
        let p = all[i];
        all.extend(parents.iter().filter(|(_, pp)| *pp == p).map(|(c, _)| *c));
        i += 1;
    }
    all
}

fn status_kb(pid: u32, file: &str, key: &str) -> u64 {
    std::fs::read_to_string(format!("/proc/{pid}/{file}"))
        .unwrap_or_default()
        .lines()
        .find(|l| l.starts_with(key))
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|v| v.parse().ok())
        .unwrap_or(0)
}

fn name(pid: u32) -> String {
    std::fs::read_to_string(format!("/proc/{pid}/comm"))
        .unwrap_or_default()
        .trim()
        .to_string()
}

/// Lauschende TCP-Sockets der angegebenen Prozesse (IPv4 und IPv6).
fn tcp_listeners(pids: &[u32]) -> Vec<String> {
    let mut inodes = HashSet::new();
    for pid in pids {
        let Ok(fds) = std::fs::read_dir(format!("/proc/{pid}/fd")) else {
            continue;
        };
        for fd in fds.flatten() {
            if let Ok(target) = std::fs::read_link(fd.path()) {
                let t = target.to_string_lossy().into_owned();
                if let Some(inode) = t.strip_prefix("socket:[").and_then(|s| s.strip_suffix(']')) {
                    inodes.insert(inode.to_string());
                }
            }
        }
    }
    let mut found = Vec::new();
    for table in ["/proc/net/tcp", "/proc/net/tcp6"] {
        for line in std::fs::read_to_string(table)
            .unwrap_or_default()
            .lines()
            .skip(1)
        {
            let f: Vec<&str> = line.split_whitespace().collect();
            if f.len() > 9 && f[3] == "0A" && inodes.contains(f[9]) {
                found.push(format!("{table} {}", f[1]));
            }
        }
    }
    found
}

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

async fn register_mock(c: &mut Client) -> Uuid {
    let reg: Value = c
        .call(
            "engines.register",
            json!({ "program": built("mock-engine"), "name": "Mock" }),
        )
        .await
        .unwrap();
    serde_json::from_value(reg["installation"]["id"].clone()).unwrap()
}

/// Startet die simulierte Engine mit zusätzlichen Argumenten und wartet auf „bereit“.
async fn start_mock(c: &mut Client, engine: Uuid, extra: &[&str]) -> u32 {
    let mut p = ServerPreset::new(Uuid::new_v4(), "E2E", engine);
    p.settings.model_ref = Some("org/model".into());
    p.settings.set(ParamPath::top("--port"), json!(free_port()));
    p.settings.raw_extra = extra.iter().map(|s| s.to_string()).collect();
    let _: Value = c
        .call("server.start", json!({ "preset": p }))
        .await
        .unwrap();
    wait_ready(c).await
}

async fn start_mock_server(c: &mut Client) -> u32 {
    let engine = register_mock(c).await;
    start_mock(c, engine, &[]).await
}

async fn wait_ready(c: &mut Client) -> u32 {
    let deadline = Instant::now() + WAIT;
    loop {
        let snap = c.status().await.unwrap();
        if snap.state.kind() == StateKind::Ready {
            return snap.state.pid().unwrap();
        }
        assert!(Instant::now() < deadline, "nicht bereit: {:?}", snap.state);
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

fn package_files_deb() -> Vec<String> {
    run(Command::new("dpkg-deb")
        .arg("-c")
        .arg(env_path("VLLM_DECK_TEST_DEB")))
    .lines()
    .filter_map(|l| {
        l.split_whitespace()
            .nth(5)
            .map(|p| format!("/{}", p.trim_start_matches("./")))
    })
    .collect()
}

fn appimage_root() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("deck-appimage-{}", std::process::id()));
    if !dir.join("squashfs-root").is_dir() {
        std::fs::create_dir_all(&dir).unwrap();
        run(Command::new(env_path("VLLM_DECK_TEST_APPIMAGE"))
            .arg("--appimage-extract")
            .current_dir(&dir));
    }
    dir.join("squashfs-root")
}

fn walk(dir: &Path, base: &Path, out: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        let rel = format!("/{}", path.strip_prefix(base).unwrap().display());
        if entry.file_type().unwrap().is_dir() {
            walk(&path, base, out);
        }
        out.push(rel);
    }
}

fn bundled_browser(files: &[String]) -> Vec<String> {
    files
        .iter()
        .filter(|f| {
            let l = f.to_lowercase();
            let file = l.rsplit('/').next().unwrap_or_default();
            [
                "electron",
                "chromium",
                "chrome",
                "libcef",
                "libnode",
                "node_modules",
                ".asar",
            ]
            .iter()
            .any(|bad| l.contains(bad))
                || file == "node"
        })
        .cloned()
        .collect()
}

/// DIST-003/AK1: Weder .deb noch AppImage enthalten Electron, Chromium oder Node.js.
/// Das .deb nutzt die WebKitGTK-Bibliothek des Systems (Abhängigkeit statt Inhalt).
#[test]
#[ignore = "nur im Paketbau (tools/package.ps1)"]
fn dist_003_ak1_kein_gebuendelter_browser() {
    let deb = package_files_deb();
    assert_eq!(bundled_browser(&deb), Vec::<String>::new(), "im .deb");
    assert!(
        !deb.iter().any(|f| f.contains("webkit")),
        "das .deb bringt keine Web-Ansicht mit"
    );
    let depends = run(Command::new("dpkg-deb")
        .args(["-f"])
        .arg(env_path("VLLM_DECK_TEST_DEB"))
        .arg("Depends"));
    assert!(depends.contains("libwebkit2gtk-4.1"), "Depends: {depends}");

    let mut files = Vec::new();
    let root = appimage_root();
    walk(&root, &root, &mut files);
    assert_eq!(bundled_browser(&files), Vec::<String>::new(), "im AppImage");
    let webkit = files.iter().filter(|f| f.contains("libwebkit2gtk")).count();
    println!(
        "PAKET DIST-003: .deb ohne Web-Laufzeit (Depends: {}); AppImage mit {webkit} WebKitGTK-Dateien der Build-Distribution, ohne Chromium/Node",
        depends.trim()
    );
}

/// DIST-001/AK1: Anwendung und Dienst liegen in /usr/bin, ein gültiger Menüeintrag startet
/// die Anwendung. DIST-001/AK2: keine Bibliothek fehlt außer denen der Distribution.
#[test]
#[ignore = "nur im Paketbau (tools/package.ps1)"]
fn dist_001_ak1_ak2_paketinhalt() {
    let files: BTreeSet<String> = package_files_deb().into_iter().collect();
    for f in [
        "/usr/bin/vllm-deck",
        "/usr/bin/vllm-deck-daemon",
        "/usr/share/applications/vllm-deck.desktop",
    ] {
        assert!(files.contains(f), "{f} fehlt im .deb: {files:?}");
    }
    let root = deb_root();
    let desktop = root.join("usr/share/applications/vllm-deck.desktop");
    run(Command::new("desktop-file-validate").arg(&desktop));
    let entry = std::fs::read_to_string(&desktop).unwrap();
    assert!(entry.lines().any(|l| l == "Exec=vllm-deck"), "{entry}");
    for bin in ["vllm-deck", "vllm-deck-daemon"] {
        let ldd = run(Command::new("ldd").arg(root.join("usr/bin").join(bin)));
        assert!(!ldd.contains("not found"), "{bin}: {ldd}");
    }
    let appimage = appimage_root();
    assert!(appimage.join("usr/bin/vllm-deck-daemon").is_file());
}

fn pss_mb(pids: &[u32]) -> u64 {
    pids.iter()
        .map(|p| status_kb(*p, "smaps_rollup", "Pss:"))
        .sum::<u64>()
        / 1024
}

/// DIST-005/AK3: Weder Oberfläche (samt WebKit-Prozessen) noch Dienst lauschen auf einem
/// TCP-Port. Außerdem wird der Grundbedarf an Speicher ausgegeben (ohne festen Grenzwert,
/// RES-001).
#[tokio::test]
#[ignore = "nur im Paketbau (tools/package.ps1)"]
async fn dist_005_ak3_ports_und_speichermessung() {
    let session = Session::new("ports");
    let app = session.start(&deb_root().join("usr/bin/vllm-deck"));
    app.window();
    let daemon = session.client().await.welcome.daemon_pid;
    // Einschwingen: Web-Ansicht gerendert, Ereignisstrom verbunden
    tokio::time::sleep(Duration::from_secs(3)).await;

    let service = tree(daemon);
    let ui: Vec<u32> = tree(app.pid())
        .into_iter()
        .filter(|p| !service.contains(p))
        .collect();
    let all: Vec<u32> = ui.iter().chain(&service).copied().collect();
    let listeners = tcp_listeners(&all);
    assert_eq!(listeners, Vec::<String>::new(), "lauschende TCP-Sockets");

    let rss_mb = all
        .iter()
        .map(|p| status_kb(*p, "status", "VmRSS:"))
        .sum::<u64>()
        / 1024;
    let parts: Vec<String> = all
        .iter()
        .map(|p| {
            format!(
                "{} {} MB",
                name(*p),
                status_kb(*p, "smaps_rollup", "Pss:") / 1024
            )
        })
        .collect();
    let (ui_mb, service_mb) = (pss_mb(&ui), pss_mb(&service));
    println!(
        "MESSUNG Speicher: Oberfläche {ui_mb} MB + Dienst {service_mb} MB PSS (RSS-Summe {rss_mb} MB) – {}",
        parts.join(", ")
    );
}

/// Schranke für das Wachstum durch Ausgabe bei Standardeinstellung (RES-001/AK2).
const OUTPUT_GROWTH_MB: u64 = 80;
/// Bei vollem Ringspeicher schwankt der Bedarf nur noch mit der Speicherbereinigung von
/// JavaScript (gemessen bis 26 MB zwischen zwei Fluten); ohne Bündelung in der Brücke
/// wuchs er dagegen mit jeder Flut weiter (+63 MB nach vier, +153 MB nach sechs Fluten).
const STEADY_TOLERANCE_MB: u64 = 30;

/// Flutet die Ausgabe und wartet, bis Dienst und Oberfläche sie verarbeitet haben.
async fn flood(c: &mut Client, engine: Uuid, lines: u64) {
    let _ = c.stop().await;
    start_mock(c, engine, &["--simulate-log-flood", &lines.to_string()]).await;
    let deadline = Instant::now() + Duration::from_secs(120);
    while !c
        .status()
        .await
        .unwrap()
        .lines
        .iter()
        .any(|l| l.contains("FLOOD_DONE"))
    {
        assert!(Instant::now() < deadline, "Flut endet nicht");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    // Die Oberfläche zeichnet nach; danach ist der Stand eingeschwungen.
    tokio::time::sleep(Duration::from_secs(5)).await;
}

/// RES-001/AK2: Die Ausgabe der Engine vergrößert den Speicherbedarf von Oberfläche (samt
/// Web-Ansicht) und Dienst bei Standardeinstellung nur bis zu einer festen Schranke.
/// RES-001/AK3: Ist der Ringspeicher voll, wächst der Bedarf mit weiterer Ausgabe nicht.
#[tokio::test]
#[ignore = "nur im Paketbau (tools/package.ps1)"]
async fn res_001_ak2_ak3_ausgabe_begrenzt() {
    let session = Session::new("flood");
    let app = session.start(&deb_root().join("usr/bin/vllm-deck"));
    app.window();
    let mut c = session.client().await;
    let daemon = c.welcome.daemon_pid;
    let engine = register_mock(&mut c).await;
    start_mock(&mut c, engine, &[]).await;
    tokio::time::sleep(Duration::from_secs(3)).await;

    // Oberfläche mit Web-Prozessen und der Dienst selbst, ohne die Engine.
    let measure = |label: &str| {
        let service = tree(daemon);
        let mut pids: Vec<u32> = tree(app.pid())
            .into_iter()
            .filter(|p| !service.contains(p))
            .collect();
        pids.push(daemon);
        let mb = pss_mb(&pids);
        let parts: Vec<String> = pids
            .iter()
            .map(|p| {
                format!(
                    "{} {}",
                    name(*p),
                    status_kb(*p, "smaps_rollup", "Pss:") / 1024
                )
            })
            .collect();
        println!(
            "VERLAUF Ausgabeverlauf {label}: {mb} MB PSS (Oberfläche und Dienst: {})",
            parts.join(", ")
        );
        mb
    };
    let base = measure("Grundbedarf");
    flood(&mut c, engine, 200_000).await;
    let first = measure("nach Flut 1 (200 000 Zeilen)");
    let mut later = Vec::new();
    for i in 2..=4 {
        flood(&mut c, engine, 200_000).await;
        later.push(measure(&format!("nach Flut {i}")));
    }
    c.stop().await.unwrap();
    let peak = later.iter().copied().max().unwrap_or(first);
    // DIST-006/AK1: Messwert für den Bericht
    println!(
        "MESSUNG RES-001/AK2 Wachstum durch Ausgabe: +{} MB nach 200 000 Zeilen, danach Spitze +{} MB über drei weitere Fluten (Grenze {OUTPUT_GROWTH_MB} MB, Schwankung {STEADY_TOLERANCE_MB} MB; Grundbedarf {base} MB PSS)",
        first.saturating_sub(base),
        peak.saturating_sub(first)
    );

    assert!(
        first.saturating_sub(base) <= OUTPUT_GROWTH_MB,
        "Wachstum durch Ausgabe {} MB > {OUTPUT_GROWTH_MB} MB",
        first.saturating_sub(base)
    );
    assert!(
        peak.saturating_sub(first) <= STEADY_TOLERANCE_MB,
        "Speicher wächst bei vollem Ringspeicher weiter: {first} → {later:?} MB"
    );
}

/// PROC-011/AK6: Ein zweiter Start holt das bestehende Fenster nach vorn und endet; es
/// entsteht weder eine zweite Oberfläche noch ein zweiter Dienst.
#[tokio::test]
#[ignore = "nur im Paketbau (tools/package.ps1)"]
async fn proc_011_ak6_zweiter_start() {
    let session = Session::new("second");
    let exe = deb_root().join("usr/bin/vllm-deck");
    let app = session.start(&exe);
    app.window();
    let daemon = session.client().await.welcome.daemon_pid;
    let started = Instant::now();
    let out = session
        .command(&exe)
        .stderr(Stdio::piped())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "zweiter Start endet sofort"
    );
    app.wait_log("Fenster nach vorn geholt");
    assert!(alive(app.pid()));
    assert_eq!(
        session.client().await.welcome.daemon_pid,
        daemon,
        "derselbe Dienst"
    );
}

/// PROC-013/AK4: Ohne laufenden Server schließt das Fenster ohne Warnung, und der Prozess
/// der Oberfläche endet.
#[tokio::test]
#[ignore = "nur im Paketbau (tools/package.ps1)"]
async fn proc_013_ak4_schliessen_ohne_server() {
    let session = Session::new("close-idle");
    let mut app = session.start(&deb_root().join("usr/bin/vllm-deck"));
    app.close_window();
    let status = app
        .wait_exit(Duration::from_secs(10))
        .expect("Oberfläche endet");
    assert!(status.success(), "{status:?}");
}

/// PROC-013/AK1, AK2: Mit laufendem Server warnt das Schließen; „Server weiterlaufen
/// lassen" (Vorauswahl, Eingabetaste) beendet den Prozess der Oberfläche vollständig, der
/// Server läuft unverändert weiter. PROC-011/AK1: Nach erneutem Öffnen verbindet sich die
/// Oberfläche mit demselben Server.
#[tokio::test]
#[ignore = "nur im Paketbau (tools/package.ps1)"]
async fn proc_013_ak2_server_laeuft_weiter() {
    let session = Session::new("close-running");
    let exe = deb_root().join("usr/bin/vllm-deck");
    let mut app = session.start(&exe);
    let mut c = session.client().await;
    let engine_pid = start_mock_server(&mut c).await;
    drop(c);

    let service = tree(session.client().await.welcome.daemon_pid);
    let ui: Vec<u32> = tree(app.pid())
        .into_iter()
        .filter(|p| !service.contains(p))
        .collect();
    app.close_window();
    assert!(
        app.wait_exit(Duration::from_secs(2)).is_none(),
        "mit laufendem Server schließt das Fenster nicht ohne Rückfrage"
    );
    app.wait_log("Schließen angefragt");
    // Tastendruck über XTEST wie vom Benutzer; der Dialog hat die sichere Wahl vorausgewählt.
    let window = app.window();
    tokio::time::sleep(Duration::from_millis(500)).await;
    run(Command::new("xdotool").args(["windowactivate", "--sync", &window, "key", "Return"]));
    let status = app
        .wait_exit(Duration::from_secs(10))
        .expect("Oberfläche endet");
    assert!(status.success(), "{status:?}");
    // Auch die Prozesse der Web-Ansicht enden: Der Speicher der Oberfläche ist frei.
    let deadline = Instant::now() + Duration::from_secs(5);
    while ui.iter().any(|p| alive(*p)) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(50));
    }
    let left: Vec<String> = ui.iter().filter(|p| alive(**p)).map(|p| name(*p)).collect();
    assert!(
        left.is_empty(),
        "verbliebene Prozesse der Oberfläche: {left:?}"
    );

    let mut c = session.client().await;
    assert_eq!(
        wait_ready(&mut c).await,
        engine_pid,
        "derselbe Server läuft weiter"
    );
    drop(c);

    let again = session.start(&exe);
    again.window();
    let mut c = session.client().await;
    assert_eq!(wait_ready(&mut c).await, engine_pid);
    c.stop().await.unwrap();
}

/// DIST-002/AK2 (Teil): Das AppImage startet, und der Dienst läuft aus einer festen Kopie,
/// damit er das Ende der Oberfläche und das Aushängen des Abbilds überlebt.
#[tokio::test]
#[ignore = "nur im Paketbau (tools/package.ps1)"]
async fn dist_002_ak2_appimage() {
    let session = Session::new("appimage");
    let mut app = session.start(&env_path("VLLM_DECK_TEST_APPIMAGE"));
    app.window();
    let daemon = session.client().await.welcome.daemon_pid;
    let exe = std::fs::read_link(format!("/proc/{daemon}/exe")).unwrap();
    assert!(
        exe.starts_with(session.root.join("data/vllm-deck/bin")),
        "Dienst läuft aus {}",
        exe.display()
    );
    app.close_window();
    assert!(
        app.wait_exit(Duration::from_secs(10)).is_some(),
        "Oberfläche endet"
    );
}

/// Grenzwert für die Zeit vom Programmstart bis zur bedienbaren Oberfläche (DIST-006/AK3),
/// gemessen beim Kaltstart einschließlich Start des Dienstes, unter Xvfb ohne GPU.
const STARTUP_LIMIT: Duration = Duration::from_secs(3);

/// DIST-006/AK3: Kaltstart bis zur bedienbaren Oberfläche (Dienst läuft noch nicht).
#[tokio::test]
#[ignore = "nur im Paketbau (tools/package.ps1)"]
async fn dist_006_ak3_startzeit() {
    let session = Session::new("startup");
    let app = session.start(&deb_root().join("usr/bin/vllm-deck"));
    println!(
        "MESSUNG DIST-006/AK3 Start bis zur bedienbaren Oberfläche: {:.2} s (Grenze {} s, Kaltstart mit Dienst)",
        app.startup.as_secs_f64(),
        STARTUP_LIMIT.as_secs()
    );
    assert!(app.startup < STARTUP_LIMIT, "{:?}", app.startup);
}

/// Adresse aus einer strace-Zeile mit IPv4- oder IPv6-Ziel.
fn inet_target(line: &str) -> Option<String> {
    let after = |marker: &str| {
        line.find(marker).and_then(|i| {
            let rest = line.get(i + marker.len()..)?;
            rest.split('"').next().map(str::to_string)
        })
    };
    if line.contains("sa_family=AF_INET6") {
        after("inet_pton(AF_INET6, \"")
    } else if line.contains("sa_family=AF_INET") {
        after("inet_addr(\"")
    } else {
        None
    }
}

fn loopback(addr: &str) -> bool {
    addr.starts_with("127.")
        || addr == "::1"
        || addr.starts_with("::ffff:127.")
        || addr == "0.0.0.0"
}

/// DIST-005/AK1, AK2: Eine Sitzung ohne Engine-Bezug – Start, Engine registrieren, Server
/// starten, Smoke-Test, stoppen, Leerlauf – veranlasst keine Verbindung zu externen Hosts;
/// auch keine Nutzungsdaten oder Prüfung auf Aktualisierungen. Mitgeschnitten werden alle
/// Verbindungsversuche von Oberfläche, Web-Ansicht und Dienst (strace über alle Prozesse).
/// DIST-005/AK4: Der Container hat kein Netz; alle Funktionen der Sitzung arbeiten trotzdem.
#[tokio::test]
#[ignore = "nur im Paketbau (tools/package.ps1)"]
async fn dist_005_ak1_ak2_ak4_keine_verbindungen_nach_aussen() {
    let interfaces: Vec<String> = std::fs::read_dir("/sys/class/net")
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(interfaces, ["lo"], "Ende-zu-Ende-Prüfung läuft ohne Netz");

    let session = Session::new("offline");
    let trace = session.root.join("connect.trace");
    let mut cmd = session.command(Path::new("strace"));
    cmd.args(["-f", "-qq", "-e", "trace=connect,sendto,sendmsg", "-o"])
        .arg(&trace)
        .arg(deb_root().join("usr/bin/vllm-deck"));
    let mut app = session.start_cmd(cmd);
    app.window();

    let mut c = session.client().await;
    let daemon = c.welcome.daemon_pid;
    start_mock_server(&mut c).await;
    let smoke: Value = c
        .call("smoke.run", json!({ "prompt": "Hallo", "max_tokens": 8 }))
        .await
        .unwrap();
    assert!(
        smoke["text"].as_str().is_some_and(|t| !t.is_empty()),
        "{smoke}"
    );
    let _: Value = c.call("catalog.list", Value::Null).await.unwrap();
    c.stop().await.unwrap();
    drop(c);
    // Leerlauf: selbsttätige Abrufe würden hier auffallen.
    tokio::time::sleep(Duration::from_secs(5)).await;
    app.close_window();
    // strace endet erst mit allen verfolgten Prozessen; der Dienst überlebt die Oberfläche
    // absichtlich (PROC-012) und wird hier deshalb ausdrücklich beendet.
    let deadline = Instant::now() + Duration::from_secs(10);
    while Command::new("pgrep")
        .args(["-x", "vllm-deck"])
        .status()
        .is_ok_and(|s| s.success())
        && Instant::now() < deadline
    {
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let _ = Command::new("kill").arg(daemon.to_string()).status();
    app.wait_exit(Duration::from_secs(15))
        .expect("Oberfläche und Dienst enden");

    let text = std::fs::read_to_string(&trace).unwrap();
    let mut local = 0;
    let external: Vec<&str> = text
        .lines()
        .filter(|l| match inet_target(l) {
            Some(addr) if loopback(&addr) => {
                local += 1;
                false
            }
            Some(_) => true,
            None => false,
        })
        .collect();
    println!(
        "PAKET DIST-005: {} Socket-Aufrufe mitgeschnitten (connect, sendto, sendmsg; überwiegend lokale Unix-Sockets), {local} zu Loopback, {} nach außen",
        text.lines().count(),
        external.len()
    );
    assert!(
        local > 0,
        "Mitschnitt enthält die lokalen Verbindungen nicht"
    );
    assert_eq!(external, Vec::<&str>::new(), "Verbindungen nach außen");
}
