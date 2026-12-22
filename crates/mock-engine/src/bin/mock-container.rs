//! Simuliertes Laufzeitprogramm für Container (ENG-025/AK7, Spec v1.10 §2.2): versteht die
//! Aufrufe, die der Dienst an `docker` richtet, ohne Docker. Für Tests.
//!
//! Zustand und Steuerung liegen im Verzeichnis `MOCK_CONTAINER_STATE` (Pflicht):
//!   calls.log            jeder Aufruf als JSON-Liste seiner Argumente, eine Zeile je Aufruf
//!   images/<schlüssel>   vorhandene Images (Inhalt: Ausgabe von `image inspect`), Schlüssel
//!                        ist der Name mit `/` und `:` als `_`
//!   containers/<name>    laufende Container: PID der Engine, Marke
//!   unavailable          vorhanden: Laufzeit nicht erreichbar
//!   os                   Betriebssystem der Laufzeit (`info`), Vorgabe Debian
//!   pull.txt             Zeilen von `pull` statt der Vorgabe ({image} wird ersetzt)
//!   pull-fail            vorhanden: `pull` scheitert nach den Zeilen
//!   pull-hang            vorhanden: `pull` bleibt nach den Zeilen stehen
//!   next-id              Kennung des nächsten geladenen Images (sonst aus Name und Zähler)
//!   size                 Größe des nächsten geladenen Images in Bytes
//!
//! Umgebung: `MOCK_CONTAINER_ENGINE` Programm, das `run` als „Container“ startet (die
//! simulierte Engine); `MOCK_PULL_DELAY_MS` Abstand der Zeilen von `pull` (Vorgabe 20);
//! `MOCK_CONTAINER_VERSION` Version (Vorgabe 29.1.3).
//!
//! Endpunkte (Kontexte, ENG-033): `--context <name>` wählt den Endpunkt, `context show`
//! nennt den aktiven (Datei `active` im Zustandsverzeichnis, Vorgabe `default`). Für einen
//! Endpunkt mit eigenem Zustand steht die Umgebungsvariable `MOCK_CONTAINER_STATE_<NAME>`
//! bereit (Name groß, Nicht-Buchstaben/Ziffern als `_`); sonst gilt der Basiszustand.
//! Die Schalter `denied`/`unavailable` wirken je Endpunkt auch mit Präfix
//! (`<name>-denied`, `<name>-unavailable`), wie schon `default-` für die Systemprüfung (E-044).
//!
//! `run` startet die Engine in eigener Prozessgruppe, wie ein Container außerhalb des Baums
//! des Aufrufers; SIGTERM und SIGINT reicht es weiter (wie `--sig-proxy`). Wird `run` hart
//! beendet, läuft die Engine weiter, bis `stop` oder `rm -f` sie beendet. Mit `-p A:H:C`
//! erhält die Engine `--host A --port H` statt eigener Angaben, denn ohne Netz-Namensraum
//! lauscht sie unmittelbar an der veröffentlichten Adresse.
//!
//! Die Form der Ausgaben (`version`, `image inspect`, Zeilen von `pull`) folgt der Docker-
//! Kommandozeile, ist aber an der eingesetzten Version noch zu belegen (Spec v1.10 §10).

use std::fs;
use std::io::Write;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::{Duration, Instant};

static SIGNAL: AtomicI32 = AtomicI32::new(0);

extern "C" fn on_signal(sig: libc::c_int) {
    SIGNAL.store(sig, Ordering::SeqCst);
}

/// Optionen von `run`, die einen Wert nehmen
const WITH_VALUE: &[&str] = &[
    "--name",
    "--label",
    "--device",
    "--group-add",
    "--ipc",
    "-p",
    "--publish",
    "-v",
    "--volume",
    "-e",
    "--env",
    "--network",
    "--entrypoint",
    "--pull",
    "--user",
    "-u",
    "--shm-size",
    "--security-opt",
    "--cap-add",
    "--ulimit",
    "--workdir",
    "-w",
];

/// Zustandsverzeichnis des gewählten Endpunkts (Kontext); ohne eigene Umgebungsvariable
/// der Basiszustand (ENG-033)
fn state(context: Option<&str>) -> PathBuf {
    if let Some(c) = context {
        let key: String = c
            .chars()
            .map(|ch| {
                if ch.is_ascii_alphanumeric() {
                    ch.to_ascii_uppercase()
                } else {
                    '_'
                }
            })
            .collect();
        if let Some(dir) = std::env::var_os(format!("MOCK_CONTAINER_STATE_{key}")) {
            return PathBuf::from(dir);
        }
    }
    match std::env::var_os("MOCK_CONTAINER_STATE") {
        Some(dir) => PathBuf::from(dir),
        None => {
            eprintln!("mock-container: MOCK_CONTAINER_STATE fehlt");
            std::process::exit(2)
        }
    }
}

fn key(image: &str) -> String {
    image.replace(['/', ':'], "_")
}

fn log_call(dir: &Path, args: &[String]) {
    let _ = fs::create_dir_all(dir);
    if let Ok(mut f) = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("calls.log"))
    {
        let _ = writeln!(f, "{}", serde_json::to_string(args).unwrap_or_default());
    }
}

/// Kurze, feste Prüfsumme (FNV-1a) als Hex, für erfundene Kennungen
fn fnv(text: &str) -> String {
    let mut out = String::new();
    for round in 0u64..4 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325 ^ round;
        for b in text.bytes() {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
        out.push_str(&format!("{h:016x}"));
    }
    out
}

fn alive(pid: i32) -> bool {
    pid > 0 && unsafe { libc::kill(pid, 0) } == 0
}

fn signal_group(pid: i32, sig: libc::c_int) {
    if pid > 0 {
        unsafe {
            libc::kill(-pid, sig);
            libc::kill(pid, sig);
        }
    }
}

/// Container dieses Namens: (PID, Marke)
fn container(dir: &Path, name: &str) -> Option<(i32, String)> {
    let text = fs::read_to_string(dir.join("containers").join(name)).ok()?;
    let mut lines = text.lines();
    let pid = lines.next()?.trim().parse().ok()?;
    Some((pid, lines.next().unwrap_or_default().to_string()))
}

/// Erreichbarkeit des Endpunkts; Schalter mit Endpunkt-Präfix gelten nur für ihn (ENG-033)
fn unavailable(dir: &Path, context: Option<&str>) -> bool {
    let flag = |name: &str| dir.join(name).exists();
    let (denied, unavailable) = match context {
        None => (flag("denied"), flag("unavailable")),
        Some(p) => {
            let p = p.to_ascii_lowercase();
            (
                flag(&format!("{p}-denied")) || flag("denied"),
                flag(&format!("{p}-unavailable")) || flag("unavailable"),
            )
        }
    };
    if denied {
        eprintln!(
            "permission denied while trying to connect to the Docker daemon socket at unix:///var/run/docker.sock"
        );
        return true;
    }
    if unavailable {
        eprintln!(
            "Cannot connect to the Docker daemon at unix:///var/run/docker.sock. Is the docker daemon running?"
        );
        return true;
    }
    false
}

fn main() -> ExitCode {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let mut args = raw.clone();
    // `--context <name>` wählt den Endpunkt; es darf an jeder Stelle stehen (ENG-033)
    let mut context: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--context" && i + 1 < args.len() {
            context = Some(args[i + 1].clone());
            args.remove(i);
            args.remove(i);
        } else {
            i += 1;
        }
    }
    let dir = state(context.as_deref());
    // rohe Argumente (mit `--context`), damit die Tests den Endpunkt belegen können
    log_call(&dir, &raw);
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["version", "--format", _] => {
            if unavailable(&dir, context.as_deref()) {
                return ExitCode::from(1);
            }
            println!(
                "{}",
                std::env::var("MOCK_CONTAINER_VERSION").unwrap_or_else(|_| "29.1.3".into())
            );
            ExitCode::SUCCESS
        }
        ["context", "show"] => {
            println!(
                "{}",
                fs::read_to_string(dir.join("active"))
                    .unwrap_or_else(|_| "default".into())
                    .trim()
            );
            ExitCode::SUCCESS
        }
        ["info", "--format", format] => {
            if unavailable(&dir, context.as_deref()) {
                return ExitCode::from(1);
            }
            if format.contains("OperatingSystem") {
                let os = fs::read_to_string(dir.join("os"))
                    .unwrap_or_else(|_| "Debian GNU/Linux 13 (trixie)".into());
                println!("{}", os.trim());
            } else if format.contains("DockerRootDir") {
                let root = dir.join("root");
                let _ = fs::create_dir_all(&root);
                println!("{}", root.display());
            }
            ExitCode::SUCCESS
        }
        ["image", "inspect", image] => {
            if unavailable(&dir, context.as_deref()) {
                return ExitCode::from(1);
            }
            match find_image(&dir, image) {
                Some(json) => {
                    println!("{json}");
                    ExitCode::SUCCESS
                }
                None => {
                    println!("[]");
                    eprintln!("Error response from daemon: No such image: {image}");
                    ExitCode::from(1)
                }
            }
        }
        ["image", "rm", image] | ["rmi", image] => {
            let mut path = dir.join("images").join(key(image));
            if !path.exists() {
                // nach Kennung oder Registry-Kennung
                let quoted = format!("\"{image}\"");
                if let Some(found) = fs::read_dir(dir.join("images")).ok().and_then(|entries| {
                    entries
                        .flatten()
                        .map(|e| e.path())
                        .find(|p| fs::read_to_string(p).is_ok_and(|t| t.contains(&quoted)))
                }) {
                    path = found;
                }
            }
            match fs::remove_file(&path) {
                Ok(()) => {
                    println!("Untagged: {image}");
                    ExitCode::SUCCESS
                }
                Err(_) => {
                    eprintln!("Error response from daemon: No such image: {image}");
                    ExitCode::from(1)
                }
            }
        }
        ["pull", image] => pull(&dir, image, context.as_deref()),
        ["stop", "-t", secs, name] => stop(&dir, name, secs.parse().unwrap_or(10)),
        ["rm", "-f", name] => {
            match container(&dir, name) {
                Some((pid, _)) => {
                    signal_group(pid, libc::SIGKILL);
                    let _ = fs::remove_file(dir.join("containers").join(name));
                    println!("{name}");
                }
                None => {
                    eprintln!("Error response from daemon: No such container: {name}");
                    return ExitCode::from(1);
                }
            }
            ExitCode::SUCCESS
        }
        ["ps", "-aq", "--filter", filter] => {
            let wanted = filter.strip_prefix("label=").unwrap_or(filter);
            if let Ok(entries) = fs::read_dir(dir.join("containers")) {
                for e in entries.flatten() {
                    let name = e.file_name().to_string_lossy().to_string();
                    if container(&dir, &name).is_some_and(|(_, label)| label == wanted) {
                        println!("{name}");
                    }
                }
            }
            ExitCode::SUCCESS
        }
        ["run", ..] => run(&dir, &args[1..], context.as_deref()),
        _ => {
            eprintln!("mock-container: unbekannter Aufruf {args:?}");
            ExitCode::from(2)
        }
    }
}

fn find_image(dir: &Path, image: &str) -> Option<String> {
    if let Ok(text) = fs::read_to_string(dir.join("images").join(key(image))) {
        return Some(text);
    }
    // nach Kennung (`sha256:…`)
    let entries = fs::read_dir(dir.join("images")).ok()?;
    entries
        .flatten()
        .filter_map(|e| fs::read_to_string(e.path()).ok())
        .find(|text| text.contains(&format!("\"{image}\"")))
}

fn pull(dir: &Path, image: &str, context: Option<&str>) -> ExitCode {
    if unavailable(dir, context) {
        return ExitCode::from(1);
    }
    let delay = Duration::from_millis(
        std::env::var("MOCK_PULL_DELAY_MS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(20),
    );
    let (repo, tag) = image.rsplit_once(':').unwrap_or((image, "latest"));
    let lines = match fs::read_to_string(dir.join("pull.txt")) {
        Ok(text) => text.replace("{image}", image),
        Err(_) => format!(
            "{tag}: Pulling from {repo}\n\
             a1b2c3d4e5f6: Pulling fs layer\n\
             b2c3d4e5f6a7: Pulling fs layer\n\
             a1b2c3d4e5f6: Downloading\n\
             a1b2c3d4e5f6: Download complete\n\
             a1b2c3d4e5f6: Pull complete\n\
             b2c3d4e5f6a7: Downloading\n\
             b2c3d4e5f6a7: Download complete\n\
             b2c3d4e5f6a7: Pull complete\n"
        ),
    };
    for line in lines.lines() {
        println!("{line}");
        let _ = std::io::stdout().flush();
        std::thread::sleep(delay);
    }
    if dir.join("pull-hang").exists() {
        loop {
            std::thread::sleep(Duration::from_secs(1));
        }
    }
    if dir.join("pull-fail").exists() {
        eprintln!(
            "Error response from daemon: Get \"https://registry/v2/\": dial tcp: lookup registry: no such host"
        );
        return ExitCode::from(1);
    }
    let count_file = dir.join("pull-count");
    let count: u64 = fs::read_to_string(&count_file)
        .ok()
        .and_then(|t| t.trim().parse().ok())
        .unwrap_or(0)
        + 1;
    let _ = fs::write(&count_file, count.to_string());
    let id = fs::read_to_string(dir.join("next-id"))
        .map(|t| t.trim().to_string())
        .unwrap_or_else(|_| format!("sha256:{}", fnv(&format!("{image}#{count}"))));
    let size: u64 = fs::read_to_string(dir.join("size"))
        .ok()
        .and_then(|t| t.trim().parse().ok())
        .unwrap_or(410_000_000);
    let digest = format!("sha256:{}", fnv(&format!("manifest {id}")));
    let json = serde_json::json!([{
        "Id": id,
        "RepoTags": [image],
        "RepoDigests": [format!("{repo}@{digest}")],
        "Size": size,
    }]);
    let _ = fs::create_dir_all(dir.join("images"));
    // wie bei Docker bleibt das vorige Image unter seiner Kennung erhalten
    let path = dir.join("images").join(key(image));
    if path.exists() {
        let _ = fs::rename(
            &path,
            dir.join("images")
                .join(format!("{}-alt{count}", key(image))),
        );
    }
    let _ = fs::write(&path, json.to_string());
    println!("Digest: {digest}");
    println!("Status: Downloaded newer image for {image}");
    println!("{image}");
    ExitCode::SUCCESS
}

fn stop(dir: &Path, name: &str, secs: u64) -> ExitCode {
    let Some((pid, _)) = container(dir, name) else {
        eprintln!("Error response from daemon: No such container: {name}");
        return ExitCode::from(1);
    };
    signal_group(pid, libc::SIGTERM);
    let start = Instant::now();
    while alive(pid) && start.elapsed() < Duration::from_secs(secs) {
        std::thread::sleep(Duration::from_millis(20));
    }
    if alive(pid) {
        signal_group(pid, libc::SIGKILL);
    }
    while alive(pid) && start.elapsed() < Duration::from_secs(secs + 5) {
        std::thread::sleep(Duration::from_millis(20));
    }
    println!("{name}");
    ExitCode::SUCCESS
}

struct RunOpts {
    rm: bool,
    name: Option<String>,
    label: String,
    devices: Vec<String>,
    publish: Option<(String, String)>,
    pull: Option<String>,
    image: String,
    args: Vec<String>,
}

fn parse_run(args: &[String]) -> Result<RunOpts, String> {
    let mut o = RunOpts {
        rm: false,
        name: None,
        label: String::new(),
        devices: Vec::new(),
        publish: None,
        pull: None,
        image: String::new(),
        args: Vec::new(),
    };
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if !a.starts_with('-') {
            o.image = a.clone();
            o.args = it.cloned().collect();
            return Ok(o);
        }
        let (flag, inline) = match a.split_once('=') {
            Some((f, v)) if f.starts_with("--") => (f.to_string(), Some(v.to_string())),
            _ => (a.clone(), None),
        };
        if !WITH_VALUE.contains(&flag.as_str()) {
            if flag == "--rm" {
                o.rm = true;
            }
            continue;
        }
        let value = match inline {
            Some(v) => v,
            None => it.next().cloned().ok_or(format!("{flag} ohne Wert"))?,
        };
        match flag.as_str() {
            "--name" => o.name = Some(value),
            "--label" => o.label = value,
            "--device" => o.devices.push(value),
            "-p" | "--publish" => {
                let parts: Vec<&str> = value.split(':').collect();
                if let [addr, host, _container] = parts.as_slice() {
                    o.publish = Some((addr.to_string(), host.to_string()));
                } else if let [host, _container] = parts.as_slice() {
                    o.publish = Some(("0.0.0.0".into(), host.to_string()));
                }
            }
            "--pull" => o.pull = Some(value),
            _ => {}
        }
    }
    Err("kein Image angegeben".into())
}

fn run(dir: &Path, args: &[String], context: Option<&str>) -> ExitCode {
    if unavailable(dir, context) {
        return ExitCode::from(125);
    }
    let o = match parse_run(args) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("docker: {e}");
            return ExitCode::from(125);
        }
    };
    if find_image(dir, &o.image).is_none() {
        if o.pull.as_deref() == Some("never") {
            eprintln!(
                "docker: Error response from daemon: No such image: {}",
                o.image
            );
        } else {
            eprintln!(
                "Unable to find image '{}' locally (mock-container lädt nichts)",
                o.image
            );
        }
        return ExitCode::from(125);
    }
    for device in &o.devices {
        let host = device.split(':').next().unwrap_or_default();
        if !Path::new(host).exists() {
            eprintln!(
                "docker: Error response from daemon: error gathering device information while adding custom device \"{host}\": no such file or directory."
            );
            return ExitCode::from(125);
        }
    }
    if let Some(name) = &o.name
        && let Some((pid, _)) = container(dir, name)
        && alive(pid)
    {
        eprintln!(
            "docker: Error response from daemon: Conflict. The container name \"/{name}\" is already in use."
        );
        return ExitCode::from(125);
    }
    let Some(engine) = std::env::var_os("MOCK_CONTAINER_ENGINE") else {
        eprintln!("mock-container: MOCK_CONTAINER_ENGINE fehlt");
        return ExitCode::from(125);
    };
    // ohne Netz-Namensraum: die Engine lauscht an der veröffentlichten Adresse
    let mut engine_args: Vec<String> = Vec::new();
    let mut it = o.args.iter();
    while let Some(a) = it.next() {
        if o.publish.is_some() && (a == "--host" || a == "--port") {
            it.next();
            continue;
        }
        engine_args.push(a.clone());
    }
    if let Some((addr, port)) = &o.publish {
        engine_args.extend(["--host".into(), addr.clone(), "--port".into(), port.clone()]);
    }
    let mut child = match Command::new(engine)
        .args(&engine_args)
        .process_group(0)
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            eprintln!("mock-container: Engine nicht startbar: {e}");
            return ExitCode::from(125);
        }
    };
    let pid = child.id() as i32;
    let name = o.name.clone().unwrap_or_else(|| format!("mock-{pid}"));
    let _ = fs::create_dir_all(dir.join("containers"));
    let _ = fs::write(
        dir.join("containers").join(&name),
        format!("{pid}\n{}\n", o.label),
    );
    // SAFETY: Handler schreibt nur ein Atomic (async-signal-safe)
    unsafe {
        let handler = on_signal as extern "C" fn(libc::c_int) as libc::sighandler_t;
        libc::signal(libc::SIGTERM, handler);
        libc::signal(libc::SIGINT, handler);
    }
    let status = loop {
        let sig = SIGNAL.swap(0, Ordering::SeqCst);
        if sig != 0 {
            signal_group(pid, sig);
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(_) => break std::process::ExitStatus::default(),
        }
    };
    if o.rm {
        let _ = fs::remove_file(dir.join("containers").join(&name));
    }
    match status.code() {
        Some(code) => ExitCode::from(u8::try_from(code).unwrap_or(1)),
        None => ExitCode::from(137),
    }
}
