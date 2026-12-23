//! Adapter-Schnittstelle (ENG-004): Engine-spezifisches Wissen und Ein-/Ausgabe je Engine.
//!
//! Das Profil beschreibt als Daten, wie gestartet wird; die Methoden übernehmen das, was
//! Prozesse braucht: Erkennung, Fingerabdruck, Schema-Ermittlung.

mod llamacpp;
mod mock;
mod paiton;
mod radiance;
mod vllm;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use infvr_core::catalog::{ModelFormat, ModelLocation};
use infvr_core::engine::{AdapterProfile, EngineInstallation};
use infvr_core::schema::ParamSchema;
use infvr_core::settings::LaunchSettings;
use infvr_core::vram::VramInputs;

pub use llamacpp::{LlamaCppAdapter, parse_llama_help};
pub use mock::{MockAdapter, MockConfigAdapter};
pub use paiton::PaitonAdapter;
pub use radiance::{RadianceAdapter, parse_radiance_help};
pub use vllm::{VllmAdapter, interpreter_of};

use crate::run::RunError;
use crate::runner::{InImage, Local, Runner};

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

/// Zähler der Engine, aus dem der Durchsatz entsteht (UI-008/AK4): Adresse am Server und
/// Name im Textformat von Prometheus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThroughputMetric {
    /// Pfad am Server, etwa `/metrics`
    pub path: &'static str,
    /// Zähler der erzeugten Tokens, wie er in der Ausgabe steht
    pub counter: &'static str,
}

/// Kennzahlen der KV-Cache-Höchstbelegung einer Engine (UI-013/AK7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KvCacheMetric {
    /// Pfad am Server, etwa `/metrics`
    pub path: &'static str,
    /// Kennzahl der Höchstbelegung in Bytes, wie sie in der Ausgabe steht
    pub bytes: &'static str,
    /// Kennzahl der Tokenzahl bei Höchstbelegung
    pub tokens: &'static str,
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
    /// Prüft die Engine und ermittelt die Version; `run` führt die Aufrufe lokal oder im
    /// kurzlebigen Container aus (ENG-027/AK4).
    fn detect_in(&self, run: &dyn Runner) -> Result<Detection, DetectError>;
    /// Prüft ein angegebenes Programm und ermittelt die Version.
    fn detect(&self, program: &Path) -> Result<Detection, DetectError> {
        self.detect_in(&Local(program))
    }
    /// Billiger Fingerabdruck des installierten Stands, ohne Engine-Prozess (ENG-007/AK2).
    fn fingerprint(&self, install: &EngineInstallation) -> String;
    /// Schema über den Hauptweg, ersatzweise über die Hilfeausgabe (ENG-003), ausgeführt von
    /// `run` (ENG-027/AK4).
    fn read_schema_in(
        &self,
        run: &dyn Runner,
        env: &BTreeMap<String, String>,
    ) -> Result<ParamSchema, SchemaReadError>;
    /// Schema einer lokalen Installation.
    fn read_schema(&self, install: &EngineInstallation) -> Result<ParamSchema, SchemaReadError> {
        self.read_schema_in(&Local(Path::new(&install.program)), &install.default_env)
    }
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
    /// Zähler der erzeugten Tokens (UI-008/AK4); erst gemeldet, wenn an Dokumentation oder
    /// Installation belegt. Ohne Angabe zeigt die Oberfläche „nicht verfügbar“.
    fn throughput_metric(&self) -> Option<ThroughputMetric> {
        None
    }
    /// Endpunkt, unter dem die Engine die tatsächlich verwendete Kontextlänge
    /// meldet (UI-008/AK6), etwa `/slots` mit `n_ctx` je Slot. Erst gemeldet,
    /// wenn an Dokumentation oder Installation belegt. Ohne Angabe zeigt die
    /// Oberfläche „nicht verfügbar“, statt die Preset-Angabe zu wiederholen.
    fn context_path(&self) -> Option<&'static str> {
        None
    }
    /// Endpunkt, unter dem die Engine die verwendete Kontextlänge je Modell
    /// meldet (UI-008/AK6), etwa `/v1/models` mit `max_model_len` je Eintrag.
    /// Wird nur gefragt, wenn die Engine keinen Slot-Endpunkt nennt (`context_path`).
    fn context_models_path(&self) -> Option<&'static str> {
        None
    }
    /// Kennzahlen der Höchstbelegung des KV-Caches (UI-013/AK7), gelesen im
    /// Textformat von Prometheus; erst gemeldet, wenn an der Installation belegt.
    fn kv_cache_metric(&self) -> Option<KvCacheMetric> {
        None
    }
    /// Vom Adapter beigesteuerte Modellorte, z. B. ein eigener Cache der Engine (MDL-005).
    fn model_sources(&self, _env: &dyn Fn(&str) -> Option<String>) -> Vec<PathBuf> {
        Vec::new()
    }
    /// Was an die Engine als Modell übergeben wird (MDL-005/AK3): Pfad bzw. Bezeichner.
    fn model_argument(&self, location: &ModelLocation) -> String {
        location.text().to_string()
    }
    /// Hinweise vor dem Start, die sich aus der Bedeutung der Einstellungen ergeben (PROC-007);
    /// sie verhindern nichts.
    fn start_hints(&self, _settings: &LaunchSettings) -> Vec<String> {
        Vec::new()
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
        Box::new(PaitonAdapter),
        Box::new(LlamaCppAdapter),
    ]
}

/// Ausführung für eine Installation: lokal oder im kurzlebigen Container ihres Images,
/// möglichst über die Kennung des Inhalts (ENG-027/AK1, ENG-028/AK4). `context` ist der
/// Endpunkt der Container-Laufzeit, auf dem das Image liegt; `None`: der aktive (ENG-033).
pub fn runner_for<'a>(
    install: &'a EngineInstallation,
    context: Option<&'a str>,
) -> Box<dyn Runner + 'a> {
    match &install.container {
        Some(c) if !install.runtime.is_local() => Box::new(InImage {
            program: c.program.clone(),
            image: image_ref(c),
            entrypoint: None,
            label: c.image.clone(),
            context: context.map(str::to_string),
        }),
        _ => Box::new(Local(Path::new(&install.program))),
    }
}

/// Image, mit dem gestartet und ermittelt wird: die festgehaltene Kennung des Inhalts, sonst
/// der Name mit Marke (ENG-028/AK4).
pub fn image_ref(c: &infvr_core::container::ContainerInstall) -> String {
    if c.digest.is_empty() {
        c.image.clone()
    } else {
        c.digest.clone()
    }
}

/// Kennung, die eine Installation festhält (ENG-028/AK4): die Kennung in der Registry
/// (`name@sha256:…`), damit Vorschau und Befehl den Namen des Images zeigen; ohne sie, etwa
/// bei einem selbst gebauten Image, die Kennung des Inhalts.
pub fn pinned(image: &str, info: &infvr_core::container::ImageInfo) -> String {
    let repo = image
        .rsplit_once('@')
        .map(|(r, _)| r)
        .or_else(|| {
            image
                .rsplit_once(':')
                .filter(|(_, tag)| !tag.contains('/'))
                .map(|(r, _)| r)
        })
        .unwrap_or(image);
    info.digests
        .iter()
        .find(|d| d.split_once('@').is_some_and(|(r, _)| r == repo))
        .cloned()
        .unwrap_or_else(|| info.id.clone())
}

/// Fingerabdruck einer Installation: bei Containern die Kennung des Image-Inhalts, sodass
/// ein anderes Image unter derselben Marke neu ermittelt wird (ENG-027/AK2).
pub fn install_fingerprint(adapter: &dyn EngineAdapter, install: &EngineInstallation) -> String {
    match &install.container {
        Some(c) if !install.runtime.is_local() => format!("image {}", image_ref(c)),
        _ => adapter.fingerprint(install),
    }
}

/// Version einer Installation über ihre Ausführung; `context`: Endpunkt der
/// Container-Laufzeit, `None`: der aktive (ENG-033).
pub fn detect_install(
    adapter: &dyn EngineAdapter,
    install: &EngineInstallation,
    context: Option<&str>,
) -> Result<Detection, DetectError> {
    adapter.detect_in(runner_for(install, context).as_ref())
}

/// Schema einer Installation über ihre Ausführung; `context` wie bei [`detect_install`].
pub fn read_install_schema(
    adapter: &dyn EngineAdapter,
    install: &EngineInstallation,
    context: Option<&str>,
) -> Result<ParamSchema, SchemaReadError> {
    adapter.read_schema_in(runner_for(install, context).as_ref(), &install.default_env)
}

/// Adapter zu einer Kennung.
pub fn by_kind(kind: &str) -> Option<Box<dyn EngineAdapter>> {
    all().into_iter().find(|a| a.profile().kind == kind)
}
