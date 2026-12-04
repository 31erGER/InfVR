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
use crate::settings::LaunchSettings;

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
