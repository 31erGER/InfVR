//! Prüfbefehle der Voraussetzungen ausführen (ENG-015). Bewertet wird in der Kernlogik.
//! Es wird nichts installiert und keine Administratorrechte verlangt (ENG-015/AK4).

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use infvr_core::prereq::{CheckOutcome, DeviceState, HostProbe, PrereqResult, Recipe, evaluate_on};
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

/// Tatsachen dieses Rechners für die Prüfarten (ENG-030); geändert wird nichts (AK7).
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemProbe;

impl HostProbe for SystemProbe {
    fn command(&self, check: &[String]) -> CheckOutcome {
        run_check(check)
    }

    fn file(&self, path: &str) -> Option<String> {
        std::fs::read_to_string(path).ok()
    }

    fn kernel(&self) -> Option<String> {
        std::fs::read_to_string("/proc/sys/kernel/osrelease")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    }

    fn device(&self, path: &str) -> DeviceState {
        if !Path::new(path).exists() {
            return DeviceState::Missing;
        }
        if accessible(path) {
            DeviceState::Usable
        } else {
            DeviceState::NoAccess
        }
    }

    fn in_group(&self, name: &str) -> Option<bool> {
        in_group(name)
    }
}

#[cfg(unix)]
fn accessible(path: &str) -> bool {
    use nix::unistd::{AccessFlags, access};
    access(Path::new(path), AccessFlags::R_OK | AccessFlags::W_OK).is_ok()
}

#[cfg(not(unix))]
fn accessible(_path: &str) -> bool {
    false
}

#[cfg(unix)]
fn in_group(name: &str) -> Option<bool> {
    let gid = nix::unistd::Group::from_name(name).ok()??.gid;
    if nix::unistd::getegid() == gid {
        return Some(true);
    }
    Some(nix::unistd::getgroups().ok()?.contains(&gid))
}

#[cfg(not(unix))]
fn in_group(_name: &str) -> Option<bool> {
    None
}

/// Prüft nur die Voraussetzungen für einen Zweck (ENG-014/AK2: vor dem Bezug; ENG-030/AK6:
/// vor dem Start).
pub fn check_recipe_for(recipe: &Recipe, purpose: Purpose, variant: &str) -> Vec<PrereqResult> {
    check_recipe_for_on(recipe, purpose, variant, &SystemProbe)
}

/// Wie [`check_recipe_for`] mit eingespeisten Tatsachen (ENG-030/AK8).
pub fn check_recipe_for_on(
    recipe: &Recipe,
    purpose: Purpose,
    variant: &str,
    probe: &dyn HostProbe,
) -> Vec<PrereqResult> {
    let distros = distros();
    recipe
        .prerequisites_for_variant(purpose, variant)
        .map(|p| evaluate_on(p, probe, &distros))
        .collect()
}

/// Prüft alle Voraussetzungen eines Rezepts auf diesem Rechner.
pub fn check_recipe(recipe: &Recipe) -> Vec<PrereqResult> {
    let distros = distros();
    recipe
        .prerequisites
        .iter()
        .map(|p| evaluate_on(p, &SystemProbe, &distros))
        .collect()
}
