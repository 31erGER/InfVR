//! Lokaler Prozesstreiber: Engine im Pseudo-Terminal und in eigener Prozessgruppe
//! (PROC-001, PROC-002, TERM-002/AK1).

use std::fs::File;
use std::io::{self, Read};
use std::os::fd::OwnedFd;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use infvr_core::cmdline::CommandSpec;
use nix::fcntl::{FcntlArg, FdFlag, fcntl};
use nix::pty::{Winsize, openpty};
use nix::sys::signal::{Signal, killpg};
use nix::unistd::Pid;
use tokio::sync::{mpsc, oneshot};

/// Ende eines Prozesses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExitInfo {
    pub code: Option<i32>,
    pub signal: Option<i32>,
}

/// Fehler beim Starten; nennt die Ursache des Betriebssystems (PROC-001/AK4).
#[derive(Debug, thiserror::Error)]
pub enum SpawnError {
    #[error("Pseudo-Terminal konnte nicht angelegt werden: {0}")]
    Pty(String),
    #[error("{program} konnte nicht gestartet werden: {source}")]
    Exec {
        program: String,
        #[source]
        source: io::Error,
    },
}

/// Ein laufender Engine-Prozess. Die Prozess-ID ist zugleich die Prozessgruppe.
#[derive(Debug)]
pub struct PtyProcess {
    pub pid: u32,
    /// Ausgabe des Pseudo-Terminals in Stücken, in der Reihenfolge des Eintreffens.
    pub output: mpsc::Receiver<Vec<u8>>,
    /// Meldet das Ende des Hauptprozesses.
    pub exit: oneshot::Receiver<ExitInfo>,
}

/// Variablen des Produkts, die kein gestartetes Programm erbt: Engines und Rezeptbefehle
/// sind fremder Code (DIST-015/AK5).
pub const PRIVATE_ENV: [&str; 1] = ["INFVR_ZUGANG"];

const READ_CHUNK: usize = 64 * 1024;
const OUTPUT_QUEUE: usize = 256;

fn set_cloexec(fd: &OwnedFd) -> io::Result<()> {
    fcntl(fd, FcntlArg::F_SETFD(FdFlag::FD_CLOEXEC))
        .map(|_| ())
        .map_err(io::Error::from)
}

/// Startet den Befehl in einem neuen Pseudo-Terminal als Leiter einer neuen Sitzung und
/// Prozessgruppe. Argumente werden einzeln übergeben, keine Shell (PROC-001/AK2).
pub fn spawn_in_pty(spec: &CommandSpec) -> Result<PtyProcess, SpawnError> {
    let size = Winsize {
        ws_row: 40,
        ws_col: 160,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    let pty = openpty(Some(&size), None).map_err(|e| SpawnError::Pty(e.to_string()))?;
    let pty_err = |e: io::Error| SpawnError::Pty(e.to_string());
    set_cloexec(&pty.master).map_err(pty_err)?;
    set_cloexec(&pty.slave).map_err(pty_err)?;
    // Eine zweite Referenz hält das Terminal offen, bis der Prozess geendet hat. Schließt
    // er seine Standardkanäle schon vorher (GNU cp tut das beim Beenden), endet zwar das
    // Lesen; schlösse der Leser damit die letzte Referenz, legte der Kernel auf und
    // beendete den noch laufenden Prozess mit SIGHUP statt mit seinem Exit-Code.
    let keep_open = pty.master.try_clone().map_err(pty_err)?;
    let slave_out = pty.slave.try_clone().map_err(pty_err)?;
    let slave_err = pty.slave.try_clone().map_err(pty_err)?;

    let mut cmd = Command::new(&spec.program);
    for name in PRIVATE_ENV {
        cmd.env_remove(name);
    }
    cmd.args(&spec.args)
        .envs(&spec.env)
        .stdin(Stdio::from(pty.slave))
        .stdout(Stdio::from(slave_out))
        .stderr(Stdio::from(slave_err));
    if !spec.env.contains_key("TERM") {
        // TERM-002/AK1: Die Engine soll ihre Ausgabe als Terminal erkennen.
        cmd.env("TERM", "xterm-256color");
    }
    // SAFETY: Zwischen fork und exec werden nur async-signal-sichere Systemaufrufe
    // verwendet (setsid, ioctl).
    unsafe {
        cmd.pre_exec(|| {
            if libc::setsid() == -1 {
                return Err(io::Error::last_os_error());
            }
            if libc::ioctl(0, libc::TIOCSCTTY, 0) == -1 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let mut child = cmd.spawn().map_err(|source| SpawnError::Exec {
        program: spec.program.clone(),
        source,
    })?;
    // Die Kopien der Terminal-Gegenseite im Elternprozess schließen, sonst endet das
    // Lesen nie.
    drop(cmd);
    let pid = child.id();

    let (out_tx, out_rx) = mpsc::channel(OUTPUT_QUEUE);
    let mut master = File::from(pty.master);
    std::thread::Builder::new()
        .name(format!("pty-read-{pid}"))
        .spawn(move || {
            let mut buf = vec![0u8; READ_CHUNK];
            loop {
                match master.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        let chunk = buf.get(..n).unwrap_or_default().to_vec();
                        if out_tx.blocking_send(chunk).is_err() {
                            break;
                        }
                    }
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                    // EIO: Alle Prozesse haben die Terminal-Gegenseite geschlossen.
                    Err(_) => break,
                }
            }
        })
        .map_err(|e| SpawnError::Pty(e.to_string()))?;

    let (exit_tx, exit_rx) = oneshot::channel();
    std::thread::Builder::new()
        .name(format!("wait-{pid}"))
        .spawn(move || {
            let info = match child.wait() {
                Ok(status) => ExitInfo {
                    code: status.code(),
                    signal: status.signal(),
                },
                Err(_) => ExitInfo {
                    code: None,
                    signal: None,
                },
            };
            drop(keep_open);
            let _ = exit_tx.send(info);
        })
        .map_err(|e| SpawnError::Pty(e.to_string()))?;

    Ok(PtyProcess {
        pid,
        output: out_rx,
        exit: exit_rx,
    })
}

/// Sendet ein Signal an die ganze Prozessgruppe. Eine bereits leere Gruppe ist kein Fehler.
pub fn signal_group(pgid: u32, signal: Signal) -> io::Result<()> {
    let pgid = i32::try_from(pgid).map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
    match killpg(Pid::from_raw(pgid), signal) {
        Ok(()) | Err(nix::errno::Errno::ESRCH) => Ok(()),
        Err(e) => Err(e.into()),
    }
}

/// Lebende (nicht beendete) Prozesse einer Prozessgruppe, ermittelt über `/proc`.
pub fn group_members(pgid: u32) -> Vec<u32> {
    let Ok(dir) = std::fs::read_dir("/proc") else {
        return Vec::new();
    };
    dir.flatten()
        .filter_map(|entry| entry.file_name().to_str()?.parse::<u32>().ok())
        .filter(|pid| {
            let Ok(stat) = std::fs::read_to_string(format!("/proc/{pid}/stat")) else {
                return false;
            };
            // Format: pid (comm) state ppid pgrp …; comm kann Leerzeichen und Klammern enthalten.
            let Some(rest) = stat.rsplit_once(')').map(|(_, r)| r) else {
                return false;
            };
            let mut fields = rest.split_whitespace();
            let state = fields.next();
            let pgrp = fields.nth(1).and_then(|f| f.parse::<u32>().ok());
            pgrp == Some(pgid) && !matches!(state, Some("Z") | Some("X"))
        })
        .collect()
}

/// Ergebnis des Beendens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StopOutcome {
    /// Die Frist ist abgelaufen und die Gruppe erhielt SIGKILL (PROC-002/AK2).
    pub escalated: bool,
    /// Nach SIGKILL lebte noch ein Prozess der Gruppe (sollte nie vorkommen).
    pub survivors: bool,
}

const POLL: Duration = Duration::from_millis(25);
const KILL_WAIT: Duration = Duration::from_secs(5);

async fn wait_group_empty(pgid: u32, limit: Duration) -> bool {
    let start = Instant::now();
    loop {
        if group_members(pgid).is_empty() {
            return true;
        }
        if start.elapsed() >= limit {
            return false;
        }
        tokio::time::sleep(POLL).await;
    }
}

/// Beendet die Prozessgruppe: SIGTERM an alle, nach Ablauf der Frist SIGKILL (PROC-002).
/// `on_escalate` wird vor dem SIGKILL aufgerufen, damit der Zustand die Eskalation zeigt.
pub async fn terminate_group(
    pgid: u32,
    grace: Duration,
    on_escalate: impl FnOnce(),
) -> io::Result<StopOutcome> {
    signal_group(pgid, Signal::SIGTERM)?;
    if wait_group_empty(pgid, grace).await {
        return Ok(StopOutcome {
            escalated: false,
            survivors: false,
        });
    }
    on_escalate();
    signal_group(pgid, Signal::SIGKILL)?;
    let empty = wait_group_empty(pgid, KILL_WAIT).await;
    Ok(StopOutcome {
        escalated: true,
        survivors: !empty,
    })
}
