//! Bezug und Aktualisierung einer Engine nach Rezept (ENG-014, ENG-008, ENG-017).
//!
//! Ein Rezept nennt je Variante (z. B. je Rechen-Backend) die Schritte als Befehle ohne
//! Shell. `{dir}` steht für das eigene Verzeichnis der Installation; andere Platzhalter
//! gibt es nicht. Hier wird nur geprüft und geplant; ausgeführt wird im Dienst.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::shell::quote;

/// Platzhalter für das Installationsverzeichnis
pub const DIR: &str = "{dir}";

/// Wofür eine Voraussetzung gilt; ohne Angabe für beides.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Purpose {
    /// Registrieren einer selbst installierten Engine
    Register,
    /// Bezug über das Produkt
    Install,
}

/// Ein Schritt: Titel und Befehl ohne Shell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Step {
    pub title: String,
    pub run: Vec<String>,
}

/// Eine beziehbare Variante.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Variant {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    /// woher geladen wird; die Oberfläche nennt es vor dem Bezug (DIST-005/AK5)
    #[serde(default)]
    pub source: String,
    /// zu registrierendes Programm, innerhalb von `{dir}`
    pub program: String,
    /// Umgebung für alle Schritte
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    /// Standard-Umgebung der entstehenden Installation (ENG-005/AK3)
    #[serde(default)]
    pub default_env: BTreeMap<String, String>,
    /// Pflicht; fehlt der Abschnitt, meldet die Prüfung „keine Schritte“ mit der Stelle
    #[serde(default)]
    pub steps: Vec<Step>,
    /// eigene Schritte für die Aktualisierung; ohne Angabe dieselben wie beim Bezug
    #[serde(default)]
    pub update_steps: Vec<Step>,
}

/// Ein Schritt, wie er ausgeführt wird (ENG-017/AK5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct PlannedStep {
    pub title: String,
    pub program: String,
    pub args: Vec<String>,
    pub env: BTreeMap<String, String>,
    /// kopierbare Befehlszeile
    pub line: String,
}

/// Ablauf eines Bezugs bzw. einer Aktualisierung.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct InstallPlan {
    pub engine: String,
    pub variant: String,
    pub variant_title: String,
    /// Quelle des Bezugs (DIST-005/AK5)
    pub source: String,
    pub dir: String,
    pub program: String,
    pub default_env: BTreeMap<String, String>,
    pub steps: Vec<PlannedStep>,
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

/// Prüft einen Text auf unbekannte Platzhalter.
fn check_placeholders(text: &str, at: &str) -> Result<(), String> {
    let mut rest = text;
    while let Some(start) = rest.find('{') {
        let after = rest.get(start..).unwrap_or_default();
        let end = after.find('}').map(|e| e + 1).unwrap_or(after.len());
        let token = after.get(..end).unwrap_or(after);
        if token != DIR {
            return Err(format!(
                "{at}: unbekannter Platzhalter {token} (erlaubt ist nur {DIR})"
            ));
        }
        rest = after.get(end..).unwrap_or_default();
    }
    Ok(())
}

fn check_steps(steps: &[Step], at: &str, kind: &str) -> Result<(), String> {
    for (i, step) in steps.iter().enumerate() {
        let here = format!("{at}, {kind} {}", i + 1);
        if step.run.first().is_none_or(|p| p.trim().is_empty()) {
            return Err(format!("{here} ({:?}): kein Befehl", step.title));
        }
        for word in &step.run {
            check_placeholders(word, &here)?;
        }
    }
    Ok(())
}

/// Prüft die Varianten eines Rezepts; die Meldung nennt die fehlerhafte Stelle
/// (ENG-017/AK4).
pub fn validate_variants(variants: &[Variant]) -> Result<(), String> {
    let mut seen = std::collections::BTreeSet::new();
    for v in variants {
        let at = format!("Variante {:?}", v.id);
        if !valid_id(&v.id) {
            return Err(format!(
                "{at}: Kennung nur aus Kleinbuchstaben, Ziffern, - und _"
            ));
        }
        if !seen.insert(v.id.clone()) {
            return Err(format!("{at}: Kennung doppelt vergeben"));
        }
        if v.source.trim().is_empty() {
            return Err(format!(
                "{at}: Quelle fehlt (source) – die Oberfläche nennt sie vor dem Bezug"
            ));
        }
        if !v.program.starts_with(DIR) {
            return Err(format!(
                "{at}: das Programm muss im eigenen Verzeichnis liegen und mit {DIR} beginnen"
            ));
        }
        check_placeholders(&v.program, &at)?;
        for (key, value) in v.env.iter().chain(&v.default_env) {
            check_placeholders(value, &format!("{at}, Umgebung {key}"))?;
        }
        if v.steps.is_empty() {
            return Err(format!("{at}: keine Schritte"));
        }
        check_steps(&v.steps, &at, "Schritt")?;
        check_steps(&v.update_steps, &at, "Aktualisierungsschritt")?;
    }
    Ok(())
}

fn fill(text: &str, dir: &str) -> String {
    text.replace(DIR, dir)
}

/// Plan für Bezug (`update = false`) oder Aktualisierung in das Verzeichnis `dir`.
pub fn plan(
    recipe: &crate::prereq::Recipe,
    variant: &str,
    dir: &str,
    update: bool,
) -> Result<InstallPlan, String> {
    let v = recipe
        .variants
        .iter()
        .find(|v| v.id == variant)
        .ok_or_else(|| format!("Variante {variant:?} gibt es im Rezept nicht"))?;
    let env: BTreeMap<String, String> = v
        .env
        .iter()
        .map(|(k, val)| (k.clone(), fill(val, dir)))
        .collect();
    let steps = if update && !v.update_steps.is_empty() {
        &v.update_steps
    } else {
        &v.steps
    };
    let steps = steps
        .iter()
        .filter_map(|s| {
            let mut words = s.run.iter().map(|w| fill(w, dir));
            let program = words.next()?;
            let args: Vec<String> = words.collect();
            let line = std::iter::once(&program)
                .chain(&args)
                .map(|w| quote(w))
                .collect::<Vec<_>>()
                .join(" ");
            Some(PlannedStep {
                title: s.title.clone(),
                program,
                args,
                env: env.clone(),
                line,
            })
        })
        .collect();
    Ok(InstallPlan {
        engine: recipe.engine.clone(),
        variant: v.id.clone(),
        variant_title: v.title.clone(),
        source: v.source.clone(),
        dir: dir.to_string(),
        program: fill(&v.program, dir),
        default_env: v
            .default_env
            .iter()
            .map(|(k, val)| (k.clone(), fill(val, dir)))
            .collect(),
        steps,
    })
}
