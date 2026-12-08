//! Presets als eigene, menschenlesbare TOML-Dateien im Konfigurationsverzeichnis
//! (CMD-005). Jede Datei heißt `<kennung>.toml`; außerhalb des Produkts angelegte oder
//! geänderte Dateien werden beim nächsten Laden übernommen.

use std::io;
use std::path::PathBuf;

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
}

impl PresetStore {
    pub fn new(dir: PathBuf) -> Self {
        PresetStore { dir }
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
