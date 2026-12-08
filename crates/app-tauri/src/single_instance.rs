//! Höchstens ein Fenster je Benutzer (PROC-011/AK6).
//!
//! Die erste Instanz hält eine Sperre und lauscht auf einem Unix-Socket im privaten
//! Laufzeitverzeichnis; ein zweiter Start meldet sich dort, damit das bestehende Fenster
//! nach vorn kommt, und endet, bevor er ein Fenster öffnet. Kein Netzwerkport
//! (DIST-005/AK3), keine Abhängigkeit von D-Bus.

use std::fs::{File, OpenOptions};
use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

use infvr_daemon::paths::ensure_private_dir;
use nix::fcntl::{Flock, FlockArg};

const LOCK: &str = "ui.lock";
const SOCKET: &str = "ui.sock";
const SHOW: &str = "show";

pub enum Instance {
    /// Dieser Start ist die Instanz; das Fenster wird geöffnet.
    Primary(Primary),
    /// Eine andere Instanz läuft und wurde nach vorn geholt; dieser Start endet.
    Secondary,
}

pub struct Primary {
    _lock: Flock<File>,
    listener: UnixListener,
    socket: PathBuf,
}

/// Erwirbt die Instanz im Verzeichnis `dir` (wird nur für den Benutzer angelegt).
pub fn acquire(dir: &Path) -> io::Result<Instance> {
    ensure_private_dir(dir)?;
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join(LOCK))?;
    let socket = dir.join(SOCKET);
    match Flock::lock(file, FlockArg::LockExclusiveNonblock) {
        Ok(lock) => {
            // Die Sperre gehört uns; ein vorhandener Socket stammt von einer beendeten Instanz.
            match std::fs::remove_file(&socket) {
                Ok(()) => {}
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e),
            }
            let listener = UnixListener::bind(&socket)?;
            Ok(Instance::Primary(Primary {
                _lock: lock,
                listener,
                socket,
            }))
        }
        Err((_, nix::errno::Errno::EWOULDBLOCK)) => {
            notify(&socket)?;
            Ok(Instance::Secondary)
        }
        Err((_, e)) => Err(e.into()),
    }
}

/// Bittet die laufende Instanz, ihr Fenster zu zeigen.
fn notify(socket: &Path) -> io::Result<()> {
    let mut stream = UnixStream::connect(socket)?;
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;
    stream.write_all(format!("{SHOW}\n").as_bytes())
}

impl Primary {
    /// Beantwortet Meldungen weiterer Starts in einem eigenen Faden; `show` holt das
    /// Fenster nach vorn.
    pub fn serve(&self, show: impl Fn() + Send + 'static) {
        let Ok(listener) = self.listener.try_clone() else {
            return;
        };
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { break };
                let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                let mut line = String::new();
                if BufReader::new(stream).read_line(&mut line).is_ok() && line.trim() == SHOW {
                    show();
                }
            }
        });
    }
}

impl Drop for Primary {
    fn drop(&mut self) {
        // Den wartenden Faden beenden: nicht blockierend schalten (gilt auch für dessen
        // Kopie des Sockets) und mit einer leeren Verbindung aufwecken; das nächste
        // `accept` kehrt dann mit einem Fehler zurück.
        let _ = self.listener.set_nonblocking(true);
        let _ = UnixStream::connect(&self.socket);
        let _ = std::fs::remove_file(&self.socket);
    }
}
