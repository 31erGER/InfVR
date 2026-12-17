//! Register der Engine-Installationen (ENG-005, ENG-006) als lesbare TOML-Datei.

use std::io;
use std::path::{Path, PathBuf};

use infvr_core::engine::{EngineInstallation, InstallOrigin};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::engines::{DetectError, EngineAdapter};
use crate::files::write_atomic;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("{path}: {source}")]
    Io {
        path: String,
        #[source]
        source: io::Error,
    },
    #[error("{path} ist ungültig: {cause}")]
    Invalid { path: String, cause: String },
}

#[derive(Debug, thiserror::Error)]
pub enum RegisterError {
    #[error("Erkennung gescheitert: {0}")]
    Detect(#[from] DetectError),
    #[error("{0}")]
    Store(#[from] StoreError),
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(default, rename = "installation")]
    installations: Vec<EngineInstallation>,
}

#[derive(Debug, Clone)]
pub struct InstallationStore {
    path: PathBuf,
}

impl InstallationStore {
    pub fn new(path: PathBuf) -> Self {
        InstallationStore { path }
    }

    fn load(&self) -> Result<File, StoreError> {
        let text = match std::fs::read_to_string(&self.path) {
            Ok(t) => t,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(File::default()),
            Err(source) => {
                return Err(StoreError::Io {
                    path: self.path.display().to_string(),
                    source,
                });
            }
        };
        toml::from_str(&text).map_err(|e| StoreError::Invalid {
            path: self.path.display().to_string(),
            cause: e.to_string(),
        })
    }

    fn save(&self, file: &File) -> Result<(), StoreError> {
        let text = toml::to_string(file).map_err(|e| StoreError::Invalid {
            path: self.path.display().to_string(),
            cause: e.to_string(),
        })?;
        write_atomic(&self.path, text.as_bytes()).map_err(|source| StoreError::Io {
            path: self.path.display().to_string(),
            source,
        })
    }

    pub fn list(&self) -> Result<Vec<EngineInstallation>, StoreError> {
        Ok(self.load()?.installations)
    }

    pub fn get(&self, id: Uuid) -> Result<Option<EngineInstallation>, StoreError> {
        Ok(self.list()?.into_iter().find(|i| i.id == id))
    }

    /// Prüft das Programm mit dem Adapter und speichert die Installation nur bei Erfolg
    /// (ENG-006/AK1, AK2).
    pub fn register(
        &self,
        adapter: &dyn EngineAdapter,
        program: &Path,
        name: &str,
    ) -> Result<EngineInstallation, RegisterError> {
        let detection = adapter.detect(program)?;
        let mut inst = EngineInstallation {
            id: Uuid::new_v4(),
            name: name.to_string(),
            kind: adapter.profile().kind,
            program: program.display().to_string(),
            detected_version: detection.version,
            fingerprint: String::new(),
            default_env: Default::default(),
            origin: InstallOrigin::External,
            runtime: Default::default(),
            container: None,
        };
        inst.fingerprint = adapter.fingerprint(&inst);
        self.add(&mut inst)?;
        Ok(inst)
    }

    /// Trägt eine fertig erkannte Installation ein, etwa ein Image (ENG-025/AK1). Ist ihr
    /// Name schon vergeben, bekommt sie eine Nummer dazu (ENG-006/AK5).
    pub fn add(&self, inst: &mut EngineInstallation) -> Result<(), StoreError> {
        let mut file = self.load()?;
        let taken = |name: &str| file.installations.iter().any(|i| i.name == name);
        if taken(&inst.name) {
            let base = inst.name.clone();
            inst.name = (2u32..)
                .map(|n| format!("{base} {n}"))
                .find(|name| !taken(name))
                .unwrap_or(base);
        }
        file.installations.push(inst.clone());
        self.save(&file)
    }

    /// Ändert Bezeichnung, Umgebung o. Ä. einer bestehenden Installation.
    pub fn update(&self, inst: &EngineInstallation) -> Result<bool, StoreError> {
        let mut file = self.load()?;
        let Some(slot) = file.installations.iter_mut().find(|i| i.id == inst.id) else {
            return Ok(false);
        };
        *slot = inst.clone();
        self.save(&file)?;
        Ok(true)
    }

    pub fn remove(&self, id: Uuid) -> Result<bool, StoreError> {
        let mut file = self.load()?;
        let before = file.installations.len();
        file.installations.retain(|i| i.id != id);
        if file.installations.len() == before {
            return Ok(false);
        }
        self.save(&file)?;
        Ok(true)
    }
}
