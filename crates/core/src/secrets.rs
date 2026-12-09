//! Geheime Werte (FLAG-011, MDL-002).
//!
//! Presets enthalten nie Klartexte, sondern Verweise auf einen Eintrag im Schlüsselbund:
//! Parameterwerte als `{"$secret": "name"}`, Umgebungsvariablen über
//! [`LaunchSettings::secret_env`] (Variable → Name). Erst beim Start werden die Verweise
//! aufgelöst; Vorschau und Export arbeiten mit Platzhaltern.

use std::collections::BTreeSet;

use serde_json::{Map, Value};

use crate::settings::{LaunchSettings, ParamPath};

/// Schlüssel des Verweises in einem Parameterwert.
pub const SECRET_KEY: &str = "$secret";

/// Verweis auf den geheimen Wert `name`.
pub fn secret_value(name: &str) -> Value {
    let mut map = Map::new();
    map.insert(SECRET_KEY.into(), Value::String(name.into()));
    Value::Object(map)
}

/// Name des Verweises, falls der Wert einer ist.
pub fn secret_ref(value: &Value) -> Option<&str> {
    match value.as_object() {
        Some(map) if map.len() == 1 => map.get(SECRET_KEY)?.as_str(),
        _ => None,
    }
}

/// Erlaubte Namen geheimer Werte.
pub fn valid_secret_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
}

/// Platzhalter für die Vorschau (FLAG-011/AK1).
pub fn mask_placeholder(name: &str) -> String {
    format!("‹geheim:{name}›")
}

/// Ersatz in Protokollen (FLAG-011/AK3, TERM-005/AK3).
pub const MASK: &str = "‹geheim›";

/// Name der Umgebungsvariablen, über die ein geheimer Wert die Engine erreicht.
pub fn secret_env_var(name: &str) -> String {
    format!(
        "INFVR_SECRET_{}",
        name.to_ascii_uppercase().replace('-', "_")
    )
}

/// Leitet geheime Werte über die Umgebung, wo die Engine das erlaubt (ENG-012/AK4): Ist
/// ein Parameter aus `routes` ein Verweis, entfällt er; an seiner Stelle nennt der zweite
/// Parameter die Umgebungsvariable, und die Variable erhält beim Start den Wert. Welche
/// Parameter das sind, sagt der Adapter.
pub fn route_secrets_via_env(
    settings: &LaunchSettings,
    routes: &[(ParamPath, ParamPath)],
) -> LaunchSettings {
    let mut out = settings.clone();
    for (param, env_param) in routes {
        let Some(name) = out
            .values
            .get(param)
            .and_then(secret_ref)
            .map(str::to_string)
        else {
            continue;
        };
        let var = secret_env_var(&name);
        out.values.remove(param);
        out.values
            .insert(env_param.clone(), Value::String(var.clone()));
        out.secret_env.insert(var, name);
    }
    out
}

/// Stellt nach dem Einlesen eines bearbeiteten Texts (FLAG-010) die Verweise auf geheime
/// Werte aus `original` wieder her, wo der Text noch deren Vorschau zeigt: den Platzhalter
/// ([`mask_placeholder`]) oder, für umgeleitete Parameter, den Namen der Umgebungsvariablen
/// ([`route_secrets_via_env`]). Was der Benutzer geändert hat, bleibt, wie er es geschrieben hat.
pub fn restore_secret_refs(
    parsed: &mut LaunchSettings,
    original: &LaunchSettings,
    routes: &[(ParamPath, ParamPath)],
) {
    for (path, value) in &original.values {
        let Some(name) = secret_ref(value) else {
            continue;
        };
        let placeholder = Value::String(mask_placeholder(name));
        if parsed.values.get(path) == Some(&placeholder) {
            parsed.values.insert(path.clone(), value.clone());
            continue;
        }
        let Some((_, env_param)) = routes.iter().find(|(p, _)| p == path) else {
            continue;
        };
        let var = Value::String(secret_env_var(name));
        if !parsed.values.contains_key(path) && parsed.values.get(env_param) == Some(&var) {
            parsed.values.remove(env_param);
            parsed.values.insert(path.clone(), value.clone());
        }
    }
}

/// Alle Namen, auf die die Einstellungen verweisen.
pub fn referenced_secrets(settings: &LaunchSettings) -> BTreeSet<String> {
    settings
        .values
        .values()
        .filter_map(secret_ref)
        .chain(settings.secret_env.values().map(String::as_str))
        .map(str::to_string)
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("geheimer Wert {0:?} ist nicht hinterlegt")]
pub struct MissingSecret(pub String);

/// Ersetzt alle Verweise durch das Ergebnis von `lookup` – Platzhalter für die Vorschau,
/// echte Werte für den Start (MDL-002/AK2).
pub fn resolve_secrets(
    settings: &LaunchSettings,
    lookup: &dyn Fn(&str) -> Option<String>,
) -> Result<LaunchSettings, MissingSecret> {
    let mut out = settings.clone();
    for value in out.values.values_mut() {
        if let Some(name) = secret_ref(value).map(str::to_string) {
            let resolved = lookup(&name).ok_or(MissingSecret(name))?;
            *value = Value::String(resolved);
        }
    }
    for (var, name) in std::mem::take(&mut out.secret_env) {
        let resolved = lookup(&name).ok_or_else(|| MissingSecret(name.clone()))?;
        out.env.insert(var, resolved);
    }
    Ok(out)
}

/// Maskiert geheime Werte in einem Ausgabestrom, zeilenweise, damit auch über
/// Stückgrenzen verteilte Werte erkannt werden.
#[derive(Debug, Clone)]
pub struct Masker {
    secrets: Vec<Vec<u8>>,
    pending: Vec<u8>,
}

/// Obergrenze einer zurückgehaltenen Zeile; längere werden ohne Abwarten maskiert.
const MAX_PENDING: usize = 64 * 1024;

impl Masker {
    pub fn new(secrets: Vec<String>) -> Self {
        let mut secrets: Vec<Vec<u8>> = secrets
            .into_iter()
            .filter(|s| !s.is_empty())
            .map(String::into_bytes)
            .collect();
        // Längere zuerst, damit ein Wert, der einen anderen enthält, ganz ersetzt wird.
        secrets.sort_by_key(|s| std::cmp::Reverse(s.len()));
        Masker {
            secrets,
            pending: Vec::new(),
        }
    }

    fn mask(&self, line: &[u8]) -> Vec<u8> {
        let mut out = line.to_vec();
        for secret in &self.secrets {
            let mut result = Vec::with_capacity(out.len());
            let mut i = 0;
            while i < out.len() {
                if out.get(i..i + secret.len()) == Some(secret.as_slice()) {
                    result.extend_from_slice(MASK.as_bytes());
                    i += secret.len();
                } else {
                    result.extend(out.get(i).copied());
                    i += 1;
                }
            }
            out = result;
        }
        out
    }

    /// Nimmt ein Stück Ausgabe auf und liefert die fertig maskierten Zeilen.
    pub fn feed(&mut self, chunk: &[u8]) -> Vec<u8> {
        if self.secrets.is_empty() {
            return chunk.to_vec();
        }
        self.pending.extend_from_slice(chunk);
        let cut = self
            .pending
            .iter()
            .rposition(|b| *b == b'\n' || *b == b'\r')
            .map(|i| i + 1)
            .or_else(|| (self.pending.len() > MAX_PENDING).then_some(self.pending.len()));
        match cut {
            Some(n) => {
                let ready: Vec<u8> = self.pending.drain(..n).collect();
                self.mask(&ready)
            }
            None => Vec::new(),
        }
    }

    /// Gibt den Rest aus.
    pub fn finish(&mut self) -> Vec<u8> {
        let rest = std::mem::take(&mut self.pending);
        self.mask(&rest)
    }
}
