//! Brücke zwischen Fenster und Hintergrunddienst, ohne Abhängigkeit vom Fenster.
//!
//! Die Hülle ist ein dünner Client (PROC-012): Aufrufe der Oberfläche gehen unverändert an
//! dieselbe Anwendungslogik wie beim Entwicklungsserver (DEV-002/AK1), Ereignisse kommen
//! über eine eigene Verbindung mit `attach` (PROC-011/AK3).

use std::path::PathBuf;
use std::time::Duration;

use deck_core::state::ServerState;
use deck_daemon::client::{Client, ClientError};
use deck_daemon::paths::Paths;
use deck_daemon::protocol::{ErrorKind, Event, RemoteError, Snapshot, Welcome};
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
/// Obergrenze vorgehaltener freier Verbindungen.
const POOL_MAX: usize = 4;

pub struct Bridge {
    paths: Paths,
    daemon: PathBuf,
    daemon_args: Vec<String>,
    idle: Mutex<Vec<Client>>,
    resync: Notify,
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

    /// Begrüßung des Dienstes (Version, Prozess-ID).
    pub async fn welcome(&self) -> Result<Welcome, RemoteError> {
        // Erst ein Lebenszeichen: Verwaiste Verbindungen eines beendeten Dienstes werden dabei
        // verworfen, die geprüfte liegt danach oben im Vorrat.
        self.rpc("status", Value::Null).await?;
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
                        sink.event(&Event::Notice {
                            message: r.message.clone(),
                        });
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
            loop {
                tokio::select! {
                    received = client.recv_event() => match received {
                        Ok(event) => sink.event(&event),
                        Err(_) => {
                            connected = false;
                            sink.connection(false);
                            break;
                        }
                    },
                    // Neu anmelden: `attach` liefert Stand und Folgeereignisse lückenlos.
                    () = self.resync.notified() => break,
                }
            }
        }
    }
}
