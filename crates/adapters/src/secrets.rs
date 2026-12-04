//! Ablage geheimer Werte (MDL-002): ausschließlich im Schlüsselbund des Betriebssystems.
//! Ist keiner verfügbar, wird nichts ersatzweise im Klartext gespeichert (AK4).

use std::collections::BTreeMap;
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
}

/// Name des Dienstes im Schlüsselbund.
pub const SERVICE: &str = "vllm-deck";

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

/// Ablage nach Name: `keyring` (Standard), `memory`, `unavailable`.
pub fn store_by_name(name: &str) -> Option<Box<dyn SecretStore>> {
    match name {
        "keyring" => Some(Box::new(KeyringStore)),
        "memory" => Some(Box::new(MemoryStore::default())),
        "unavailable" => Some(Box::new(UnavailableStore)),
        _ => None,
    }
}
