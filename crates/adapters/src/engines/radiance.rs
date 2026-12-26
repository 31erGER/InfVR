//! Adapter für Radiance ab 2.0 (ENG-004, ENG-012, ENG-013).
//!
//! Radiance liest seine Einstellungen aus einer YAML-Datei (`radiance --config FILE`,
//! Prüfung mit `--check`). Das Schema stammt aus `radiance --help`, das die Ebenen der
//! Datei und ihre Schlüssel als Text aufführt; ein strukturiertes Format gibt es nicht.
//! Belegt an Radiance 2.7.0 (Image `stilldeadcode/radiance:2.7.0`, 09.12.2026).

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use infvr_core::catalog::{FormatMatcher, ModelFormat, hf_folder_format};
use infvr_core::engine::{AdapterProfile, Delivery, EngineInstallation};
use infvr_core::gateway::ModelNames;
use infvr_core::schema::{ParamDef, ParamSchema, SchemaSource, SectionDef, ValueType};
use infvr_core::settings::{LaunchSettings, ParamPath};

use super::{
    DetectError, Detection, EngineAdapter, KvCacheMetric, SchemaReadError, ThroughputMetric,
};
use crate::run::Fingerprint;
use crate::runner::Runner;

const RECIPE: &str = include_str!("../../assets/radiance-recipe.toml");
const OVERLAY: &str = include_str!("../../assets/radiance-overlay.toml");
/// `--help` startet keine GPU und kein Netz; gemessen unter einer Sekunde.
const TIMEOUT: Duration = Duration::from_secs(15);
/// Kennzeichen der Hilfeausgabe ab 2.0 (Konfigurationsdatei statt Flags).
const USAGE: &str = "usage: radiance --config";

#[derive(Debug, Clone, Copy, Default)]
pub struct RadianceAdapter;

impl EngineAdapter for RadianceAdapter {
    fn profile(&self) -> AdapterProfile {
        AdapterProfile {
            kind: "radiance".into(),
            title: "Radiance".into(),
            launcher_args: vec![],
            delivery: Delivery::ConfigFile {
                flag: "--config".into(),
            },
            // Anleitung (GUIDE.md): /health antwortet ohne API-Schlüssel.
            health_path: "/health".into(),
            // Länger als die Frist, die Radiance beim Beenden laufenden Anfragen lässt
            // (scheduler.drain-timeout, Vorgabe 30 s laut --help).
            default_stop_grace_ms: 40_000,
            default_env: BTreeMap::new(),
            host_param: Some(ParamPath::section("server", "host")),
            port_param: Some(ParamPath::section("server", "port")),
            // Vorgaben laut Anleitung (GUIDE.md): 127.0.0.1, 8000
            default_host: "127.0.0.1".into(),
            default_port: 8000,
            check_args: vec!["--check".into()],
            config_export: None,
            // --help: „api-key-env: NAME  read the API key from the named environment variable“
            secret_env_params: vec![(
                ParamPath::section("server", "api-key"),
                ParamPath::section("server", "api-key-env"),
            )],
            // --help 2.7.0: „models: NAME: the model id requests name“, „aliases: [NAME, ...]
            // more ids for this model“ (GW-013/AK1), „model: PATH“ (MDL-011/AK1)
            model_names: ModelNames::Instances {
                section: "models".into(),
                aliases: Some("aliases".into()),
                model: Some("model".into()),
            },
            own_model_switching: true,
        }
    }

    /// GW-013/AK2: --help 2.7.0: „groups: NAME: {exclusive: [A, B, ...]} never resident at
    /// the same time“ und je Modell „park: ram|disk|unload“. Einträge ohne Modelldatei
    /// (`pool:`) laden nichts und bleiben außen vor.
    fn single_model_values(
        &self,
        settings: &LaunchSettings,
    ) -> BTreeMap<ParamPath, serde_json::Value> {
        let models: Vec<String> = settings
            .values
            .keys()
            .filter(|p| p.section == "models" && p.name == "model")
            .filter_map(|p| p.instance.clone())
            .collect();
        let mut out = BTreeMap::new();
        if models.len() < 2 {
            return out;
        }
        for m in &models {
            out.insert(
                ParamPath::instance("models", m.clone(), "park"),
                serde_json::Value::String("unload".into()),
            );
        }
        out.insert(
            ParamPath::instance("groups", "infvr", "exclusive"),
            serde_json::Value::Array(models.into_iter().map(serde_json::Value::String).collect()),
        );
        out
    }

    /// Erkennt Radiance an seiner Hilfeausgabe. Radiance selbst kennt kein `--version`;
    /// die Version liefert das Startskript eines über das Produkt bezogenen Radiance,
    /// sonst bleibt sie leer.
    fn detect_in(&self, run: &dyn Runner) -> Result<Detection, DetectError> {
        let help = run.engine(&["--help"], &BTreeMap::new(), TIMEOUT)?;
        if !help.stdout.contains(USAGE) {
            return Err(DetectError::NotThisEngine {
                program: run.describe(),
                cause: format!(
                    "keine Hilfeausgabe von Radiance ab 2.0 ({:?} fehlt; letzte Zeile: {:?})",
                    USAGE,
                    help.last_line()
                ),
            });
        }
        let version = run
            .engine(&["--version"], &BTreeMap::new(), TIMEOUT)
            .ok()
            .filter(|out| out.success())
            .and_then(|out| {
                out.stdout
                    .lines()
                    .find_map(|l| l.trim().strip_prefix("radiance ").map(str::to_string))
            })
            .and_then(|v| infvr_core::prereq::extract_version(&v))
            // ENG-032/AK6: Ein Image nennt seine Version nur in der Marke
            .or_else(|| {
                let image = run.local_program().is_none().then(|| run.describe())?;
                let (_, tag) = image.rsplit_once(':')?;
                infvr_core::prereq::extract_version(tag)
            })
            .unwrap_or_default();
        Ok(Detection { version })
    }

    fn fingerprint(&self, install: &EngineInstallation) -> String {
        Fingerprint::default()
            .with(install.program.as_bytes())
            .with_file_meta(Path::new(&install.program))
            .hex()
    }

    fn read_schema_in(
        &self,
        run: &dyn Runner,
        env: &BTreeMap<String, String>,
    ) -> Result<ParamSchema, SchemaReadError> {
        let fail = |primary: String| SchemaReadError {
            primary,
            fallback: None,
        };
        let out = run
            .engine(&["--help"], env, TIMEOUT)
            .map_err(|e| fail(e.to_string()))?;
        if !out.success() {
            return Err(fail(format!(
                "--help endete mit Exit-Code {:?}: {}",
                out.code,
                out.last_line()
            )));
        }
        parse_radiance_help(&out.stdout).map_err(fail)
    }

    fn default_overlay(&self) -> Option<&'static str> {
        Some(OVERLAY)
    }

    fn default_recipe(&self) -> Option<&'static str> {
        Some(RECIPE)
    }

    /// --help: „model: PATH  the .rad container, a checkpoint served as it stands, or a
    /// Hugging Face repo id“.
    fn model_formats(&self) -> Vec<ModelFormat> {
        vec![
            ModelFormat {
                id: "rad".into(),
                title: "Radiance-Container (.rad)".into(),
                matcher: FormatMatcher::Extension(".rad".into()),
            },
            hf_folder_format(),
        ]
    }

    // Belegt am Image stilldeadcode/radiance:2.10.0 (23.12.2026, Modell resident):
    // `GET /v1/models` meldet je Eintrag `max_model_len`; es gibt keinen `/slots`.
    fn context_models_path(&self) -> Option<&'static str> {
        Some("/v1/models")
    }

    // Belegt (Codeberg-Issue #376, 03.11.2026; Zähler im Image 2.10.0 enthalten):
    // `GET /metrics` meldet `radiance:decode_tokens_total`, die je Schritt erzeugten
    // Tokens – der Dienst bildet daraus die Rate. Der vLLM-artige
    // `vllm:generation_tokens_total` zählt erst beim Beenden einer Anfrage.
    fn throughput_metric(&self) -> Option<ThroughputMetric> {
        Some(ThroughputMetric {
            path: "/metrics",
            counter: "radiance:decode_tokens_total",
        })
    }

    // Belegt am Image stilldeadcode/radiance:2.10.0 (23.12.2026, Modell resident):
    // `GET /metrics` meldet `radiance:kv_cache_max_bytes` (Höchstbelegung, eine
    // Karte) und `radiance:kv_cache_max_tokens`; der Endpunkt antwortet auch
    // vom Rechner aus, anders als die loopback-only Admin-Routen.
    fn kv_cache_metric(&self) -> Option<KvCacheMetric> {
        Some(KvCacheMetric {
            path: "/metrics",
            bytes: "radiance:kv_cache_max_bytes",
            tokens: "radiance:kv_cache_max_tokens",
        })
    }
}

// ---------------------------------------------------------------------------------------
// Hilfeausgabe lesen
// ---------------------------------------------------------------------------------------

/// Ein Eintrag der obersten Ebene, solange seine Zeilen gelesen werden.
struct Block {
    name: String,
    help: String,
    params: Vec<ParamDef>,
    /// frei benannte Einträge (`NAME:`) – ein wiederholbarer Abschnitt
    repeatable: bool,
    /// frei benannte Einträge ohne beschriebene Schlüssel (`PLUGIN: {KEY: VALUE, ...}`)
    free_form: bool,
}

/// Liest das Schema aus der Hilfeausgabe von Radiance (ENG-003).
///
/// Aufbau (2.7.0): Nach einer Einleitung folgen die Ebenen der Datei ohne Einzug
/// (`server:`), ihre Schlüssel mit zwei Leerzeichen Einzug in der Form
/// `schluessel: TYP   Beschreibung`, Fortsetzungen der Beschreibung weit eingerückt. Frei
/// benannte Einträge stehen als `NAME:` (Schlüssel darunter mit vier Leerzeichen) oder
/// `NAME: {schluessel: TYP, ...}`. Ein Schlüssel mit Typ ohne Einzug gehört zur obersten
/// Ebene. Zeilen, die keinem dieser Muster folgen, werden samt Fortsetzung übergangen.
///
/// Typen: `true|false` → Wahrheitswert, Wortalternativen → Auswahl, `N` → Ganzzahl,
/// `F` → Zahl, `[X, ...]` → Liste; was mehrere Formen zulässt (`all | [N, ...]`,
/// `{…}`, `JSON`) → beliebiger Wert; alle übrigen Kürzel (`S`, `MODE`, `DURATION`, …) sind
/// mehrdeutig oder frei und bleiben Text (ENG-003/AK4).
pub fn parse_radiance_help(text: &str) -> Result<ParamSchema, String> {
    let lines: Vec<&str> = text.lines().collect();
    let start = lines
        .iter()
        .position(|l| is_level_line(l))
        .ok_or("keine Ebenen der Konfigurationsdatei in der Hilfeausgabe gefunden")?;

    let mut top: Vec<ParamDef> = Vec::new();
    let mut sections: Vec<SectionDef> = Vec::new();
    let mut block: Option<Block> = None;
    // wohin Fortsetzungszeilen gehören; `None` übergeht sie
    let mut last: Option<Target> = None;

    for line in lines.iter().skip(start) {
        let indent = line.len() - line.trim_start().len();
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        match indent {
            0 => {
                finish(block.take(), &mut top, &mut sections);
                last = None;
                let Some((name, spec, help)) = key_line(trimmed) else {
                    continue;
                };
                match spec {
                    Some(spec) => {
                        top.push(param(name, &spec, help));
                        last = Some(Target::Top);
                    }
                    None => {
                        block = Some(Block {
                            name: name.to_string(),
                            help,
                            params: Vec::new(),
                            repeatable: false,
                            free_form: false,
                        });
                        last = Some(Target::BlockHelp);
                    }
                }
            }
            2 | 4 => {
                last = None;
                let Some(b) = block.as_mut() else {
                    continue;
                };
                let Some((name, spec, help)) = key_line(trimmed) else {
                    continue;
                };
                if indent == 4 {
                    if b.repeatable && !b.free_form {
                        if let Some(spec) = spec {
                            b.params.push(param(name, &spec, help));
                            last = Some(Target::Block);
                        }
                    }
                    continue;
                }
                if is_placeholder(name) {
                    b.repeatable = true;
                    match spec.as_deref().map(brace_entries) {
                        None => {}
                        Some(Some(entries)) => {
                            for (key, ty) in entries {
                                b.params.push(param(&key, &ty, help.clone()));
                            }
                        }
                        Some(None) => {
                            b.free_form = true;
                            append(&mut b.help, &help);
                            last = Some(Target::BlockHelp);
                        }
                    }
                    continue;
                }
                if let Some(spec) = spec {
                    b.params.push(param(name, &spec, help));
                    last = Some(Target::Block);
                }
            }
            _ => {
                // Fortsetzung der Beschreibung
                match (&last, block.as_mut()) {
                    (Some(Target::Top), _) => {
                        if let Some(p) = top.last_mut() {
                            append(&mut p.help, trimmed);
                        }
                    }
                    (Some(Target::Block), Some(b)) => {
                        if let Some(p) = b.params.last_mut() {
                            append(&mut p.help, trimmed);
                        }
                    }
                    (Some(Target::BlockHelp), Some(b)) => append(&mut b.help, trimmed),
                    _ => {}
                }
            }
        }
    }
    finish(block.take(), &mut top, &mut sections);

    if !top.is_empty() {
        sections.insert(
            0,
            SectionDef {
                key: String::new(),
                repeatable: false,
                params: top,
            },
        );
    }
    if sections.iter().all(|s| s.params.is_empty()) {
        return Err("keine Schlüssel in der Hilfeausgabe gefunden".into());
    }
    Ok(ParamSchema {
        sections,
        source: SchemaSource::HelpOutput,
    })
}

enum Target {
    Top,
    Block,
    BlockHelp,
}

fn finish(block: Option<Block>, top: &mut Vec<ParamDef>, sections: &mut Vec<SectionDef>) {
    let Some(b) = block else {
        return;
    };
    if b.free_form || b.params.is_empty() {
        // frei aufgebauter Eintrag (z. B. `defaults:`, `plugin-options:`): ein JSON-Objekt
        top.push(ParamDef {
            help: b.help,
            ..ParamDef::new(b.name, ValueType::JsonObject)
        });
    } else {
        sections.push(SectionDef {
            key: b.name,
            repeatable: b.repeatable,
            params: b.params,
        });
    }
}

fn append(help: &mut String, more: &str) {
    if more.is_empty() {
        return;
    }
    if !help.is_empty() {
        help.push(' ');
    }
    help.push_str(more);
}

fn is_level_line(line: &str) -> bool {
    line.strip_suffix(':').is_some_and(is_key)
}

fn is_key(s: &str) -> bool {
    let mut chars = s.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn is_placeholder(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_uppercase() || c == '_')
}

/// `schluessel: TYP   Beschreibung`. Ein Typ folgt dem Doppelpunkt nach genau einem
/// Leerzeichen; mehrere Leerzeichen leiten nur eine Beschreibung ein.
fn key_line(line: &str) -> Option<(&str, Option<String>, String)> {
    let (name, rest) = line.split_once(':')?;
    if !(is_key(name) || is_placeholder(name)) {
        return None;
    }
    if rest.is_empty() {
        return Some((name, None, String::new()));
    }
    let after = rest.strip_prefix(' ')?;
    if after.starts_with(' ') {
        return Some((name, None, after.trim().to_string()));
    }
    let (spec, help) = split_spec(after);
    Some((name, Some(spec), help))
}

/// Trennt die Typangabe von der Beschreibung: ein Wort oder ein geklammerter Ausdruck,
/// weitere Formen mit ` | ` angehängt.
fn split_spec(text: &str) -> (String, String) {
    let (mut spec, mut rest) = take_token(text);
    while let Some(more) = rest.strip_prefix(" | ") {
        let (token, after) = take_token(more);
        spec = format!("{spec} | {token}");
        rest = after;
    }
    (spec, rest.trim().to_string())
}

fn take_token(text: &str) -> (String, &str) {
    if text.starts_with('[') || text.starts_with('{') {
        let mut depth = 0usize;
        for (i, c) in text.char_indices() {
            match c {
                '[' | '{' => depth += 1,
                ']' | '}' => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        let end = i + c.len_utf8();
                        return (
                            text.get(..end).unwrap_or(text).to_string(),
                            text.get(end..).unwrap_or(""),
                        );
                    }
                }
                _ => {}
            }
        }
        return (text.to_string(), "");
    }
    let end = text.find(char::is_whitespace).unwrap_or(text.len());
    (
        text.get(..end).unwrap_or(text).to_string(),
        text.get(end..).unwrap_or(""),
    )
}

/// Schlüssel eines geklammerten Eintrags (`{together: [A, B, ...]}`); `None`, wenn die
/// Schlüssel selbst frei sind (`{KEY: VALUE, ...}`).
fn brace_entries(spec: &str) -> Option<Vec<(String, String)>> {
    let inner = spec.strip_prefix('{')?.strip_suffix('}')?;
    let mut out = Vec::new();
    for part in split_top_level(inner) {
        let (key, ty) = part.split_once(':')?;
        let key = key.trim();
        if !is_key(key) {
            return None;
        }
        out.push((key.to_string(), ty.trim().to_string()));
    }
    (!out.is_empty()).then_some(out)
}

fn split_top_level(text: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut current = String::new();
    for c in text.chars() {
        match c {
            '[' | '{' => depth += 1,
            ']' | '}' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                parts.push(std::mem::take(&mut current));
                continue;
            }
            _ => {}
        }
        current.push(c);
    }
    if !current.trim().is_empty() {
        parts.push(current);
    }
    parts
}

fn param(name: &str, spec: &str, help: String) -> ParamDef {
    ParamDef {
        help,
        ..ParamDef::new(name, value_type(spec))
    }
}

fn value_type(spec: &str) -> ValueType {
    let is_word = |w: &str| {
        !w.is_empty()
            && w.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
    };
    let is_list = spec.starts_with('[')
        && spec.ends_with(", ...]")
        && !spec.contains(" | ")
        && !spec.contains('{');
    if is_list {
        return ValueType::StringList;
    }
    if spec == "true|false" {
        return ValueType::Bool { negation: None };
    }
    if spec.contains(" | ") || spec.contains('{') || spec.contains('[') || spec == "JSON" {
        return ValueType::Any;
    }
    let words: Vec<&str> = spec.split('|').collect();
    if words.len() > 1 && words.iter().all(|w| is_word(w)) {
        return ValueType::Enum {
            choices: words.iter().map(|w| w.to_string()).collect(),
        };
    }
    match spec {
        "N" => ValueType::Integer,
        "F" => ValueType::Float,
        _ => ValueType::String,
    }
}
