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
    /// Prüfart (ENG-030/AK1); ohne Angabe der Prüfbefehl
    #[serde(default, skip_serializing_if = "PrereqKind::is_command")]
    #[ts(as = "Option<PrereqKind>", optional)]
    pub kind: PrereqKind,
    /// Prüfbefehl ohne Shell; seine Ausgabe enthält die Version (Art `command`)
    #[serde(default)]
    pub check: Vec<String>,
    /// Datei (Art `file`) bzw. Gerätedatei (Art `device`)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub path: Option<String>,
    /// erlaubte Inhalte der Datei, ohne Leerraum am Rand (Art `file`)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub expect: Vec<String>,
    /// zu meidende Versionsbereiche (Art `kernel`)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<VersionRange>>", optional)]
    pub avoid: Vec<VersionRange>,
    /// Name der Gruppe (Art `group`)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    /// Schwere bei einem Mangel (ENG-030/AK2); ohne Angabe „blockiert“
    #[serde(default, skip_serializing_if = "Severity::is_block")]
    #[ts(as = "Option<Severity>", optional)]
    pub severity: Severity,
    /// Ist die Angabe an einer Quelle geprüft? Ungeprüftes wirkt höchstens als Hinweis
    /// (ENG-030/AK3).
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    #[ts(as = "Option<bool>", optional)]
    pub checked: bool,
    /// Quelle der Angabe (ENG-030/AK3)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    #[ts(as = "Option<String>", optional)]
    pub source: String,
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

fn yes() -> bool {
    true
}

fn is_true(b: &bool) -> bool {
    *b
}

/// Prüfart einer Voraussetzung (ENG-030/AK1, Spec v1.10 §5.1).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum PrereqKind {
    /// Prüfbefehl mit Versionsangabe (ENG-015)
    #[default]
    Command,
    /// Inhalt einer Datei gegen erlaubte Werte
    File,
    /// Kernelversion gegen erlaubte und zu meidende Bereiche
    Kernel,
    /// Gerätedatei vorhanden und für den Benutzer les- und schreibbar
    Device,
    /// Mitgliedschaft des Benutzers in einer Gruppe
    Group,
}

impl PrereqKind {
    pub fn is_command(&self) -> bool {
        *self == PrereqKind::Command
    }
}

/// Schwere einer Voraussetzung (ENG-030/AK2).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Severity {
    /// Start oder Bezug wird mit Meldung verweigert
    #[default]
    Block,
    /// Meldung, nichts wird verweigert
    Hint,
}

impl Severity {
    pub fn is_block(&self) -> bool {
        *self == Severity::Block
    }
}

/// Versionsbereich `[minimum, below)`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct VersionRange {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub minimum: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub below: Option<String>,
}

impl VersionRange {
    fn contains(&self, v: &str) -> bool {
        self.minimum
            .as_deref()
            .is_none_or(|m| compare_versions(v, m) != Ordering::Less)
            && self
                .below
                .as_deref()
                .is_none_or(|b| compare_versions(v, b) == Ordering::Less)
    }

    fn text(&self) -> String {
        match (&self.minimum, &self.below) {
            (Some(m), Some(b)) => format!("{m} bis vor {b}"),
            (Some(m), None) => format!("ab {m}"),
            (None, Some(b)) => format!("vor {b}"),
            (None, None) => "alle".into(),
        }
    }
}

/// Zustand einer Gerätedatei (ENG-030/AK1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeviceState {
    Missing,
    NoAccess,
    /// ohne Zugriff, weil eine schon eingetragene Gruppe noch nicht gilt (START-008/AK10)
    Pending(PendingGroup),
    Usable,
}

/// Gruppe, in die der Benutzer eingetragen ist, die der laufende Dienst aber noch nicht hat:
/// Gruppen gelten erst für danach angemeldete Sitzungen (START-008/AK10).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingGroup {
    pub name: String,
    /// Befehl, der das eigenständige Programm sofort mit der Gruppe startet
    pub restart: Option<String>,
}

impl PendingGroup {
    pub fn detail(&self) -> String {
        format!(
            "Gruppe {} ist eingetragen, gilt für das laufende InfVR aber noch nicht",
            self.name
        )
    }

    pub fn remedy(&self) -> String {
        match &self.restart {
            Some(cmd) => format!(
                "Sofort: infvr-server mit Strg+C beenden und im Terminal so starten: `{cmd}`. Nach dem nächsten Neustart des Rechners geht es ohne diesen Zusatz."
            ),
            None => "Den Rechner einmal neu starten, danach erneut prüfen.".into(),
        }
    }
}

/// Tatsachen des Rechners für die Prüfarten (ENG-030/AK8); eine Umsetzung für den Rechner,
/// eine für Tests (DEV-007/AK1).
pub trait HostProbe {
    /// Prüfbefehl ausführen (Art `command`)
    fn command(&self, check: &[String]) -> CheckOutcome;
    /// Inhalt einer Datei; `None`, wenn nicht lesbar
    fn file(&self, path: &str) -> Option<String>;
    /// Kernelversion (`uname -r`)
    fn kernel(&self) -> Option<String>;
    fn device(&self, path: &str) -> DeviceState;
    /// Gehört der Benutzer des Dienstes der Gruppe an? `None`, wenn nicht ermittelbar
    fn in_group(&self, name: &str) -> Option<bool>;
}

/// Bewertet eine Voraussetzung jeder Prüfart (ENG-015, ENG-030).
pub fn evaluate_on(
    prereq: &Prerequisite,
    probe: &dyn HostProbe,
    distros: &[String],
) -> PrereqResult {
    let (status, found, required) = match prereq.kind {
        PrereqKind::Command => {
            return evaluate(prereq, &probe.command(&prereq.check), distros);
        }
        PrereqKind::File => {
            let path = prereq.path.clone().unwrap_or_default();
            let wanted = prereq.expect.join(" oder ");
            match probe.file(&path) {
                None => (
                    PrereqStatus::Unverifiable,
                    Some(format!("{path} nicht lesbar")),
                    Some(wanted),
                ),
                Some(content) => {
                    let content = content.trim().to_string();
                    let ok = prereq.expect.iter().any(|e| e.trim() == content);
                    (
                        if ok {
                            PrereqStatus::Present
                        } else {
                            PrereqStatus::Missing
                        },
                        Some(content),
                        Some(wanted),
                    )
                }
            }
        }
        PrereqKind::Kernel => {
            let mut required: Vec<String> = required_text(prereq).into_iter().collect();
            required.extend(prereq.avoid.iter().map(|r| format!("nicht {}", r.text())));
            let required = Some(required.join(", "));
            match probe.kernel() {
                None => (PrereqStatus::Unverifiable, None, required),
                Some(release) => match extract_version(&release) {
                    None => (PrereqStatus::Unverifiable, Some(release), required),
                    Some(v) => {
                        let allowed = VersionRange {
                            minimum: prereq.minimum.clone(),
                            below: prereq.below.clone(),
                        };
                        let ok =
                            allowed.contains(&v) && !prereq.avoid.iter().any(|r| r.contains(&v));
                        (
                            if ok {
                                PrereqStatus::Present
                            } else {
                                PrereqStatus::Outdated
                            },
                            Some(release),
                            required,
                        )
                    }
                },
            }
        }
        PrereqKind::Device => {
            let path = prereq.path.clone().unwrap_or_default();
            match probe.device(&path) {
                DeviceState::Usable => (PrereqStatus::Present, Some(path), None),
                DeviceState::Missing => (PrereqStatus::Missing, None, Some(path)),
                DeviceState::NoAccess => (
                    PrereqStatus::Missing,
                    Some(format!("{path} ohne Zugriff")),
                    Some(format!("{path} les- und schreibbar")),
                ),
                DeviceState::Pending(group) => {
                    let mut r = finish(
                        prereq,
                        PrereqStatus::Missing,
                        Some(format!("{path} ohne Zugriff; {}", group.detail())),
                        None,
                        distros,
                    );
                    r.hint = Some(group.remedy());
                    r.command = None;
                    return r;
                }
            }
        }
        PrereqKind::Group => {
            let name = prereq.name.clone().unwrap_or_default();
            match probe.in_group(&name) {
                None => (PrereqStatus::Unverifiable, None, Some(name)),
                Some(true) => (PrereqStatus::Present, Some(name), None),
                Some(false) => (
                    PrereqStatus::Missing,
                    None,
                    Some(format!("Mitglied von {name}")),
                ),
            }
        }
    };
    finish(prereq, status, found, required, distros)
}

fn finish(
    prereq: &Prerequisite,
    status: PrereqStatus,
    found: Option<String>,
    required: Option<String>,
    distros: &[String],
) -> PrereqResult {
    PrereqResult {
        id: prereq.id.clone(),
        title: prereq.title.clone(),
        status,
        found,
        required,
        hint: status.blocks().then(|| hint_for(prereq, distros)).flatten(),
        command: status
            .blocks()
            .then(|| command_for(prereq, distros))
            .flatten(),
        blocking: status.blocks() && prereq.severity == Severity::Block && prereq.checked,
        severity: prereq.severity,
        checked: prereq.checked,
        source: prereq.source.clone(),
    }
}

fn check_fields(p: &Prerequisite) -> Result<(), RecipeError> {
    let missing = |what: &str| {
        Err(RecipeError::Invalid(format!(
            "Voraussetzung {:?} (Art {:?}): {what} fehlt",
            p.id, p.kind
        )))
    };
    match p.kind {
        PrereqKind::Command if p.check.is_empty() => Err(RecipeError::EmptyCheck(p.id.clone())),
        PrereqKind::File if p.path.is_none() => missing("path"),
        PrereqKind::File if p.expect.is_empty() => missing("expect"),
        PrereqKind::Kernel if p.minimum.is_none() && p.below.is_none() && p.avoid.is_empty() => {
            missing("minimum, below oder avoid")
        }
        PrereqKind::Device if p.path.is_none() => missing("path"),
        PrereqKind::Group if p.name.is_none() => missing("name"),
        _ => Ok(()),
    }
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
        for p in &recipe.prerequisites {
            check_fields(p)?;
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
    /// Ohne `needed_for` gilt eine Voraussetzung für Registrieren und Bezug, für den Start nur
    /// ausdrücklich (ENG-030/AK6).
    pub fn prerequisites_for(&self, purpose: Purpose) -> impl Iterator<Item = &Prerequisite> {
        self.prerequisites.iter().filter(move |p| {
            p.needed_for.contains(&purpose)
                || (p.needed_for.is_empty() && purpose != Purpose::Start)
        })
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
    /// Installationsbefehl für die Distribution des Rechners bei „fehlt" und „veraltet":
    /// deren Eintrag unter `hints`, nie `default` (START-008/AK2)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub command: Option<String>,
    /// verweigert Start oder Bezug: Mangel, Schwere „blockiert“ und geprüfte Angabe
    /// (ENG-030/AK2, AK3)
    #[serde(default)]
    #[ts(as = "Option<bool>", optional)]
    pub blocking: bool,
    #[serde(default)]
    #[ts(as = "Option<Severity>", optional)]
    pub severity: Severity,
    #[serde(default = "yes")]
    #[ts(as = "Option<bool>", optional)]
    pub checked: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    #[ts(as = "Option<String>", optional)]
    pub source: String,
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

/// Eintrag der Distribution unter `hints`: ein Befehl, den der Knopf „Installieren“ in
/// einem Terminal ausführt (START-008/AK2). `default` ist Text und kein Befehl.
pub fn command_for(prereq: &Prerequisite, distros: &[String]) -> Option<String> {
    distros
        .iter()
        .filter(|d| d.as_str() != "default")
        .find_map(|d| prereq.hints.get(d))
        .cloned()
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
    finish(prereq, status, found, required_text(prereq), distros)
}
