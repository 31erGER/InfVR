//! Lokaler Kanal des Dienstes: Unix-Domain-Socket nur für den Benutzer (PROC-012/AK4),
//! eine Instanz je Benutzer (AK5), Selbstbeendigung ohne Server und Oberfläche (AK3).

use std::fs::OpenOptions;
use std::io;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use nix::fcntl::{Flock, FlockArg};
use serde_json::Value;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::signal::unix::{SignalKind, signal};
use tokio::sync::{broadcast, mpsc};

use crate::app::App;
use crate::paths::Paths;
use crate::protocol::{
    DaemonInfo, ErrorKind, Event, Hello, LaunchRequest, PROTOCOL, RemoteError, Request, ServerMsg,
    VERSION, Welcome,
};
use crate::supervisor::{GuardSpec, Supervisor, SupervisorConfig};
use infvr_adapters::files::DataDirs;

#[derive(Debug, Clone)]
pub struct DaemonOptions {
    pub paths: Paths,
    /// Konfiguration (Presets, Register) und Zwischenspeicher
    pub dirs: DataDirs,
    /// Wartezeit ohne Server und ohne Oberfläche bis zum Beenden
    pub idle_timeout: Duration,
    pub ring_lines: usize,
    pub guard: Option<GuardSpec>,
    /// Ablage geheimer Werte: `keyring` (Standard), `memory` (Entwicklung), `unavailable`
    pub secret_store: String,
    /// Quelle der GPU-Telemetrie: `system`, `simulated` oder `none` (RES-003)
    pub telemetry: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunOutcome {
    /// Ein anderer Dienst desselben Benutzers läuft bereits (PROC-012/AK5).
    AlreadyRunning,
    Finished,
}

const CLIENT_QUEUE: usize = 256;

/// Zählt verbundene Oberflächen; beim Fallenlassen wird abgezogen.
struct ClientSlot {
    clients: Arc<AtomicUsize>,
    last_change: Arc<std::sync::Mutex<Instant>>,
}

impl ClientSlot {
    fn new(clients: Arc<AtomicUsize>, last_change: Arc<std::sync::Mutex<Instant>>) -> Self {
        clients.fetch_add(1, Ordering::SeqCst);
        ClientSlot {
            clients,
            last_change,
        }
    }
}

impl Drop for ClientSlot {
    fn drop(&mut self) {
        self.clients.fetch_sub(1, Ordering::SeqCst);
        if let Ok(mut t) = self.last_change.lock() {
            *t = Instant::now();
        }
    }
}

/// Lokaler Kanal: Sperre (eine Instanz je Benutzer, PROC-012/AK5) und Socket nur für den
/// Benutzer (AK4). Der Hintergrunddienst und der Server-Modus öffnen ihn auf dieselbe Weise.
pub struct LocalChannel {
    listener: UnixListener,
    socket_path: std::path::PathBuf,
    _lock: Flock<std::fs::File>,
}

impl LocalChannel {
    /// Öffnet den Kanal; `None`, wenn schon ein Dienst desselben Benutzers läuft.
    pub fn open(paths: &Paths) -> io::Result<Option<LocalChannel>> {
        paths.ensure_runtime_dir()?;
        let lock_file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .mode(0o600)
            .open(paths.lock())?;
        let lock = match Flock::lock(lock_file, FlockArg::LockExclusiveNonblock) {
            Ok(lock) => lock,
            Err((_, nix::errno::Errno::EWOULDBLOCK)) => return Ok(None),
            Err((_, e)) => return Err(e.into()),
        };
        let socket_path = paths.socket();
        match std::fs::remove_file(&socket_path) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
        let listener = UnixListener::bind(&socket_path)?;
        std::fs::set_permissions(&socket_path, std::fs::Permissions::from_mode(0o600))?;
        Ok(Some(LocalChannel {
            listener,
            socket_path,
            _lock: lock,
        }))
    }

    /// Läuft kein Dienst dieses Benutzers (mehr)? Geprüft an der Sperre, die ein Dienst
    /// bis zu seinem Ende hält.
    pub fn is_free(paths: &Paths) -> bool {
        let Ok(lock_file) = OpenOptions::new().write(true).open(paths.lock()) else {
            return true;
        };
        Flock::lock(lock_file, FlockArg::LockExclusiveNonblock).is_ok()
    }

    pub async fn accept(&self) -> io::Result<UnixStream> {
        self.listener.accept().await.map(|(stream, _)| stream)
    }

    /// Bedient Verbindungen, bis die Aufgabe abgebrochen wird (Server-Modus: Der Dienst
    /// bleibt, solange das Programm läuft).
    pub async fn serve(&self, app: App) {
        loop {
            if let Ok(stream) = self.accept().await {
                tokio::spawn(handle_connection(stream, app.clone()));
            }
        }
    }
}

impl Drop for LocalChannel {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.socket_path);
    }
}

pub async fn run(opts: DaemonOptions) -> io::Result<RunOutcome> {
    let Some(channel) = LocalChannel::open(&opts.paths)? else {
        return Ok(RunOutcome::AlreadyRunning);
    };

    let supervisor = Supervisor::new(SupervisorConfig {
        ring_lines: opts.ring_lines,
        guard: opts.guard.clone(),
        crash_report: Some(opts.paths.crash_report()),
    });
    let secrets = infvr_adapters::secrets::store_by_name(&opts.secret_store)
        .unwrap_or_else(|| Box::new(infvr_adapters::secrets::KeyringStore));
    let app = App::with_secrets(
        opts.dirs.clone(),
        opts.paths.clone(),
        supervisor.clone(),
        secrets,
    );
    if let Some(source) = infvr_adapters::telemetry::source_by_name(&opts.telemetry) {
        app.set_telemetry_source(source);
    }
    // ENG-025/AK4: verbliebene Engine-Container entfernen, bevor Befehle angenommen werden
    app.remove_container_leftovers().await;
    // GW-010/AK2: ein eingeschalteter Modell-Endpunkt lauscht ab dem Start des Dienstes
    app.apply_gateway().await;
    let clients = Arc::new(AtomicUsize::new(0));
    let last_change = Arc::new(std::sync::Mutex::new(Instant::now()));
    let mut sigterm = signal(SignalKind::terminate())?;
    let mut sigint = signal(SignalKind::interrupt())?;
    let mut tick = tokio::time::interval(Duration::from_millis(100));

    loop {
        tokio::select! {
            accepted = channel.accept() => {
                if let Ok(stream) = accepted {
                    let slot = ClientSlot::new(clients.clone(), last_change.clone());
                    let app = app.clone();
                    tokio::spawn(async move {
                        handle_connection(stream, app).await;
                        drop(slot);
                    });
                }
            }
            _ = tick.tick() => {
                let idle_since = last_change.lock().map(|t| *t).unwrap_or_else(|_| Instant::now());
                // Ein laufender Bezug gehört dem Dienst wie ein Server; mit ihm endete
                // sonst auch der Auftrag.
                // GW-010/AK1: Mit eingeschaltetem Modell-Endpunkt bleibt der Dienst bereit.
                if clients.load(Ordering::SeqCst) == 0
                    && !supervisor.has_process()
                    && !supervisor.job_running()
                    && !app.downloads_busy()
                    && !app.gateway_enabled()
                    && idle_since.elapsed() >= opts.idle_timeout
                {
                    break;
                }
            }
            // Ablösung durch den Dienst einer anderen Version (DIST-017)
            () = app.retired() => { let _ = supervisor.stop().await; break; }
            _ = sigterm.recv() => { let _ = supervisor.stop().await; break; }
            _ = sigint.recv() => { let _ = supervisor.stop().await; break; }
        }
    }

    supervisor.persist_crash_report()?;
    drop(channel);
    Ok(RunOutcome::Finished)
}

fn response(id: u64, result: Result<Value, RemoteError>) -> String {
    serde_json::to_string(&ServerMsg::Response { id, result }).unwrap_or_default()
}

fn event_line(event: Event) -> String {
    serde_json::to_string(&ServerMsg::Event { event }).unwrap_or_default()
}

fn to_value<T: serde::Serialize>(v: T) -> Result<Value, RemoteError> {
    serde_json::to_value(v).map_err(|e| RemoteError::new(ErrorKind::Io, e.to_string()))
}

fn params<T: serde::de::DeserializeOwned>(value: Value) -> Result<T, RemoteError> {
    serde_json::from_value(value)
        .map_err(|e| RemoteError::new(ErrorKind::BadRequest, format!("Parameter: {e}")))
}

/// Auskunft über den Dienst, unabhängig von Version und Begrüßung (DIST-017).
fn info(sup: &Supervisor) -> DaemonInfo {
    let snapshot = sup.snapshot();
    DaemonInfo {
        protocol: PROTOCOL,
        version: VERSION.into(),
        daemon_pid: std::process::id(),
        server_running: sup.has_process(),
        server_label: snapshot.run.map(|r| r.label),
    }
}

/// Bedient eine Verbindung des lokalen Kanals.
pub async fn handle_connection(stream: UnixStream, app: App) {
    let sup = app.supervisor().clone();
    let (read, mut write) = stream.into_split();
    let (tx, mut rx) = mpsc::channel::<String>(CLIENT_QUEUE);
    let writer = tokio::spawn(async move {
        while let Some(mut line) = rx.recv().await {
            line.push('\n');
            if write.write_all(line.as_bytes()).await.is_err() {
                break;
            }
        }
    });

    let mut lines = BufReader::new(read).lines();
    let mut greeted = false;
    let mut forwarder: Option<tokio::task::JoinHandle<()>> = None;
    let mut retiring = false;

    while let Ok(Some(line)) = lines.next_line().await {
        let req: Request = match serde_json::from_str(&line) {
            Ok(r) => r,
            Err(e) => {
                let err =
                    RemoteError::new(ErrorKind::BadRequest, format!("ungültige Anfrage: {e}"));
                if tx.send(response(0, Err(err))).await.is_err() {
                    break;
                }
                continue;
            }
        };
        let id = req.id;
        // DIST-017: Auskunft und Ablösung müssen auch der Oberfläche einer anderen Version
        // offenstehen, die sich nicht begrüßen kann. Der Kanal gehört nur dem Benutzer.
        match req.method.as_str() {
            "info" => {
                if tx.send(response(id, to_value(info(&sup)))).await.is_err() {
                    break;
                }
                continue;
            }
            "retire" => {
                // Erst die Antwort schreiben, dann ablösen: sonst endet der Dienst, solange
                // sie noch in der Schlange liegt, und der Client liest nur das Ende.
                let _ = tx.send(response(id, to_value(info(&sup)))).await;
                retiring = true;
                break;
            }
            _ => {}
        }
        if !greeted && req.method != "hello" {
            let err = RemoteError::new(ErrorKind::NotGreeted, "zuerst hello senden");
            if tx.send(response(id, Err(err))).await.is_err() {
                break;
            }
            continue;
        }

        let result = match req.method.as_str() {
            "hello" => params::<Hello>(req.params).and_then(|hello| {
                if hello.protocol != PROTOCOL || hello.version != VERSION {
                    Err(RemoteError::new(
                        ErrorKind::VersionMismatch,
                        format!(
                            "Versionen passen nicht zusammen: Oberfläche {} (Protokoll {}), Dienst {} (Protokoll {})",
                            hello.version, hello.protocol, VERSION, PROTOCOL
                        ),
                    ))
                } else {
                    greeted = true;
                    to_value(Welcome {
                        protocol: PROTOCOL,
                        version: VERSION.into(),
                        daemon_pid: std::process::id(),
                    })
                }
            }),
            "attach" => {
                let (snapshot, events) = sup.attach();
                let reply = to_value(snapshot);
                if tx.send(response(id, reply)).await.is_err() {
                    break;
                }
                if let Some(old) = forwarder.take() {
                    old.abort();
                }
                forwarder = Some(tokio::spawn(forward_events(events, tx.clone(), sup.clone())));
                continue;
            }
            // Startauftrag mit fertigem Befehl (Phase 1, Werkzeuge und Tests)
            "start" => match params::<LaunchRequest>(req.params) {
                Ok(launch) => sup.start(launch).await.and_then(to_value),
                Err(e) => Err(e),
            },
            method => app.dispatch(method, req.params).await,
        };
        if tx.send(response(id, result)).await.is_err() {
            break;
        }
    }

    if let Some(f) = forwarder {
        f.abort();
    }
    drop(tx);
    let _ = writer.await;
    if retiring {
        app.retire();
    }
}

/// Leitet Ereignisse an einen Client weiter. Ist er zu langsam, verwirft der Rundfunkkanal
/// alte Ereignisse; der Client erhält dann den vollständigen aktuellen Stand (RES-002/AK2).
async fn forward_events(
    mut events: broadcast::Receiver<Event>,
    tx: mpsc::Sender<String>,
    sup: Supervisor,
) {
    loop {
        let event = match events.recv().await {
            Ok(e) => e,
            Err(broadcast::error::RecvError::Lagged(_)) => Event::Resync {
                snapshot: Box::new(sup.snapshot()),
            },
            Err(broadcast::error::RecvError::Closed) => break,
        };
        if tx.send(event_line(event)).await.is_err() {
            break;
        }
    }
}
