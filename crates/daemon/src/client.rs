//! Client des Dienstes für Oberfläche, Entwicklungswerkzeuge und Tests.

use std::collections::VecDeque;
use std::io;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::net::UnixStream;
use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};

use crate::paths::Paths;
use crate::protocol::{
    DaemonInfo, Event, LaunchRequest, PROTOCOL, RemoteError, Request, ServerMsg, Snapshot,
    StopResult, VERSION, Welcome,
};
use crate::server::LocalChannel;

#[derive(Debug, thiserror::Error)]
pub enum ClientError {
    #[error("Verbindung zum Dienst: {0}")]
    Io(#[from] io::Error),
    #[error("Dienst meldet: {0}")]
    Remote(#[from] RemoteError),
    #[error("Protokollfehler: {0}")]
    Protocol(String),
    #[error("Dienst antwortet nicht")]
    Timeout,
}

pub struct Client {
    lines: Lines<BufReader<OwnedReadHalf>>,
    writer: OwnedWriteHalf,
    next_id: u64,
    events: VecDeque<Event>,
    pub welcome: Welcome,
}

const CONNECT_WAIT: Duration = Duration::from_secs(5);

impl Client {
    /// Verbindet sich mit einem laufenden Dienst und begrüßt ihn.
    pub async fn connect(paths: &Paths) -> Result<Client, ClientError> {
        Self::connect_with_version(paths, PROTOCOL, VERSION).await
    }

    /// Verbindung ohne Begrüßung; so stehen nur die Methoden offen, die jeder Version
    /// gelten (DIST-017).
    async fn ungreeted(paths: &Paths) -> Result<Client, ClientError> {
        let stream = UnixStream::connect(paths.socket()).await?;
        let (read, writer) = stream.into_split();
        Ok(Client {
            lines: BufReader::new(read).lines(),
            writer,
            next_id: 1,
            events: VecDeque::new(),
            welcome: Welcome {
                protocol: 0,
                version: String::new(),
                daemon_pid: 0,
            },
        })
    }

    /// Wie [`Client::connect`], mit frei wählbarer Version (für Tests von PROC-012/AK6).
    pub async fn connect_with_version(
        paths: &Paths,
        protocol: u32,
        version: &str,
    ) -> Result<Client, ClientError> {
        let mut client = Self::ungreeted(paths).await?;
        client.welcome = client
            .call("hello", json!({ "protocol": protocol, "version": version }))
            .await?;
        Ok(client)
    }

    /// Verbindet sich; läuft kein Dienst, wird er gestartet (PROC-012/AK1). Starten zwei
    /// Oberflächen gleichzeitig, setzt sich ein Dienst durch und beide verbinden sich mit
    /// ihm (AK5).
    pub async fn connect_or_spawn(paths: &Paths, daemon: &Path) -> Result<Client, ClientError> {
        Self::connect_or_spawn_with(paths, daemon, &[]).await
    }

    /// Wie [`Client::connect_or_spawn`]; `extra_args` gehen an einen neu gestarteten Dienst.
    pub async fn connect_or_spawn_with(
        paths: &Paths,
        daemon: &Path,
        extra_args: &[String],
    ) -> Result<Client, ClientError> {
        match Self::connect(paths).await {
            Ok(c) => return Ok(c),
            // Ein Dienst läuft und hat geantwortet, etwa mit einer anderen Version
            // (PROC-012/AK6): Dann wird kein zweiter gestartet.
            Err(e @ ClientError::Remote(_)) => return Err(e),
            Err(_) => {}
        }
        spawn_daemon(paths, daemon, extra_args)?;
        let deadline = Instant::now() + CONNECT_WAIT;
        loop {
            match Self::connect(paths).await {
                Ok(c) => return Ok(c),
                Err(ClientError::Io(_)) if Instant::now() < deadline => {
                    tokio::time::sleep(Duration::from_millis(25)).await;
                }
                Err(ClientError::Io(_)) => return Err(ClientError::Timeout),
                Err(e) => return Err(e),
            }
        }
    }

    async fn read_msg(&mut self) -> Result<ServerMsg, ClientError> {
        match self.lines.next_line().await? {
            Some(line) => serde_json::from_str(&line)
                .map_err(|e| ClientError::Protocol(format!("{e}: {line}"))),
            None => Err(ClientError::Io(io::Error::from(
                io::ErrorKind::UnexpectedEof,
            ))),
        }
    }

    /// Ruft eine Methode auf; dazwischen eintreffende Ereignisse werden vorgemerkt.
    pub async fn call<T: DeserializeOwned>(
        &mut self,
        method: &str,
        params: Value,
    ) -> Result<T, ClientError> {
        let id = self.next_id;
        self.next_id += 1;
        let mut line = serde_json::to_string(&Request {
            id,
            method: method.into(),
            params,
        })
        .map_err(|e| ClientError::Protocol(e.to_string()))?;
        line.push('\n');
        self.writer.write_all(line.as_bytes()).await?;
        loop {
            match self.read_msg().await? {
                ServerMsg::Response { id: rid, result } if rid == id => {
                    let value = result?;
                    return serde_json::from_value(value)
                        .map_err(|e| ClientError::Protocol(e.to_string()));
                }
                ServerMsg::Response { .. } => {}
                ServerMsg::Event { event } => self.events.push_back(event),
            }
        }
    }

    /// Nächstes Ereignis oder `None` nach Ablauf der Zeit.
    pub async fn next_event(&mut self, timeout: Duration) -> Option<Event> {
        if let Some(e) = self.events.pop_front() {
            return Some(e);
        }
        let deadline = Instant::now() + timeout;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match tokio::time::timeout(left, self.read_msg()).await {
                Ok(Ok(ServerMsg::Event { event })) => return Some(event),
                Ok(Ok(ServerMsg::Response { .. })) => {}
                _ => return None,
            }
        }
    }

    /// Wartet auf das nächste Ereignis; ein Fehler bedeutet, dass die Verbindung endete.
    /// Abbruchsicher: in `select!` verwendbar, ohne Teile einer Zeile zu verlieren.
    pub async fn recv_event(&mut self) -> Result<Event, ClientError> {
        if let Some(e) = self.events.pop_front() {
            return Ok(e);
        }
        loop {
            if let ServerMsg::Event { event } = self.read_msg().await? {
                return Ok(event);
            }
        }
    }

    pub async fn attach(&mut self) -> Result<Snapshot, ClientError> {
        self.call("attach", Value::Null).await
    }

    pub async fn status(&mut self) -> Result<Snapshot, ClientError> {
        self.call("status", Value::Null).await
    }

    pub async fn start(&mut self, req: &LaunchRequest) -> Result<Value, ClientError> {
        let params = serde_json::to_value(req).map_err(|e| ClientError::Protocol(e.to_string()))?;
        self.call("start", params).await
    }

    pub async fn stop(&mut self) -> Result<StopResult, ClientError> {
        self.call("stop", Value::Null).await
    }

    pub async fn acknowledge(&mut self) -> Result<Value, ClientError> {
        self.call("acknowledge", Value::Null).await
    }
}

/// Auskunft über den laufenden Dienst, gleich welcher Version (DIST-017).
pub async fn daemon_info(paths: &Paths) -> Result<DaemonInfo, ClientError> {
    Client::ungreeted(paths)
        .await?
        .call("info", Value::Null)
        .await
}

/// Fordert den laufenden Dienst gleich welcher Version auf, sich zu beenden, und wartet
/// höchstens `wait`, bis er Kanal und Sperre freigegeben hat (DIST-017). Ein laufender
/// Server endet dabei.
pub async fn retire_daemon(paths: &Paths, wait: Duration) -> Result<DaemonInfo, ClientError> {
    let mut client = Client::ungreeted(paths).await?;
    let info: DaemonInfo = client.call("retire", Value::Null).await?;
    let deadline = Instant::now() + wait;
    // Der Dienst schließt die Verbindung, wenn er endet.
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        match tokio::time::timeout(left, client.read_msg()).await {
            Ok(Ok(_)) => {}
            Ok(Err(_)) => break,
            Err(_) => return Err(ClientError::Timeout),
        }
    }
    while !LocalChannel::is_free(paths) {
        if Instant::now() >= deadline {
            return Err(ClientError::Timeout);
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    Ok(info)
}

/// Startet den Dienst losgelöst in eigener Sitzung, ohne Terminal.
pub fn spawn_daemon(paths: &Paths, daemon: &Path, extra_args: &[String]) -> io::Result<()> {
    let mut cmd = Command::new(daemon);
    cmd.arg("serve")
        .args(extra_args)
        .arg("--runtime-dir")
        .arg(&paths.runtime_dir)
        .arg("--state-dir")
        .arg(&paths.state_dir)
        .current_dir("/")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // SAFETY: nur setsid zwischen fork und exec (async-signal-sicher).
    unsafe {
        cmd.pre_exec(|| {
            if libc::setsid() == -1 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let mut child = cmd.spawn()?;
    // Abholen, sobald der Dienst endet, damit kein Zombie bleibt.
    std::thread::spawn(move || child.wait());
    Ok(())
}
