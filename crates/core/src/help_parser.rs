//! Schema aus einer argparse-Hilfeausgabe (ENG-003/AK2 bis AK5).
//!
//! Ersatzweg, wenn das strukturierte Auslesen scheitert. Erkannt wird das Standardformat
//! von Pythons `argparse` (zwei Leerzeichen Einzug vor Optionen, Hilfetext ab der
//! Spalte nach mindestens zwei Leerzeichen oder auf den Folgezeilen,
//! `(default: …)` am Ende). Der Werttyp wird aus Metavariable und Standardwert
//! erschlossen; was sich nicht bestimmen lässt, wird Text (AK4).

use std::collections::BTreeSet;

use serde_json::Value;

use crate::schema::{ParamDef, ParamSchema, SchemaError, SchemaSource, SectionDef, ValueType};

struct Pending {
    spellings: Vec<(String, String)>,
    help: Vec<String>,
}

fn is_heading(line: &str) -> bool {
    !line.starts_with(' ') && line.trim_end().ends_with(':') && !line.trim().is_empty()
}

fn valid_spelling(s: &str) -> bool {
    s.len() > 1
        && s.starts_with('-')
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
}

/// Zerlegt `--name METAVAR, -n METAVAR` in Schreibweisen mit Metavariable.
fn parse_invocation(invocation: &str) -> Vec<(String, String)> {
    invocation
        .split(", ")
        .filter_map(|part| {
            let mut words = part.split_whitespace();
            let name = words.next()?.to_string();
            valid_spelling(&name).then(|| (name, words.collect::<Vec<_>>().join(" ")))
        })
        .collect()
}

fn split_default(help: &str) -> (String, Option<String>) {
    let trimmed = help.trim_end();
    if let Some(start) = trimmed.rfind("(default:") {
        if trimmed.ends_with(')') {
            let inner = trimmed
                .get(start + "(default:".len()..trimmed.len() - 1)
                .unwrap_or_default()
                .trim()
                .to_string();
            let text = trimmed
                .get(..start)
                .unwrap_or_default()
                .trim_end()
                .to_string();
            return (text, Some(inner));
        }
    }
    (trimmed.to_string(), None)
}

fn default_value(raw: &str) -> Option<Value> {
    match raw {
        "None" | "" => None,
        "True" => Some(Value::Bool(true)),
        "False" => Some(Value::Bool(false)),
        other => other
            .parse::<i64>()
            .map(Value::from)
            .ok()
            .or_else(|| {
                other
                    .parse::<f64>()
                    .ok()
                    .filter(|f| f.is_finite())
                    .and_then(serde_json::Number::from_f64)
                    .map(Value::Number)
            })
            .or_else(|| Some(Value::String(other.to_string()))),
    }
}

fn value_type(metavar: &str, negation: Option<String>, default: Option<&Value>) -> ValueType {
    let metavar = metavar.trim();
    if metavar.is_empty() {
        return ValueType::Bool { negation };
    }
    if metavar.contains("...") {
        return ValueType::StringList;
    }
    if let Some(inner) = metavar.strip_prefix('{').and_then(|m| m.strip_suffix('}')) {
        let choices: Vec<String> = inner
            .split(',')
            .map(|c| c.trim().to_string())
            .filter(|c| !c.is_empty())
            .collect();
        if !choices.is_empty() {
            return ValueType::Enum { choices };
        }
    }
    match default {
        Some(Value::Number(n)) if n.is_i64() => ValueType::Integer,
        Some(Value::Number(_)) => ValueType::Float,
        _ => ValueType::String,
    }
}

fn finish(pending: Option<Pending>, params: &mut Vec<ParamDef>, seen: &mut BTreeSet<String>) {
    let Some(p) = pending else { return };
    if p.spellings.iter().any(|(n, _)| n == "-h" || n == "--help") {
        return;
    }
    let Some((name, metavar)) = p
        .spellings
        .iter()
        .find(|(n, _)| n.starts_with("--"))
        .or_else(|| p.spellings.first())
        .cloned()
    else {
        return;
    };
    if seen.contains(&name) {
        return;
    }
    // Gegenstücke nach argparse-Konvention (`--no-x`) und im Stil `--enable-x`/`--disable-x`.
    let bare = name.trim_start_matches('-');
    let mut negation_names = vec![format!("--no-{bare}")];
    if let Some(rest) = bare.strip_prefix("enable-") {
        negation_names.push(format!("--disable-{rest}"));
    }
    if let Some(rest) = bare.strip_prefix("disable-") {
        negation_names.push(format!("--enable-{rest}"));
    }
    let negation_name = p
        .spellings
        .iter()
        .map(|(n, _)| n.clone())
        .find(|n| negation_names.contains(n))
        .unwrap_or_default();
    let negation = Some(negation_name.clone()).filter(|n| !n.is_empty() && !seen.contains(n));
    let aliases: Vec<String> = p
        .spellings
        .iter()
        .map(|(n, _)| n.clone())
        .filter(|n| *n != name && *n != negation_name && !seen.contains(n))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();

    let (help, default_raw) = split_default(&p.help.join(" "));
    let default = default_raw.as_deref().and_then(default_value);
    let lower = help.to_lowercase();
    let deprecated = lower.contains("[deprecated]") || lower.starts_with("deprecated");
    let value_type = value_type(&metavar, negation.clone(), default.as_ref());

    seen.insert(name.clone());
    seen.extend(aliases.iter().cloned());
    seen.extend(negation.iter().cloned());
    params.push(ParamDef {
        name,
        aliases,
        value_type,
        default,
        help,
        deprecated,
    });
}

/// Liest die Optionen einer argparse-Hilfeausgabe in einen einzigen Abschnitt.
pub fn parse_argparse_help(text: &str, source: SchemaSource) -> Result<ParamSchema, SchemaError> {
    let mut params = Vec::new();
    let mut seen = BTreeSet::new();
    let mut pending: Option<Pending> = None;
    let mut in_usage = false;
    let mut positional = false;

    for line in text.lines() {
        if line.starts_with("usage:") {
            in_usage = true;
            continue;
        }
        if in_usage {
            if line.trim().is_empty() {
                in_usage = false;
            }
            continue;
        }
        if is_heading(line) {
            finish(pending.take(), &mut params, &mut seen);
            positional = line.trim_start().starts_with("positional arguments");
            continue;
        }
        if line.trim().is_empty() {
            finish(pending.take(), &mut params, &mut seen);
            continue;
        }
        let indent = line.len() - line.trim_start().len();
        let body = line.trim_start();
        if !positional && indent == 2 && body.starts_with('-') {
            finish(pending.take(), &mut params, &mut seen);
            let (invocation, help) = match body.find("  ") {
                Some(i) => (
                    body.get(..i).unwrap_or_default(),
                    body.get(i..).unwrap_or_default().trim(),
                ),
                None => (body, ""),
            };
            let spellings = parse_invocation(invocation);
            if !spellings.is_empty() {
                pending = Some(Pending {
                    spellings,
                    help: if help.is_empty() {
                        vec![]
                    } else {
                        vec![help.to_string()]
                    },
                });
            }
            continue;
        }
        match pending.as_mut() {
            Some(p) if indent > 4 => p.help.push(body.trim_end().to_string()),
            _ => finish(pending.take(), &mut params, &mut seen),
        }
    }
    finish(pending.take(), &mut params, &mut seen);

    if params.is_empty() {
        return Err(SchemaError::NoParams);
    }
    let schema = ParamSchema {
        sections: vec![SectionDef {
            key: String::new(),
            repeatable: false,
            params,
        }],
        source,
    };
    schema.validate()?;
    Ok(schema)
}
