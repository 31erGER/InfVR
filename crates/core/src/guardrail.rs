//! Leitplanken der Anfrage (GW-018 bis GW-020, Spec v1.9 §3).
//!
//! Ein Regelsatz ist eine TOML-Datei außerhalb des Programms; das Programm kennt weder
//! Parameter- noch Modellnamen (GW-018/AK2). Angewandt wird er nur auf die genannten Pfade
//! und nur auf Körper, die JSON-Objekte sind (AK4); geändert werden ausschließlich die Bytes
//! der genannten Felder (AK3, `json_edit`).

use std::collections::BTreeSet;
use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::{Number, Value};

use crate::json_edit::{self, Located};

/// Pfade, für die ein Regelsatz ohne Angabe gilt (GW-018/AK4)
pub const DEFAULT_PATHS: [&str; 2] = ["/v1/chat/completions", "/v1/completions"];

/// Regelsatz am Preset: Kennung und ob er angewandt wird (GW-018/AK7, Spec v1.9 §3.1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct GuardRef {
    pub id: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RuleSet {
    pub id: String,
    pub title: String,
    /// Angaben belegt (Grundsatz „Wissen in Datendateien“)
    pub checked: bool,
    pub source: String,
    pub paths: Vec<String>,
    pub rules: Vec<Rule>,
    /// Schleifenwächter (GW-021); ohne Abschnitt keiner
    pub stream: Option<StreamGuard>,
    /// eigene Werte des Stillstandswächters für dieses Preset (GW-022)
    pub stall: StallOverride,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Rule {
    pub id: String,
    /// Pfad aus Schlüsseln (`chat_template_kwargs.enable_thinking`)
    pub field: Vec<String>,
    pub kind: RuleKind,
}

#[derive(Debug, Clone, PartialEq)]
pub enum RuleKind {
    /// fehlt das Feld, wird es mit dem Wert ergänzt (GW-019/AK1)
    Default(Value),
    /// Zahl gegen Grenzen prüfen, beide einschließlich (GW-019/AK2)
    Limit {
        min: Option<Number>,
        max: Option<Number>,
        action: LimitAction,
    },
    /// Text durch einen anderen ersetzen oder das Feld streichen (GW-020)
    Map(Vec<(String, MapTo)>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LimitAction {
    Warn,
    Clamp,
    Reject,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MapTo {
    Text(String),
    Remove,
}

/// Abschnitt `[stream]` (Spec v1.9 §4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamGuard {
    pub content_fields: Vec<String>,
    pub reasoning_fields: Vec<String>,
    pub repeat_count: usize,
    pub repeat_min_span: usize,
    pub repeat_max_len: usize,
    /// 0 = keine Grenze
    pub reasoning_max_chars: usize,
    pub on_trigger: OnTrigger,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnTrigger {
    /// letztes Ereignis mit `finish_reason: "length"`, danach `[DONE]`
    Finish,
    /// Verbindung zum Client ohne Abschluss schließen
    Abort,
}

/// Abschnitt `[stall]` (Spec v1.9 §5); fehlende Werte kommen aus den Einstellungen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StallOverride {
    pub after_s: Option<u64>,
    pub gpu_idle_percent: Option<u64>,
    pub restart: Option<bool>,
}

/// Fehler eines Regelsatzes mit der betroffenen Regel (GW-018/AK6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleSetError {
    pub rule: Option<String>,
    pub reason: String,
}

impl fmt::Display for RuleSetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.rule {
            Some(rule) => write!(f, "Regel „{rule}“: {}", self.reason),
            None => f.write_str(&self.reason),
        }
    }
}

impl std::error::Error for RuleSetError {}

fn fail<T>(rule: Option<&str>, reason: impl Into<String>) -> Result<T, RuleSetError> {
    Err(RuleSetError {
        rule: rule.map(str::to_string),
        reason: reason.into(),
    })
}

fn known(t: &toml::Table, keys: &[&str], rule: Option<&str>, at: &str) -> Result<(), RuleSetError> {
    match t.keys().find(|k| !keys.contains(&k.as_str())) {
        Some(k) => fail(
            rule,
            format!(
                "unbekannter Schlüssel „{at}{k}“ (erlaubt: {})",
                keys.join(", ")
            ),
        ),
        None => Ok(()),
    }
}

fn opt_str(t: &toml::Table, key: &str, rule: Option<&str>) -> Result<Option<String>, RuleSetError> {
    match t.get(key) {
        None => Ok(None),
        Some(toml::Value::String(s)) => Ok(Some(s.clone())),
        Some(_) => fail(rule, format!("{key}: Text erwartet")),
    }
}

fn req_str(t: &toml::Table, key: &str, rule: Option<&str>) -> Result<String, RuleSetError> {
    match opt_str(t, key, rule)? {
        Some(s) if !s.is_empty() => Ok(s),
        _ => fail(rule, format!("{key} fehlt")),
    }
}

fn opt_bool(t: &toml::Table, key: &str, rule: Option<&str>) -> Result<Option<bool>, RuleSetError> {
    match t.get(key) {
        None => Ok(None),
        Some(toml::Value::Boolean(b)) => Ok(Some(*b)),
        Some(_) => fail(rule, format!("{key}: Wahrheitswert erwartet")),
    }
}

fn opt_list(
    t: &toml::Table,
    key: &str,
    rule: Option<&str>,
) -> Result<Option<Vec<String>>, RuleSetError> {
    match t.get(key) {
        None => Ok(None),
        Some(toml::Value::Array(items)) => items
            .iter()
            .map(|v| match v {
                toml::Value::String(s) if !s.is_empty() => Ok(s.clone()),
                _ => fail(rule, format!("{key}: Liste von Texten erwartet")),
            })
            .collect::<Result<Vec<_>, _>>()
            .map(Some),
        Some(_) => fail(rule, format!("{key}: Liste von Texten erwartet")),
    }
}

fn opt_count(
    t: &toml::Table,
    key: &str,
    range: (u64, u64),
    rule: Option<&str>,
) -> Result<Option<u64>, RuleSetError> {
    match t.get(key) {
        None => Ok(None),
        Some(toml::Value::Integer(i)) => match u64::try_from(*i) {
            Ok(n) if n >= range.0 && n <= range.1 => Ok(Some(n)),
            _ => fail(
                rule,
                format!("{key}: ganze Zahl von {} bis {} erwartet", range.0, range.1),
            ),
        },
        Some(_) => fail(rule, format!("{key}: ganze Zahl erwartet")),
    }
}

fn opt_number(
    t: &toml::Table,
    key: &str,
    rule: Option<&str>,
) -> Result<Option<Number>, RuleSetError> {
    match t.get(key) {
        None => Ok(None),
        Some(toml::Value::Integer(i)) => Ok(Some(Number::from(*i))),
        Some(toml::Value::Float(f)) => match Number::from_f64(*f) {
            Some(n) => Ok(Some(n)),
            None => fail(rule, format!("{key}: endliche Zahl erwartet")),
        },
        Some(_) => fail(rule, format!("{key}: Zahl erwartet")),
    }
}

fn to_json(v: &toml::Value, rule: Option<&str>) -> Result<Value, RuleSetError> {
    Ok(match v {
        toml::Value::String(s) => Value::String(s.clone()),
        toml::Value::Integer(i) => Value::Number(Number::from(*i)),
        toml::Value::Float(f) => match Number::from_f64(*f) {
            Some(n) => Value::Number(n),
            None => return fail(rule, "value: endliche Zahl erwartet"),
        },
        toml::Value::Boolean(b) => Value::Bool(*b),
        toml::Value::Array(items) => Value::Array(
            items
                .iter()
                .map(|i| to_json(i, rule))
                .collect::<Result<_, _>>()?,
        ),
        toml::Value::Table(t) => Value::Object(
            t.iter()
                .map(|(k, v)| Ok((k.clone(), to_json(v, rule)?)))
                .collect::<Result<_, RuleSetError>>()?,
        ),
        toml::Value::Datetime(_) => return fail(rule, "value: Datum ist als Wert nicht erlaubt"),
    })
}

fn parse_rule(item: &toml::Value, n: usize) -> Result<Rule, RuleSetError> {
    let Some(t) = item.as_table() else {
        return fail(None, format!("rules[{n}] ist keine Tabelle"));
    };
    let id = match t.get("id") {
        Some(toml::Value::String(s)) if !s.is_empty() => s.clone(),
        Some(_) => return fail(None, format!("rules[{n}]: id muss ein Text sein")),
        None => return fail(None, format!("rules[{n}]: id fehlt")),
    };
    let ctx = Some(id.as_str());
    // die Kennung steht in der Kopfzeile X-InfVR-Leitplanken
    if !id
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return fail(ctx, "id: nur Buchstaben a–z, Ziffern, - und _");
    }
    let kind = req_str(t, "kind", ctx)?;
    let field = req_str(t, "field", ctx)?;
    let path: Vec<String> = field.split('.').map(str::to_string).collect();
    if path.iter().any(String::is_empty) {
        return fail(ctx, format!("field „{field}“ ist kein gültiger Pfad"));
    }
    let kind = match kind.as_str() {
        "default" => {
            known(t, &["id", "kind", "field", "value"], ctx, "")?;
            match t.get("value") {
                Some(v) => RuleKind::Default(to_json(v, ctx)?),
                None => return fail(ctx, "value fehlt"),
            }
        }
        "limit" => {
            known(t, &["id", "kind", "field", "min", "max", "action"], ctx, "")?;
            let min = opt_number(t, "min", ctx)?;
            let max = opt_number(t, "max", ctx)?;
            if min.is_none() && max.is_none() {
                return fail(ctx, "min oder max fehlt");
            }
            if let (Some(lo), Some(hi)) = (&min, &max)
                && lo.as_f64() > hi.as_f64()
            {
                return fail(ctx, format!("min {lo} ist größer als max {hi}"));
            }
            let action = match req_str(t, "action", ctx)?.as_str() {
                "warn" => LimitAction::Warn,
                "clamp" => LimitAction::Clamp,
                "reject" => LimitAction::Reject,
                other => {
                    return fail(
                        ctx,
                        format!("action „{other}“ ist unbekannt (warn, clamp, reject)"),
                    );
                }
            };
            RuleKind::Limit { min, max, action }
        }
        "map" => {
            known(t, &["id", "kind", "field", "map"], ctx, "")?;
            let Some(toml::Value::Table(m)) = t.get("map") else {
                return fail(ctx, "map fehlt oder ist keine Tabelle");
            };
            if m.is_empty() {
                return fail(ctx, "map ist leer");
            }
            let entries = m
                .iter()
                .map(|(k, v)| match v {
                    toml::Value::String(s) => Ok((k.clone(), MapTo::Text(s.clone()))),
                    toml::Value::Boolean(false) => Ok((k.clone(), MapTo::Remove)),
                    _ => fail(ctx, format!("map.{k}: Text oder false erwartet")),
                })
                .collect::<Result<Vec<_>, _>>()?;
            RuleKind::Map(entries)
        }
        other => {
            return fail(
                ctx,
                format!("unbekannte Regelart „{other}“ (default, limit, map)"),
            );
        }
    };
    Ok(Rule {
        id,
        field: path,
        kind,
    })
}

fn parse_stream(v: &toml::Value) -> Result<StreamGuard, RuleSetError> {
    let Some(t) = v.as_table() else {
        return fail(None, "[stream] ist keine Tabelle");
    };
    known(
        t,
        &[
            "content_fields",
            "reasoning_fields",
            "repeat_count",
            "repeat_min_span",
            "repeat_max_len",
            "reasoning_max_chars",
            "on_trigger",
        ],
        None,
        "stream.",
    )?;
    let count = |key, range, default: u64| -> Result<usize, RuleSetError> {
        let n = opt_count(t, key, range, None)
            .map_err(|e| RuleSetError {
                rule: None,
                reason: format!("stream.{}", e.reason),
            })?
            .unwrap_or(default);
        Ok(usize::try_from(n).unwrap_or(usize::MAX))
    };
    let on_trigger = match opt_str(t, "on_trigger", None)?.as_deref() {
        None | Some("finish") => OnTrigger::Finish,
        Some("abort") => OnTrigger::Abort,
        Some(other) => {
            return fail(
                None,
                format!("stream.on_trigger „{other}“ ist unbekannt (finish, abort)"),
            );
        }
    };
    Ok(StreamGuard {
        content_fields: opt_list(t, "content_fields", None)?
            .unwrap_or_else(|| vec!["content".into(), "text".into()]),
        reasoning_fields: opt_list(t, "reasoning_fields", None)?
            .unwrap_or_else(|| vec!["reasoning_content".into(), "reasoning".into()]),
        repeat_count: count("repeat_count", (2, 10_000), 6)?,
        repeat_min_span: count("repeat_min_span", (0, 10_000_000), 600)?,
        repeat_max_len: count("repeat_max_len", (1, 100_000), 2000)?,
        reasoning_max_chars: count("reasoning_max_chars", (0, u64::MAX), 0)?,
        on_trigger,
    })
}

fn parse_stall(v: &toml::Value) -> Result<StallOverride, RuleSetError> {
    let Some(t) = v.as_table() else {
        return fail(None, "[stall] ist keine Tabelle");
    };
    known(
        t,
        &["after_s", "gpu_idle_percent", "restart"],
        None,
        "stall.",
    )?;
    let prefixed = |e: RuleSetError| RuleSetError {
        rule: None,
        reason: format!("stall.{}", e.reason),
    };
    Ok(StallOverride {
        after_s: opt_count(t, "after_s", (2, 3600), None).map_err(prefixed)?,
        gpu_idle_percent: opt_count(t, "gpu_idle_percent", (0, 100), None).map_err(prefixed)?,
        restart: opt_bool(t, "restart", None).map_err(prefixed)?,
    })
}

/// Liest und prüft einen Regelsatz (GW-018/AK6): unbekannte Regelart, fehlende Pflichtfelder,
/// falsche Typen und unbekannte Schlüssel machen ihn ungültig.
pub fn parse_rule_set(text: &str) -> Result<RuleSet, RuleSetError> {
    let table: toml::Table = match text.parse() {
        Ok(t) => t,
        Err(e) => {
            let e: toml::de::Error = e;
            return fail(None, format!("kein gültiges TOML: {}", e.message()));
        }
    };
    known(
        &table,
        &[
            "id", "title", "checked", "source", "paths", "rules", "stream", "stall",
        ],
        None,
        "",
    )?;
    let id = req_str(&table, "id", None)?;
    if !id
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return fail(None, format!("id „{id}“: nur Buchstaben, Ziffern, - und _"));
    }
    let paths = opt_list(&table, "paths", None)?
        .unwrap_or_else(|| DEFAULT_PATHS.iter().map(|p| p.to_string()).collect());
    if let Some(p) = paths.iter().find(|p| !p.starts_with('/')) {
        return fail(None, format!("paths: „{p}“ beginnt nicht mit /"));
    }
    let rules = match table.get("rules") {
        None => Vec::new(),
        Some(toml::Value::Array(items)) => items
            .iter()
            .enumerate()
            .map(|(n, item)| parse_rule(item, n))
            .collect::<Result<Vec<_>, _>>()?,
        Some(_) => return fail(None, "rules: Liste von Regeln erwartet ([[rules]])"),
    };
    let mut seen = BTreeSet::new();
    if let Some(dup) = rules.iter().find(|r| !seen.insert(r.id.as_str())) {
        return fail(Some(&dup.id), "Kennung kommt mehrfach vor");
    }
    Ok(RuleSet {
        title: opt_str(&table, "title", None)?.unwrap_or_else(|| id.clone()),
        checked: opt_bool(&table, "checked", None)?.unwrap_or(false),
        source: opt_str(&table, "source", None)?.unwrap_or_default(),
        id,
        paths,
        rules,
        stream: table.get("stream").map(parse_stream).transpose()?,
        stall: table
            .get("stall")
            .map(parse_stall)
            .transpose()?
            .unwrap_or_default(),
    })
}

// --- Anwenden ----------------------------------------------------------------------------

/// Art einer Wirkung (Spec v1.9 §3.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub enum EffectKind {
    #[serde(rename = "ergänzt")]
    Added,
    #[serde(rename = "gewarnt")]
    Warned,
    #[serde(rename = "begrenzt")]
    Clamped,
    #[serde(rename = "abgebildet")]
    Mapped,
    #[serde(rename = "gestrichen")]
    Removed,
    #[serde(rename = "abgewiesen")]
    Rejected,
    #[serde(rename = "übersprungen")]
    Skipped,
    /// Schleifenwächter (GW-021)
    #[serde(rename = "strom beendet")]
    StreamEnded,
}

/// Wirkung einer Regel; Werte nur aus den genannten Feldern, gekürzt (GW-014, GW-018/AK5).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct Effect {
    pub rule: String,
    pub field: String,
    pub kind: EffectKind,
    pub old: Option<Value>,
    pub new: Option<Value>,
    pub note: Option<String>,
}

/// Ergebnis des Anwendens.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Outcome {
    /// geänderter Körper; `None`: unverändert durchleiten
    pub body: Option<Vec<u8>>,
    pub effects: Vec<Effect>,
    /// Meldung für die Abweisung mit 400 (GW-019/AK2)
    pub reject: Option<Rejected>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rejected {
    pub field: String,
    pub message: String,
}

/// Höchstlänge gezeigter Texte (Spec v1.9 §3.4)
const SHOWN_CHARS: usize = 64;

/// Wert für Ereignisse: Zahlen, Wahrheitswerte, kurze Texte; nie Inhalte größerer Teile.
pub fn shown(v: &Value) -> Value {
    match v {
        Value::String(s) if s.chars().count() > SHOWN_CHARS => {
            Value::String(s.chars().take(SHOWN_CHARS).collect::<String>() + "…")
        }
        Value::Array(items) => Value::String(format!("(Liste mit {} Einträgen)", items.len())),
        Value::Object(_) => Value::String("(Objekt)".into()),
        other => other.clone(),
    }
}

fn type_name(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "Wahrheitswert",
        Value::Number(_) => "Zahl",
        Value::String(_) => "Text",
        Value::Array(_) => "Liste",
        Value::Object(_) => "Objekt",
    }
}

enum Step {
    Nothing,
    Note(Effect),
    Edit(Vec<u8>, Effect),
    Reject(Effect, Rejected),
}

fn effect(rule: &Rule, kind: EffectKind, old: Option<&Value>, new: Option<&Value>) -> Effect {
    Effect {
        rule: rule.id.clone(),
        field: rule.field.join("."),
        kind,
        old: old.map(shown),
        new: new.map(shown),
        note: None,
    }
}

fn with_note(mut e: Effect, note: String) -> Effect {
    e.note = Some(note);
    e
}

fn step(set_id: &str, rule: &Rule, body: &[u8]) -> Step {
    let Some(at) = json_edit::locate(body, &rule.field) else {
        return Step::Nothing;
    };
    let field = rule.field.join(".");
    let current = match &at {
        Located::Found { start, end } => json_edit::value_at(body, *start, *end),
        _ => None,
    };
    match (&rule.kind, &at) {
        (_, Located::NotObject { at }) => Step::Note(with_note(
            effect(rule, EffectKind::Skipped, None, None),
            format!("„{at}“ ist kein Objekt"),
        )),
        // GW-019/AK1: ein vorhandener Wert bleibt, auch null
        (RuleKind::Default(_), Located::Found { .. }) => Step::Nothing,
        (RuleKind::Default(value), Located::Missing { open, rest }) => {
            match json_edit::insert(body, *open, rest, value) {
                Some(b) => Step::Edit(b, effect(rule, EffectKind::Added, None, Some(value))),
                None => Step::Nothing,
            }
        }
        (RuleKind::Limit { .. } | RuleKind::Map(_), Located::Missing { .. }) => Step::Nothing,
        (RuleKind::Limit { min, max, action }, Located::Found { start, end }) => {
            let Some(old) = current else {
                return Step::Nothing;
            };
            let Some(x) = old.as_f64() else {
                // GW-019/AK4
                return Step::Note(with_note(
                    effect(rule, EffectKind::Skipped, Some(&old), None),
                    format!("Zahl erwartet, {} gefunden", type_name(&old)),
                ));
            };
            let below = min.as_ref().filter(|m| m.as_f64().is_some_and(|m| x < m));
            let above = max.as_ref().filter(|m| m.as_f64().is_some_and(|m| x > m));
            let Some((bound, word)) = below
                .map(|b| (b, "mindestens"))
                .or(above.map(|b| (b, "höchstens")))
            else {
                return Step::Nothing;
            };
            let note = format!("erlaubt {word} {bound}");
            match action {
                LimitAction::Warn => Step::Note(with_note(
                    effect(rule, EffectKind::Warned, Some(&old), None),
                    note,
                )),
                LimitAction::Clamp => {
                    let new = Value::Number(bound.clone());
                    match json_edit::splice(body, *start, *end, bound.to_string().as_bytes()) {
                        Some(b) => Step::Edit(
                            b,
                            with_note(
                                effect(rule, EffectKind::Clamped, Some(&old), Some(&new)),
                                note,
                            ),
                        ),
                        None => Step::Nothing,
                    }
                }
                LimitAction::Reject => Step::Reject(
                    with_note(effect(rule, EffectKind::Rejected, Some(&old), None), note),
                    Rejected {
                        field: field.clone(),
                        message: format!(
                            "Das Feld „{field}“ hat den Wert {x}, erlaubt ist {word} {bound} (Leitplanke „{}“ im Regelsatz „{set_id}“).",
                            rule.id
                        ),
                    },
                ),
            }
        }
        (RuleKind::Map(map), Located::Found { start, end }) => {
            let Some(old) = current else {
                return Step::Nothing;
            };
            let Value::String(text) = &old else {
                return Step::Note(with_note(
                    effect(rule, EffectKind::Skipped, Some(&old), None),
                    format!("Text erwartet, {} gefunden", type_name(&old)),
                ));
            };
            match map.iter().find(|(from, _)| from == text).map(|(_, to)| to) {
                None => Step::Nothing,
                Some(MapTo::Text(to)) => {
                    let new = Value::String(to.clone());
                    let encoded = new.to_string();
                    match json_edit::splice(body, *start, *end, encoded.as_bytes()) {
                        Some(b) => {
                            Step::Edit(b, effect(rule, EffectKind::Mapped, Some(&old), Some(&new)))
                        }
                        None => Step::Nothing,
                    }
                }
                Some(MapTo::Remove) => {
                    // GW-020/AK2: im Objekt des Felds jedes Vorkommen streichen
                    let Some((key, parent)) = rule.field.split_last() else {
                        return Step::Nothing;
                    };
                    let open = if parent.is_empty() {
                        json_edit::root_object(body)
                    } else {
                        match json_edit::locate(body, parent) {
                            Some(Located::Found { start, .. }) => Some(start),
                            _ => None,
                        }
                    };
                    match open.and_then(|o| json_edit::remove_all(body, o, key)) {
                        Some(b) => {
                            Step::Edit(b, effect(rule, EffectKind::Removed, Some(&old), None))
                        }
                        None => Step::Nothing,
                    }
                }
            }
        }
    }
}

/// Wendet einen Regelsatz auf eine Anfrage an (GW-018 bis GW-020); Regeln wirken in der
/// Reihenfolge der Datei (GW-019/AK5).
pub fn apply(set: &RuleSet, path: &str, body: &[u8]) -> Outcome {
    let mut out = Outcome::default();
    // GW-018/AK4
    if !set.paths.iter().any(|p| p == path) {
        return out;
    }
    if !matches!(serde_json::from_slice::<Value>(body), Ok(Value::Object(_))) {
        return out;
    }
    let mut current: Option<Vec<u8>> = None;
    for rule in &set.rules {
        let bytes = current.as_deref().unwrap_or(body);
        match step(&set.id, rule, bytes) {
            Step::Nothing => {}
            Step::Note(e) => out.effects.push(e),
            Step::Edit(b, e) => {
                current = Some(b);
                out.effects.push(e);
            }
            Step::Reject(e, r) => {
                out.effects.push(e);
                out.reject = Some(r);
                return out;
            }
        }
    }
    out.body = current;
    out
}

/// Wert der Kopfzeile `X-InfVR-Leitplanken`: Kennungen der Regeln, die etwas geändert oder
/// gewarnt haben (GW-018/AK5); `None` ohne solche.
pub fn header_value(effects: &[Effect]) -> Option<String> {
    let mut ids: Vec<&str> = Vec::new();
    for e in effects.iter().filter(|e| e.kind != EffectKind::Skipped) {
        if !ids.contains(&e.rule.as_str()) {
            ids.push(&e.rule);
        }
    }
    (!ids.is_empty()).then(|| ids.join(","))
}

/// Zählwerte, wenn der Schleifenwächter einen Strom beendet (GW-021/AK6); ohne Text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct StreamCounts {
    /// `wiederholung` oder `denkanteil`
    pub reason: String,
    /// Länge des wiederholten Abschnitts in Zeichen
    pub unit_len: u64,
    /// Zahl der Wiederholungen
    pub repeats: u64,
    /// Zeichen der Antwort bzw. des Denkanteils bis zum Auslösen
    pub chars: u64,
}
