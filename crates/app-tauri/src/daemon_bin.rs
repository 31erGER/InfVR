//! Ort des Dienstprogramms (DIST-001, PROC-012/AK1).
//!
//! Im .deb-Paket liegt `infvr-daemon` neben der Anwendung in `/usr/bin`. Ein AppImage
//! ist nur eingehängt, solange die Anwendung läuft; der Dienst soll sie aber überleben
//! (PROC-013/AK2). Deshalb wird das Dienstprogramm aus einem AppImage heraus an einen
//! festen Ort im Datenverzeichnis des Benutzers kopiert, je Version eine Datei.

use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use infvr_daemon::cli::Locations;
use infvr_daemon::protocol::VERSION;

pub const DAEMON_NAME: &str = "infvr-daemon";

/// Liefert das zu startende Dienstprogramm. `exe` ist die laufende Anwendung,
/// `from_appimage` gibt an, ob sie aus einem eingehängten AppImage läuft, `data_dir` ist
/// das Datenverzeichnis des Benutzers für die Kopie (`INFVR_DATA_DIR`).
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
    let dir = data_dir.join("bin");
    let size = std::fs::metadata(&sibling)?.len();
    if !std::fs::metadata(&target).is_ok_and(|m| m.len() == size) {
        std::fs::create_dir_all(&dir)?;
        // Erst vollständig schreiben, dann umbenennen: Ein gleichzeitiger Start sieht nie
        // eine halbe Datei.
        let partial = dir.join(format!(".{DAEMON_NAME}-{VERSION}.{}", std::process::id()));
        std::fs::copy(&sibling, &partial)?;
        std::fs::set_permissions(&partial, std::fs::Permissions::from_mode(0o755))?;
        std::fs::rename(&partial, &target)?;
    }
    link_current(&dir)?;
    Ok(target)
}

/// Fester Verweis `bin/infvr-daemon` auf die Kopie dieser Version. Der Start mit der
/// Anmeldung nennt ihn, damit nach einem Update der neue Dienst startet (GW-010/AK3).
fn link_current(dir: &Path) -> io::Result<()> {
    let name = format!("{DAEMON_NAME}-{VERSION}");
    let link = dir.join(DAEMON_NAME);
    if std::fs::read_link(&link).is_ok_and(|t| t == Path::new(&name)) {
        return Ok(());
    }
    // Neuer Verweis unter anderem Namen, dann umbenennen: nie ein Augenblick ohne Verweis.
    let partial = dir.join(format!(".{DAEMON_NAME}-verweis.{}", std::process::id()));
    let _ = std::fs::remove_file(&partial);
    std::os::unix::fs::symlink(&name, &partial)?;
    std::fs::rename(&partial, &link)
}

/// Schalter, mit denen ein neu gestarteter Dienst dieselben Verzeichnisse verwendet wie
/// die Oberfläche (DIST-016/AK1).
pub fn dir_args(locations: &Locations) -> Vec<String> {
    locations.dir_args()
}
