//! Befehl aus Einstellungen bauen und Befehlszeilen wieder einlesen
//! (FLAG-005, FLAG-006, FLAG-008, FLAG-010).
//!
//! Gilt für Engines, die ihre Parameter als Kommandozeilen-Flags erwarten. Das Wissen, wie
//! eine Engine aufgerufen wird, steckt im [`CliLayout`] des Adapters, nicht hier.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::schema::{ParamDef, ParamSchema, ValueType};
use crate::settings::{LaunchSettings, ParamPath};
use crate::shell::{self, SplitError, Token};

/// Wie ein Adapter das Modell übergibt (ENG-004/AK2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "flag", rename_all = "snake_case")]
#[derive(ts_rs::TS)]
#[ts(export)]
pub enum ModelArg {
    /// erstes Positionsargument nach dem Startbefehl, z. B. `vllm serve <modell>`
    Positional,
    /// eigenes Flag, z. B. `--model <modell>`
    Flag(String),
    /// Modell steckt im Schema (z. B. in einem wiederholbaren Abschnitt)
    None,
}

/// Aufrufform einer Kommandozeilen-Engine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CliLayout {
    /// Programm und feste Argumente, z. B. `["/opt/venv/bin/vllm", "serve"]`.
    pub launcher: Vec<String>,
    pub model: ModelArg,
    /// Werte stehen immer als eigenes Argument, auch negative (ENG-031/AK6)
    pub separate_values: bool,
}

/// Einteilung der Vorschau, nach der die Oberfläche färbt (FLAG-008/AK2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[derive(ts_rs::TS)]
#[ts(export)]
pub enum SegmentKind {
    Env,
    Program,
    Model,
    Flag,
    Value,
    Raw,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct Segment {
    pub kind: SegmentKind,
    pub text: String,
}

/// Der auszuführende Befehl: Programm, einzeln übergebene Argumente und Umgebung
/// (PROC-001/AK1, AK2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandSpec {
    pub env: BTreeMap<String, String>,
    pub program: String,
    pub args: Vec<String>,
    pub segments: Vec<Segment>,
}

impl CommandSpec {
    pub(crate) fn from_segments(segments: Vec<Segment>, env: BTreeMap<String, String>) -> Self {
        let mut words = segments
            .iter()
            .filter(|s| s.kind != SegmentKind::Env)
            .map(|s| s.text.clone());
        let program = words.next().unwrap_or_default();
        CommandSpec {
            env,
            program,
            args: words.collect(),
            segments,
        }
    }

    /// Befehlsvorschau als POSIX-Shell-Zeile (FLAG-006/AK3).
    pub fn to_shell_line(&self) -> String {
        self.segments
            .iter()
            .map(|s| match s.kind {
                SegmentKind::Env => match s.text.split_once('=') {
                    Some((name, value)) => format!("{name}={}", shell::quote(value)),
                    None => shell::quote(&s.text),
                },
                _ => shell::quote(&s.text),
            })
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// Fehler beim Bauen eines Befehls; ein solcher Befehl wird nie gestartet (FLAG-009/AK4).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum BuildError {
    #[error("Startbefehl ist leer")]
    EmptyLauncher,
    #[error("ungültiger Name einer Umgebungsvariable: {0:?}")]
    InvalidEnvName(String),
    #[error("ungültige Modellangabe {0:?}")]
    InvalidModel(String),
    #[error("diese Engine nimmt keine gesonderte Modellangabe")]
    ModelNotSupported,
    #[error("{0} ist im Schema der Engine nicht enthalten")]
    UnknownParam(ParamPath),
    #[error("{path}: ungültiger Wert ({reason})")]
    InvalidValue { path: ParamPath, reason: String },
    #[error("{0}: der Wert lässt sich auf der Kommandozeile nicht ausdrücken")]
    NotRepresentable(ParamPath),
    #[error("Ort der Konfigurationsdatei fehlt")]
    MissingConfigPath,
}

/// Fehler beim Einlesen einer Befehlszeile (FLAG-010/AK3). Positionen sind 0-basierte
/// Zeichenindizes; die Meldung nennt die 1-basierte Spalte.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CommandParseError {
    #[error("{0}")]
    Shell(#[from] SplitError),
    #[error("Spalte {}: erwartet wird der Startbefehl {expected:?}", .position + 1)]
    LauncherMismatch { expected: String, position: usize },
    #[error("Spalte {}: {flag} erwartet einen Wert", .position + 1)]
    MissingValue { flag: String, position: usize },
    #[error("Spalte {}: {flag} nimmt keinen Wert", .position + 1)]
    ValueNotAllowed { flag: String, position: usize },
    #[error("Spalte {}: {flag}: ungültiger Wert {value:?} ({reason})", .position + 1)]
    InvalidValue {
        flag: String,
        value: String,
        reason: String,
        position: usize,
    },
}

pub(crate) fn is_env_name(name: &str) -> bool {
    let mut chars = name.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

pub(crate) fn env_segments(env: &BTreeMap<String, String>) -> Result<Vec<Segment>, BuildError> {
    env.iter()
        .map(|(name, value)| {
            if is_env_name(name) {
                Ok(Segment {
                    kind: SegmentKind::Env,
                    text: format!("{name}={value}"),
                })
            } else {
                Err(BuildError::InvalidEnvName(name.clone()))
            }
        })
        .collect()
}

pub(crate) fn launcher_segments(launcher: &[String]) -> Result<Vec<Segment>, BuildError> {
    if launcher.first().is_none_or(String::is_empty) {
        return Err(BuildError::EmptyLauncher);
    }
    Ok(launcher
        .iter()
        .map(|w| Segment {
            kind: SegmentKind::Program,
            text: w.clone(),
        })
        .collect())
}

fn seg(kind: SegmentKind, text: impl Into<String>) -> Segment {
    Segment {
        kind,
        text: text.into(),
    }
}

/// Prüft einen Wert gegen den Werttyp eines Parameters und liefert seine Textform für
/// skalare Typen.
pub(crate) fn check_value(
    path: &ParamPath,
    def: &ParamDef,
    value: &Value,
) -> Result<(), BuildError> {
    let invalid = |reason: &str| BuildError::InvalidValue {
        path: path.clone(),
        reason: reason.to_string(),
    };
    match &def.value_type {
        ValueType::Bool { .. } if value.is_boolean() => Ok(()),
        ValueType::Bool { .. } => Err(invalid("Wahrheitswert erwartet")),
        ValueType::Integer if value.is_i64() => Ok(()),
        ValueType::Integer => Err(invalid("Ganzzahl erwartet")),
        ValueType::Float => match value.as_f64() {
            Some(f) if f.is_finite() => Ok(()),
            _ => Err(invalid("Zahl erwartet")),
        },
        ValueType::String if value.is_string() => Ok(()),
        ValueType::String => Err(invalid("Text erwartet")),
        ValueType::Enum { choices } => match value.as_str() {
            Some(s) if choices.iter().any(|c| c == s) => Ok(()),
            _ => Err(invalid(&format!("einer von {}", choices.join(", ")))),
        },
        ValueType::StringList => match value.as_array() {
            Some(items) if !items.is_empty() && items.iter().all(Value::is_string) => Ok(()),
            _ => Err(invalid("nicht leere Liste von Texten erwartet")),
        },
        ValueType::JsonObject if value.is_object() || value.is_array() => Ok(()),
        ValueType::JsonObject => Err(invalid("JSON-Objekt oder -Liste erwartet")),
        ValueType::Any if value.is_null() => Err(invalid("Wert fehlt")),
        ValueType::Any => Ok(()),
    }
}

/// Textform eines skalaren Werts (nach [`check_value`]).
fn scalar_text(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Number(n) => match (n.as_i64(), n.as_f64()) {
            (Some(i), _) => i.to_string(),
            (None, Some(f)) => f.to_string(),
            _ => n.to_string(),
        },
        other => other.to_string(),
    }
}

/// Flag und Wert; Werte, die mit `-` beginnen, werden angehängt (`--flag=-1`), damit die
/// Engine sie nicht für ein Flag hält – außer sie kennt nur getrennte Argumente
/// (`separate`, ENG-031/AK6).
fn flag_with_value(name: &str, text: String, separate: bool) -> Vec<Segment> {
    if text.starts_with('-') && !separate {
        vec![seg(SegmentKind::Flag, format!("{name}={text}"))]
    } else {
        vec![seg(SegmentKind::Flag, name), seg(SegmentKind::Value, text)]
    }
}

fn render(
    path: &ParamPath,
    def: &ParamDef,
    value: &Value,
    separate: bool,
) -> Result<Vec<Segment>, BuildError> {
    check_value(path, def, value)?;
    match &def.value_type {
        ValueType::Bool { negation } => match (value.as_bool(), negation) {
            (Some(true), _) => Ok(vec![seg(SegmentKind::Flag, &def.name)]),
            (_, Some(neg)) => Ok(vec![seg(SegmentKind::Flag, neg)]),
            (_, None) => Err(BuildError::NotRepresentable(path.clone())),
        },
        ValueType::StringList => {
            let items: Vec<&str> = value
                .as_array()
                .map(|a| a.iter().filter_map(Value::as_str).collect())
                .unwrap_or_default();
            if items.iter().any(|i| i.starts_with('-')) {
                return Err(BuildError::NotRepresentable(path.clone()));
            }
            let mut out = vec![seg(SegmentKind::Flag, &def.name)];
            out.extend(items.into_iter().map(|i| seg(SegmentKind::Value, i)));
            Ok(out)
        }
        ValueType::JsonObject => Ok(flag_with_value(&def.name, value.to_string(), separate)),
        ValueType::Any if value.is_object() || value.is_array() => {
            Ok(flag_with_value(&def.name, value.to_string(), separate))
        }
        _ => Ok(flag_with_value(&def.name, scalar_text(value), separate)),
    }
}

/// Baut den Befehl aus den Einstellungen. Nur gesetzte Parameter werden übergeben
/// (FLAG-005); Freitext-Argumente stehen am Ende (FLAG-008/AK1). Die Reihenfolge ist durch
/// die Sortierung der Parameterpfade festgelegt (FLAG-006/AK2).
pub fn build_cli(
    settings: &LaunchSettings,
    schema: &ParamSchema,
    layout: &CliLayout,
) -> Result<CommandSpec, BuildError> {
    let mut segments = env_segments(&settings.env)?;
    segments.extend(launcher_segments(&layout.launcher)?);

    if let Some(model) = &settings.model_ref {
        if model.is_empty() || model.starts_with('-') {
            return Err(BuildError::InvalidModel(model.clone()));
        }
        match &layout.model {
            ModelArg::Positional => segments.push(seg(SegmentKind::Model, model)),
            ModelArg::Flag(flag) => {
                segments.push(seg(SegmentKind::Flag, flag));
                segments.push(seg(SegmentKind::Model, model));
            }
            ModelArg::None => return Err(BuildError::ModelNotSupported),
        }
    }

    for (path, value) in &settings.values {
        if !path.section.is_empty() || path.instance.is_some() {
            return Err(BuildError::UnknownParam(path.clone()));
        }
        let def = schema
            .find("", &path.name)
            .ok_or_else(|| BuildError::UnknownParam(path.clone()))?;
        segments.extend(render(path, def, value, layout.separate_values)?);
    }

    segments.extend(settings.raw_extra.iter().map(|r| seg(SegmentKind::Raw, r)));
    Ok(CommandSpec::from_segments(segments, settings.env.clone()))
}

/// Liest eine Befehlszeile ein: Umgebungsvariablen am Anfang, Startbefehl, Modell, bekannte
/// Flags in die Werte, alles Unbekannte verlustfrei in die Freitext-Argumente (FLAG-010).
pub fn parse_cli(
    line: &str,
    schema: &ParamSchema,
    layout: &CliLayout,
) -> Result<LaunchSettings, CommandParseError> {
    let tokens = shell::split_tokens(line)?;
    let mut settings = LaunchSettings::default();
    let mut idx = 0;

    while let Some(t) = tokens.get(idx) {
        match t.text.split_once('=') {
            Some((name, value)) if is_env_name(name) => {
                settings.env.insert(name.to_string(), value.to_string());
                idx += 1;
            }
            _ => break,
        }
    }

    for expected in &layout.launcher {
        match tokens.get(idx) {
            Some(t) if &t.text == expected => idx += 1,
            other => {
                return Err(CommandParseError::LauncherMismatch {
                    expected: layout.launcher.join(" "),
                    position: other.map_or(line.chars().count(), |t| t.position),
                });
            }
        }
    }

    if layout.model == ModelArg::Positional {
        if let Some(t) = tokens.get(idx).filter(|t| !t.text.starts_with('-')) {
            settings.model_ref = Some(t.text.clone());
            idx += 1;
        }
    }

    while let Some(token) = tokens.get(idx) {
        idx += 1;
        let text = &token.text;
        if !(text.starts_with('-') && text.len() > 1) {
            settings.raw_extra.push(text.clone());
            continue;
        }
        let (spelling, inline) = match text.split_once('=') {
            Some((s, v)) => (s, Some(v.to_string())),
            None => (text.as_str(), None),
        };

        if let ModelArg::Flag(flag) = &layout.model {
            // auch die übrigen Schreibweisen, etwa `-m`
            let known = schema.find_spelling("", spelling);
            if spelling == flag || known.is_some_and(|d| &d.name == flag) {
                let value = take_value(spelling, inline, token, &tokens, &mut idx, false)?;
                settings.model_ref = Some(value);
                continue;
            }
        }

        match schema.find_spelling("", spelling) {
            Some(def) => {
                let separate = layout.separate_values;
                let value = parse_value(def, spelling, inline, token, &tokens, &mut idx, separate)?;
                settings.set(ParamPath::top(def.name.clone()), value);
            }
            None => {
                // Unbekanntes Flag: es und die zugehörigen Werte unverändert übernehmen.
                settings.raw_extra.push(text.clone());
                while let Some(next) = tokens.get(idx).filter(|t| !t.text.starts_with('-')) {
                    settings.raw_extra.push(next.text.clone());
                    idx += 1;
                }
            }
        }
    }
    Ok(settings)
}

fn looks_numeric(text: &str) -> bool {
    text.parse::<f64>().is_ok()
}

fn take_value(
    flag: &str,
    inline: Option<String>,
    token: &Token,
    tokens: &[Token],
    idx: &mut usize,
    numeric: bool,
) -> Result<String, CommandParseError> {
    if let Some(v) = inline {
        return Ok(v);
    }
    match tokens.get(*idx) {
        Some(next) if !next.text.starts_with('-') || (numeric && looks_numeric(&next.text)) => {
            *idx += 1;
            Ok(next.text.clone())
        }
        _ => Err(CommandParseError::MissingValue {
            flag: flag.to_string(),
            position: token.position,
        }),
    }
}

fn parse_value(
    def: &ParamDef,
    spelling: &str,
    inline: Option<String>,
    token: &Token,
    tokens: &[Token],
    idx: &mut usize,
    separate: bool,
) -> Result<Value, CommandParseError> {
    let invalid = |value: &str, reason: &str| CommandParseError::InvalidValue {
        flag: spelling.to_string(),
        value: value.to_string(),
        reason: reason.to_string(),
        position: token.position,
    };
    match &def.value_type {
        ValueType::Bool { negation } => {
            if inline.is_some() {
                return Err(CommandParseError::ValueNotAllowed {
                    flag: spelling.to_string(),
                    position: token.position,
                });
            }
            Ok(Value::Bool(negation.as_deref() != Some(spelling)))
        }
        ValueType::StringList => {
            let mut items = Vec::new();
            if let Some(v) = inline {
                items.push(Value::String(v));
            } else {
                while let Some(next) = tokens.get(*idx).filter(|t| !t.text.starts_with('-')) {
                    items.push(Value::String(next.text.clone()));
                    *idx += 1;
                }
            }
            if items.is_empty() {
                return Err(CommandParseError::MissingValue {
                    flag: spelling.to_string(),
                    position: token.position,
                });
            }
            Ok(Value::Array(items))
        }
        ValueType::Integer => {
            let text = take_value(spelling, inline, token, tokens, idx, true)?;
            text.parse::<i64>()
                .map(Value::from)
                .map_err(|_| invalid(&text, "Ganzzahl erwartet"))
        }
        ValueType::Float => {
            let text = take_value(spelling, inline, token, tokens, idx, true)?;
            text.parse::<f64>()
                .ok()
                .filter(|f| f.is_finite())
                .and_then(serde_json::Number::from_f64)
                .map(Value::Number)
                .ok_or_else(|| invalid(&text, "Zahl erwartet"))
        }
        ValueType::String => Ok(Value::String(take_value(
            spelling, inline, token, tokens, idx, separate,
        )?)),
        ValueType::Enum { choices } => {
            let text = take_value(spelling, inline, token, tokens, idx, separate)?;
            if choices.iter().any(|c| c == &text) {
                Ok(Value::String(text))
            } else {
                Err(invalid(&text, &format!("einer von {}", choices.join(", "))))
            }
        }
        ValueType::JsonObject => {
            let text = take_value(spelling, inline, token, tokens, idx, separate)?;
            match serde_json::from_str::<Value>(&text) {
                Ok(v @ (Value::Object(_) | Value::Array(_))) => Ok(v),
                _ => Err(invalid(&text, "JSON-Objekt oder -Liste erwartet")),
            }
        }
        ValueType::Any => {
            let text = take_value(spelling, inline, token, tokens, idx, separate)?;
            Ok(match serde_json::from_str::<Value>(&text) {
                Ok(v @ (Value::Object(_) | Value::Array(_))) => v,
                _ => Value::String(text),
            })
        }
    }
}
