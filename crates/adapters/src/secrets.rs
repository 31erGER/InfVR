//! Ablage geheimer Werte (MDL-002): ausschließlich im Schlüsselbund des Betriebssystems.
//! Ist keiner verfügbar, wird nichts ersatzweise im Klartext gespeichert (AK4).
//!
//! Im Container gibt es keinen Schlüsselbund (DIST-014): Geheimnisse kommen von außen, als
//! Umgebungsvariable oder eingehängte Geheimnis-Datei, und werden nie gespeichert.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SecretError {
    #[error("kein Schlüsselbund verfügbar ({0}); der Wert wurde nicht gespeichert")]
    Unavailable(String),
    #[error("Schlüsselbund: {0}")]
    Other(String),
}

pub trait SecretStore: Send + Sync {
    fn get(&self, name: &str) -> Result<Option<String>, SecretError>;
    fn set(&self, name: &str, value: &str) -> Result<(), SecretError>;
    fn delete(&self, name: &str) -> Result<(), SecretError>;
    /// Bezeichnung für die Oberfläche.
    fn describe(&self) -> &'static str;
    /// Überdauern gesetzte Werte einen Neustart? Wo nicht, sagt die Oberfläche das bei der
    /// Eingabe (DIST-014/AK5).
    fn persistent(&self) -> bool {
        true
    }
    /// Kommt der Wert von außen (Umgebungsvariable, Geheimnis-Datei) statt aus der Ablage?
    fn external(&self, _name: &str) -> bool {
        false
    }
    /// Namen der von außen mitgegebenen Geheimnisse, soweit aufzählbar.
    fn external_names(&self) -> Vec<String> {
        Vec::new()
    }
}

/// Name des Dienstes im Schlüsselbund.
pub const SERVICE: &str = "infvr";

/// Schlüsselbund des Betriebssystems (unter Linux der Secret Service).
#[derive(Debug, Default, Clone, Copy)]
pub struct KeyringStore;

#[cfg(target_os = "linux")]
mod os {
    use super::{SERVICE, SecretError};

    fn map(e: keyring::Error) -> SecretError {
        match e {
            keyring::Error::PlatformFailure(_) | keyring::Error::NoStorageAccess(_) => {
                SecretError::Unavailable(e.to_string())
            }
            other => SecretError::Other(other.to_string()),
        }
    }

    pub fn get(name: &str) -> Result<Option<String>, SecretError> {
        let entry = keyring::Entry::new(SERVICE, name).map_err(map)?;
        match entry.get_password() {
            Ok(v) => Ok(Some(v)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(map(e)),
        }
    }

    pub fn set(name: &str, value: &str) -> Result<(), SecretError> {
        keyring::Entry::new(SERVICE, name)
            .and_then(|e| e.set_password(value))
            .map_err(map)
    }

    pub fn delete(name: &str) -> Result<(), SecretError> {
        match keyring::Entry::new(SERVICE, name).and_then(|e| e.delete_credential()) {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(map(e)),
        }
    }
}

#[cfg(not(target_os = "linux"))]
mod os {
    use super::SecretError;

    fn unavailable<T>() -> Result<T, SecretError> {
        Err(SecretError::Unavailable(
            "auf diesem Betriebssystem noch nicht angebunden".into(),
        ))
    }

    pub fn get(_: &str) -> Result<Option<String>, SecretError> {
        unavailable()
    }

    pub fn set(_: &str, _: &str) -> Result<(), SecretError> {
        unavailable()
    }

    pub fn delete(_: &str) -> Result<(), SecretError> {
        unavailable()
    }
}

impl SecretStore for KeyringStore {
    fn get(&self, name: &str) -> Result<Option<String>, SecretError> {
        os::get(name)
    }

    fn set(&self, name: &str, value: &str) -> Result<(), SecretError> {
        os::set(name, value)
    }

    fn delete(&self, name: &str) -> Result<(), SecretError> {
        os::delete(name)
    }

    fn describe(&self) -> &'static str {
        "Schlüsselbund des Betriebssystems"
    }
}

/// Nur im Speicher des Dienstes, für Entwicklung und Tests; nichts wird geschrieben.
#[derive(Debug, Default)]
pub struct MemoryStore(Mutex<BTreeMap<String, String>>);

impl SecretStore for MemoryStore {
    fn get(&self, name: &str) -> Result<Option<String>, SecretError> {
        Ok(self.0.lock().ok().and_then(|m| m.get(name).cloned()))
    }

    fn set(&self, name: &str, value: &str) -> Result<(), SecretError> {
        let mut map = self
            .0
            .lock()
            .map_err(|e| SecretError::Other(e.to_string()))?;
        map.insert(name.into(), value.into());
        Ok(())
    }

    fn delete(&self, name: &str) -> Result<(), SecretError> {
        if let Ok(mut map) = self.0.lock() {
            map.remove(name);
        }
        Ok(())
    }

    fn describe(&self) -> &'static str {
        "nur im Speicher (Entwicklung)"
    }

    fn persistent(&self) -> bool {
        false
    }
}

/// Üblicher Ort eingehängter Geheimnis-Dateien in Containern.
pub const SECRETS_DIR: &str = "/run/secrets";

/// Liest eine Variable der Umgebung; austauschbar für Tests.
pub type EnvLookup = Box<dyn Fn(&str) -> Option<String> + Send + Sync>;

/// Geheimnisse im Container (DIST-014): von außen als Umgebungsvariable `NAME` oder als
/// Datei `<verzeichnis>/<name>`; in der Oberfläche eingegebene Werte bleiben im Speicher
/// des Dienstes und gehen mit ihm verloren. Geschrieben wird nichts.
pub struct EnvironmentStore {
    entered: Mutex<BTreeMap<String, String>>,
    env: EnvLookup,
    dir: PathBuf,
}

impl std::fmt::Debug for EnvironmentStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // ohne Werte
        f.debug_struct("EnvironmentStore")
            .field("dir", &self.dir)
            .finish_non_exhaustive()
    }
}

impl EnvironmentStore {
    /// Umgebung des Dienstes und `/run/secrets` (verlegbar mit `INFVR_SECRETS_DIR`).
    pub fn system() -> Self {
        let dir = std::env::var_os("INFVR_SECRETS_DIR")
            .filter(|d| !d.is_empty())
            .map_or_else(|| SECRETS_DIR.into(), PathBuf::from);
        Self::new(Box::new(|k| std::env::var(k).ok()), dir)
    }

    pub fn new(env: EnvLookup, dir: PathBuf) -> Self {
        EnvironmentStore {
            entered: Mutex::new(BTreeMap::new()),
            env,
            dir,
        }
    }

    /// Name der Umgebungsvariable zu einem Geheimnis: `hf_token` → `HF_TOKEN`.
    pub fn variable(name: &str) -> String {
        name.to_ascii_uppercase().replace('-', "_")
    }

    fn outside(&self, name: &str) -> Option<String> {
        let variable = Self::variable(name);
        (self.env)(&variable)
            .or_else(|| std::fs::read_to_string(self.dir.join(name)).ok())
            .or_else(|| std::fs::read_to_string(self.dir.join(&variable)).ok())
            .map(|v| v.trim_end().to_string())
            .filter(|v| !v.is_empty())
    }
}

impl SecretStore for EnvironmentStore {
    fn get(&self, name: &str) -> Result<Option<String>, SecretError> {
        let entered = self.entered.lock().ok().and_then(|m| m.get(name).cloned());
        Ok(entered.or_else(|| self.outside(name)))
    }

    fn set(&self, name: &str, value: &str) -> Result<(), SecretError> {
        let mut map = self
            .entered
            .lock()
            .map_err(|e| SecretError::Other(e.to_string()))?;
        map.insert(name.into(), value.into());
        Ok(())
    }

    fn delete(&self, name: &str) -> Result<(), SecretError> {
        if let Ok(mut map) = self.entered.lock() {
            map.remove(name);
        }
        Ok(())
    }

    fn describe(&self) -> &'static str {
        "kein Schlüsselbund im Container: Geheimnisse von außen (Umgebungsvariable oder Geheimnis-Datei)"
    }

    fn persistent(&self) -> bool {
        false
    }

    fn external(&self, name: &str) -> bool {
        let entered = self.entered.lock().is_ok_and(|m| m.contains_key(name));
        !entered && self.outside(name).is_some()
    }

    /// Dateien im Geheimnis-Verzeichnis; Umgebungsvariablen sind nicht aufzählbar, ohne
    /// fremde Variablen als Geheimnisse auszugeben.
    fn external_names(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().is_file())
            .map(|e| e.file_name().to_string_lossy().to_ascii_lowercase())
            .collect();
        names.sort();
        names.dedup();
        names
    }
}

/// Simuliert einen fehlenden Schlüsselbund (MDL-002/AK4).
#[derive(Debug, Default, Clone, Copy)]
pub struct UnavailableStore;

impl SecretStore for UnavailableStore {
    fn get(&self, _: &str) -> Result<Option<String>, SecretError> {
        Err(SecretError::Unavailable("nicht eingerichtet".into()))
    }

    fn set(&self, _: &str, _: &str) -> Result<(), SecretError> {
        Err(SecretError::Unavailable("nicht eingerichtet".into()))
    }

    fn delete(&self, _: &str) -> Result<(), SecretError> {
        Err(SecretError::Unavailable("nicht eingerichtet".into()))
    }

    fn describe(&self) -> &'static str {
        "kein Schlüsselbund"
    }
}

/// Ablage nach Name: `keyring` (Standard), `environment` (Container), `memory`,
/// `unavailable`.
pub fn store_by_name(name: &str) -> Option<Box<dyn SecretStore>> {
    match name {
        "keyring" => Some(Box::new(KeyringStore)),
        "environment" => Some(Box::new(EnvironmentStore::system())),
        "memory" => Some(Box::new(MemoryStore::default())),
        "unavailable" => Some(Box::new(UnavailableStore)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn store(root: &std::path::Path, vars: &[(&str, &str)]) -> EnvironmentStore {
        let vars: BTreeMap<String, String> = vars
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        EnvironmentStore::new(Box::new(move |k| vars.get(k).cloned()), root.to_path_buf())
    }

    /// DIST-014/AK3: Geheimnisse kommen aus einer Umgebungsvariable oder einer eingehängten
    /// Geheimnis-Datei. AK5: Eingegebene Werte gelten nur im Speicher; geschrieben wird
    /// nichts.
    #[test]
    fn dist_014_ak3_ak5_umgebung_datei_und_eingabe() {
        let root = std::env::temp_dir().join(format!("infvr-envstore-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("api_key"), "aus-datei\n").unwrap();
        let s = store(&root, &[("HF_TOKEN", "aus-umgebung")]);

        assert_eq!(s.get("hf_token").unwrap().as_deref(), Some("aus-umgebung"));
        assert_eq!(s.get("api_key").unwrap().as_deref(), Some("aus-datei"));
        assert_eq!(s.get("fehlt").unwrap(), None);
        assert!(s.external("hf_token") && s.external("api_key"));
        assert!(!s.external("fehlt"));
        assert_eq!(s.external_names(), vec!["api_key"]);
        assert!(!s.persistent());

        // Eingabe in der Oberfläche: geht vor, bleibt im Speicher, hinterlässt keine Datei.
        s.set("hf_token", "eingegeben").unwrap();
        s.set("neu", "wert").unwrap();
        assert_eq!(s.get("hf_token").unwrap().as_deref(), Some("eingegeben"));
        assert!(!s.external("hf_token"));
        let files: Vec<_> = std::fs::read_dir(&root).unwrap().flatten().collect();
        assert_eq!(files.len(), 1, "die Ablage hat etwas geschrieben");
        // Ein neuer Dienst (Neustart des Containers) kennt die Eingaben nicht mehr.
        let after = store(&root, &[("HF_TOKEN", "aus-umgebung")]);
        assert_eq!(after.get("neu").unwrap(), None);
        assert_eq!(
            after.get("hf_token").unwrap().as_deref(),
            Some("aus-umgebung")
        );
        // Löschen entfernt die Eingabe; der Wert von außen gilt wieder.
        s.delete("hf_token").unwrap();
        assert_eq!(s.get("hf_token").unwrap().as_deref(), Some("aus-umgebung"));
        assert!(!format!("{s:?}").contains("wert"));
        let _ = std::fs::remove_dir_all(&root);
    }
}
