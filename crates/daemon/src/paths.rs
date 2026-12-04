//! Orte des Dienstes: Laufzeitverzeichnis (Socket, Sperre) und Zustandsverzeichnis.

use std::io;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths {
    /// nur für den Benutzer zugänglich (0700)
    pub runtime_dir: PathBuf,
    pub state_dir: PathBuf,
}

impl Paths {
    /// Ermittelt die Orte aus der Umgebung:
    /// `VLLM_DECK_RUNTIME_DIR` bzw. `$XDG_RUNTIME_DIR/vllm-deck` bzw. `/tmp/vllm-deck-<uid>`,
    /// `VLLM_DECK_STATE_DIR` bzw. `$XDG_STATE_HOME/vllm-deck` bzw. `~/.local/state/vllm-deck`.
    pub fn from_env() -> Paths {
        let var = |name: &str| {
            std::env::var_os(name)
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        };
        let runtime_dir = var("VLLM_DECK_RUNTIME_DIR")
            .or_else(|| var("XDG_RUNTIME_DIR").map(|d| d.join("vllm-deck")))
            .unwrap_or_else(|| {
                let uid = nix::unistd::getuid();
                std::env::temp_dir().join(format!("vllm-deck-{uid}"))
            });
        let state_dir = var("VLLM_DECK_STATE_DIR")
            .or_else(|| var("XDG_STATE_HOME").map(|d| d.join("vllm-deck")))
            .or_else(|| var("HOME").map(|h| h.join(".local/state/vllm-deck")))
            .unwrap_or_else(|| runtime_dir.join("state"));
        Paths {
            runtime_dir,
            state_dir,
        }
    }

    pub fn socket(&self) -> PathBuf {
        self.runtime_dir.join("daemon.sock")
    }

    pub fn lock(&self) -> PathBuf {
        self.runtime_dir.join("daemon.lock")
    }

    /// Absturzbericht eines Servers, der ohne verbundene Oberfläche abgestürzt ist.
    pub fn crash_report(&self) -> PathBuf {
        self.state_dir.join("last-crash.json")
    }

    /// Legt das Laufzeitverzeichnis nur für den Benutzer an und prüft die Rechte.
    pub fn ensure_runtime_dir(&self) -> io::Result<()> {
        ensure_private_dir(&self.runtime_dir)
    }
}

pub fn ensure_private_dir(dir: &Path) -> io::Result<()> {
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)?;
    let mut perms = std::fs::metadata(dir)?.permissions();
    if perms.mode() & 0o077 != 0 {
        perms.set_mode(0o700);
        std::fs::set_permissions(dir, perms)?;
    }
    Ok(())
}
