//! Presets als eigene, menschenlesbare TOML-Dateien im Konfigurationsverzeichnis
//! (CMD-005). Jede Datei heißt `<kennung>.toml`; außerhalb des Produkts angelegte oder
//! geänderte Dateien werden beim nächsten Laden übernommen.

use std::io;
use std::path::{Path, PathBuf};

use infvr_core::preset::ServerPreset;
use uuid::Uuid;

use crate::files::{now_rfc3339, write_atomic};

#[derive(Debug, Clone, Default)]
pub struct PresetListing {
    pub presets: Vec<ServerPreset>,
    /// unlesbare Dateien mit Ursache (RES-005/AK2)
    pub errors: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct PresetStore {
    dir: PathBuf,
    /// vom Benutzer gewählt: Fehlt der Ordner, ist er nicht erreichbar (CMD-005/AK6)
    chosen: bool,
}

impl PresetStore {
    pub fn new(dir: PathBuf) -> Self {
        PresetStore { dir, chosen: false }
    }

    /// Ablage in einem vom Benutzer gewählten Ordner. Fehlt er, etwa weil ein Datenträger
    /// nicht eingehängt ist, wird das gemeldet und nichts angelegt (CMD-005/AK6).
    pub fn chosen(dir: PathBuf) -> Self {
        PresetStore { dir, chosen: true }
    }

    fn unreachable(&self) -> Option<String> {
        (self.chosen && !self.dir.is_dir()).then(|| {
            format!(
                "Der Ordner der Templates {} ist nicht erreichbar; ist der Datenträger eingehängt? Ein anderer Ordner steht unter „Einstellungen“.",
                self.dir.display()
            )
        })
    }

    /// Kopiert alle Presets nach `to` (CMD-005/AK5) und nennt die Dateien, die danach am
    /// alten Ort überflüssig sind. Bei einem Konflikt geschieht nichts.
    pub fn copy_to(&self, to: &Path) -> Result<Vec<PathBuf>, String> {
        let shown = to.display();
        std::fs::create_dir_all(to)
            .map_err(|e| format!("{shown} lässt sich nicht anlegen: {e}"))?;
        if !crate::files::writable(to) {
            return Err(format!("In {shown} darf InfVR nicht schreiben"));
        }
        let same = |a: &Path, b: &Path| matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b);
        if same(&self.dir, to) {
            return Ok(Vec::new());
        }
        let there = PresetStore::new(to.to_path_buf()).list().presets;
        let (mut obsolete, mut copies, mut conflicts) = (Vec::new(), Vec::new(), Vec::new());
        for file in self.files() {
            let text =
                std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            let dest = to.join(file.file_name().unwrap_or_default());
            let preset = ServerPreset::from_toml(&text).ok();
            let twin = preset
                .as_ref()
                .and_then(|p| there.iter().find(|t| t.id == p.id));
            let conflict = match (&preset, twin) {
                (Some(p), Some(t)) => t.differs_from(p),
                _ => dest.exists() && std::fs::read_to_string(&dest).ok().as_ref() != Some(&text),
            };
            if conflict {
                conflicts.push(preset.map_or_else(|| dest.display().to_string(), |p| p.name));
            } else if twin.is_none() && !dest.exists() {
                copies.push((dest, text));
            }
            obsolete.push(file);
        }
        if !conflicts.is_empty() {
            return Err(format!(
                "In {shown} liegen schon andere Fassungen von: {}. Nichts wurde verschoben.",
                conflicts.join(", ")
            ));
        }
        for (i, (dest, text)) in copies.iter().enumerate() {
            if let Err(e) = write_atomic(dest, text.as_bytes()) {
                for (done, _) in copies.iter().take(i) {
                    let _ = std::fs::remove_file(done);
                }
                return Err(format!("{}: {e}", dest.display()));
            }
        }
        Ok(obsolete)
    }

    fn files(&self) -> Vec<PathBuf> {
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        let mut files: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.extension().is_some_and(|e| e == "toml")
                    && !p
                        .file_name()
                        .is_some_and(|n| n.to_string_lossy().starts_with('.'))
            })
            .collect();
        files.sort();
        files
    }

    /// Liest alle Presets neu von der Platte, nach Namen sortiert.
    pub fn list(&self) -> PresetListing {
        let mut listing = PresetListing::default();
        listing.errors.extend(self.unreachable());
        for path in self.files() {
            match std::fs::read_to_string(&path)
                .map_err(|e| e.to_string())
                .and_then(|t| ServerPreset::from_toml(&t).map_err(|e| e.to_string()))
            {
                Ok(p) => listing.presets.push(p),
                Err(e) => listing.errors.push(format!("{}: {e}", path.display())),
            }
        }
        listing
            .presets
            .sort_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
        listing
    }

    fn path_of(&self, id: Uuid) -> PathBuf {
        // Eine außerhalb angelegte Datei mit anderem Namen behält ihren Ort.
        self.files()
            .into_iter()
            .find(|p| {
                std::fs::read_to_string(p)
                    .ok()
                    .and_then(|t| ServerPreset::from_toml(&t).ok())
                    .is_some_and(|x| x.id == id)
            })
            .unwrap_or_else(|| self.dir.join(format!("{id}.toml")))
    }

    /// Speichert das Preset. Unterscheidet es sich nicht vom gespeicherten Stand, wird
    /// nichts geschrieben (CMD-005/AK2); sonst erhält es den aktuellen Zeitstempel.
    /// Rückgabe: ob geschrieben wurde.
    pub fn save(&self, preset: &ServerPreset) -> io::Result<bool> {
        if let Some(e) = self.unreachable() {
            return Err(io::Error::new(io::ErrorKind::NotFound, e));
        }
        let path = self.path_of(preset.id);
        let existing = std::fs::read_to_string(&path)
            .ok()
            .and_then(|t| ServerPreset::from_toml(&t).ok());
        if existing.as_ref().is_some_and(|e| !e.differs_from(preset)) {
            return Ok(false);
        }
        let mut stamped = preset.clone();
        stamped.updated_at = now_rfc3339();
        let text = stamped.to_toml().map_err(io::Error::other)?;
        write_atomic(&path, text.as_bytes())?;
        Ok(true)
    }

    pub fn delete(&self, id: Uuid) -> io::Result<bool> {
        let path = self.path_of(id);
        match std::fs::remove_file(path) {
            Ok(()) => Ok(true),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(e),
        }
    }
}
