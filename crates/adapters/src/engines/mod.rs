//! Adapter-Schnittstelle (ENG-004): Engine-spezifisches Wissen und Ein-/Ausgabe je Engine.
//!
//! Das Profil beschreibt als Daten, wie gestartet wird; die Methoden übernehmen das, was
//! Prozesse braucht: Erkennung, Fingerabdruck, Schema-Ermittlung.

mod mock;
mod radiance;
mod vllm;

use std::path::{Path, PathBuf};

use infvr_core::catalog::{ModelFormat, ModelLocation};
use infvr_core::engine::{AdapterProfile, EngineInstallation};
use infvr_core::schema::ParamSchema;
use infvr_core::settings::LaunchSettings;
use infvr_core::vram::VramInputs;

pub use mock::{MockAdapter, MockConfigAdapter};
pub use radiance::{RadianceAdapter, parse_radiance_help};
pub use vllm::{VllmAdapter, interpreter_of};

use crate::run::RunError;

/// Ergebnis der Erkennung einer Installation (ENG-006/AK1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Detection {
    pub version: String,
}

#[derive(Debug, thiserror::Error)]
pub enum DetectError {
    #[error("{0}")]
    Run(#[from] RunError),
    #[error("{program}: {cause}")]
    NotThisEngine { program: String, cause: String },
    #[error("Version {found} wird nicht unterstützt, mindestens {minimum} ist nötig")]
    Unsupported { found: String, minimum: String },
}

/// Beide Wege der Schema-Ermittlung sind gescheitert (ENG-003/AK6).
#[derive(Debug, thiserror::Error)]
#[error("Schema nicht ermittelbar – {}", describe(.primary, .fallback))]
pub struct SchemaReadError {
    pub primary: String,
    pub fallback: Option<String>,
}

fn describe(primary: &str, fallback: &Option<String>) -> String {
    match fallback {
        Some(f) => format!("Hauptweg: {primary}; Hilfeausgabe: {f}"),
        None => format!("Hilfeausgabe: {primary}"),
    }
}

pub trait EngineAdapter: Send + Sync {
    fn profile(&self) -> AdapterProfile;
    /// Prüft ein angegebenes Programm und ermittelt die Version.
    fn detect(&self, program: &Path) -> Result<Detection, DetectError>;
    /// Billiger Fingerabdruck des installierten Stands, ohne Engine-Prozess (ENG-007/AK2).
    fn fingerprint(&self, install: &EngineInstallation) -> String;
    /// Schema über den Hauptweg, ersatzweise über die Hilfeausgabe (ENG-003).
    fn read_schema(&self, install: &EngineInstallation) -> Result<ParamSchema, SchemaReadError>;
    /// Zuordnungsdatei mit Kategorien (FLAG-012), als mitgelieferte Vorlage.
    fn default_overlay(&self) -> Option<&'static str> {
        None
    }
    /// Nutzt die Engine Modelle aus dem Hugging-Face-Cache (MDL-001/AK5)?
    fn uses_hf_cache(&self) -> bool {
        false
    }
    /// Mitgeliefertes Rezept (Voraussetzungen, später Bezug) als Vorlage (ENG-015/AK5).
    fn default_recipe(&self) -> Option<&'static str> {
        None
    }
    /// Modellformate, die die Engine laden kann (MDL-006/AK2, MDL-008/AK1); ein Format
    /// wird erst gemeldet, wenn es an Dokumentation oder Installation belegt ist.
    /// Einstellungen der Engine für „Nur ein Modell gleichzeitig“ (GW-013/AK2, AK3); leer,
    /// wo die Engine keine mehreren Modelle selbst verwaltet.
    fn single_model_values(
        &self,
        _settings: &infvr_core::settings::LaunchSettings,
    ) -> std::collections::BTreeMap<infvr_core::settings::ParamPath, serde_json::Value> {
        std::collections::BTreeMap::new()
    }

    fn model_formats(&self) -> Vec<ModelFormat> {
        Vec::new()
    }
    /// Vom Adapter beigesteuerte Modellorte, z. B. ein eigener Cache der Engine (MDL-005).
    fn model_sources(&self, _env: &dyn Fn(&str) -> Option<String>) -> Vec<PathBuf> {
        Vec::new()
    }
    /// Was an die Engine als Modell übergeben wird (MDL-005/AK3): Pfad bzw. Bezeichner.
    fn model_argument(&self, location: &ModelLocation) -> String {
        location.text().to_string()
    }
    /// Eingaben der VRAM-Schätzung aus den Einstellungen (RES-004). Engine-gebunden, weil
    /// die Bedeutung der Flags bekannt sein muss; ohne Berechnung oder bei fehlenden Flags
    /// eine Begründung (AK5).
    fn vram_inputs(
        &self,
        _schema: &ParamSchema,
        _settings: &LaunchSettings,
    ) -> Result<VramInputs, String> {
        Err(format!(
            "Für {} gibt es keine Berechnung des GPU-Speicherbedarfs",
            self.profile().title
        ))
    }
}

/// Alle mitgelieferten Adapter.
pub fn all() -> Vec<Box<dyn EngineAdapter>> {
    vec![
        Box::new(VllmAdapter),
        Box::new(RadianceAdapter),
        Box::new(MockAdapter),
        Box::new(MockConfigAdapter),
    ]
}

/// Adapter zu einer Kennung.
pub fn by_kind(kind: &str) -> Option<Box<dyn EngineAdapter>> {
    all().into_iter().find(|a| a.profile().kind == kind)
}
