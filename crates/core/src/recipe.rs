//! Bezug und Aktualisierung einer Engine nach Rezept (ENG-014, ENG-008, ENG-017).
//!
//! Ein Rezept nennt je Variante (z. B. je Rechen-Backend) die Schritte als Befehle ohne
//! Shell. `{dir}` steht für das eigene Verzeichnis der Installation, `{version}` für die
//! zu beziehende Version (ENG-022) und `{<kennung>}` für eine Eingabe der Variante
//! (ENG-016/AK1). Wie die neueste Version zu ermitteln ist, steht ebenfalls im Rezept
//! (ENG-018); das Programm kennt dafür weder Adressen noch Paketnamen. Hier wird nur
//! geprüft und geplant; ausgeführt wird im Dienst.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::prereq::compare_versions;
use crate::shell::quote;

/// Platzhalter für das Installationsverzeichnis
pub const DIR: &str = "{dir}";
/// Platzhalter für die zu beziehende Version (ENG-022)
pub const VERSION: &str = "{version}";

/// Wofür eine Voraussetzung gilt; ohne Angabe für beides.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Purpose {
    /// Registrieren einer selbst installierten Engine
    Register,
    /// Bezug über das Produkt
    Install,
    /// Prüfung vor dem Start (ENG-030/AK6); nur ausdrücklich genannt
    Start,
}

/// Ein Schritt: Titel und Befehl ohne Shell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Step {
    pub title: String,
    pub run: Vec<String>,
}

/// Wie die Version aus der Ausgabe der Abfrage gelesen wird (ENG-018/AK1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Extract {
    /// Pfad in einer JSON-Ausgabe, Stellen mit Punkt getrennt (`info.version`, `0.name`)
    Json(String),
    /// Muster; die erste Gruppe (ohne Gruppe der ganze Treffer) ist die Version, von
    /// mehreren Treffern gilt die höchste
    Regex(String),
}

/// Abfrage der neuesten Version einer Variante (ENG-018/AK1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Latest {
    /// Befehl ohne Shell, wie ein Schritt
    pub run: Vec<String>,
    pub extract: Extract,
    /// woher die Auskunft stammt; die Oberfläche nennt es, bevor sie fragt (ENG-019/AK2)
    #[serde(default)]
    pub source: String,
    /// Verweis auf die Beschreibung der Änderungen (ENG-020/AK1)
    #[serde(default)]
    pub changes: String,
}

/// Eine Eingabe der Variante, z. B. die GPU-Familie, für die gebaut wird (ENG-016/AK1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Input {
    /// Kennung; in den Schritten als `{kennung}`
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub help: String,
    /// Befehl, dessen Ausgabe den Vorschlag liefert; der Benutzer kann ihn ändern
    #[serde(default)]
    pub detect: Vec<String>,
    /// Vorgabe, wenn nichts erkannt und nichts angegeben ist
    #[serde(default)]
    pub default: String,
}

const DEFAULT_RANK: u32 = 100;

fn default_rank() -> u32 {
    DEFAULT_RANK
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_default_rank(rank: &u32) -> bool {
    *rank == DEFAULT_RANK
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
    /// Hersteller der GPU, für die die Variante gebaut ist; ohne Angabe braucht sie keine
    /// (START-003/AK6)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub gpu: Option<crate::telemetry::GpuVendor>,
    /// Rang für die Empfehlung im Assistenten, kleiner zuerst (START-003/AK6)
    #[serde(default = "default_rank", skip_serializing_if = "is_default_rank")]
    #[ts(as = "Option<u32>", optional)]
    pub rank: u32,
    /// Laufzeit der entstehenden Installation (ENG-025/AK1); gespeicherte Rezepte ohne das
    /// Feld sind lokal
    #[serde(default, skip_serializing_if = "crate::container::Runtime::is_local")]
    #[ts(as = "Option<crate::container::Runtime>", optional)]
    pub runtime: crate::container::Runtime,
    /// Prüfstand der Angaben, etwa „Startskript …, gelesen 13.12.2026“ (CLAUDE.md)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    #[ts(as = "Option<String>", optional)]
    pub checked: String,
    /// zu registrierendes Programm, innerhalb von `{dir}`; bei Laufzeit „Container“ leer
    #[serde(default)]
    pub program: String,
    /// Startoptionen für die Laufzeit „Container“ (ENG-026/AK1)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub container: Option<crate::container::ContainerSpec>,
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
    /// wie die neueste Version zu ermitteln ist; ohne Angabe wird nicht gesucht (ENG-018)
    #[serde(default)]
    pub latest: Option<Latest>,
    /// Eingaben, die vor dem Bezug sichtbar und änderbar sind (ENG-016/AK1)
    #[serde(default)]
    pub inputs: Vec<Input>,
    /// Parameter der Engine, falls sie keine auswertbare Hilfe ausgibt (ENG-029/AK3)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parameters: Vec<RecipeParam>,
}

/// Ein Parameter aus dem Rezept (ENG-029/AK3, Spec v1.10 §3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct RecipeParam {
    /// Name, wie die Engine ihn erwartet, etwa `--weights`
    pub name: String,
    /// `bool`, `string`, `integer`, `float` oder `enum`
    #[serde(rename = "type")]
    pub kind: String,
    /// erlaubte Werte bei `enum`
    #[serde(default)]
    pub values: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub default: Option<String>,
    #[serde(default)]
    pub help: String,
    /// Stand der Angabe, etwa „Startskript, gelesen 13.12.2026“
    pub stand: String,
}

/// Schema aus der Parameterliste des Rezepts; jeder Parameter trägt den Vermerk „aus dem
/// Rezept, nicht aus der Engine ermittelt“ mit seinem Stand (ENG-029/AK3).
pub fn recipe_schema(params: &[RecipeParam]) -> Result<crate::schema::ParamSchema, String> {
    use crate::schema::{ParamDef, ParamSchema, SchemaSource, SectionDef, ValueType};
    let mut defs = Vec::new();
    for p in params {
        let value_type = match p.kind.as_str() {
            "bool" => ValueType::Bool { negation: None },
            "string" => ValueType::String,
            "integer" => ValueType::Integer,
            "float" => ValueType::Float,
            "enum" if !p.values.is_empty() => ValueType::Enum {
                choices: p.values.clone(),
            },
            other => {
                return Err(format!(
                    "Parameter {:?}: unbekannter Typ {other:?} (bool, string, integer, float, enum mit values)",
                    p.name
                ));
            }
        };
        let default = match (&p.default, &value_type) {
            (None, _) => None,
            (Some(d), ValueType::Integer) => Some(serde_json::json!(
                d.parse::<i64>()
                    .map_err(|_| format!("Parameter {:?}: Vorgabe {d:?} ist keine Zahl", p.name))?
            )),
            (Some(d), ValueType::Bool { .. }) => Some(serde_json::json!(d == "true")),
            (Some(d), _) => Some(serde_json::json!(d)),
        };
        let mut def = ParamDef::new(p.name.clone(), value_type);
        def.default = default;
        def.help = format!(
            "{}{}(aus dem Rezept, nicht aus der Engine ermittelt; Stand: {})",
            p.help,
            if p.help.is_empty() { "" } else { " " },
            p.stand
        );
        defs.push(def);
    }
    Ok(ParamSchema {
        source: SchemaSource::Recipe,
        sections: vec![SectionDef {
            key: String::new(),
            repeatable: false,
            params: defs,
        }],
    })
}

impl Variant {
    /// Sieht das Rezept die Wahl einer Version vor (ENG-022/AK3)?
    pub fn takes_version(&self) -> bool {
        self.steps
            .iter()
            .chain(&self.update_steps)
            .any(|s| s.run.iter().any(|w| w.contains(VERSION)))
            || self
                .container
                .as_ref()
                .is_some_and(|c| c.image.contains(VERSION))
    }

    /// Läuft die entstehende Installation im Container?
    pub fn is_container(&self) -> bool {
        self.runtime == crate::container::Runtime::Container
    }
}

/// Angaben des Benutzers zu einem Bezug: Version und Eingaben.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanValues {
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub inputs: BTreeMap<String, String>,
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
    /// Version, die bezogen wird, wenn das Rezept eine Versionsangabe vorsieht (ENG-022)
    #[serde(default)]
    pub version: Option<String>,
    /// eingesetzte Eingaben (ENG-016/AK1); eine Aktualisierung verwendet sie wieder
    #[serde(default)]
    pub inputs: BTreeMap<String, String>,
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

/// Prüft einen Text auf unbekannte Platzhalter. Platzhalter haben die Form `{kennung}`;
/// andere geschweifte Klammern (etwa in einem Skript) bleiben unberührt.
fn check_placeholders(text: &str, at: &str, allowed: &[String]) -> Result<(), String> {
    let mut rest = text;
    while let Some(start) = rest.find('{') {
        let after = rest.get(start..).unwrap_or_default();
        let end = after.find('}').map(|e| e + 1).unwrap_or(after.len());
        let token = after.get(..end).unwrap_or(after);
        let inner = token.trim_start_matches('{').trim_end_matches('}');
        if token.ends_with('}') && valid_id(inner) && !allowed.iter().any(|a| a == token) {
            return Err(format!(
                "{at}: unbekannter Platzhalter {token} (erlaubt: {})",
                if allowed.is_empty() {
                    "keiner".to_string()
                } else {
                    allowed.join(", ")
                }
            ));
        }
        // ein Zeichen weiter: Klammern können geschachtelt sein
        rest = after.get(1..).unwrap_or_default();
    }
    Ok(())
}

fn check_steps(steps: &[Step], at: &str, kind: &str, allowed: &[String]) -> Result<(), String> {
    for (i, step) in steps.iter().enumerate() {
        let here = format!("{at}, {kind} {}", i + 1);
        if step.run.first().is_none_or(|p| p.trim().is_empty()) {
            return Err(format!("{here} ({:?}): kein Befehl", step.title));
        }
        for word in &step.run {
            check_placeholders(word, &here, allowed)?;
        }
    }
    Ok(())
}

fn check_latest(latest: &Latest, at: &str) -> Result<(), String> {
    let here = format!("{at}, Versionsabfrage (latest)");
    if latest.run.first().is_none_or(|p| p.trim().is_empty()) {
        return Err(format!("{here}: kein Befehl"));
    }
    for word in &latest.run {
        // Die Abfrage läuft vor dem Bezug; es gibt weder Verzeichnis noch Version.
        check_placeholders(word, &here, &[])?;
    }
    match &latest.extract {
        Extract::Json(path) if path.trim().is_empty() => {
            return Err(format!("{here}: der Pfad in der JSON-Ausgabe fehlt"));
        }
        Extract::Json(_) => {}
        Extract::Regex(pattern) => {
            regex_lite::Regex::new(pattern)
                .map_err(|e| format!("{here}: Muster ist ungültig: {e}"))?;
        }
    }
    if latest.source.trim().is_empty() {
        return Err(format!(
            "{here}: es fehlt, woher die Auskunft stammt (source) – die Oberfläche nennt es vor der Suche"
        ));
    }
    Ok(())
}

fn check_inputs(inputs: &[Input], at: &str, home_allowed: bool) -> Result<(), String> {
    let mut seen = std::collections::BTreeSet::new();
    for input in inputs {
        let here = format!("{at}, Eingabe {:?}", input.id);
        if !valid_id(&input.id) {
            return Err(format!(
                "{here}: Kennung nur aus Kleinbuchstaben, Ziffern, - und _"
            ));
        }
        if input.id == "dir" || input.id == "version" {
            return Err(format!(
                "{here}: die Kennung ist vergeben ({DIR} und {VERSION} setzt das Produkt)"
            ));
        }
        if !seen.insert(input.id.as_str()) {
            return Err(format!("{here}: Kennung doppelt vergeben"));
        }
        if input.title.trim().is_empty() {
            return Err(format!("{here}: Bezeichnung fehlt (title)"));
        }
        for word in &input.detect {
            check_placeholders(word, &here, &[])?;
        }
        // Container: `{home}` in der Vorgabe wird beim Bezug eingesetzt (Spec v1.10 §2.4)
        let default = if home_allowed {
            input.default.replace("{home}", "/home")
        } else {
            input.default.clone()
        };
        if !default.is_empty() && !safe_value(&default) {
            return Err(format!("{here}: die Vorgabe enthält unzulässige Zeichen"));
        }
    }
    Ok(())
}

/// Abschnitt `container` einer Variante (ENG-026/AK1): Image vorhanden, nur bekannte
/// Platzhalter. Beschreibbar ist nur, was unter `volumes` steht (AK3).
fn check_container(v: &Variant, at: &str) -> Result<(), String> {
    let Some(c) = &v.container else {
        return Err(format!(
            "{at}: runtime = \"container\" verlangt den Abschnitt container"
        ));
    };
    if c.image.trim().is_empty() {
        return Err(format!("{at}: Image fehlt (container.image)"));
    }
    let inputs = v.inputs.iter().map(|i| format!("{{{}}}", i.id));
    let image_allowed: Vec<String> = [VERSION.to_string()]
        .into_iter()
        .chain(inputs.clone())
        .collect();
    check_placeholders(&c.image, &format!("{at}, container.image"), &image_allowed)?;
    let allowed: Vec<String> = [
        "{render}", "{card}", "{listen}", "{port}", "{home}", VERSION,
    ]
    .iter()
    .map(|s| s.to_string())
    .chain(inputs)
    .collect();
    let words = c
        .devices
        .iter()
        .chain(&c.group_add)
        .chain(&c.options)
        .chain(&c.volumes)
        .chain(c.ipc.iter())
        .chain(c.entrypoint.iter())
        .chain(c.command.iter().flatten())
        .chain(c.schema_command.iter().flatten())
        .chain(c.needs_space.iter().map(|n| &n.path));
    for word in words {
        check_placeholders(word, &format!("{at}, container"), &allowed)?;
    }
    for g in &c.group_add {
        if g.contains("{gid:") && !g.ends_with('}') {
            return Err(format!(
                "{at}, container.group_add: {g:?} nicht geschlossen"
            ));
        }
    }
    for vol in &c.volumes {
        if !vol.contains(':') {
            return Err(format!(
                "{at}, container.volumes: {vol:?} braucht die Form Quelle:Ziel"
            ));
        }
    }
    Ok(())
}

/// Warnungen der Prüfung eines Rezepts (ENG-026/AK8): Optionen, die einen Container weit
/// öffnen. Sie verhindern nichts.
pub fn warnings(recipe: &crate::prereq::Recipe) -> Vec<String> {
    recipe
        .variants
        .iter()
        .filter_map(|v| v.container.as_ref().map(|c| (v, c)))
        .flat_map(|(v, c)| {
            crate::container::wide_open(c)
                .into_iter()
                .map(move |w| format!("Variante {:?}: {w}", v.id))
        })
        .collect()
}

/// Werte, die in Befehle eingesetzt werden, bestehen nur aus Zeichen, die dort nichts
/// anderes bedeuten können.
pub fn safe_value(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 200
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._+-,;:=/@".contains(c))
}

/// Versionsangabe aus Ziffern und Punkten, wie sie eine Abfrage liefern darf; ein
/// vorangestelltes „v“ gehört nicht dazu.
fn plain_version(text: &str) -> Option<String> {
    let t = text.trim();
    let t = t.strip_prefix(['v', 'V']).unwrap_or(t);
    let ok = t.contains('.')
        && t.split('.')
            .all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()));
    ok.then(|| t.to_string())
}

/// Liest die Version aus der Ausgabe der Abfrage (ENG-018/AK1); bei Unlesbarem nennt der
/// Fehler den Grund (ENG-018/AK3).
pub fn read_latest(extract: &Extract, output: &str) -> Result<String, String> {
    if output.trim().is_empty() {
        return Err("die Ausgabe der Abfrage ist leer".into());
    }
    match extract {
        Extract::Json(path) => {
            let doc: serde_json::Value = serde_json::from_str(output)
                .map_err(|e| format!("die Ausgabe ist kein gültiges JSON: {e}"))?;
            let mut value = &doc;
            for part in path.split('.') {
                let next = match part.parse::<usize>() {
                    Ok(index) if value.is_array() => value.get(index),
                    _ => value.get(part),
                };
                value = next.ok_or_else(|| format!("{path} fehlt in der Ausgabe"))?;
            }
            let text = match value {
                serde_json::Value::String(s) => s.clone(),
                serde_json::Value::Number(n) => n.to_string(),
                other => other.to_string(),
            };
            plain_version(&text)
                .ok_or_else(|| format!("keine Versionsangabe unter {path}: {text:?}"))
        }
        Extract::Regex(pattern) => {
            let regex =
                regex_lite::Regex::new(pattern).map_err(|e| format!("Muster ist ungültig: {e}"))?;
            let found: Vec<String> = regex
                .captures_iter(output)
                .filter_map(|c| {
                    c.get(1)
                        .or_else(|| c.get(0))
                        .map(|m| m.as_str().to_string())
                })
                .collect();
            let Some(first) = found.first().cloned() else {
                return Err("das Muster trifft in der Ausgabe nicht zu".into());
            };
            found
                .iter()
                .filter_map(|t| plain_version(t))
                .max_by(|a, b| compare_versions(a, b))
                .ok_or_else(|| format!("keine Versionsangabe im Treffer des Musters: {first:?}"))
        }
    }
}

/// Ist `available` höher als die installierte Version (ENG-018/AK2)? Zusätze der
/// installierten Version (`0.35.0+cpu`) zählen nicht; ohne erkennbare installierte
/// Version gilt nichts als Update.
pub fn is_newer(installed: &str, available: &str) -> bool {
    match crate::prereq::extract_version(installed) {
        Some(have) => compare_versions(available, &have) == std::cmp::Ordering::Greater,
        None => false,
    }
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
                "{at}: Quelle fehlt (source) – die Oberfläche nennt sie vor der Installation"
            ));
        }
        let only_dir = [DIR.to_string()];
        if v.is_container() {
            check_container(v, &at)?;
        } else {
            if v.container.is_some() {
                return Err(format!(
                    "{at}: Abschnitt container nur mit runtime = \"container\""
                ));
            }
            if !v.program.starts_with(DIR) {
                return Err(format!(
                    "{at}: das Programm muss im eigenen Verzeichnis liegen und mit {DIR} beginnen"
                ));
            }
            check_placeholders(&v.program, &at, &only_dir)?;
            if v.steps.is_empty() {
                return Err(format!("{at}: keine Schritte"));
            }
        }
        for (key, value) in v.env.iter().chain(&v.default_env) {
            check_placeholders(value, &format!("{at}, Umgebung {key}"), &only_dir)?;
        }
        check_inputs(&v.inputs, &at, v.is_container())?;
        if !v.parameters.is_empty() {
            recipe_schema(&v.parameters).map_err(|e| format!("{at}: {e}"))?;
            if let Some(p) = v.parameters.iter().find(|p| p.stand.trim().is_empty()) {
                return Err(format!("{at}: Parameter {:?} ohne Stand", p.name));
            }
        }
        let allowed: Vec<String> = [DIR.to_string(), VERSION.to_string()]
            .into_iter()
            .chain(v.inputs.iter().map(|i| format!("{{{}}}", i.id)))
            .collect();
        check_steps(&v.steps, &at, "Schritt", &allowed)?;
        check_steps(&v.update_steps, &at, "Aktualisierungsschritt", &allowed)?;
        if let Some(latest) = &v.latest {
            check_latest(latest, &at)?;
        } else if v.takes_version() {
            return Err(format!(
                "{at}: die Schritte nutzen {VERSION}, das Rezept nennt aber keine Versionsabfrage (latest) – ohne sie ist die neueste Version nicht bestimmbar"
            ));
        }
    }
    Ok(())
}

/// Plan für Bezug (`update = false`) oder Aktualisierung in das Verzeichnis `dir`.
pub fn plan(
    recipe: &crate::prereq::Recipe,
    variant: &str,
    dir: &str,
    update: bool,
    values: &PlanValues,
) -> Result<InstallPlan, String> {
    plan_with(recipe, variant, dir, update, values, false)
}

/// Plan zur Ansicht vor dem Bezug: Fehlt die Version oder eine Eingabe noch, bleibt ihr
/// Platzhalter in den Schritten stehen (ENG-017/AK5). Angegebene Werte werden geprüft.
pub fn plan_preview(
    recipe: &crate::prereq::Recipe,
    variant: &str,
    dir: &str,
    update: bool,
    values: &PlanValues,
) -> Result<InstallPlan, String> {
    plan_with(recipe, variant, dir, update, values, true)
}

fn plan_with(
    recipe: &crate::prereq::Recipe,
    variant: &str,
    dir: &str,
    update: bool,
    values: &PlanValues,
    lenient: bool,
) -> Result<InstallPlan, String> {
    let v = recipe
        .variants
        .iter()
        .find(|v| v.id == variant)
        .ok_or_else(|| format!("Variante {variant:?} gibt es im Rezept nicht"))?;

    // ENG-022: Version nur, wo das Rezept sie vorsieht; dann aber bestimmt.
    let version = if v.takes_version() {
        match values.version.as_deref().filter(|s| !s.is_empty()) {
            Some(version) if safe_value(version) => Some(version.to_string()),
            Some(version) => {
                return Err(format!(
                    "Version {version:?} enthält unzulässige Zeichen (erlaubt: Buchstaben, Ziffern und . _ + - , ; : = / @)"
                ));
            }
            None if lenient => None,
            None => {
                return Err("Version fehlt: Das Rezept setzt sie in seine Schritte ein".into());
            }
        }
    } else if values.version.as_deref().is_some_and(|s| !s.is_empty()) {
        return Err(format!(
            "Variante {variant:?} sieht keine Wahl der Version vor"
        ));
    } else {
        None
    };
    // ENG-016/AK1: Eingaben – Angabe des Benutzers, sonst die Vorgabe des Rezepts.
    if let Some(unknown) = values
        .inputs
        .keys()
        .find(|k| !v.inputs.iter().any(|i| &i.id == *k))
    {
        return Err(format!(
            "Eingabe {unknown:?} gibt es in Variante {variant:?} nicht"
        ));
    }
    let mut inputs = BTreeMap::new();
    for input in &v.inputs {
        let value = values
            .inputs
            .get(&input.id)
            .map(String::as_str)
            .filter(|s| !s.is_empty())
            .unwrap_or(&input.default);
        if value.is_empty() {
            if lenient {
                continue;
            }
            return Err(format!("{}: Angabe fehlt", input.title));
        }
        if !safe_value(value) {
            return Err(format!(
                "{}: {value:?} enthält unzulässige Zeichen (erlaubt: Buchstaben, Ziffern und . _ + - , ; : = / @)",
                input.title
            ));
        }
        inputs.insert(input.id.clone(), value.to_string());
    }
    let fill = |text: &str, dir: &str| -> String {
        let mut out = text.replace(DIR, dir);
        if let Some(version) = &version {
            out = out.replace(VERSION, version);
        }
        for (id, value) in &inputs {
            out = out.replace(&format!("{{{id}}}"), value);
        }
        out
    };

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
        version,
        inputs,
    })
}
