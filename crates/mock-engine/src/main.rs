//! Simulierte Engine für Tests (DEV-003/AK3).
//!
//! Aufrufformen:
//!   mock-engine serve <modell> [--host H] [--port N] [weitere Flags] [Simulation]
//!   mock-engine --config <datei.yaml> [--check] [Simulation]
//!   mock-engine introspect            Schema im Austauschformat ausgeben
//!   mock-engine --version
//!
//! Simulation (Flags oder Umgebungsvariablen in Klammern):
//!   --simulate-introspection <datei>  Schema aus Datei ausgeben       (MOCK_SCHEMA_FILE)
//!   --simulate-broken-introspection   kaputtes Schema, Exit-Code 1
//!   --simulate-startup-ms <n>         /health liefert erst nach n ms 200
//!   --simulate-children <n>           n echte Kindprozesse in derselben Prozessgruppe
//!   --simulate-crash <code>           nach --crash-after-ms mit Exit-Code abstürzen
//!   --crash-after-ms <n>              Zeitpunkt des Absturzes (Standard 0)
//!   --simulate-log-flood <zeilen>     Ausgabeflut mit Farbcodes und Wagenrückläufen
//!   --ignore-sigterm                  SIGTERM ignorieren (auch in Kindprozessen)
//!   --sigterm-delay-ms <n>            nach SIGTERM erst nach n ms enden
//!   --dump-invocation <datei>         Argumente und Umgebung als JSON schreiben
//!   --simulate-download <dateien>     Download-Fortschritt vor dem Start ausgeben
//!   --simulate-ticker-ms <n>          alle n ms eine Zeile „tick i"
//!   --print-env <name>                Wert einer Umgebungsvariable ausgeben
//!   --served-model-name <n> [<n> …]   Modellnamen der API; ohne Angabe die Modellangabe,
//!                                     im Konfigurationsmodus die Einträge unter `models:`
//!   --simulate-response-ms <n>        Antwortdauer vor dem ersten Token (MOCK_RESPONSE_MS)
//!   --record-bodies <ordner>          jeden Körper an /v1/chat/completions und /v1/completions
//!                                     unverändert als Datei ablegen (Spec v1.9 §7)
//!   --simulate-stream <datei>         statt der fünf Tokens diesen hinterlegten Strom (SSE)
//!                                     Ereignis für Ereignis senden
//!   --simulate-conversation <datei>   Gesprächsverlauf: Ströme, getrennt durch eine Zeile
//!                                     „=====“; die n-te Anfrage erhält den n-ten (Pi-Schleife)
//!   --stream-delay-ms <n>             Abstand der Ereignisse dabei (Standard 2)
//!   --simulate-silence-after-bytes <n> nach n Bytes des Stroms schweigen, ohne zu schließen
//!   Körper mit "stream": false        der gesamte Text als eine Antwort (JSON, nicht gestreamt)
//!   Ereignis „: schweigen“ im Strom   ab dort schweigen, ohne zu schließen (je Strom, GW-022)
//!   /echo…                            gibt Körper unverändert zurück, Methode, Pfad und
//!                                     Kopfzeilen in x-echo-*; /echo/status/<n> mit Status n
//!   introspect --sections            gegliedertes Schema (MOCK_SECTIONS)
//!   MOCK_INTROSPECT_DELAY_MS          Schema-Ausgabe verzögern
//!   MOCK_VERSION                      ausgegebene Version (Standard 1.0.0)
//!   MOCK_BROKEN_INTROSPECTION         wie --simulate-broken-introspection
//!   MOCK_CALL_LOG                     jeden Aufruf mit Argumenten in diese Datei schreiben
//!   --help, serve --help              Hilfeausgabe im argparse-Format

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, IsTerminal, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use std::{env, fs, process, thread};

static TERM_REQUESTED: AtomicBool = AtomicBool::new(false);

const DEFAULT_SCHEMA: &str = include_str!("default_schema.json");
const DEFAULT_HELP: &str = include_str!("default_help.txt");
const SECTIONS_SCHEMA: &str = include_str!("sections_schema.json");

struct Opts {
    args: Vec<String>,
}

impl Opts {
    fn flag(&self, name: &str) -> bool {
        self.args.iter().any(|a| a == name)
    }

    fn value(&self, name: &str) -> Option<String> {
        let prefix = format!("{name}=");
        let mut it = self.args.iter();
        while let Some(a) = it.next() {
            if a == name {
                return it.next().cloned();
            }
            if let Some(v) = a.strip_prefix(&prefix) {
                return Some(v.to_string());
            }
        }
        None
    }

    fn number(&self, name: &str) -> Option<u64> {
        self.value(name).and_then(|v| v.parse().ok())
    }

    /// Alle Werte nach `name` bis zum nächsten Flag (`nargs="+"`).
    fn values(&self, name: &str) -> Vec<String> {
        let mut it = self.args.iter().skip_while(|a| *a != name);
        if it.next().is_none() {
            return Vec::new();
        }
        it.take_while(|a| !a.starts_with("--")).cloned().collect()
    }
}

/// Was die simulierte Engine anbietet.
struct Served {
    /// Modellnamen der API
    names: Vec<String>,
    /// Antwortdauer vor dem ersten Token
    response_ms: u64,
    /// Ablage der empfangenen Körper
    record: Option<String>,
    /// hinterlegte Ströme; die n-te Anfrage erhält den n-ten, danach den letzten
    streams: Vec<String>,
    stream_delay_ms: u64,
    /// nach so vielen Bytes des Stroms schweigen
    silence_after: Option<usize>,
    /// gezählte Anfragen (für Gesprächsverlauf und Ablage)
    seq: std::sync::atomic::AtomicU64,
    /// erzeugte Tokens für die Kennzahlen unter `/metrics` (UI-008/AK4)
    tokens: std::sync::atomic::AtomicU64,
    /// zusätzlich gemeldete Tokens je Sekunde seit dem Start (`MOCK_TOKENS_PER_S`)
    tokens_per_s: u64,
    /// effektive Kontextlänge je Slot, wie sie llama.cpp unter `/slots` meldet:
    /// `--ctx-size`, sonst der simulierte `--fit`-Wert (`MOCK_CTX_SIZE`, Vorgabe 8192)
    ctx_size: u64,
    started: Instant,
}

/// Einträge unter `models:` im einfachen YAML der Konfigurationsdatei.
fn yaml_model_keys(text: &str) -> Vec<String> {
    let mut inside = false;
    let mut out = Vec::new();
    for line in text.lines() {
        if !line.starts_with(' ') {
            inside = line.trim_end() == "models:";
            continue;
        }
        if inside
            && let Some(key) = line.strip_prefix("  ")
            && !key.starts_with(' ')
            && let Some(key) = key.trim_end().strip_suffix(':')
        {
            out.push(key.trim_matches('"').to_string());
        }
    }
    out
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if let Ok(log) = env::var("MOCK_CALL_LOG") {
        use std::io::Write as _;
        if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(log) {
            let _ = writeln!(f, "{}", args.join(" "));
        }
    }
    let opts = Opts { args };

    match opts.args.first().map(String::as_str) {
        Some("__child") => child(&opts),
        Some("--version") => {
            println!("mock-engine {}", version());
        }
        Some("introspect") => introspect(&opts),
        Some("--help") | Some("-h") => print!("{DEFAULT_HELP}"),
        Some("serve") if opts.flag("--help") => print!("{DEFAULT_HELP}"),
        _ => serve(&opts),
    }
}

fn version() -> String {
    env::var("MOCK_VERSION").unwrap_or_else(|_| "1.0.0".into())
}

fn introspect(opts: &Opts) {
    if let Some(ms) = env::var("MOCK_INTROSPECT_DELAY_MS")
        .ok()
        .and_then(|v| v.parse().ok())
    {
        thread::sleep(Duration::from_millis(ms));
    }
    if opts.flag("--sections") || env::var_os("MOCK_SECTIONS").is_some() {
        print!("{SECTIONS_SCHEMA}");
        return;
    }
    if opts.flag("--simulate-broken-introspection")
        || env::var_os("MOCK_BROKEN_INTROSPECTION").is_some()
    {
        println!("{{\"format\": 1, \"sections\": [ kaputt");
        eprintln!(
            "Traceback (most recent call last):\nAttributeError: 'NoneType' object has no attribute '_actions'"
        );
        process::exit(1);
    }
    let file = opts
        .value("--simulate-introspection")
        .or_else(|| env::var("MOCK_SCHEMA_FILE").ok());
    let text = match file {
        Some(path) => fs::read_to_string(&path).unwrap_or_else(|e| {
            eprintln!("kann {path} nicht lesen: {e}");
            process::exit(2)
        }),
        None => DEFAULT_SCHEMA.to_string(),
    };
    print!("{text}");
}

fn install_sigterm(ignore: bool) {
    extern "C" fn on_term(_: libc::c_int) {
        TERM_REQUESTED.store(true, Ordering::SeqCst);
    }
    // SAFETY: Setzen eines Signal-Handlers, der nur ein Atomic schreibt
    // (async-signal-safe), bzw. Ignorieren des Signals.
    unsafe {
        let handler = if ignore {
            libc::SIG_IGN
        } else {
            on_term as extern "C" fn(libc::c_int) as libc::sighandler_t
        };
        libc::signal(libc::SIGTERM, handler);
    }
}

fn child(opts: &Opts) {
    install_sigterm(opts.flag("--ignore-sigterm"));
    println!("worker {} bereit", process::id());
    loop {
        if TERM_REQUESTED.load(Ordering::SeqCst) {
            process::exit(0);
        }
        thread::sleep(Duration::from_millis(50));
    }
}

fn dump_invocation(path: &str) {
    let env: BTreeMap<String, String> = env::vars().collect();
    let argv: Vec<String> = env::args().collect();
    let json = serde_json::json!({ "argv": argv, "env": env, "pid": process::id() });
    if let Err(e) = fs::write(path, json.to_string()) {
        eprintln!("kann {path} nicht schreiben: {e}");
    }
}

fn serve(opts: &Opts) {
    install_sigterm(opts.flag("--ignore-sigterm"));
    if let Some(path) = opts.value("--dump-invocation") {
        dump_invocation(&path);
    }

    if let Some(name) = opts.value("--print-env") {
        println!("ENV {name}={}", env::var(&name).unwrap_or_default());
    }
    let tty = std::io::stdout().is_terminal();
    println!(
        "\x1b[32mINFO\x1b[0m mock-engine {} startet (tty={})",
        version(),
        if tty { "yes" } else { "no" }
    );

    let mut names = opts.values("--served-model-name");
    let (host, port) = match opts.value("--config") {
        Some(path) => {
            let text = match fs::read_to_string(&path) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("\x1b[31mERROR\x1b[0m Konfiguration {path} nicht lesbar: {e}");
                    process::exit(2);
                }
            };
            if opts.flag("--check") {
                if text.contains("server:") {
                    println!("Konfiguration gültig: {path}");
                    process::exit(0);
                }
                eprintln!("ERROR Konfiguration ungültig: Abschnitt server fehlt");
                process::exit(3);
            }
            println!("Konfiguration:\n{text}");
            if names.is_empty() {
                names = yaml_model_keys(&text);
            }
            (
                yaml_scalar(&text, "host").unwrap_or_else(|| "127.0.0.1".into()),
                yaml_scalar(&text, "port")
                    .and_then(|p| p.parse().ok())
                    .unwrap_or(8000),
            )
        }
        None => {
            let model = opts
                .args
                .get(1)
                .filter(|_| opts.args.first().map(String::as_str) == Some("serve"));
            println!("INFO Modell: {}", model.map_or("(keins)", String::as_str));
            if names.is_empty() {
                names.extend(model.cloned());
            }
            (
                opts.value("--host").unwrap_or_else(|| "127.0.0.1".into()),
                opts.number("--port").unwrap_or(8000) as u16,
            )
        }
    };

    let mut children = Vec::new();
    for _ in 0..opts.number("--simulate-children").unwrap_or(0) {
        let mut cmd =
            process::Command::new(env::current_exe().unwrap_or_else(|_| "mock-engine".into()));
        cmd.arg("__child");
        if opts.flag("--ignore-sigterm") {
            cmd.arg("--ignore-sigterm");
        }
        match cmd.spawn() {
            Ok(c) => children.push(c),
            Err(e) => eprintln!("ERROR Kindprozess: {e}"),
        }
    }

    if let Some(files) = opts.number("--simulate-download") {
        download(files);
    }
    if names.is_empty() {
        names.push("mock".into());
    }
    println!("INFO Modellnamen: {}", names.join(", "));
    let read = |path: String| {
        fs::read_to_string(&path).unwrap_or_else(|e| {
            eprintln!("\x1b[31mERROR\x1b[0m {path} nicht lesbar: {e}");
            process::exit(2)
        })
    };
    let mut streams = Vec::new();
    if let Some(path) = opts.value("--simulate-stream") {
        streams.push(read(path));
    }
    if let Some(path) = opts.value("--simulate-conversation") {
        streams.extend(
            read(path)
                .split("\n=====\n")
                .map(|s| s.trim_matches('\n').to_string() + "\n\n"),
        );
    }
    let served = Arc::new(Served {
        names,
        response_ms: opts
            .number("--simulate-response-ms")
            .or_else(|| {
                env::var("MOCK_RESPONSE_MS")
                    .ok()
                    .and_then(|v| v.parse().ok())
            })
            .unwrap_or(0),
        record: opts.value("--record-bodies"),
        streams,
        stream_delay_ms: opts.number("--stream-delay-ms").unwrap_or(2),
        silence_after: opts
            .number("--simulate-silence-after-bytes")
            .map(|n| n as usize),
        seq: std::sync::atomic::AtomicU64::new(0),
        tokens: std::sync::atomic::AtomicU64::new(0),
        tokens_per_s: env::var("MOCK_TOKENS_PER_S")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0),
        ctx_size: opts
            .number("--ctx-size")
            .filter(|n| *n > 0)
            .or_else(|| env::var("MOCK_CTX_SIZE").ok().and_then(|v| v.parse().ok()))
            .unwrap_or(8192),
        started: Instant::now(),
    });
    let startup = Duration::from_millis(opts.number("--simulate-startup-ms").unwrap_or(0));
    let started = Instant::now();
    let listener = match TcpListener::bind((host.as_str(), port)) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("\x1b[31mERROR\x1b[0m [Errno 98] Port {port} nicht verfügbar: {e}");
            process::exit(1);
        }
    };
    println!("INFO Listening on http://{host}:{port}");
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let ready = started.elapsed() >= startup;
            let served = Arc::clone(&served);
            thread::spawn(move || handle(stream, ready, &served));
        }
    });

    if let Some(lines) = opts.number("--simulate-log-flood") {
        flood(lines);
        println!("FLOOD_DONE");
    }

    let crash = opts
        .value("--simulate-crash")
        .and_then(|c| c.parse::<i32>().ok());
    let crash_at = Duration::from_millis(opts.number("--crash-after-ms").unwrap_or(0));
    let term_delay = Duration::from_millis(opts.number("--sigterm-delay-ms").unwrap_or(0));
    let ticker = opts
        .number("--simulate-ticker-ms")
        .map(Duration::from_millis);
    let mut last_tick = Instant::now();
    let mut ticks = 0u64;
    let mut announced = false;
    let mut term_seen: Option<Instant> = None;
    loop {
        if let Some(code) = crash {
            if started.elapsed() >= crash_at {
                println!("Traceback (most recent call last):");
                println!("  File \"mock_engine.py\", line 42, in run");
                println!("\x1b[31mRuntimeError: simulierter Absturz mit Code {code}\x1b[0m");
                let _ = std::io::stdout().flush();
                process::exit(code);
            }
        }
        if !announced && started.elapsed() >= startup {
            println!("INFO Application startup complete.");
            announced = true;
        }
        if let Some(every) = ticker {
            if last_tick.elapsed() >= every {
                println!("tick {ticks}");
                ticks += 1;
                last_tick = Instant::now();
            }
        }
        if TERM_REQUESTED.load(Ordering::SeqCst) {
            let since = *term_seen.get_or_insert_with(Instant::now);
            if since.elapsed() >= term_delay {
                println!("INFO Shutting down");
                process::exit(0);
            }
        }
        let _ = std::io::stdout().flush();
        thread::sleep(Duration::from_millis(20));
    }
}

fn flood(lines: u64) {
    let mut out = std::io::stdout().lock();
    for i in 0..lines {
        if i % 100 == 0 {
            for pct in [10, 50, 100] {
                let _ = write!(
                    out,
                    "\rLoading safetensors: {pct:3}%|{}|",
                    "#".repeat(pct / 10)
                );
            }
            let _ = writeln!(out);
        }
        let _ = writeln!(
            out,
            "\x1b[36mDEBUG\x1b[0m Zeile {i} \x1b[1;33mmit Farbe\x1b[0m"
        );
    }
    let _ = out.flush();
}

/// Liest den ersten Wert `schlüssel: wert` aus einfachem YAML (für die Simulation genügt das).
fn yaml_scalar(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let rest = line.trim_start().strip_prefix(key)?.strip_prefix(':')?;
        Some(rest.trim().trim_matches('"').to_string())
    })
}

fn handle(mut stream: TcpStream, ready: bool, served: &Served) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let mut reader = BufReader::new(match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    });
    let mut request_line = String::new();
    if reader.read_line(&mut request_line).is_err() {
        return;
    }
    // Kopf lesen, Länge des Körpers merken
    let mut line = String::new();
    let mut length = 0usize;
    let mut headers = BTreeMap::new();
    while reader.read_line(&mut line).map(|n| n > 2).unwrap_or(false) {
        if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
            length = v.trim().parse().unwrap_or(0);
        }
        if let Some((k, v)) = line.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
        line.clear();
    }
    let mut body_in = vec![0u8; length];
    if length > 0 && std::io::Read::read_exact(&mut reader, &mut body_in).is_err() {
        return;
    }
    let path = request_line.split_whitespace().nth(1).unwrap_or("/");
    if let Ok(log) = env::var("MOCK_CALL_LOG") {
        if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(log) {
            let _ = writeln!(
                f,
                "HTTP {} {}",
                request_line.trim(),
                String::from_utf8_lossy(&body_in)
            );
        }
    }
    if path.starts_with("/echo") {
        echo(stream, &request_line, path, &headers, &body_in);
        return;
    }
    if (path == "/v1/chat/completions" || path == "/v1/completions")
        && request_line.starts_with("POST")
    {
        let n = served.seq.fetch_add(1, Ordering::SeqCst);
        if let Some(dir) = &served.record {
            let _ = fs::create_dir_all(dir);
            if let Err(e) = fs::write(format!("{dir}/{n:04}.json"), &body_in) {
                eprintln!("ERROR Körper nicht abgelegt: {e}");
            }
        }
        stream_completion(stream, &body_in, served, n as usize);
        return;
    }
    let models = serde_json::json!({
        "object": "list",
        "data": served.names.iter().map(|n| serde_json::json!({"id": n, "object": "model"})).collect::<Vec<_>>()
    });
    let (status, body) = match path {
        "/health" if ready => ("200 OK", String::new()),
        "/health" => ("503 Service Unavailable", "loading".into()),
        "/v1/models" => ("200 OK", models.to_string()),
        // wie llama.cpp: `n_ctx` je Slot, auch wenn `--ctx-size` ungesetzt war (UI-008/AK6)
        "/slots" => (
            "200 OK",
            serde_json::json!([{ "id": 0, "n_ctx": served.ctx_size, "is_processing": false }])
                .to_string(),
        ),
        // Kennzahlen im Textformat von Prometheus, wie bei vLLM ein Zähler mit `_total`
        "/metrics" => {
            let simulated =
                served.started.elapsed().as_millis() as u64 * served.tokens_per_s / 1000;
            let total = served.tokens.load(Ordering::SeqCst) + simulated;
            let name = served.names.first().cloned().unwrap_or_default();
            (
                "200 OK",
                format!(
                    "# HELP mock:generation_tokens_total Number of generation tokens processed.\n\
                     # TYPE mock:generation_tokens_total counter\n\
                     mock:generation_tokens_total{{model_name=\"{name}\"}} {total}.0\n\
                     mock:num_requests_running{{model_name=\"{name}\"}} 0.0\n"
                ),
            )
        }
        _ => ("404 Not Found", String::new()),
    };
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.flush();
    let _ = stream.shutdown(std::net::Shutdown::Write);
}

/// Fortschritt wie bei Hugging-Face-Downloads (tqdm), je Datei eine sich überschreibende Zeile.
fn download(files: u64) {
    let mut out = std::io::stdout().lock();
    for i in 1..=files {
        for pct in [0, 25, 50, 75, 100] {
            let _ = write!(
                out,
                "\rDownloading model-{i:05}-of-{files:05}.safetensors: {pct:3}%|{:<10}| {pct}/100",
                "#".repeat(pct / 10)
            );
            let _ = out.flush();
            thread::sleep(Duration::from_millis(80));
        }
        let _ = writeln!(out);
    }
}

/// Gestreamte Antwort im Format der OpenAI-kompatiblen API (SSE, `data: …`, `[DONE]`),
/// übertragen in Stücken (Transfer-Encoding: chunked) wie bei uvicorn. Fünf Tokens im
/// Abstand von 30 ms, danach die Zählung, wenn `stream_options.include_usage` gesetzt ist.
fn stream_completion(mut stream: TcpStream, body: &[u8], served: &Served, n: usize) {
    let request: serde_json::Value = serde_json::from_slice(body).unwrap_or_default();
    let usage = request["stream_options"]["include_usage"] == true;
    // wie vLLM: ein unbekannter Modellname wird abgewiesen
    let model = match request["model"].as_str() {
        Some(m) if !served.names.iter().any(|n| n == m) => {
            let error = serde_json::json!({"error": {
                "message": format!("The model `{m}` does not exist."),
                "type": "NotFoundError",
                "param": "model",
                "code": 404
            }})
            .to_string();
            let _ = write!(
                stream,
                "HTTP/1.1 404 Not Found\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{error}",
                error.len()
            );
            let _ = stream.flush();
            return;
        }
        Some(m) => m.to_string(),
        None => served.names.first().cloned().unwrap_or_default(),
    };
    thread::sleep(Duration::from_millis(served.response_ms));
    // Ereignisse samt Trennzeile und Abstand davor
    let mut events: Vec<(String, u64)> = Vec::new();
    match served.streams.get(n).or(served.streams.last()) {
        Some(text) => {
            for event in text
                .split_inclusive("\n\n")
                .filter(|e| !e.trim().is_empty())
            {
                events.push((event.to_string(), served.stream_delay_ms));
            }
        }
        None => {
            let data = |event: String| format!("data: {event}\n\n");
            let tokens = ["Hallo", " aus", " der", " Mock", "-Engine."];
            served
                .tokens
                .fetch_add(tokens.len() as u64, Ordering::SeqCst);
            for (i, t) in tokens.iter().enumerate() {
                events.push((
                    data(serde_json::json!({"object": "chat.completion.chunk", "model": model, "choices": [{"index": 0, "delta": {"content": t}}]}).to_string()),
                    if i == 0 { 40 } else { 30 },
                ));
            }
            if usage {
                events.push((data(serde_json::json!({"object": "chat.completion.chunk", "choices": [], "usage": {"prompt_tokens": 3, "completion_tokens": tokens.len(), "total_tokens": 3 + tokens.len()}}).to_string()), 30));
            }
            events.push((data("[DONE]".into()), 30));
        }
    }
    if request["stream"] == false {
        // nicht gestreamt: der gesamte Text in einer Antwort (GW-021/AK7)
        let mut text = String::new();
        for (event, _) in &events {
            let data = event
                .trim()
                .strip_prefix("data:")
                .unwrap_or_default()
                .trim();
            let value: serde_json::Value = serde_json::from_str(data).unwrap_or_default();
            let choice = &value["choices"][0];
            for part in [&choice["delta"]["content"], &choice["text"]] {
                text.push_str(part.as_str().unwrap_or_default());
            }
        }
        let reply = serde_json::json!({
            "id": "chatcmpl-mock", "object": "chat.completion", "model": model,
            "choices": [{"index": 0, "message": {"role": "assistant", "content": text}, "finish_reason": "stop"}]
        })
        .to_string();
        let _ = write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
            reply.len()
        );
        let _ = stream.flush();
        return;
    }
    let _ = write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n"
    );
    let mut sent = 0usize;
    for (data, delay) in events {
        thread::sleep(Duration::from_millis(delay));
        if served.silence_after.is_some_and(|limit| sent >= limit)
            || data.trim_start().starts_with(": schweigen")
        {
            // schweigen, ohne die Verbindung zu schließen (Stillstand)
            thread::sleep(Duration::from_secs(600));
            return;
        }
        let _ = write!(stream, "{:x}\r\n{data}\r\n", data.len());
        let _ = stream.flush();
        sent += data.len();
    }
    let _ = write!(stream, "0\r\n\r\n");
    let _ = stream.flush();
    let _ = stream.shutdown(std::net::Shutdown::Write);
}

/// Gibt den Körper unverändert zurück; Methode, Pfad und Kopfzeilen stehen in `x-echo-*`.
/// `/echo/status/<n>` antwortet mit Status n.
fn echo(
    mut stream: TcpStream,
    request_line: &str,
    path: &str,
    headers: &BTreeMap<String, String>,
    body: &[u8],
) {
    let status = path
        .strip_prefix("/echo/status/")
        .and_then(|c| c.parse::<u16>().ok())
        .unwrap_or(200);
    let method = request_line.split_whitespace().next().unwrap_or_default();
    let head = serde_json::to_string(headers).unwrap_or_default();
    let _ = write!(
        stream,
        "HTTP/1.1 {status} Echo\r\nContent-Type: application/octet-stream\r\nX-Echo-Method: {method}\r\nX-Echo-Path: {path}\r\nX-Echo-Headers: {head}\r\nX-Mock-Custom: ja\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(body);
    let _ = stream.flush();
    let _ = stream.shutdown(std::net::Shutdown::Write);
}
