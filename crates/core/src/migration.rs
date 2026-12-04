//! Presets gegen das aktuelle Schema prüfen und Abweichungen auf Entscheidung des Benutzers
//! auflösen (FLAG-009, ENG-007/AK6).
//!
//! Die Prüfung verändert nichts. Erst [`resolve`] ändert die Einstellungen, und zwar nur
//! für den einen Parameter, über den der Benutzer entschieden hat.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::cmdline::{BuildError, check_value};
use crate::schema::ParamSchema;
use crate::secrets::secret_ref;
use crate::settings::{LaunchSettings, ParamPath};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[derive(ts_rs::TS)]
#[ts(export)]
pub enum DeviationKind {
    /// Parameter gibt es im Schema nicht mehr.
    Removed,
    /// Der alte Name ist jetzt ein Alias eines anderen Parameters.
    Renamed {
        #[ts(as = "String")]
        to: ParamPath,
    },
    /// Typ geändert oder Wert passt nicht mehr (z. B. Auswahl ohne diesen Wert).
    InvalidValue { reason: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct Deviation {
    #[ts(as = "String")]
    pub path: ParamPath,
    pub kind: DeviationKind,
}

/// Entscheidung des Benutzers für eine Abweichung (FLAG-009/AK2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
#[derive(ts_rs::TS)]
#[ts(export)]
pub enum Resolution {
    Remove,
    MoveToRaw,
    Rename {
        #[ts(as = "String")]
        to: ParamPath,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ResolveError {
    #[error("{0} ist nicht gesetzt")]
    NotSet(ParamPath),
    #[error(
        "{0} liegt in einem Abschnitt der Konfigurationsdatei und lässt sich nicht als Freitext-Argument übernehmen"
    )]
    NotACommandLineFlag(ParamPath),
}

/// Liefert alle gesetzten Parameter, die zum Schema nicht (mehr) passen (FLAG-009/AK1).
pub fn check_settings(settings: &LaunchSettings, schema: &ParamSchema) -> Vec<Deviation> {
    let mut out = Vec::new();
    for (path, value) in &settings.values {
        let section = schema.section(&path.section);
        let shape_ok = section.is_some_and(|s| {
            s.repeatable == path.instance.is_some()
                && !(path.section.is_empty() && path.instance.is_some())
        });
        let def = section
            .filter(|_| shape_ok)
            .and_then(|s| s.params.iter().find(|p| p.name == path.name));
        let kind = match def {
            // Ein Verweis auf einen geheimen Wert wird erst beim Start aufgelöst und geprüft.
            Some(_) if secret_ref(value).is_some() => continue,
            Some(def) => match check_value(path, def, value) {
                Ok(()) => continue,
                Err(BuildError::InvalidValue { reason, .. }) => {
                    DeviationKind::InvalidValue { reason }
                }
                Err(other) => DeviationKind::InvalidValue {
                    reason: other.to_string(),
                },
            },
            None => match section.filter(|_| shape_ok).and_then(|s| {
                s.params
                    .iter()
                    .find(|p| p.spellings().any(|n| n == path.name))
            }) {
                Some(renamed) => DeviationKind::Renamed {
                    to: ParamPath {
                        name: renamed.name.clone(),
                        ..path.clone()
                    },
                },
                None => DeviationKind::Removed,
            },
        };
        out.push(Deviation {
            path: path.clone(),
            kind,
        });
    }
    out
}

/// Kommandozeilen-Form eines Werts ohne Kenntnis des Typs (für „In Freitext-Argumente
/// verschieben"). Wahrheitswerte folgen der üblichen `--flag`/`--no-flag`-Form.
fn raw_tokens(name: &str, value: &Value) -> Vec<String> {
    match value {
        Value::Bool(true) => vec![name.to_string()],
        Value::Bool(false) => vec![format!("--no-{}", name.trim_start_matches('-'))],
        Value::Array(items) => std::iter::once(name.to_string())
            .chain(items.iter().map(|i| match i {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            }))
            .collect(),
        Value::String(s) => vec![format!("{name}={s}")],
        other => vec![format!("{name}={other}")],
    }
}

/// Wendet die Entscheidung für einen Parameter an (FLAG-009/AK2).
pub fn resolve(
    settings: &mut LaunchSettings,
    path: &ParamPath,
    resolution: Resolution,
) -> Result<(), ResolveError> {
    let value = settings
        .get(path)
        .cloned()
        .ok_or_else(|| ResolveError::NotSet(path.clone()))?;
    match resolution {
        Resolution::Remove => settings.reset(path),
        Resolution::MoveToRaw => {
            if !path.section.is_empty() || !path.name.starts_with('-') {
                return Err(ResolveError::NotACommandLineFlag(path.clone()));
            }
            settings.reset(path);
            settings.raw_extra.extend(raw_tokens(&path.name, &value));
        }
        Resolution::Rename { to } => {
            settings.reset(path);
            settings.set(to, value);
        }
    }
    Ok(())
}
