//! Voraussetzungen einer Engine bewerten (ENG-015).
//!
//! Welche Voraussetzungen gelten, steht in einer Rezeptdatei (ENG-015/AK5). Das Ausführen
//! der Prüfbefehle übernimmt ein Adapter; hier wird nur bewertet, damit die Prüfung gegen
//! eine simulierte Systemumgebung testbar ist (AK7). Installiert wird nie etwas (AK4).

use std::cmp::Ordering;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::recipe::{Purpose, Variant, validate_variants};

pub const RECIPE_FORMAT: u64 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Prerequisite {
    pub id: String,
    pub title: String,
    /// Prüfbefehl ohne Shell; seine Ausgabe enthält die Version
    pub check: Vec<String>,
    /// geforderte Mindestversion (einschließlich)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minimum: Option<String>,
    /// erste nicht mehr unterstützte Version (ausschließlich)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub below: Option<String>,
    /// Installationshinweis je Distribution (`ID` aus os-release) und `default`
    #[serde(default)]
    pub hints: BTreeMap<String, String>,
    /// wofür die Voraussetzung gilt; leer heißt für Registrieren und Bezug
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub needed_for: Vec<Purpose>,
    /// nur für den Bezug dieser Varianten; leer heißt für alle
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variants: Vec<String>,
}

/// Rezept einer Engine: Voraussetzungen (ENG-015) und beziehbare Varianten (ENG-014).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Recipe {
    pub format: u64,
    pub engine: String,
    pub title: String,
    #[serde(default)]
    pub prerequisites: Vec<Prerequisite>,
    #[serde(default)]
    pub variants: Vec<Variant>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RecipeError {
    #[error("Rezept ist ungültig: {0}")]
    Toml(String),
    #[error("Rezept hat Format {found}, unterstützt wird {expected}")]
    UnsupportedFormat { found: u64, expected: u64 },
    #[error("Voraussetzung {0:?} hat keinen Prüfbefehl")]
    EmptyCheck(String),
    #[error("Rezept ist ungültig: {0}")]
    Invalid(String),
}

impl Recipe {
    pub fn from_toml(text: &str) -> Result<Recipe, RecipeError> {
        let recipe: Recipe = toml::from_str(text).map_err(|e| RecipeError::Toml(e.to_string()))?;
        if recipe.format != RECIPE_FORMAT {
            return Err(RecipeError::UnsupportedFormat {
                found: recipe.format,
                expected: RECIPE_FORMAT,
            });
        }
        if let Some(p) = recipe.prerequisites.iter().find(|p| p.check.is_empty()) {
            return Err(RecipeError::EmptyCheck(p.id.clone()));
        }
        validate_variants(&recipe.variants).map_err(RecipeError::Invalid)?;
        for p in &recipe.prerequisites {
            if let Some(v) = p
                .variants
                .iter()
                .find(|v| !recipe.variants.iter().any(|x| &x.id == *v))
            {
                return Err(RecipeError::Invalid(format!(
                    "Voraussetzung {:?}: Variante {v:?} gibt es im Rezept nicht",
                    p.id
                )));
            }
        }
        Ok(recipe)
    }

    /// Voraussetzungen für einen Zweck (ENG-014/AK2, ENG-015/AK1).
    pub fn prerequisites_for(&self, purpose: Purpose) -> impl Iterator<Item = &Prerequisite> {
        self.prerequisites
            .iter()
            .filter(move |p| p.needed_for.is_empty() || p.needed_for.contains(&purpose))
    }

    /// Voraussetzungen für den Bezug oder die Aktualisierung einer bestimmten Variante.
    pub fn prerequisites_for_variant<'a>(
        &'a self,
        purpose: Purpose,
        variant: &'a str,
    ) -> impl Iterator<Item = &'a Prerequisite> {
        self.prerequisites_for(purpose)
            .filter(move |p| p.variants.is_empty() || p.variants.iter().any(|v| v == variant))
    }
}

/// Ergebnis eines ausgeführten Prüfbefehls.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "detail", rename_all = "snake_case")]
pub enum CheckOutcome {
    /// Programm nicht gefunden
    NotFound,
    /// Programm lief; Exit-Code und zusammengefasste Ausgabe
    Output { code: Option<i32>, text: String },
    /// Prüfung selbst scheiterte (Zeitüberschreitung, keine Rechte …)
    Error(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[derive(ts_rs::TS)]
#[ts(export)]
pub enum PrereqStatus {
    Present,
    Missing,
    Outdated,
    Unverifiable,
}

impl PrereqStatus {
    /// „nicht prüfbar" blockiert nichts (ENG-015/AK6).
    pub fn blocks(self) -> bool {
        matches!(self, PrereqStatus::Missing | PrereqStatus::Outdated)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct PrereqResult {
    pub id: String,
    pub title: String,
    pub status: PrereqStatus,
    pub found: Option<String>,
    pub required: Option<String>,
    /// kopierbarer Installationshinweis bei „fehlt" und „veraltet" (ENG-015/AK3)
    pub hint: Option<String>,
}

/// Erste Versionsangabe der Form `1.2` oder `1.2.3` im Text.
pub fn extract_version(text: &str) -> Option<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars.get(i).is_some_and(char::is_ascii_digit)
            && (i == 0 || !chars.get(i - 1).is_some_and(|c| c.is_ascii_alphanumeric()))
        {
            let mut j = i;
            let mut dots = 0;
            while let Some(c) = chars.get(j) {
                if c.is_ascii_digit() {
                    j += 1;
                } else if *c == '.' && chars.get(j + 1).is_some_and(char::is_ascii_digit) {
                    dots += 1;
                    j += 1;
                } else {
                    break;
                }
            }
            if dots >= 1 {
                return Some(chars.get(i..j).unwrap_or_default().iter().collect());
            }
            i = j.max(i + 1);
        } else {
            i += 1;
        }
    }
    None
}

/// Vergleicht Versionen numerisch je Stelle; fehlende Stellen zählen als 0.
pub fn compare_versions(a: &str, b: &str) -> Ordering {
    let parts = |v: &str| -> Vec<u64> {
        v.split('.')
            .map(|p| {
                p.chars()
                    .take_while(char::is_ascii_digit)
                    .collect::<String>()
                    .parse()
                    .unwrap_or(0)
            })
            .collect()
    };
    let (pa, pb) = (parts(a), parts(b));
    for i in 0..pa.len().max(pb.len()) {
        let x = pa.get(i).copied().unwrap_or(0);
        let y = pb.get(i).copied().unwrap_or(0);
        match x.cmp(&y) {
            Ordering::Equal => continue,
            other => return other,
        }
    }
    Ordering::Equal
}

fn hint_for(prereq: &Prerequisite, distros: &[String]) -> Option<String> {
    distros
        .iter()
        .find_map(|d| prereq.hints.get(d))
        .or_else(|| prereq.hints.get("default"))
        .cloned()
}

fn required_text(prereq: &Prerequisite) -> Option<String> {
    match (&prereq.minimum, &prereq.below) {
        (Some(min), Some(below)) => Some(format!(">= {min}, < {below}")),
        (Some(min), None) => Some(format!(">= {min}")),
        (None, Some(below)) => Some(format!("< {below}")),
        (None, None) => None,
    }
}

/// Bewertet das Ergebnis eines Prüfbefehls. `distros`: `ID` und `ID_LIKE` aus os-release.
pub fn evaluate(prereq: &Prerequisite, outcome: &CheckOutcome, distros: &[String]) -> PrereqResult {
    let needs_version = prereq.minimum.is_some() || prereq.below.is_some();
    let (status, found) = match outcome {
        CheckOutcome::NotFound => (PrereqStatus::Missing, None),
        CheckOutcome::Error(_) => (PrereqStatus::Unverifiable, None),
        CheckOutcome::Output { code, .. } if *code != Some(0) => (PrereqStatus::Missing, None),
        CheckOutcome::Output { text, .. } => match extract_version(text) {
            None if needs_version => (PrereqStatus::Unverifiable, None),
            None => (PrereqStatus::Present, None),
            Some(v) => {
                let too_old = prereq
                    .minimum
                    .as_deref()
                    .is_some_and(|m| compare_versions(&v, m) == Ordering::Less);
                let too_new = prereq
                    .below
                    .as_deref()
                    .is_some_and(|b| compare_versions(&v, b) != Ordering::Less);
                let status = if too_old || too_new {
                    PrereqStatus::Outdated
                } else {
                    PrereqStatus::Present
                };
                (status, Some(v))
            }
        },
    };
    PrereqResult {
        id: prereq.id.clone(),
        title: prereq.title.clone(),
        status,
        found,
        required: required_text(prereq),
        hint: status.blocks().then(|| hint_for(prereq, distros)).flatten(),
    }
}
