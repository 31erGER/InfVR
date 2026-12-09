//! Eintrag im Anwendungsmenü für das AppImage (DIST-010/AK4).
//!
//! Ein AppImage ist eine einzelne Datei ohne Installation; im Anwendungsmenü erscheint es
//! nur, wenn dort ein Eintrag auf die Datei zeigt. Die Anwendung legt ihn ausschließlich
//! auf Wunsch des Benutzers an und entfernt ihn auf Wunsch wieder. Ohne diese Wahl schreibt
//! sie nichts außerhalb ihrer eigenen Verzeichnisse. Das `.deb` bringt seinen Menüeintrag
//! mit; dort gibt es nichts einzutragen.

use std::io;
use std::path::{Path, PathBuf};

use infvr_daemon::protocol::{ErrorKind, MenuStatus, RemoteError};
use serde_json::Value;

const ENTRY: &str = "applications/infvr-appimage.desktop";
const ICON: &str = "icons/hicolor/128x128/apps/infvr-appimage.png";
const ICON_BYTES: &[u8] = include_bytes!("../icons/128x128.png");

pub struct MenuEntry {
    /// die laufende AppImage-Datei; `None` bei anderen Installationswegen
    appimage: Option<PathBuf>,
    /// Datenverzeichnis des Benutzers für Menüeinträge (`$XDG_DATA_HOME`)
    data_home: PathBuf,
}

impl MenuEntry {
    pub fn new(appimage: Option<PathBuf>, data_home: PathBuf) -> MenuEntry {
        MenuEntry {
            appimage,
            data_home,
        }
    }

    /// Aus der Umgebung: `APPIMAGE` setzt die Laufzeit des AppImage auf den Pfad der Datei;
    /// Menüeinträge des Benutzers liegen unter `$XDG_DATA_HOME` bzw. `~/.local/share`.
    pub fn from_env() -> MenuEntry {
        let var = |name: &str| {
            std::env::var_os(name)
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        };
        let data_home = var("XDG_DATA_HOME")
            .or_else(|| var("HOME").map(|h| h.join(".local/share")))
            .unwrap_or_else(|| PathBuf::from("/nonexistent"));
        MenuEntry::new(var("APPIMAGE"), data_home)
    }

    fn entry(&self) -> PathBuf {
        self.data_home.join(ENTRY)
    }

    fn icon(&self) -> PathBuf {
        self.data_home.join(ICON)
    }

    fn exec_line(&self) -> Option<String> {
        self.appimage
            .as_deref()
            .map(|p| format!("Exec={}", exec_quote(&p.display().to_string())))
    }

    pub fn status(&self) -> MenuStatus {
        let text = std::fs::read_to_string(self.entry()).ok();
        let current = match (&text, self.exec_line()) {
            (Some(text), Some(exec)) => text.lines().any(|l| l == exec),
            _ => false,
        };
        MenuStatus {
            available: self.appimage.is_some(),
            installed: text.is_some(),
            current,
            file: self.entry().display().to_string(),
        }
    }

    /// Trägt die Anwendung ein oder richtet einen Eintrag, der auf einen alten Ort zeigt.
    pub fn install(&self) -> io::Result<()> {
        let Some(exec) = self.exec_line() else {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "Einen Menüeintrag legt nur das AppImage an; das .deb bringt seinen mit.",
            ));
        };
        write(&self.icon(), ICON_BYTES)?;
        let text = format!(
            "[Desktop Entry]\nType=Application\nName=InfVR\n\
             Comment=Startet, überwacht und beendet lokale Inferenz-Engines\n\
             {exec}\nIcon={}\nTerminal=false\nCategories=Development;\n",
            self.icon().display()
        );
        write(&self.entry(), text.as_bytes())
    }

    /// Entfernt Eintrag und Symbol; leere Ordner, die dabei übrig bleiben, ebenfalls.
    pub fn remove(&self) -> io::Result<()> {
        for file in [self.entry(), self.icon()] {
            match std::fs::remove_file(&file) {
                Ok(()) => {}
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e),
            }
            // nur leere Ordner unterhalb des Datenverzeichnisses, nie dieses selbst
            let mut dir = file.parent();
            while let Some(d) = dir {
                if d == self.data_home || std::fs::remove_dir(d).is_err() {
                    break;
                }
                dir = d.parent();
            }
        }
        Ok(())
    }

    /// Aufrufe der Oberfläche; `None`, wenn die Methode nicht dem Menüeintrag gilt.
    pub fn rpc(&self, method: &str, params: &Value) -> Option<Result<Value, RemoteError>> {
        let result = match method {
            "app.menu.status" => Ok(()),
            "app.menu.set" => {
                let enabled = params.get("enabled").and_then(Value::as_bool);
                match enabled {
                    Some(true) if self.appimage.is_none() => Err(RemoteError::new(
                        ErrorKind::NotAllowed,
                        "Einen Menüeintrag legt nur das AppImage an; das .deb bringt seinen mit.",
                    )),
                    Some(true) => self.install().map_err(io_error),
                    Some(false) => self.remove().map_err(io_error),
                    None => Err(RemoteError::new(
                        ErrorKind::BadRequest,
                        "Parameter: enabled fehlt",
                    )),
                }
            }
            _ => return None,
        };
        Some(result.and_then(|()| {
            serde_json::to_value(self.status())
                .map_err(|e| RemoteError::new(ErrorKind::Io, e.to_string()))
        }))
    }
}

fn io_error(e: io::Error) -> RemoteError {
    RemoteError::new(ErrorKind::Io, format!("Menüeintrag: {e}"))
}

fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, bytes)
}

/// Schützt einen Pfad für den Schlüssel `Exec` eines Menüeintrags (Desktop Entry
/// Specification, „The Exec key“): in Anführungszeichen, mit Rückstrich vor `"`, `` ` ``,
/// `$` und `\`; ein Prozentzeichen wird verdoppelt.
fn exec_quote(path: &str) -> String {
    let mut out = String::with_capacity(path.len() + 2);
    out.push('"');
    for c in path.chars() {
        match c {
            '"' | '`' | '$' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            '%' => out.push_str("%%"),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}
