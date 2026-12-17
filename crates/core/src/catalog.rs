//! Modellkatalog (MDL-003 bis MDL-017, Spec v1.2): Verweise auf Modelle, die schon auf dem
//! Rechner liegen. Reine Logik ohne Ein- und Ausgabe: Katalogdatei, Ortsschlüssel und
//! Kennung, Erkennung von Formaten aus einer Verzeichnisliste, Angaben aus der
//! `config.json`, Zusammenführen von Funden mit der Katalogdatei, Verwendbarkeit je Engine.
//! Das Lesen des Dateisystems übernehmen die Adapter, das Einlesen der Dienst.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

/// Format der Katalogdatei
pub const CATALOG_FORMAT: u64 = 1;
/// Vorgabe der Suchtiefe in Modellordnern (MDL-004, Details)
pub const DEFAULT_DEPTH: u8 = 4;
/// Höchstens so viel liest die Erkennung je Modell (MDL-006/AK3, Spec §5)
pub const READ_LIMIT_BYTES: u64 = 8 * 1024 * 1024;
/// Das einzige Format, das die Kernlogik selbst kennt (MDL-006/AK1)
pub const HF_FOLDER: &str = "hf-ordner";

/// Namensraum der aus dem Ortsschlüssel berechneten Kennungen (Spec §4)
const NAMESPACE: Uuid = Uuid::from_u128(0x7a1e_6b0c_3d24_4f8e_9a51_c0de_ca7a_1090);

/// Wo ein Modell liegt.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, ts_rs::TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export)]
pub enum ModelLocation {
    /// Ordner oder Datei auf dem Datenträger, wie eingegeben
    Path { path: String },
    /// Bezeichner im Hugging-Face-Cache, z. B. `Qwen/Qwen3-8B`
    HubId { id: String },
}

impl ModelLocation {
    /// Anzeige: Pfad bzw. Bezeichner
    pub fn text(&self) -> &str {
        match self {
            ModelLocation::Path { path } => path,
            ModelLocation::HubId { id } => id,
        }
    }

    /// Aus dem Ort abgeleiteter Name: letzter Pfadteil bzw. der Bezeichner
    pub fn derived_name(&self) -> String {
        match self {
            ModelLocation::Path { path } => path
                .trim_end_matches('/')
                .rsplit('/')
                .next()
                .filter(|s| !s.is_empty())
                .unwrap_or(path)
                .to_string(),
            ModelLocation::HubId { id } => id.clone(),
        }
    }
}

/// Ortsschlüssel (Spec §4): für einen Pfad der aufgelöste absolute Pfad, den der Aufrufer
/// übergibt, für einen Cache-Eintrag der Bezeichner. Gleicher Ort, gleicher Schlüssel.
pub fn location_key(location: &ModelLocation) -> String {
    match location {
        ModelLocation::Path { path } => format!("path:{path}"),
        ModelLocation::HubId { id } => format!("hub:{id}"),
    }
}

/// Stabile Kennung aus dem Ortsschlüssel (UUID Version 5), ohne gespeichert zu sein.
pub fn entry_id(key: &str) -> Uuid {
    Uuid::new_v5(&NAMESPACE, key.as_bytes())
}

/// Woher ein Eintrag stammt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export)]
pub enum EntryOrigin {
    /// einzeln aufgenommen (MDL-003)
    Manual,
    /// Fund aus einer Quelle (MDL-004, MDL-005)
    Source { id: Uuid },
}

/// Ein Modell im Katalog.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct CatalogEntry {
    pub id: Uuid,
    pub location: ModelLocation,
    pub origin: EntryOrigin,
    /// eigene Angaben (MDL-009)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Zeitpunkt der Aufnahme nach RFC 3339
    #[serde(default)]
    pub added_at: String,
}

impl CatalogEntry {
    /// Ein Eintrag hat eigene Angaben, wenn der Benutzer etwas eingegeben hat.
    pub fn has_own_details(&self) -> bool {
        self.display_name.is_some() || !self.tags.is_empty() || self.note.is_some()
    }

    /// Anzeigename: eigener Name, sonst aus dem Ort abgeleitet (MDL-009/AK1).
    pub fn name(&self) -> String {
        self.display_name
            .clone()
            .unwrap_or_else(|| self.location.derived_name())
    }
}

/// Art einer Quelle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SourceKind {
    /// vom Benutzer hinterlegter Modellordner (MDL-004)
    Folder,
    /// eingebauter Hugging-Face-Cache (MDL-005)
    HfCache,
    /// von einem Adapter beigesteuerter Ort (MDL-005)
    Adapter,
}

/// Eine Quelle des Katalogs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct CatalogSource {
    pub id: Uuid,
    pub kind: SourceKind,
    /// Ordner (bei `folder` und `adapter`)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_depth: Option<u8>,
    /// Engine, die den Ort beisteuert (bei `adapter`)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub engine: Option<String>,
    pub enabled: bool,
}

impl CatalogSource {
    /// Eingebaute Quellen lassen sich abschalten, aber nicht entfernen (MDL-005/AK4).
    pub fn built_in(&self) -> bool {
        self.kind != SourceKind::Folder
    }
}

/// Feste Kennung der eingebauten Quelle „Hugging-Face-Cache“
pub fn hf_source_id() -> Uuid {
    entry_id("source:hf-cache")
}

/// Kennung einer vom Adapter beigesteuerten Quelle
pub fn adapter_source_id(engine: &str, path: &str) -> Uuid {
    entry_id(&format!("source:adapter:{engine}:{path}"))
}

/// Die Katalogdatei `$config/models.toml` (MDL-016).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CatalogFile {
    pub format: u64,
    #[serde(default)]
    pub sources: Vec<CatalogSource>,
    /// einzeln aufgenommene Einträge und solche mit eigenen Angaben
    #[serde(default)]
    pub entries: Vec<CatalogEntry>,
    /// Ortsschlüssel ausgeblendeter Funde (MDL-004/AK4)
    #[serde(default)]
    pub hidden: Vec<String>,
}

impl Default for CatalogFile {
    fn default() -> Self {
        let mut file = CatalogFile {
            format: CATALOG_FORMAT,
            sources: Vec::new(),
            entries: Vec::new(),
            hidden: Vec::new(),
        };
        file.ensure_built_in();
        file
    }
}

impl CatalogFile {
    /// Liest die Datei; ein Fehler nennt die Stelle (MDL-016/AK4).
    pub fn from_toml(text: &str) -> Result<CatalogFile, String> {
        let mut file: CatalogFile =
            toml::from_str(text).map_err(|e| format!("Katalogdatei ist ungültig: {e}"))?;
        if file.format != CATALOG_FORMAT {
            return Err(format!(
                "Katalogdatei hat Format {}, unterstützt wird {CATALOG_FORMAT}",
                file.format
            ));
        }
        file.ensure_built_in();
        Ok(file)
    }

    /// Schreibt die Datei; gleiche Daten ergeben gleichen Text (MDL-016/AK2).
    pub fn to_toml(&self) -> Result<String, String> {
        toml::to_string(self).map_err(|e| e.to_string())
    }

    fn ensure_built_in(&mut self) {
        if !self.sources.iter().any(|s| s.kind == SourceKind::HfCache) {
            self.sources.insert(
                0,
                CatalogSource {
                    id: hf_source_id(),
                    kind: SourceKind::HfCache,
                    path: None,
                    max_depth: None,
                    engine: None,
                    enabled: true,
                },
            );
        }
    }

    pub fn add_folder_source(&mut self, id: Uuid, path: &str, max_depth: u8) {
        self.sources.push(CatalogSource {
            id,
            kind: SourceKind::Folder,
            path: Some(path.to_string()),
            max_depth: Some(max_depth),
            engine: None,
            enabled: true,
        });
    }

    /// Ist die Quelle mit dieser Kennung eingeschaltet? Unbekannte Quellen (etwa von
    /// Adaptern, die nicht in der Datei stehen) gelten als eingeschaltet.
    pub fn source_enabled(&self, id: Uuid) -> bool {
        self.sources
            .iter()
            .find(|s| s.id == id)
            .is_none_or(|s| s.enabled)
    }
}

/// Ein beim Einlesen einer Quelle gefundenes Modell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub location: ModelLocation,
    /// Ortsschlüssel mit aufgelöstem Pfad
    pub key: String,
    pub source: Uuid,
}

/// Führt Funde mit den Einträgen der Katalogdatei über den Ortsschlüssel zusammen
/// (Spec §6, Schritt 3): jeder Ort einmal (MDL-003/AK4, MDL-004/AK3), ausgeblendete Funde
/// fehlen (MDL-004/AK4), eigene Angaben bleiben (MDL-009/AK3). `key_of` liefert den
/// Ortsschlüssel eines gespeicherten Eintrags (mit aufgelöstem Pfad, falls erreichbar).
pub fn merge_with(
    file: &CatalogFile,
    found: &[Found],
    key_of: &dyn Fn(&CatalogEntry) -> String,
) -> Vec<(String, CatalogEntry)> {
    let mut out: Vec<(String, CatalogEntry)> = Vec::new();
    for e in &file.entries {
        let key = key_of(e);
        let hidden = file.hidden.contains(&key) && e.origin != EntryOrigin::Manual;
        if !hidden && !out.iter().any(|(k, _)| *k == key) {
            out.push((key, e.clone()));
        }
    }
    for f in found {
        if file.hidden.contains(&f.key) || out.iter().any(|(k, _)| *k == f.key) {
            continue;
        }
        out.push((
            f.key.clone(),
            CatalogEntry {
                id: entry_id(&f.key),
                location: f.location.clone(),
                origin: EntryOrigin::Source { id: f.source },
                display_name: None,
                tags: Vec::new(),
                note: None,
                added_at: String::new(),
            },
        ));
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// Wie [`merge_with`], mit dem gespeicherten Ort als Schlüssel.
pub fn merge(file: &CatalogFile, found: &[Found]) -> Vec<CatalogEntry> {
    merge_with(file, found, &|e| location_key(&e.location))
        .into_iter()
        .map(|(_, e)| e)
        .collect()
}

/// Wie ein Format erkannt wird.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
#[ts(export)]
pub enum FormatMatcher {
    /// erkennt die Kernlogik selbst (Hugging-Face-Ordner)
    Builtin,
    /// Datei mit dieser Endung, z. B. `.rad`
    Extension(String),
    /// Ordner mit dieser Kennzeichendatei
    MarkerFile(String),
}

/// Ein Modellformat, wie ein Adapter es meldet (MDL-006/AK2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct ModelFormat {
    pub id: String,
    pub title: String,
    pub matcher: FormatMatcher,
}

/// Verbreitete Modelldatei, die der Katalog führt, auch wenn keine Engine sie liest
/// (MDL-018/AK5). Das Wissen steht in einer Datendatei.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KnownFile {
    pub id: String,
    pub title: String,
    /// Dateiendung mit Punkt
    pub extension: String,
    /// Anfang der Namen von Begleitdateien, die kein eigenes Modell sind
    #[serde(default)]
    pub companions: Vec<String>,
    /// Geteilte Modelle heißen `…-<Teil>-of-<Anzahl>`; nur der erste Teil zählt
    #[serde(default)]
    pub shards: bool,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KnownFiles {
    pub format: u32,
    pub files: Vec<KnownFile>,
}

impl KnownFile {
    pub fn model_format(&self) -> ModelFormat {
        ModelFormat {
            id: self.id.clone(),
            title: self.title.clone(),
            matcher: FormatMatcher::Extension(self.extension.clone()),
        }
    }

    /// Gehört die Datei zu einem Modell, ohne selbst eines zu sein?
    pub fn is_companion(&self, name: &str) -> bool {
        let lower = name.to_ascii_lowercase();
        let Some(stem) = lower.strip_suffix(&self.extension.to_ascii_lowercase()) else {
            return false;
        };
        self.companions.iter().any(|c| stem.starts_with(c.as_str()))
            || (self.shards && split_part(stem).is_some_and(|(_, part, _)| part > 1))
    }

    /// Namen aller Teile des geteilten Modells, zu dem die Datei gehört; leer, wenn sie
    /// allein steht (ENG-031/AK5).
    pub fn part_names(&self, name: &str) -> Vec<String> {
        let cut = name.len().saturating_sub(self.extension.len());
        let (Some(stem), Some(ext)) = (name.get(..cut), name.get(cut..)) else {
            return Vec::new();
        };
        if !self.shards || !ext.eq_ignore_ascii_case(&self.extension) {
            return Vec::new();
        }
        match split_part(stem) {
            Some((base, _, total)) if total <= MAX_PARTS => (1..=total)
                .map(|n| format!("{base}-{n:05}-of-{total:05}{ext}"))
                .collect(),
            _ => Vec::new(),
        }
    }
}

/// Mehr Teile nimmt kein Modell; begrenzt, was ein Dateiname auslösen kann
const MAX_PARTS: u32 = 1000;

/// Zerlegt `<Name>-<Teil>-of-<Anzahl>` (je fünfstellig) in Name, Teil und Anzahl.
fn split_part(stem: &str) -> Option<(&str, u32, u32)> {
    let number = |s: &str| {
        (s.len() == 5 && s.bytes().all(|b| b.is_ascii_digit()))
            .then(|| s.parse::<u32>().ok())
            .flatten()
    };
    let (left, total) = stem.rsplit_once("-of-")?;
    let (base, part) = left.rsplit_once('-')?;
    Some((base, number(part)?, number(total)?))
}

/// Name eines Modells ohne die Nummer seiner Teildatei.
pub fn without_part_number(stem: &str) -> &str {
    split_part(stem).map_or(stem, |(base, _, _)| base)
}

/// Das Format „Hugging-Face-Ordner“, wie ein Adapter es meldet, der es laden kann.
pub fn hf_folder_format() -> ModelFormat {
    ModelFormat {
        id: HF_FOLDER.into(),
        title: "Hugging-Face-Ordner".into(),
        matcher: FormatMatcher::Builtin,
    }
}

/// Was am Ort liegt: Dateinamen mit Größe (bei einer Datei nur sie selbst) und ob eine
/// `config.json` ein gültiges JSON-Objekt ist. Gewichte werden nie gelesen.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DirListing {
    pub files: Vec<(String, u64)>,
    pub config_is_object: bool,
}

fn is_weight_file(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.ends_with(".safetensors") || (n.ends_with(".bin") && n != "training_args.bin")
}

/// Erkennt alle zutreffenden Formate (MDL-006/AK1, AK2, AK4); leer heißt unbekannt.
pub fn detect_formats(listing: &DirListing, adapter_formats: &[ModelFormat]) -> Vec<String> {
    let mut formats = Vec::new();
    let has = |name: &str| listing.files.iter().any(|(f, _)| f == name);
    if listing.config_is_object
        && has("config.json")
        && listing.files.iter().any(|(f, _)| is_weight_file(f))
    {
        formats.push(HF_FOLDER.to_string());
    }
    for format in adapter_formats {
        let hit = match &format.matcher {
            FormatMatcher::Builtin => false,
            FormatMatcher::Extension(ext) => {
                let ext = ext.to_ascii_lowercase();
                listing
                    .files
                    .iter()
                    .any(|(f, _)| f.to_ascii_lowercase().ends_with(&ext))
            }
            FormatMatcher::MarkerFile(name) => has(name),
        };
        if hit && !formats.contains(&format.id) {
            formats.push(format.id.clone());
        }
    }
    formats
}

/// Verwendbar, wenn der Adapter eines der Formate meldet (MDL-008/AK1, AK4).
pub fn usable_with(entry_formats: &[String], adapter_format_ids: &[String]) -> bool {
    entry_formats.iter().any(|f| adapter_format_ids.contains(f))
}

/// Was sich aus `config.json` ablesen lässt (MDL-007/AK1); fehlt etwas, bleibt es leer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConfigFacts {
    pub architecture: Option<String>,
    pub max_context: Option<u64>,
    pub dtype: Option<String>,
    pub quantization: Option<String>,
}

/// Liest die Angaben aus `config.json`; bei multimodalen Modellen aus `text_config`.
/// Geschätzt oder erraten wird nichts (MDL-007/AK2).
pub fn facts_from_config(config: &Value) -> ConfigFacts {
    let text = config.get("text_config");
    let get = |key: &str| config.get(key).or_else(|| text.and_then(|t| t.get(key)));
    let architecture = config
        .get("architectures")
        .and_then(Value::as_array)
        .and_then(|a| a.first())
        .and_then(Value::as_str)
        .or_else(|| config.get("model_type").and_then(Value::as_str))
        .map(str::to_string);
    let quantization = config.get("quantization_config").map(|q| {
        let method = q
            .get("quant_method")
            .and_then(Value::as_str)
            .unwrap_or("unbekanntes Verfahren");
        match q.get("bits").and_then(Value::as_u64) {
            Some(bits) => format!("{method}, {bits} Bit"),
            None => method.to_string(),
        }
    });
    ConfigFacts {
        architecture,
        max_context: get("max_position_embeddings").and_then(Value::as_u64),
        dtype: get("torch_dtype")
            .or_else(|| get("dtype"))
            .and_then(Value::as_str)
            .map(str::to_string),
        quantization,
    }
}

/// Zustand eines Eintrags.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum EntryState {
    Present,
    /// Ort nicht erreichbar (MDL-013)
    Missing,
    Unreadable,
}

/// Aus den Dateien abgeleitete Angaben (MDL-007); liegen im Zwischenspeicher.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct ModelFacts {
    /// Formatkennungen; leer heißt unbekannt
    pub formats: Vec<String>,
    /// belegter Speicherplatz; `None`, solange er noch ermittelt wird
    pub size_bytes: Option<u64>,
    pub architecture: Option<String>,
    pub max_context: Option<u64>,
    pub dtype: Option<String>,
    pub quantization: Option<String>,
    pub weight_files: Option<u32>,
    /// letzte Änderung nach RFC 3339
    pub modified: Option<String>,
    /// erkennt Änderungen an Namen, Größen und Zeitpunkten (Spec §6)
    pub fingerprint: String,
    /// Hinweise, z. B. „config.json nicht lesbar“ (MDL-007/AK4)
    pub problems: Vec<String>,
}
