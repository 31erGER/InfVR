//! Prüfbefehle der Voraussetzungen ausführen (ENG-015). Bewertet wird in der Kernlogik.
//! Es wird nichts installiert und keine Administratorrechte verlangt (ENG-015/AK4).

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use infvr_core::prereq::{CheckOutcome, PrereqResult, Recipe, evaluate};
use infvr_core::recipe::Purpose;

use crate::run::{RunError, run_capture};

const CHECK_TIMEOUT: Duration = Duration::from_secs(10);

/// `ID` und `ID_LIKE` aus dem Text von `/etc/os-release`, in dieser Reihenfolge.
pub fn parse_os_release(text: &str) -> Vec<String> {
    let value = |key: &str| {
        text.lines()
            .find_map(|l| l.strip_prefix(key)?.strip_prefix('='))
            .map(|v| v.trim().trim_matches('"').to_string())
    };
    let mut ids: Vec<String> = value("ID").into_iter().collect();
    if let Some(like) = value("ID_LIKE") {
        ids.extend(like.split_whitespace().map(str::to_string));
    }
    ids
}

/// Distributionen des Rechners; leer, wenn nicht ermittelbar.
pub fn distros() -> Vec<String> {
    std::fs::read_to_string("/etc/os-release")
        .map(|t| parse_os_release(&t))
        .unwrap_or_default()
}

/// Führt einen Prüfbefehl aus.
pub fn run_check(check: &[String]) -> CheckOutcome {
    let Some((program, args)) = check.split_first() else {
        return CheckOutcome::Error("leerer Prüfbefehl".into());
    };
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match run_capture(Path::new(program), &args, &BTreeMap::new(), CHECK_TIMEOUT) {
        Ok(out) => CheckOutcome::Output {
            code: out.code,
            text: format!("{}\n{}", out.stdout, out.stderr),
        },
        Err(RunError::NotFound(_)) => CheckOutcome::NotFound,
        Err(e) => CheckOutcome::Error(e.to_string()),
    }
}

/// Prüft alle Voraussetzungen eines Rezepts auf diesem Rechner.
/// Prüft nur die Voraussetzungen für einen Zweck (ENG-014/AK2: vor dem Bezug).
pub fn check_recipe_for(recipe: &Recipe, purpose: Purpose, variant: &str) -> Vec<PrereqResult> {
    let distros = distros();
    recipe
        .prerequisites_for_variant(purpose, variant)
        .map(|p| evaluate(p, &run_check(&p.check), &distros))
        .collect()
}

pub fn check_recipe(recipe: &Recipe) -> Vec<PrereqResult> {
    let distros = distros();
    recipe
        .prerequisites
        .iter()
        .map(|p| evaluate(p, &run_check(&p.check), &distros))
        .collect()
}
