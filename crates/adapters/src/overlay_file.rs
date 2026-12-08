//! Zuordnungsdatei laden (FLAG-012/AK4, AK5).
//!
//! Die Datei wird bei jedem Laden neu gelesen und ist damit ohne Neubau des Produkts
//! änderbar. Fehlt sie, gibt es keine Zuordnung; ist sie fehlerhaft, meldet der Aufrufer
//! das und gruppiert ohne sie – bedienbar bleibt jedes Flag.

use std::io;
use std::path::Path;

use infvr_core::overlay::{Grouping, Overlay, OverlayError, group};
use infvr_core::schema::ParamSchema;

#[derive(Debug, thiserror::Error)]
pub enum OverlayLoadError {
    #[error("Zuordnungsdatei {path} nicht lesbar: {source}")]
    Io {
        path: String,
        #[source]
        source: io::Error,
    },
    #[error("{path}: {source}")]
    Invalid {
        path: String,
        #[source]
        source: OverlayError,
    },
}

/// Lädt die Datei; `Ok(None)`, wenn sie nicht existiert.
pub fn load_overlay(path: &Path) -> Result<Option<Overlay>, OverlayLoadError> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(source) => {
            return Err(OverlayLoadError::Io {
                path: path.display().to_string(),
                source,
            });
        }
    };
    Overlay::from_toml(&text)
        .map(Some)
        .map_err(|source| OverlayLoadError::Invalid {
            path: path.display().to_string(),
            source,
        })
}

/// Gruppiert das Schema mit der Datei; Ladefehler erscheinen als Hinweis.
pub fn group_with_file(schema: &ParamSchema, path: &Path) -> Grouping {
    match load_overlay(path) {
        Ok(overlay) => group(schema, overlay.as_ref()),
        Err(e) => {
            let mut grouping = group(schema, None);
            grouping.warnings.insert(0, e.to_string());
            grouping
        }
    }
}
