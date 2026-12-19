//! Modell-Endpunkt (Spec v1.6): Standard-Preset und Modellnamen, Lesen und Ersetzen des
//! Felds `model`, Steuerung der Wechsel.
//!
//! Ohne E/A: Die Zeit kommt als Millisekunden von außen, Anfragen tragen nur ihre Kennung.
//! Der Dienst führt die Aktionen aus und meldet den beobachteten Zustand des Servers zurück.

pub mod access;

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use crate::app_settings::AppSettings;
use crate::preset::ServerPreset;
use crate::schema::{ParamDef, ValueType};
use crate::settings::{LaunchSettings, ParamPath};

// --- Standard-Preset (CMD-008) ------------------------------------------------------------

/// Schlüssel des Modells eines Presets: Katalogeintrag, sonst Modellangabe.
pub fn model_key(settings: &LaunchSettings) -> Option<String> {
    settings
        .model_entry
        .map(|id| format!("eintrag:{id}"))
        .or_else(|| settings.model_ref.clone().map(|m| format!("ort:{m}")))
}

/// Presets, deren Markierung als Standard aufzuheben ist, wenn `marked` gespeichert wird
/// (CMD-008/AK1): dasselbe Modell, markiert, ein anderes Preset.
pub fn defaults_to_clear(presets: &[ServerPreset], marked: &ServerPreset) -> Vec<Uuid> {
    if !marked.default_for_model {
        return Vec::new();
    }
    let Some(key) = model_key(&marked.settings) else {
        return Vec::new();
    };
    presets
        .iter()
        .filter(|p| p.id != marked.id && p.default_for_model)
        .filter(|p| model_key(&p.settings).as_deref() == Some(key.as_str()))
        .map(|p| p.id)
        .collect()
}

/// Bekannte Kontextlänge eines Presets für `GET /v1/models` (GW-002/AK1): zuerst der am
/// Preset eingestellte Wert (`max-model-len` oder `ctx-size`, unabhängig von Abschnitt oder
/// `--`-Präfix), sonst `max_context` aus dem Katalog.
pub fn preset_context_length(
    settings: &LaunchSettings,
    catalog_max_context: Option<u64>,
) -> Option<u64> {
    let from_settings = settings.values.iter().find_map(|(path, val)| {
        let leaf = path.name.trim_start_matches('-');
        if !matches!(leaf, "max-model-len" | "ctx-size") {
            return None;
        }
        match crate::vram::parse_max_model_len(val) {
            Some(crate::vram::MaxModelLen::Tokens(n)) if n > 0 => Some(n),
            _ => None,
        }
    });
    from_settings.or_else(|| catalog_max_context.filter(|&n| n > 0))
}

/// Konservative Obergrenze für abgeleitete Ausgabelängen ohne explizite Begrenzung im Preset
/// (32 768 entspricht der Qwen3.8-Evaluierungsgrenze und hält kleinen Kontexten Raum frei).
const DERIVED_MAX_OUTPUT_CAP: u64 = 32_768;

/// Maximale Ausgabelänge eines Presets für `GET /v1/models` (GW-002/AK1): zuerst explizite
/// Begrenzung im Preset (`max-tokens-cap`, `default-max-tokens`, `n-predict`, `predict`,
/// `max-output-tokens`, `max-completion-tokens`), sonst konservativ aus der Kontextlänge
/// abgeleitet (`min(kontext / 2, 32 768)`).
pub fn preset_max_output_tokens(
    settings: &LaunchSettings,
    context_length: Option<u64>,
) -> Option<u64> {
    const KEYS: [&str; 6] = [
        "max-tokens-cap",
        "default-max-tokens",
        "n-predict",
        "predict",
        "max-output-tokens",
        "max-completion-tokens",
    ];
    for wanted in KEYS {
        let found = settings.values.iter().find_map(|(path, val)| {
            if path.name.trim_start_matches('-') != wanted {
                return None;
            }
            match crate::vram::parse_max_model_len(val) {
                Some(crate::vram::MaxModelLen::Tokens(n)) if n > 0 => Some(n),
                _ => None,
            }
        });
        if found.is_some() {
            return found;
        }
    }
    context_length
        .filter(|&ctx| ctx > 0)
        .map(|ctx| (ctx / 2).clamp(1, DERIVED_MAX_OUTPUT_CAP))
}

// --- Modellnamen (GW-003) -----------------------------------------------------------------

/// Wie die Engine Modellnamen annimmt; liefert der Adapter (GW-003, GW-013/AK3).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export)]
pub enum ModelNames {
    /// Die Engine bietet das Modell unter der Modellangabe an und nimmt keine weiteren Namen.
    #[default]
    ModelRef,
    /// Parameter mit dem Namen des Modells; ohne Wert gilt die Modellangabe. Nimmt er eine
    /// Liste, versteht die Engine jeden Namen daraus.
    Param {
        #[ts(as = "String")]
        param: ParamPath,
        /// Die Liste ist ein Text mit Komma (ENG-031/AK7)
        #[ts(as = "Option<bool>", optional)]
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        comma_separated: bool,
    },
    /// Jedes Exemplar eines wiederholbaren Abschnitts ist ein Modell mit seinem Schlüssel als
    /// Namen; `aliases` nennt den Parameter mit weiteren Namen (GW-013).
    Instances {
        section: String,
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        aliases: Option<String>,
        /// Schlüssel eines Eintrags mit seiner Modelldatei; nimmt das gewählte Modell auf
        /// ([`with_model_instance`], MDL-011/AK1)
        #[ts(optional)]
        #[serde(default, skip_serializing_if = "Option::is_none")]
        model: Option<String>,
    },
}

impl ModelNames {
    /// Nimmt der Namensparameter mehrere Namen? `def` ist der Parameter laut Schema.
    pub fn takes_list(&self, def: Option<&ParamDef>) -> bool {
        match self {
            ModelNames::Param {
                comma_separated, ..
            } => *comma_separated || def.is_some_and(|d| d.value_type == ValueType::StringList),
            _ => false,
        }
    }
}

/// Ein Name am Modell-Endpunkt und, wo die Engine ihn nicht kennt, der Name, durch den das
/// Feld `model` ersetzt wird (GW-003/AK4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct ModelName {
    pub name: String,
    #[ts(optional)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rewrite_to: Option<String>,
}

/// Trägt das gewählte Modell dort ein, wo eine Engine mit benannten Modellen es erwartet
/// (MDL-011/AK1): im einzigen Eintrag des Abschnitts, ohne Eintrag in einem neuen mit dem
/// Namen der Datei. Bei mehreren Einträgen steht das Modell in den Parametern.
pub fn with_model_instance(settings: &mut LaunchSettings, names: &ModelNames) {
    let ModelNames::Instances {
        section,
        model: Some(key),
        ..
    } = names
    else {
        return;
    };
    let Some(model) = settings.model_ref.clone().filter(|m| !m.trim().is_empty()) else {
        return;
    };
    let instances: BTreeSet<String> = settings
        .values
        .keys()
        .filter(|p| &p.section == section)
        .filter_map(|p| p.instance.clone())
        .collect();
    let instance = if instances.len() > 1 {
        return;
    } else {
        instances.into_iter().next().unwrap_or_else(|| {
            let name = model_slug(&model);
            if name.is_empty() {
                FALLBACK_NAME.into()
            } else {
                name
            }
        })
    };
    settings.set(
        ParamPath::instance(section.clone(), instance, key.clone()),
        Value::String(model),
    );
}

/// Endungen einzelner Modelldateien, die kein Teil des Namens sind
const FILE_SUFFIXES: [&str; 2] = [".rad", ".gguf"];

/// Name aus Pfad oder Kennung eines Modells: der letzte Teil, ohne Dateiendung und ohne
/// Nummer der Teildatei (ENG-031/AK7).
pub fn model_slug(model: &str) -> String {
    let last = model
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or(model)
        .to_lowercase();
    let stem = FILE_SUFFIXES
        .iter()
        .find_map(|s| last.strip_suffix(s))
        .unwrap_or(&last);
    slug(crate::catalog::without_part_number(stem))
}

fn text_list(value: Option<&Value>) -> Vec<String> {
    match value {
        Some(Value::String(s)) if !s.is_empty() => vec![s.clone()],
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect(),
        _ => Vec::new(),
    }
}

/// Namen, unter denen die Engine das Modell von sich aus anbietet.
fn engine_names(preset: &ServerPreset, names: &ModelNames) -> Vec<String> {
    let model_ref = || {
        preset
            .settings
            .model_ref
            .clone()
            .filter(|m| !m.is_empty())
            .into_iter()
            .collect::<Vec<_>>()
    };
    match names {
        ModelNames::ModelRef => model_ref(),
        ModelNames::Param {
            param,
            comma_separated,
        } => {
            let mut set = text_list(preset.settings.values.get(param));
            if *comma_separated {
                set = set
                    .iter()
                    .flat_map(|s| s.split(','))
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
            }
            if set.is_empty() { model_ref() } else { set }
        }
        ModelNames::Instances {
            section, aliases, ..
        } => {
            let mut instances: Vec<&String> = preset
                .settings
                .values
                .keys()
                .filter(|p| &p.section == section)
                .filter_map(|p| p.instance.as_ref())
                .collect();
            instances.dedup();
            let mut out = Vec::new();
            for instance in &instances {
                out.push((*instance).clone());
            }
            if let Some(key) = aliases {
                for instance in instances {
                    let path = ParamPath::instance(section.clone(), instance.clone(), key.clone());
                    out.extend(text_list(preset.settings.values.get(&path)));
                }
            }
            out
        }
    }
}

/// Alle Namen eines Presets am Modell-Endpunkt, zuerst die der Engine, dann die Aliase,
/// ohne Doppelte (GW-003/AK1). `list_param`: Der Namensparameter nimmt mehrere Werte; dann
/// übergibt der Start die Aliase an die Engine ([`with_model_names`]), sonst wird ersetzt.
pub fn preset_names(preset: &ServerPreset, names: &ModelNames, list_param: bool) -> Vec<ModelName> {
    let own = engine_names(preset, names);
    let primary = own.first().cloned();
    let alias_known = match names {
        ModelNames::ModelRef => false,
        ModelNames::Param { .. } => list_param,
        ModelNames::Instances { .. } => false,
    };
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for name in own {
        if seen.insert(name.clone()) {
            out.push(ModelName {
                name,
                rewrite_to: None,
            });
        }
    }
    for alias in &preset.aliases {
        if alias.is_empty() || !seen.insert(alias.clone()) {
            continue;
        }
        out.push(ModelName {
            name: alias.clone(),
            rewrite_to: if alias_known { None } else { primary.clone() },
        });
    }
    out
}

/// Starteinstellungen mit allen Namen des Presets für die Engine (GW-003/AK3), wo der
/// Namensparameter mehrere Werte nimmt; sonst unverändert.
pub fn with_model_names(
    preset: &ServerPreset,
    names: &ModelNames,
    list_param: bool,
) -> LaunchSettings {
    let mut settings = preset.settings.clone();
    let ModelNames::Param {
        param,
        comma_separated,
    } = names
    else {
        return settings;
    };
    if !list_param || preset.aliases.iter().all(String::is_empty) {
        return settings;
    }
    let mut all: Vec<String> = preset_names(preset, names, true)
        .into_iter()
        .map(|n| n.name)
        .collect();
    let value = if *comma_separated {
        // Ein Name mit Komma wären dort zwei. Den Pfad lässt InfVR weg: llama.cpp sortiert die
        // Namen und meldet den ersten in Antworten; ein Pfad stünde vorn.
        all.retain(|n| !n.contains(',') && Some(n) != preset.settings.model_ref.as_ref());
        if all.is_empty() {
            return settings;
        }
        Value::String(all.join(","))
    } else {
        Value::Array(all.into_iter().map(Value::String).collect())
    };
    settings.values.insert(param.clone(), value);
    settings
}

// --- Vergabe von Modellnamen (GW-003/AK6, Spec v1.12 §2) ----------------------------------

/// Anfang eines Namens, wenn weder Modell noch Preset brauchbare Zeichen liefern
const FALLBACK_NAME: &str = "template";

/// Form eines vergebenen Modellnamens: Kleinbuchstaben, Ziffern, Punkt und Bindestrich.
pub fn slug(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars().flat_map(char::to_lowercase) {
        match c {
            'ä' => out.push_str("ae"),
            'ö' => out.push_str("oe"),
            'ü' => out.push_str("ue"),
            'ß' => out.push_str("ss"),
            c if c.is_ascii_alphanumeric() || c == '.' => out.push(c),
            _ if out.ends_with('-') => {}
            _ => out.push('-'),
        }
    }
    out.trim_matches(['-', '.']).to_string()
}

/// Modellname für ein Preset ohne eigenen: aus dem Namen, den die Engine dem Modell gibt
/// (`own`; von einem Pfad der letzte Teil), sonst aus dem Namen des Presets, zuletzt mit
/// Nummer. Bei mehreren Modellen in einem Preset zählt nur dessen Name.
pub fn suggest_name(preset: &ServerPreset, own: &[String], taken: &BTreeSet<String>) -> String {
    let model = match own {
        [one] => Some(model_slug(one)),
        _ => None,
    };
    let named = slug(&preset.name);
    let base = if named.is_empty() {
        FALLBACK_NAME.to_string()
    } else {
        named
    };
    model
        .filter(|m| !m.is_empty())
        .into_iter()
        .chain([base.clone()])
        .chain((2u32..).map(|n| format!("{base}-{n}")))
        .find(|name| !taken.contains(name))
        .unwrap_or(base)
}

/// Gibt Presets ohne Modellnamen einen und nennt sie; die übrigen bleiben unverändert.
/// `own` liefert die Namen der Engine, `reserved` die festen Namen des Endpunkts.
pub fn fill_names(
    presets: &mut [ServerPreset],
    own: impl Fn(&ServerPreset) -> Vec<String>,
    reserved: &[&str],
) -> BTreeSet<Uuid> {
    let engine: Vec<(Uuid, Vec<String>)> = presets.iter().map(|p| (p.id, own(p))).collect();
    let mut entered: BTreeSet<String> = presets
        .iter()
        .flat_map(|p| p.aliases.iter().cloned())
        .chain(reserved.iter().map(|s| s.to_string()))
        .collect();
    let mut filled = BTreeSet::new();
    for p in presets.iter_mut() {
        if p.aliases.iter().any(|a| !a.is_empty()) {
            continue;
        }
        let mut taken = entered.clone();
        taken.extend(
            engine
                .iter()
                .filter(|(id, _)| *id != p.id)
                .flat_map(|(_, names)| names.iter().cloned()),
        );
        let own = engine
            .iter()
            .find(|(id, _)| *id == p.id)
            .map(|(_, names)| names.as_slice())
            .unwrap_or_default();
        let name = suggest_name(p, own, &taken);
        entered.insert(name.clone());
        p.aliases = vec![name];
        filled.insert(p.id);
    }
    filled
}

/// Steht ein Name in der Liste des Endpunkts? Dateipfade nicht (GW-002/AK1).
pub fn is_listed(name: &str) -> bool {
    !name.starts_with('/')
}

/// Ein Name, der an mehreren Presets eingetragen ist (GW-003/AK2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct NameConflict {
    pub name: String,
    /// Namen der Presets
    pub presets: Vec<String>,
}

/// Doppelt eingetragene Namen; verglichen wird genau (GW-003/AK5).
pub fn name_conflicts(presets: &[&ServerPreset]) -> Vec<NameConflict> {
    let mut by_name: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for preset in presets {
        let own: BTreeSet<&str> = preset.aliases.iter().map(String::as_str).collect();
        for name in own.into_iter().filter(|n| !n.is_empty()) {
            by_name.entry(name).or_default().push(preset.name.clone());
        }
    }
    by_name
        .into_iter()
        .filter(|(_, presets)| presets.len() > 1)
        .map(|(name, presets)| NameConflict {
            name: name.to_string(),
            presets,
        })
        .collect()
}

/// Ziel eines Namens am Modell-Endpunkt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Route {
    pub preset: Uuid,
    pub rewrite_to: Option<String>,
}

/// Alle Namen des Endpunkts außer den festen.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RouteTable {
    pub routes: BTreeMap<String, Route>,
    /// Namen, die nur die Engine vorgibt und die mehrere Presets tragen, ohne dass genau eines
    /// davon Standard ist (GW-003/AK7)
    pub ambiguous: BTreeMap<String, Vec<Uuid>>,
}

/// Zuordnung Name → Preset nach Rang (Spec v1.12 §2, GW-003/AK7): eingetragener Name, Name der
/// Engine am einzigen Standard-Preset, Name der Engine am einzigen Träger; sonst mehrdeutig.
pub fn routes(entries: &[(&ServerPreset, Vec<ModelName>)]) -> RouteTable {
    let mut out = RouteTable::default();
    let mut engine: BTreeMap<&str, Vec<(&ServerPreset, Route)>> = BTreeMap::new();
    for (preset, names) in entries {
        for n in names {
            let route = Route {
                preset: preset.id,
                rewrite_to: n.rewrite_to.clone(),
            };
            if preset.aliases.contains(&n.name) {
                out.routes.entry(n.name.clone()).or_insert(route);
            } else {
                engine.entry(&n.name).or_default().push((preset, route));
            }
        }
    }
    for (name, carriers) in engine {
        if out.routes.contains_key(name) {
            continue;
        }
        let mut standard = carriers.iter().filter(|(p, _)| p.default_for_model);
        let chosen = match (standard.next(), standard.next(), carriers.as_slice()) {
            (Some((_, route)), None, _) | (None, _, [(_, route)]) => Some(route.clone()),
            _ => None,
        };
        match chosen {
            Some(route) => {
                out.routes.insert(name.to_string(), route);
            }
            None => {
                let ids = carriers.iter().map(|(p, _)| p.id).collect();
                out.ambiguous.insert(name.to_string(), ids);
            }
        }
    }
    out
}

// --- Feste Namen (GW-016, GW-017, Spec v1.9 §2) -------------------------------------------

/// Die festen Namen des Endpunkts; ein leerer Name ist abgeschaltet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FixedNames<'a> {
    /// fester Name für das Ziel-Preset (GW-016)
    pub fixed: &'a str,
    pub target: Option<Uuid>,
    /// Name für den laufenden Server (GW-017)
    pub active: &'a str,
}

impl<'a> FixedNames<'a> {
    pub fn from_settings(s: &'a AppSettings) -> FixedNames<'a> {
        FixedNames {
            fixed: &s.gateway_fixed_name,
            target: s.gateway_fixed_target,
            active: &s.gateway_active_name,
        }
    }
}

/// Was ein Name am Modell-Endpunkt meint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolution {
    /// Name eines erreichbaren Presets (GW-003)
    Preset(Route),
    /// fester Name mit seinem Ziel; `None` ohne Ziel (GW-016/AK2, AK6)
    Fixed(Option<Uuid>),
    /// Name für den laufenden Server; löst nie einen Wechsel aus (GW-017/AK2)
    Active,
    /// unbekannt (GW-008/AK1)
    Unknown,
}

/// Löst einen Namen auf: fester Name, Name für den laufenden Server, Namen der Presets;
/// genauer Vergleich (Spec v1.9 §2.2, GW-003/AK5).
pub fn resolve_name(
    name: &str,
    fixed: &FixedNames<'_>,
    routes: &BTreeMap<String, Route>,
) -> Resolution {
    if !fixed.fixed.is_empty() && name == fixed.fixed {
        return Resolution::Fixed(fixed.target);
    }
    if !fixed.active.is_empty() && name == fixed.active {
        return Resolution::Active;
    }
    routes
        .get(name)
        .cloned()
        .map_or(Resolution::Unknown, Resolution::Preset)
}

/// Ein fester Name, der zugleich Modellname eines erreichbaren Presets ist (GW-016/AK7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct FixedConflict {
    /// Einstellung des festen Namens
    pub setting: String,
    pub name: String,
    /// Namen der Presets
    pub presets: Vec<String>,
}

impl std::fmt::Display for FixedConflict {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "„{}“ ist fester Name ({}) und Modellname von {}",
            self.name,
            self.setting,
            self.presets.join(", ")
        )
    }
}

/// Feste Namen, die mit Modellnamen erreichbarer Presets zusammenfallen (GW-016/AK7,
/// GW-017/AK4); beide Seiten werden genannt.
pub fn fixed_name_conflicts(
    fixed: &FixedNames<'_>,
    entries: &[(&ServerPreset, Vec<ModelName>)],
) -> Vec<FixedConflict> {
    [
        ("gateway_fixed_name", fixed.fixed),
        ("gateway_active_name", fixed.active),
    ]
    .into_iter()
    .filter(|(_, name)| !name.is_empty())
    .filter_map(|(setting, name)| {
        let presets: Vec<String> = entries
            .iter()
            .filter(|(_, names)| names.iter().any(|n| n.name == name))
            .map(|(p, _)| p.name.clone())
            .collect();
        (!presets.is_empty()).then(|| FixedConflict {
            setting: setting.into(),
            name: name.into(),
            presets,
        })
    })
    .collect()
}

// --- Feld `model` im Körper (GW-007/AK4, GW-003/AK4) -------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelField {
    /// kein JSON-Objekt oder kein Feld `model` mit Text auf oberster Ebene
    Absent,
    Name(String),
}

/// Lage des Werts von `model` auf oberster Ebene, ohne den Körper sonst zu deuten; bei
/// doppeltem Schlüssel der letzte, wie ihn übliche JSON-Leser der Engines sehen.
fn model_span(b: &[u8]) -> Option<(usize, usize)> {
    match crate::json_edit::locate(b, &["model".to_string()])? {
        crate::json_edit::Located::Found { start, end } => Some((start, end)),
        _ => None,
    }
}

/// Liest das Feld `model` auf oberster Ebene des JSON-Körpers (GW-007/AK4).
pub fn read_model(body: &[u8]) -> ModelField {
    model_span(body)
        .and_then(|(s, e)| body.get(s..e))
        .and_then(|v| serde_json::from_slice::<String>(v).ok())
        .map_or(ModelField::Absent, ModelField::Name)
}

/// Ersetzt ausschließlich den Wert von `model`; alle übrigen Bytes bleiben gleich
/// (GW-003/AK4, GW-007/AK1). `None`, wo es kein solches Feld gibt.
pub fn replace_model(body: &[u8], name: &str) -> Option<Vec<u8>> {
    let (start, end) = model_span(body)?;
    serde_json::from_slice::<String>(body.get(start..end)?).ok()?;
    let encoded = serde_json::to_string(name).ok()?;
    let mut out = Vec::with_capacity(body.len() + encoded.len());
    out.extend_from_slice(body.get(..start)?);
    out.extend_from_slice(encoded.as_bytes());
    out.extend_from_slice(body.get(end..)?);
    Some(out)
}

// --- Steuerung der Wechsel (GW-004 bis GW-006, GW-008, GW-009, GW-011) --------------------

pub type ReqId = u64;

/// Fristen in Millisekunden.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SchedConfig {
    pub drain_ms: u64,
    pub load_ms: u64,
    pub min_hold_ms: u64,
    pub idle_ms: Option<u64>,
    /// während eines Wechsels sofort 503 mit `Retry-After` (GW-008/AK4)
    pub retry_after: bool,
}

impl SchedConfig {
    pub fn from_settings(s: &AppSettings) -> SchedConfig {
        SchedConfig {
            drain_ms: s.gateway_drain_s.saturating_mul(1_000),
            load_ms: s.gateway_load_s.saturating_mul(1_000),
            min_hold_ms: s.gateway_min_hold_s.saturating_mul(1_000),
            idle_ms: s.gateway_idle_s.map(|i| i.saturating_mul(1_000)),
            retry_after: s.gateway_retry_after,
        }
    }
}

/// Beobachteter Zustand des Servers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Observed {
    /// kein Prozess
    Down,
    /// Prozess lebt; `ready` ab der Bereitschaft
    Up { preset: Option<Uuid>, ready: bool },
    /// wird beendet
    Stopping,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum StopReason {
    /// für einen Wechsel
    Switch,
    /// nach der Leerlaufzeit (GW-009/AK2)
    Idle,
    /// Stillstand, das Preset startet neu (GW-022/AK4)
    Stall,
}

/// Grund, eine Anfrage nicht zu vermitteln (GW-008).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rejection {
    /// ohne Modellangabe und ohne laufenden Server (GW-007/AK5)
    NoServer,
    /// gesperrt (GW-011/AK1)
    Locked,
    /// nicht innerhalb der Ladefrist bereit (GW-008/AK2)
    LoadTimeout,
    /// Start gescheitert, mit der letzten Meldung der Engine (GW-008/AK3)
    StartFailed(String),
    /// Wechsel läuft; später wiederholen (GW-008/AK4)
    Switching,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Anfrage an die Engine weitergeben
    Forward(ReqId),
    Reject(ReqId, Rejection),
    /// laufende Anfrage abbrechen, weil gewechselt wird (GW-006/AK2)
    Abort(ReqId),
    /// laufende Anfrage abbrechen, weil die Engine stillsteht (GW-022/AK4)
    Stalled(ReqId),
    Stop(StopReason),
    Start(Uuid),
    SwitchBegan {
        from: Option<Uuid>,
        to: Uuid,
    },
    /// Wechsel beendet; `error` bei Fehlschlag oder abgelaufener Ladefrist
    SwitchEnded {
        to: Uuid,
        error: Option<String>,
    },
}

/// Stufe eines Wechsels (GW-012/AK1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Stage {
    /// laufende Anfragen antworten zu Ende
    Draining,
    /// der bisherige Server endet
    Stopping,
    /// das angefragte Modell lädt
    Starting,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Switch {
    to: Uuid,
    stage: Stage,
    deadline: Option<u64>,
    /// Prozess des Ziels gesehen (danach gilt „aus“ als Fehlschlag)
    saw_up: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Waiting {
    id: ReqId,
    target: Uuid,
}

/// Stand für die Oberfläche.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchedView {
    pub running: usize,
    pub waiting: usize,
    pub locked: bool,
    /// bereites Preset
    pub current: Option<Uuid>,
    pub switching: Option<(Uuid, Stage)>,
}

#[derive(Debug, Clone)]
pub struct Scheduler {
    config: SchedConfig,
    obs: Observed,
    queue: VecDeque<Waiting>,
    inflight: BTreeSet<ReqId>,
    switch: Option<Switch>,
    locked: bool,
    /// bereit seit
    ready_since: u64,
    /// zuletzt vom Endpunkt gestartetes Preset
    started_by_us: Option<Uuid>,
    /// der laufende Server stammt vom Endpunkt (GW-009/AK3)
    by_gateway: bool,
    last_activity: u64,
    idle_stop_sent: bool,
    /// Herkunft des Servers vor einem Neustart wegen Stillstands; bleibt erhalten
    restart_origin: Option<bool>,
}

impl Scheduler {
    pub fn new(config: SchedConfig) -> Scheduler {
        Scheduler {
            config,
            obs: Observed::Down,
            queue: VecDeque::new(),
            inflight: BTreeSet::new(),
            switch: None,
            locked: false,
            ready_since: 0,
            started_by_us: None,
            by_gateway: false,
            last_activity: 0,
            idle_stop_sent: false,
            restart_origin: None,
        }
    }

    pub fn set_config(&mut self, config: SchedConfig) {
        self.config = config;
    }

    pub fn view(&self) -> SchedView {
        SchedView {
            running: self.inflight.len(),
            waiting: self.queue.len(),
            locked: self.locked,
            current: match self.obs {
                Observed::Up {
                    preset,
                    ready: true,
                } => preset,
                _ => None,
            },
            switching: self.switch.as_ref().map(|s| (s.to, s.stage)),
        }
    }

    fn ready_preset(&self) -> Option<Uuid> {
        match self.obs {
            Observed::Up {
                preset: Some(p),
                ready: true,
            } => Some(p),
            _ => None,
        }
    }

    /// Neue Anfrage; `target` ist das Preset des genannten Modells, `None` ohne Modellangabe.
    pub fn request(&mut self, id: ReqId, target: Option<Uuid>, now: u64) -> Vec<Action> {
        self.last_activity = now;
        let mut acts = Vec::new();
        match target {
            // GW-006/AK4: während eines Wechsels sofort ablehnen, statt ihn aufzuhalten
            None if self.switch.is_some() => {
                acts.push(Action::Reject(id, Rejection::Switching));
            }
            None => {
                if matches!(self.obs, Observed::Up { ready: true, .. }) {
                    self.inflight.insert(id);
                    acts.push(Action::Forward(id));
                } else {
                    acts.push(Action::Reject(id, Rejection::NoServer));
                }
            }
            Some(target) => {
                self.queue.push_back(Waiting { id, target });
                self.pump(now, &mut acts);
            }
        }
        acts
    }

    /// Eine weitergegebene Anfrage ist beendet.
    pub fn finished(&mut self, id: ReqId, now: u64) -> Vec<Action> {
        let mut acts = Vec::new();
        if self.inflight.remove(&id) {
            self.last_activity = now;
            self.pump(now, &mut acts);
        }
        acts
    }

    /// Der Client einer wartenden Anfrage ist gegangen.
    pub fn cancel(&mut self, id: ReqId, now: u64) -> Vec<Action> {
        self.queue.retain(|w| w.id != id);
        self.finished(id, now)
    }

    /// Sperre ein- oder ausschalten (GW-011).
    pub fn set_locked(&mut self, locked: bool, now: u64) -> Vec<Action> {
        self.locked = locked;
        let mut acts = Vec::new();
        self.pump(now, &mut acts);
        acts
    }

    /// Der Startaufruf selbst ist gescheitert (GW-008/AK3).
    pub fn start_failed(&mut self, error: String, now: u64) -> Vec<Action> {
        let mut acts = Vec::new();
        if let Some(sw) = self.switch.take() {
            self.fail_waiting(sw.to, Rejection::StartFailed(error.clone()), &mut acts);
            acts.push(Action::SwitchEnded {
                to: sw.to,
                error: Some(error),
            });
        }
        self.started_by_us = None;
        self.pump(now, &mut acts);
        acts
    }

    /// Beobachteter Zustand des Servers; `error` ist die letzte Meldung bei einem Absturz.
    pub fn observe(&mut self, obs: Observed, error: Option<String>, now: u64) -> Vec<Action> {
        let mut acts = Vec::new();
        let was_ready = self.ready_preset();
        match &obs {
            Observed::Up { preset, ready } => {
                if let Some(sw) = &mut self.switch
                    && *preset == Some(sw.to)
                {
                    sw.saw_up = true;
                }
                if *ready && was_ready != *preset {
                    self.ready_since = now;
                    self.idle_stop_sent = false;
                    self.by_gateway = match self.restart_origin.take() {
                        Some(origin) => origin,
                        None => preset.is_some() && self.started_by_us == *preset,
                    };
                    self.last_activity = now;
                }
            }
            Observed::Down => {
                let failed = self
                    .switch
                    .as_ref()
                    .is_some_and(|sw| sw.stage == Stage::Starting && sw.saw_up);
                if failed && let Some(sw) = self.switch.take() {
                    let msg = error
                        .clone()
                        .unwrap_or_else(|| "die Engine hat sich beendet".to_string());
                    self.fail_waiting(sw.to, Rejection::StartFailed(msg.clone()), &mut acts);
                    acts.push(Action::SwitchEnded {
                        to: sw.to,
                        error: Some(msg),
                    });
                    self.started_by_us = None;
                }
                if self.switch.is_none() {
                    self.started_by_us = None;
                    self.restart_origin = None;
                }
                self.by_gateway = false;
            }
            Observed::Stopping => {}
        }
        self.obs = obs;
        self.pump(now, &mut acts);
        acts
    }

    /// Stillstand (GW-022/AK4): laufende Anfragen abbrechen, den Server beenden und dasselbe
    /// Preset neu starten. Neue Anfragen warten wie bei einem Wechsel.
    pub fn restart(&mut self, now: u64) -> Vec<Action> {
        let mut acts = Vec::new();
        let Some(preset) = self.ready_preset() else {
            return acts;
        };
        if self.switch.is_some() {
            return acts;
        }
        for id in std::mem::take(&mut self.inflight) {
            acts.push(Action::Stalled(id));
        }
        acts.push(Action::Stop(StopReason::Stall));
        self.restart_origin = Some(self.by_gateway);
        self.switch = Some(Switch {
            to: preset,
            stage: Stage::Stopping,
            deadline: None,
            saw_up: false,
        });
        self.pump(now, &mut acts);
        acts
    }

    /// Fristen prüfen.
    pub fn tick(&mut self, now: u64) -> Vec<Action> {
        let mut acts = Vec::new();
        if let Some(sw) = &self.switch
            && let Some(deadline) = sw.deadline
            && now >= deadline
        {
            match sw.stage {
                Stage::Draining => {
                    // GW-006/AK2: Frist abgelaufen, noch laufende Anfragen abbrechen
                    for id in std::mem::take(&mut self.inflight) {
                        acts.push(Action::Abort(id));
                    }
                }
                Stage::Starting => {
                    // GW-008/AK2: Ladefrist abgelaufen
                    let to = sw.to;
                    self.switch = None;
                    self.fail_waiting(to, Rejection::LoadTimeout, &mut acts);
                    acts.push(Action::SwitchEnded {
                        to,
                        error: Some("nicht innerhalb der Ladefrist bereit".into()),
                    });
                }
                Stage::Stopping => {}
            }
        }
        self.pump(now, &mut acts);
        self.check_idle(now, &mut acts);
        acts
    }

    fn fail_waiting(&mut self, target: Uuid, why: Rejection, acts: &mut Vec<Action>) {
        let (failed, keep): (VecDeque<_>, VecDeque<_>) = std::mem::take(&mut self.queue)
            .into_iter()
            .partition(|w| w.target == target);
        self.queue = keep;
        for w in failed {
            acts.push(Action::Reject(w.id, why.clone()));
        }
    }

    fn forward(&mut self, id: ReqId, acts: &mut Vec<Action>) {
        self.inflight.insert(id);
        acts.push(Action::Forward(id));
    }

    /// Wechsel vorantreiben und wartende Anfragen in Reihenfolge bedienen.
    fn pump(&mut self, now: u64, acts: &mut Vec<Action>) {
        for _ in 0..1_000 {
            if !self.step(now, acts) {
                break;
            }
        }
    }

    /// Ein Schritt; wahr, wenn sich etwas geändert hat.
    fn step(&mut self, now: u64, acts: &mut Vec<Action>) -> bool {
        // Wechsel voranbringen
        if let Some(sw) = self.switch.clone() {
            match sw.stage {
                Stage::Draining if self.obs == Observed::Down => {
                    self.begin_start(sw.to, now, acts);
                    return true;
                }
                Stage::Draining if self.inflight.is_empty() => {
                    acts.push(Action::Stop(StopReason::Switch));
                    self.set_stage(Stage::Stopping, None);
                    return true;
                }
                Stage::Stopping if self.obs == Observed::Down => {
                    self.begin_start(sw.to, now, acts);
                    return true;
                }
                Stage::Starting if self.ready_preset() == Some(sw.to) => {
                    // GW-005/AK3: alle Wartenden für das Ziel gemeinsam
                    self.switch = None;
                    let (go, keep): (VecDeque<_>, VecDeque<_>) = std::mem::take(&mut self.queue)
                        .into_iter()
                        .partition(|w| w.target == sw.to);
                    self.queue = keep;
                    for w in go {
                        self.forward(w.id, acts);
                    }
                    acts.push(Action::SwitchEnded {
                        to: sw.to,
                        error: None,
                    });
                    return true;
                }
                _ => {}
            }
        }
        let Some(front) = self.queue.front().cloned() else {
            return false;
        };
        // GW-004/AK4, GW-005/AK1: das laufende Modell
        if self.switch.is_none() && self.ready_preset() == Some(front.target) {
            self.queue.pop_front();
            self.forward(front.id, acts);
            return true;
        }
        if self.switch.is_some() {
            if self.config.retry_after {
                self.queue.pop_front();
                acts.push(Action::Reject(front.id, Rejection::Switching));
                return true;
            }
            return false;
        }
        // Prozess des Ziels lebt schon, ist aber nicht bereit: auf ihn warten
        if let Observed::Up {
            preset: Some(p),
            ready: false,
        } = self.obs
            && p == front.target
        {
            self.switch = Some(Switch {
                to: p,
                stage: Stage::Starting,
                deadline: Some(now.saturating_add(self.config.load_ms)),
                saw_up: true,
            });
            return true;
        }
        // GW-011/AK1: Sperre hält das laufende Modell
        if self.locked && self.obs != Observed::Down {
            self.queue.pop_front();
            acts.push(Action::Reject(front.id, Rejection::Locked));
            return true;
        }
        // GW-009/AK1: Mindesthaltezeit
        if self.ready_preset().is_some()
            && now < self.ready_since.saturating_add(self.config.min_hold_ms)
        {
            if self.config.retry_after {
                self.queue.pop_front();
                acts.push(Action::Reject(front.id, Rejection::Switching));
                return true;
            }
            return false;
        }
        // Wechsel beginnen: erst abarbeiten, dann beenden, dann starten (GW-004/AK2)
        let from = match self.obs {
            Observed::Up { preset, .. } => preset,
            _ => None,
        };
        acts.push(Action::SwitchBegan {
            from,
            to: front.target,
        });
        let stage = if self.obs == Observed::Down {
            Stage::Stopping
        } else {
            Stage::Draining
        };
        self.switch = Some(Switch {
            to: front.target,
            stage,
            deadline: (stage == Stage::Draining).then(|| now.saturating_add(self.config.drain_ms)),
            saw_up: false,
        });
        true
    }

    fn set_stage(&mut self, stage: Stage, deadline: Option<u64>) {
        if let Some(sw) = &mut self.switch {
            sw.stage = stage;
            sw.deadline = deadline;
        }
    }

    fn begin_start(&mut self, to: Uuid, now: u64, acts: &mut Vec<Action>) {
        acts.push(Action::Start(to));
        self.started_by_us = Some(to);
        self.set_stage(
            Stage::Starting,
            Some(now.saturating_add(self.config.load_ms)),
        );
    }

    /// GW-009/AK2, AK3: Leerlauf beendet nur einen vom Endpunkt gestarteten Server.
    fn check_idle(&mut self, now: u64, acts: &mut Vec<Action>) {
        let Some(idle) = self.config.idle_ms else {
            return;
        };
        if self.by_gateway
            && !self.idle_stop_sent
            && self.ready_preset().is_some()
            && self.queue.is_empty()
            && self.inflight.is_empty()
            && self.switch.is_none()
            && now >= self.last_activity.saturating_add(idle)
        {
            self.idle_stop_sent = true;
            acts.push(Action::Stop(StopReason::Idle));
        }
    }
}
