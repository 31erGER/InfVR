//! Ort des Dienstprogramms (DIST-001, PROC-012/AK1).
//!
//! Im .deb-Paket liegt `vllm-deck-daemon` neben der Anwendung in `/usr/bin`. Ein AppImage
//! ist nur eingehängt, solange die Anwendung läuft; der Dienst soll sie aber überleben
//! (PROC-013/AK2). Deshalb wird das Dienstprogramm aus einem AppImage heraus an einen
//! festen Ort im Datenverzeichnis des Benutzers kopiert, je Version eine Datei.

use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use deck_daemon::protocol::VERSION;

pub const DAEMON_NAME: &str = "vllm-deck-daemon";

/// Liefert das zu startende Dienstprogramm. `exe` ist die laufende Anwendung,
/// `from_appimage` gibt an, ob sie aus einem eingehängten AppImage läuft, `data_dir` ist
/// das Datenverzeichnis des Benutzers für die Kopie.
pub fn locate(exe: &Path, from_appimage: bool, data_dir: &Path) -> io::Result<PathBuf> {
    let sibling = exe
        .parent()
        .map(|dir| dir.join(DAEMON_NAME))
        .filter(|p| p.is_file())
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                format!("{DAEMON_NAME} fehlt neben {}", exe.display()),
            )
        })?;
    if !from_appimage {
        return Ok(sibling);
    }
    let target = data_dir
        .join("bin")
        .join(format!("{DAEMON_NAME}-{VERSION}"));
    let size = std::fs::metadata(&sibling)?.len();
    if std::fs::metadata(&target).is_ok_and(|m| m.len() == size) {
        return Ok(target);
    }
    let dir = data_dir.join("bin");
    std::fs::create_dir_all(&dir)?;
    // Erst vollständig schreiben, dann umbenennen: Ein gleichzeitiger Start sieht nie eine
    // halbe Datei.
    let partial = dir.join(format!(".{DAEMON_NAME}-{VERSION}.{}", std::process::id()));
    std::fs::copy(&sibling, &partial)?;
    std::fs::set_permissions(&partial, std::fs::Permissions::from_mode(0o755))?;
    std::fs::rename(&partial, &target)?;
    Ok(target)
}

/// Datenverzeichnis: `$XDG_DATA_HOME/vllm-deck` bzw. `~/.local/share/vllm-deck`.
pub fn data_dir_from_env() -> PathBuf {
    let var = |name: &str| {
        std::env::var_os(name)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    var("XDG_DATA_HOME")
        .or_else(|| var("HOME").map(|h| h.join(".local/share")))
        .unwrap_or_else(std::env::temp_dir)
        .join("vllm-deck")
}
