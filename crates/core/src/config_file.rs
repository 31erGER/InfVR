//! Parameterübergabe per Konfigurationsdatei (ENG-012).
//!
//! Erzeugt YAML in einer festen, deterministischen Form: Blockschreibweise für Abschnitte und
//! Exemplare, Flussschreibweise für Listen und JSON-Objekte, Texte immer in doppelten
//! Anführungszeichen. Das Ergebnis ist gültiges YAML 1.2.

use std::fmt::Write as _;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::cmdline::{
    BuildError, CommandSpec, Segment, SegmentKind, check_value, env_segments, launcher_segments,
};
use crate::schema::{ParamSchema, ValueType};
use crate::settings::{LaunchSettings, ParamPath};

/// Aufrufform einer Engine, die eine Konfigurationsdatei erwartet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfigFileLayout {
    pub launcher: Vec<String>,
    /// Flag, das auf die Datei verweist, z. B. `--config`.
    pub config_flag: String,
}

const RESERVED: [&str; 11] = [
    "true", "false", "null", "yes", "no", "on", "off", "y", "n", "nan", "inf",
];

fn yaml_key(key: &str) -> String {
    let mut chars = key.chars();
    let plain = matches!(chars.next(), Some(c) if c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        && !RESERVED.contains(&key.to_ascii_lowercase().as_str());
    if plain {
        key.to_string()
    } else {
        json_string(key)
    }
}

fn json_string(s: &str) -> String {
    Value::String(s.to_string()).to_string()
}

/// Flussschreibweise eines JSON-Werts mit festen Abständen.
pub(crate) fn yaml_flow(value: &Value) -> String {
    match value {
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => match (n.as_i64(), n.as_u64(), n.as_f64()) {
            (Some(i), _, _) => i.to_string(),
            (None, Some(u), _) => u.to_string(),
            (None, None, Some(f)) => format!("{f:?}"),
            _ => n.to_string(),
        },
        Value::String(s) => json_string(s),
        Value::Array(items) => {
            let inner: Vec<String> = items.iter().map(yaml_flow).collect();
            format!("[{}]", inner.join(", "))
        }
        Value::Object(map) => {
            let inner: Vec<String> = map
                .iter()
                .map(|(k, v)| format!("{}: {}", json_string(k), yaml_flow(v)))
                .collect();
            format!("{{{}}}", inner.join(", "))
        }
    }
}

fn yaml_value(value_type: &ValueType, value: &Value) -> String {
    match (value_type, value) {
        // Gleitkommazahlen immer mit Dezimalteil, damit YAML sie nicht als Ganzzahl liest.
        (ValueType::Float, v) => match v.as_f64() {
            Some(f) => format!("{f:?}"),
            None => yaml_flow(v),
        },
        (_, v) => yaml_flow(v),
    }
}

/// Erzeugt den Inhalt der Konfigurationsdatei aus den gesetzten Parametern (ENG-012/AK1, AK2).
pub fn build_config_yaml(
    settings: &LaunchSettings,
    schema: &ParamSchema,
) -> Result<String, BuildError> {
    let mut out = String::new();
    let mut current: Option<(&str, Option<&str>)> = None;

    for (path, value) in &settings.values {
        let section = schema
            .section(&path.section)
            .ok_or_else(|| BuildError::UnknownParam(path.clone()))?;
        let top = path.section.is_empty();
        if section.repeatable != path.instance.is_some() || (top && path.instance.is_some()) {
            return Err(BuildError::UnknownParam(path.clone()));
        }
        let def = section
            .params
            .iter()
            .find(|p| p.name == path.name)
            .ok_or_else(|| BuildError::UnknownParam(path.clone()))?;
        check_value(path, def, value)?;

        let here = (path.section.as_str(), path.instance.as_deref());
        if !top && current.map(|c| c.0) != Some(here.0) {
            let _ = writeln!(out, "{}:", yaml_key(here.0));
        }
        if let Some(instance) = here.1 {
            if current != Some(here) {
                let _ = writeln!(out, "  {}:", yaml_key(instance));
            }
        }
        current = Some(here);

        let indent = match (top, here.1) {
            (true, _) => "",
            (false, None) => "  ",
            (false, Some(_)) => "    ",
        };
        let _ = writeln!(
            out,
            "{indent}{}: {}",
            yaml_key(&def.name),
            yaml_value(&def.value_type, value)
        );
    }
    Ok(out)
}

/// Startbefehl, der auf die erzeugte Datei verweist (ENG-012/AK1).
pub fn build_config_command(
    settings: &LaunchSettings,
    layout: &ConfigFileLayout,
    config_path: &str,
) -> Result<CommandSpec, BuildError> {
    let mut segments = env_segments(&settings.env)?;
    segments.extend(launcher_segments(&layout.launcher)?);
    segments.push(Segment {
        kind: SegmentKind::Flag,
        text: layout.config_flag.clone(),
    });
    segments.push(Segment {
        kind: SegmentKind::Value,
        text: config_path.to_string(),
    });
    segments.extend(settings.raw_extra.iter().map(|r| Segment {
        kind: SegmentKind::Raw,
        text: r.clone(),
    }));
    Ok(CommandSpec::from_segments(segments, settings.env.clone()))
}

/// Fehler beim Einlesen des Texts einer Konfigurationsdatei (FLAG-010/AK3, AK5); `line`
/// ist 1-basiert.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("Zeile {line}: {message}")]
pub struct ConfigParseError {
    pub line: usize,
    pub message: String,
}

/// Liest den Text einer Konfigurationsdatei zurück in die Werte (FLAG-010/AK5).
///
/// Verstanden wird die Form, die [`build_config_yaml`] schreibt, mit den üblichen
/// Erleichterungen beim Bearbeiten von Hand: Kommentare und Leerzeilen, Texte ohne oder in
/// einfachen Anführungszeichen. Listen und Objekte stehen in Flussschreibweise als JSON.
/// Unbekannte Schlüssel und unpassende Werte werden mit ihrer Zeile abgewiesen; ein
/// Teilergebnis gibt es nicht.
pub fn parse_config_yaml(
    text: &str,
    schema: &ParamSchema,
) -> Result<LaunchSettings, ConfigParseError> {
    let mut settings = LaunchSettings::default();
    // aktueller Abschnitt und Exemplar
    let mut section: Option<&crate::schema::SectionDef> = None;
    let mut instance: Option<String> = None;

    for (idx, raw) in text.lines().enumerate() {
        let line = idx + 1;
        let fail = |message: String| ConfigParseError { line, message };
        let content = raw.trim_end();
        let trimmed = content.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let lead = content
            .get(..content.len() - trimmed.len())
            .unwrap_or_default();
        if lead.contains('\t') {
            return Err(fail(
                "Einzug mit Tabulator; erlaubt sind Leerzeichen".into(),
            ));
        }
        let (key, rest) = split_key(trimmed).map_err(fail)?;
        let rest = strip_comment(rest).trim();
        let path = match lead.len() {
            0 if rest.is_empty() => {
                let found = schema
                    .section(&key)
                    .filter(|s| !s.key.is_empty())
                    .ok_or_else(|| fail(format!("Abschnitt {key:?} ist dem Schema unbekannt")))?;
                section = Some(found);
                instance = None;
                continue;
            }
            0 => {
                section = None;
                instance = None;
                ParamPath::top(key)
            }
            2 => {
                let current =
                    section.ok_or_else(|| fail(format!("{key:?} steht in keinem Abschnitt")))?;
                if current.repeatable {
                    if !rest.is_empty() {
                        return Err(fail(format!(
                            "Abschnitt {:?} besteht aus benannten Einträgen; {key:?} braucht darunter seine Schlüssel",
                            current.key
                        )));
                    }
                    instance = Some(key);
                    continue;
                }
                if rest.is_empty() {
                    return Err(fail(format!(
                        "Abschnitt {:?} hat keine benannten Einträge",
                        current.key
                    )));
                }
                ParamPath::section(current.key.clone(), key)
            }
            4 => match (section, &instance) {
                (Some(current), Some(name)) => {
                    ParamPath::instance(current.key.clone(), name.clone(), key)
                }
                _ => return Err(fail(format!("Einzug von {key:?} passt zu keinem Eintrag"))),
            },
            n => {
                return Err(fail(format!(
                    "Einzug von {n} Leerzeichen; erwartet 0, 2 oder 4"
                )));
            }
        };
        if rest.is_empty() {
            return Err(fail(format!("{path}: Wert fehlt")));
        }
        let def = schema
            .section(&path.section)
            .and_then(|s| s.params.iter().find(|p| p.name == path.name))
            .ok_or_else(|| fail(format!("{path} ist dem Schema unbekannt")))?;
        let value = parse_value(rest, &def.value_type).map_err(|m| fail(format!("{path}: {m}")))?;
        check_value(&path, def, &value).map_err(|e| fail(e.to_string()))?;
        settings.values.insert(path, value);
    }
    Ok(settings)
}

/// Schlüssel einer Zeile, ohne oder in doppelten Anführungszeichen, und der Rest nach dem
/// Doppelpunkt.
fn split_key(line: &str) -> Result<(String, &str), String> {
    if line.starts_with('"') {
        let mut escaped = false;
        for (i, c) in line.char_indices().skip(1) {
            match c {
                '\\' if !escaped => escaped = true,
                '"' if !escaped => {
                    let key: String = serde_json::from_str(line.get(..=i).unwrap_or_default())
                        .map_err(|_| "Schlüssel in Anführungszeichen ist ungültig".to_string())?;
                    let rest = line
                        .get(i + 1..)
                        .unwrap_or_default()
                        .strip_prefix(':')
                        .ok_or("nach dem Schlüssel fehlt der Doppelpunkt")?;
                    return Ok((key, rest));
                }
                _ => escaped = false,
            }
        }
        return Err("Anführungszeichen des Schlüssels nicht geschlossen".into());
    }
    let (key, rest) = line
        .split_once(':')
        .ok_or("erwartet wird „Schlüssel: Wert“")?;
    let plain = key
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    if key.is_empty() || !plain {
        return Err(format!("{key:?} ist kein Schlüssel"));
    }
    if !(rest.is_empty() || rest.starts_with(' ')) {
        return Err(format!(
            "nach {key:?}: fehlt ein Leerzeichen hinter dem Doppelpunkt"
        ));
    }
    Ok((key.to_string(), rest))
}

/// Entfernt einen Kommentar am Zeilenende (` #` außerhalb von Anführungszeichen).
fn strip_comment(text: &str) -> &str {
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut prev = ' ';
    for (i, c) in text.char_indices() {
        match (quote, c) {
            (Some('"'), '\\') if !escaped => {
                escaped = true;
                prev = c;
                continue;
            }
            (Some(q), _) if c == q && !escaped => quote = None,
            (None, '"' | '\'') => quote = Some(c),
            (None, '#') if prev == ' ' => return text.get(..i).unwrap_or_default(),
            _ => {}
        }
        escaped = false;
        prev = c;
    }
    text
}

fn parse_value(text: &str, value_type: &ValueType) -> Result<Value, String> {
    if let Ok(v) = serde_json::from_str::<Value>(text) {
        return Ok(v);
    }
    if text.starts_with('"') {
        return Err("Anführungszeichen nicht geschlossen oder Text ungültig".into());
    }
    if let Some(inner) = text.strip_prefix('\'') {
        let inner = inner
            .strip_suffix('\'')
            .ok_or("Anführungszeichen nicht geschlossen")?;
        return Ok(Value::String(inner.replace("''", "'")));
    }
    let structured = matches!(
        value_type,
        ValueType::Any | ValueType::JsonObject | ValueType::StringList
    );
    if structured && (text.starts_with('[') || text.starts_with('{')) {
        return Err(
            "Listen und Objekte bitte als JSON schreiben (Schlüssel und Texte in doppelten Anführungszeichen)"
                .into(),
        );
    }
    Ok(Value::String(text.to_string()))
}
