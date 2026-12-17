//! Brücke zwischen Fenster und Hintergrunddienst, ohne Abhängigkeit vom Fenster.
//!
//! Die Hülle ist ein dünner Client (PROC-012): Aufrufe der Oberfläche gehen unverändert an
//! dieselbe Anwendungslogik wie beim Entwicklungsserver (DEV-002/AK1), Ereignisse kommen
//! über eine eigene Verbindung mit `attach` (PROC-011/AK3).

use std::path::PathBuf;
use std::time::Duration;

use infvr_core::state::ServerState;
use infvr_daemon::client::{Client, ClientError, daemon_info, retire_daemon};
use infvr_daemon::paths::Paths;
use infvr_daemon::protocol::{
    DaemonInfo, ErrorKind, Event, PROTOCOL, RemoteError, Snapshot, VERSION, Welcome,
};
use serde_json::Value;
use tokio::sync::{Mutex, Notify};

/// Empfänger der Ereignisse des Dienstes (im Fenster: `emit` an die Oberfläche).
pub trait EventSink: Send + Sync {
    fn event(&self, event: &Event);
    fn connection(&self, connected: bool);
}

/// Ergebnis einer Schließen-Anfrage des Fensters (PROC-013).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CloseRequest {
    /// kein laufender Server: ohne Warnung schließen (AK4)
    Exit,
    /// Warnung mit dem Namen des laufenden Servers zeigen (AK1)
    Ask { label: String },
}

/// Gilt der Zustand als laufender Server, vor dessen Verlassen gewarnt wird?
/// Ein Server, der gerade beendet wird oder abgestürzt ist, läuft nicht mehr.
pub fn needs_warning(state: &ServerState) -> bool {
    matches!(
        state,
        ServerState::Inspecting
            | ServerState::Downloading { .. }
            | ServerState::Starting { .. }
            | ServerState::Ready { .. }
    )
}

/// Pausen zwischen Verbindungsversuchen, wenn der Dienst nicht erreichbar ist.
const RETRY: Duration = Duration::from_millis(500);
/// So lange darf ein abgelöster Dienst brauchen, um seinen Server zu beenden und zu enden.
const RETIRE_WAIT: Duration = Duration::from_secs(45);
/// Obergrenze vorgehaltener freier Verbindungen.
const POOL_MAX: usize = 4;

/// Takt, in dem gesammelte Ausgabe an die Oberfläche geht (RES-001, RES-002).
const OUTPUT_EVERY: Duration = Duration::from_millis(100);
/// Höchstens so viel Ausgabe je Takt; bei mehr bleibt nur das Ende (RES-001).
const OUTPUT_MAX: usize = 32 * 1024;

/// Sammelt Ausgabe zwischen zwei Takten. Die Web-Ansicht zeigt ohnehin nur den
/// Ringspeicher; eine Flut wird deshalb auf ihr Ende gekappt, damit das Volumen in der
/// Oberfläche nicht von der Ausgabemenge der Engine abhängt. Danach holt die Brücke den
/// vollständigen Stand, sodass der Verlauf wieder lückenlos ist.
#[derive(Default)]
struct OutputBuffer {
    text: String,
    /// seit dem letzten vollständigen Stand gekappt
    truncated: bool,
    /// im laufenden Takt gekappt (die Flut hält an)
    truncated_now: bool,
}

impl OutputBuffer {
    fn push(&mut self, chunk: &str) {
        self.text.push_str(chunk);
        if self.text.len() > 2 * OUTPUT_MAX {
            // Ab einer Zeilengrenze im letzten Abschnitt behalten (UTF-8-sicher).
            let mut cut = self.text.len() - OUTPUT_MAX;
            while !self.text.is_char_boundary(cut) {
                cut += 1;
            }
            let start = self
                .text
                .get(cut..)
                .and_then(|tail| tail.find('\n'))
                .map_or(cut, |i| cut + i + 1);
            self.text.drain(..start);
            self.truncated = true;
            self.truncated_now = true;
        }
    }

    /// Gibt Gesammeltes weiter; `true`, wenn es etwas gab.
    fn flush(&mut self, sink: &dyn EventSink) -> bool {
        if self.text.is_empty() {
            return false;
        }
        sink.event(&Event::Output {
            text: std::mem::take(&mut self.text),
        });
        true
    }

    /// Taktende: Wurde gekappt, aber in diesem Takt nicht mehr, ist die Flut vorbei. Dann
    /// wird das Gesammelte verworfen (der vollständige Stand enthält es) und `true` gemeldet.
    fn calmed_after_flood(&mut self) -> bool {
        let calmed = self.truncated && !self.truncated_now;
        self.truncated_now = false;
        if calmed {
            self.truncated = false;
            self.text.clear();
        }
        calmed
    }
}

pub struct Bridge {
    paths: Paths,
    daemon: PathBuf,
    daemon_args: Vec<String>,
    idle: Mutex<Vec<Client>>,
    resync: Notify,
}

fn to_value<T: serde::Serialize>(v: T) -> Result<Value, RemoteError> {
    serde_json::to_value(v).map_err(|e| RemoteError::new(ErrorKind::Io, e.to_string()))
}

fn remote(e: ClientError) -> RemoteError {
    match e {
        ClientError::Remote(r) => r,
        other => RemoteError::new(ErrorKind::Io, other.to_string()),
    }
}

impl Bridge {
    /// `daemon` ist das Dienstprogramm, das bei Bedarf gestartet wird (PROC-012/AK1);
    /// `daemon_args` gehen an einen neu gestarteten Dienst.
    pub fn new(paths: Paths, daemon: PathBuf, daemon_args: Vec<String>) -> Bridge {
        Bridge {
            paths,
            daemon,
            daemon_args,
            idle: Mutex::new(Vec::new()),
            resync: Notify::new(),
        }
    }

    async fn connect(&self) -> Result<Client, ClientError> {
        Client::connect_or_spawn_with(&self.paths, &self.daemon, &self.daemon_args).await
    }

    /// Freie Verbindung aus dem Vorrat oder eine neue; `true`, wenn aus dem Vorrat.
    async fn take(&self) -> Result<(Client, bool), RemoteError> {
        if let Some(c) = self.idle.lock().await.pop() {
            return Ok((c, true));
        }
        self.connect().await.map(|c| (c, false)).map_err(remote)
    }

    async fn put(&self, client: Client) {
        let mut idle = self.idle.lock().await;
        if idle.len() < POOL_MAX {
            idle.push(client);
        }
    }

    /// Ruft eine Methode der Anwendungslogik auf. Jeder Aufruf nutzt eine eigene
    /// Verbindung, damit lange Aufrufe (Schema-Ermittlung) andere nicht aufhalten
    /// (RES-002/AK3).
    pub async fn rpc(&self, method: &str, params: Value) -> Result<Value, RemoteError> {
        if matches!(method, "hello" | "attach") {
            return Err(RemoteError::new(
                ErrorKind::BadRequest,
                format!("{method} ist der Verbindung vorbehalten"),
            ));
        }
        // Der Dienst einer anderen Version ist Sache der Hülle (DIST-017).
        match method {
            "daemon.foreign" => return to_value(self.foreign_daemon().await),
            "daemon.replace" => {
                let stop_server = params
                    .get("stop_server")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                return to_value(self.replace_daemon(stop_server).await?);
            }
            _ => {}
        }
        self.forward(method, params).await
    }

    /// Reicht einen Aufruf an den Dienst weiter.
    async fn forward(&self, method: &str, params: Value) -> Result<Value, RemoteError> {
        let (mut client, pooled) = self.take().await?;
        match client.call::<Value>(method, params.clone()).await {
            Ok(v) => {
                self.put(client).await;
                Ok(v)
            }
            Err(ClientError::Remote(e)) => {
                self.put(client).await;
                Err(e)
            }
            // Eine vorgehaltene Verbindung kann verwaist sein, weil der Dienst inzwischen
            // neu gestartet wurde: einmal mit frischer Verbindung wiederholen.
            Err(ClientError::Io(_)) if pooled => {
                self.idle.lock().await.clear();
                let mut fresh = self.connect().await.map_err(remote)?;
                let result = fresh.call::<Value>(method, params).await;
                if !matches!(result, Err(ClientError::Io(_))) {
                    self.put(fresh).await;
                }
                result.map_err(remote)
            }
            Err(e) => Err(remote(e)),
        }
    }

    /// Der laufende Dienst, wenn er eine andere Version hat als diese Oberfläche
    /// (DIST-017); `None`, wenn keiner läuft oder er zur Oberfläche passt.
    pub async fn foreign_daemon(&self) -> Option<DaemonInfo> {
        let info = daemon_info(&self.paths).await.ok()?;
        (info.protocol != PROTOCOL || info.version != VERSION).then_some(info)
    }

    /// Ersetzt den Dienst einer anderen Version durch den dieser Oberfläche und verbindet
    /// sich mit ihm (DIST-017/AK1). Ein laufender Server endet dabei; das muss mit
    /// `stop_server` bestätigt sein (AK2).
    pub async fn replace_daemon(&self, stop_server: bool) -> Result<Welcome, RemoteError> {
        let Some(old) = self.foreign_daemon().await else {
            return Err(RemoteError::new(
                ErrorKind::NotAllowed,
                "Es läuft kein Dienst einer anderen Version.",
            ));
        };
        if old.server_running && !stop_server {
            return Err(RemoteError::new(
                ErrorKind::NotAllowed,
                format!(
                    "Der Server {} läuft und endet, wenn der Dienst ersetzt wird; das muss bestätigt sein.",
                    old.server_label.unwrap_or_default()
                ),
            ));
        }
        retire_daemon(&self.paths, RETIRE_WAIT)
            .await
            .map_err(remote)?;
        self.idle.lock().await.clear();
        self.welcome().await
    }

    /// Begrüßung des Dienstes (Version, Prozess-ID).
    pub async fn welcome(&self) -> Result<Welcome, RemoteError> {
        // Erst ein Lebenszeichen: Verwaiste Verbindungen eines beendeten Dienstes werden dabei
        // verworfen, die geprüfte liegt danach oben im Vorrat.
        self.forward("status", Value::Null).await?;
        let (client, _) = self.take().await?;
        let welcome = client.welcome.clone();
        self.put(client).await;
        Ok(welcome)
    }

    /// Stand des Servers für die Schließen-Entscheidung.
    async fn snapshot(&self) -> Result<Snapshot, RemoteError> {
        let v = self.rpc("status", Value::Null).await?;
        serde_json::from_value(v).map_err(|e| RemoteError::new(ErrorKind::Io, e.to_string()))
    }

    /// Entscheidet, ob das Fenster ohne Warnung schließen darf (PROC-013/AK1, AK4). Ist der
    /// Dienst nicht erreichbar, gibt es keinen Server, den die Oberfläche halten könnte.
    pub async fn close_request(&self) -> CloseRequest {
        match self.snapshot().await {
            Ok(snap) if needs_warning(&snap.state) => CloseRequest::Ask {
                label: snap.run.map(|r| r.label).unwrap_or_default(),
            },
            _ => CloseRequest::Exit,
        }
    }

    /// Die Oberfläche möchte den vollständigen Stand erneut (z. B. nach dem Laden).
    pub fn request_resync(&self) {
        self.resync.notify_one();
    }

    /// Leitet die Ereignisse des Dienstes an `sink` weiter, solange die Hülle läuft. Nach
    /// jedem (Wieder-)Verbinden kommt zuerst der vollständige Stand; endet der Dienst,
    /// wird er bei Bedarf neu gestartet (PROC-012/AK1).
    pub async fn run_events(&self, sink: &dyn EventSink) {
        let mut connected = false;
        let mut reported: Option<String> = None;
        loop {
            let attached = match self.connect().await {
                Ok(mut c) => c.attach().await.map(|snap| (c, snap)),
                Err(e) => Err(e),
            };
            let (mut client, snapshot) = match attached {
                Ok(pair) => pair,
                Err(e) => {
                    // Gemeldete Fehler des Dienstes (z. B. andere Version, PROC-012/AK6)
                    // einmal anzeigen statt stumm zu wiederholen.
                    if let ClientError::Remote(r) = &e
                        && reported.as_deref() != Some(r.message.as_str())
                    {
                        reported = Some(r.message.clone());
                        // Dienst einer anderen Version: Die Oberfläche bietet an, ihn zu
                        // ersetzen (DIST-017); sonst bleibt es bei der Meldung.
                        let foreign = if r.kind == ErrorKind::VersionMismatch {
                            self.foreign_daemon().await
                        } else {
                            None
                        };
                        match foreign {
                            Some(daemon) => sink.event(&Event::ForeignDaemon { daemon }),
                            None => sink.event(&Event::Notice {
                                message: r.message.clone(),
                                routine: false,
                            }),
                        }
                    }
                    if connected {
                        connected = false;
                        sink.connection(false);
                    }
                    tokio::time::sleep(RETRY).await;
                    continue;
                }
            };
            connected = true;
            reported = None;
            sink.connection(true);
            sink.event(&Event::Resync {
                snapshot: Box::new(snapshot),
            });
            let mut output = OutputBuffer::default();
            let mut tick = tokio::time::interval(OUTPUT_EVERY);
            tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            loop {
                tokio::select! {
                    received = client.recv_event() => match received {
                        Ok(Event::Output { text }) => output.push(&text),
                        Ok(event) => {
                            // Reihenfolge wahren: erst die gesammelte Ausgabe
                            output.flush(sink);
                            sink.event(&event);
                        }
                        Err(_) => {
                            connected = false;
                            sink.connection(false);
                            break;
                        }
                    },
                    _ = tick.tick() => {
                        if output.calmed_after_flood() {
                            // Neu anmelden: vollständiger Stand statt der gekappten Lücke.
                            break;
                        }
                        output.flush(sink);
                    }
                    // Neu anmelden: `attach` liefert Stand und Folgeereignisse lückenlos.
                    () = self.resync.notified() => break,
                }
            }
        }
    }
}
