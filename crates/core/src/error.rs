//! Typisierte Fehler mit Quelle und Ursache für die Oberfläche (RES-005).

use serde::{Deserialize, Serialize};

use crate::cmdline::{BuildError, CommandParseError};
use crate::overlay::OverlayError;
use crate::preset::PresetFileError;
use crate::schema::SchemaError;
use crate::state::TransitionError;

/// Äußere Eingaben nach RES-005/AK1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InputSource {
    CommandLine,
    SchemaResult,
    GpuValues,
    TerminalOutput,
    PresetFile,
    OverlayFile,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum InfvrError {
    #[error("Befehlszeile: {0}")]
    CommandLine(#[from] CommandParseError),
    #[error("Befehl: {0}")]
    Build(#[from] BuildError),
    #[error("Schema der Engine: {0}")]
    Schema(#[from] SchemaError),
    #[error("Template: {0}")]
    PresetFile(#[from] PresetFileError),
    #[error("Zuordnungsdatei: {0}")]
    Overlay(#[from] OverlayError),
    #[error("Zustand: {0}")]
    Transition(#[from] TransitionError),
}

impl InfvrError {
    /// Quelle der fehlerhaften Eingabe, falls der Fehler aus einer äußeren Eingabe stammt.
    pub fn input_source(&self) -> Option<InputSource> {
        match self {
            InfvrError::CommandLine(_) => Some(InputSource::CommandLine),
            InfvrError::Schema(_) => Some(InputSource::SchemaResult),
            InfvrError::PresetFile(_) => Some(InputSource::PresetFile),
            InfvrError::Overlay(_) => Some(InputSource::OverlayFile),
            InfvrError::Build(_) | InfvrError::Transition(_) => None,
        }
    }
}
