//! Kurzlebige Hilfsprozesse mit Zeitgrenze (Versionsabfrage, Schema-Ermittlung, Prüfungen).

use std::collections::BTreeMap;
use std::io::{self, Read};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Captured {
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

impl Captured {
    pub fn success(&self) -> bool {
        self.code == Some(0)
    }

    /// Letzte nicht leere Zeile der Fehlerausgabe, sonst der Standardausgabe.
    pub fn last_line(&self) -> String {
        let last = |text: &str| {
            text.lines()
                .rev()
                .find(|l| !l.trim().is_empty())
                .map(|l| l.trim().to_string())
        };
        last(&self.stderr)
            .or_else(|| last(&self.stdout))
            .unwrap_or_default()
    }
}

#[derive(Debug, thiserror::Error)]
pub enum RunError {
    #[error("{0} nicht gefunden")]
    NotFound(String),
    #[error("{0} ist nicht ausführbar")]
    NotExecutable(String),
    #[error("{program} antwortet nicht innerhalb von {secs} s")]
    Timeout { program: String, secs: u64 },
    #[error("{program}: {source}")]
    Io {
        program: String,
        #[source]
        source: io::Error,
    },
}

/// Führt ein Programm ohne Shell aus und sammelt seine Ausgabe; nach `timeout` wird es
/// beendet.
pub fn run_capture(
    program: &Path,
    args: &[&str],
    env: &BTreeMap<String, String>,
    timeout: Duration,
) -> Result<Captured, RunError> {
    let name = program.display().to_string();
    let mut cmd = Command::new(program);
    for name in crate::process::PRIVATE_ENV {
        cmd.env_remove(name);
    }
    let mut child = cmd
        .args(args)
        .envs(env)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| match e.kind() {
            io::ErrorKind::NotFound => RunError::NotFound(name.clone()),
            io::ErrorKind::PermissionDenied => RunError::NotExecutable(name.clone()),
            _ => RunError::Io {
                program: name.clone(),
                source: e,
            },
        })?;

    let mut out_pipe = child.stdout.take();
    let mut err_pipe = child.stderr.take();
    let out_reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(p) = out_pipe.as_mut() {
            let _ = p.read_to_end(&mut buf);
        }
        buf
    });
    let err_reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(p) = err_pipe.as_mut() {
            let _ = p.read_to_end(&mut buf);
        }
        buf
    });

    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if start.elapsed() >= timeout => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(RunError::Timeout {
                    program: name,
                    secs: timeout.as_secs(),
                });
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(10)),
            Err(e) => {
                return Err(RunError::Io {
                    program: name,
                    source: e,
                });
            }
        }
    };
    let stdout = out_reader.join().unwrap_or_default();
    let stderr = err_reader.join().unwrap_or_default();
    Ok(Captured {
        code: status.code(),
        stdout: String::from_utf8_lossy(&stdout).into_owned(),
        stderr: String::from_utf8_lossy(&stderr).into_owned(),
    })
}

/// FNV-1a über beliebige Teile; stabil über Programmversionen hinweg (ENG-007/AK2).
#[derive(Debug, Clone, Copy)]
pub struct Fingerprint(u64);

impl Default for Fingerprint {
    fn default() -> Self {
        Fingerprint(0xcbf2_9ce4_8422_2325)
    }
}

impl Fingerprint {
    pub fn with(mut self, bytes: &[u8]) -> Self {
        for b in bytes {
            self.0 ^= u64::from(*b);
            self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
        }
        // Trenner, damit ("ab","c") und ("a","bc") verschieden sind
        self.0 ^= 0xff;
        self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
        self
    }

    /// Größe und Änderungszeit einer Datei (billig, ohne den Inhalt zu lesen).
    pub fn with_file_meta(self, path: &Path) -> Self {
        match std::fs::metadata(path) {
            Ok(m) => {
                let mtime = m
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map_or(0, |d| d.as_nanos());
                self.with(&m.len().to_le_bytes()).with(&mtime.to_le_bytes())
            }
            Err(_) => self.with(b"<fehlt>"),
        }
    }

    /// Inhalt einer (kleinen) Datei.
    pub fn with_file(self, path: &Path) -> Self {
        match std::fs::read(path) {
            Ok(bytes) => self.with(&bytes),
            Err(_) => self.with(b"<fehlt>"),
        }
    }

    pub fn hex(self) -> String {
        format!("{:016x}", self.0)
    }
}
