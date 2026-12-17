//! Prüfbefehle der Voraussetzungen ausführen (ENG-015). Bewertet wird in der Kernlogik.
//! Es wird nichts installiert und keine Administratorrechte verlangt (ENG-015/AK4).

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use infvr_core::prereq::{
    CheckOutcome, DeviceState, HostProbe, PendingGroup, PrereqResult, Recipe, evaluate_on,
};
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
            match owner_group(path).and_then(|g| pending_group(&g)) {
                Some(group) => DeviceState::Pending(group),
                None => DeviceState::NoAccess,
            }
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

/// Gruppe der Datei, soweit benannt.
#[cfg(unix)]
fn owner_group(path: &str) -> Option<String> {
    use std::os::unix::fs::MetadataExt;
    let gid = std::fs::metadata(path).ok()?.gid();
    Some(
        nix::unistd::Group::from_gid(nix::unistd::Gid::from_raw(gid))
            .ok()??
            .name,
    )
}

#[cfg(not(unix))]
fn owner_group(_path: &str) -> Option<String> {
    None
}

/// Ist der Benutzer in die Gruppe eingetragen, ohne dass dieser Prozess sie hat? Das ist der
/// Stand zwischen `usermod -aG` und der nächsten Anmeldung (START-008/AK10).
#[cfg(unix)]
pub fn pending_group(name: &str) -> Option<PendingGroup> {
    if in_group(name) != Some(false) {
        return None;
    }
    let user = nix::unistd::User::from_uid(nix::unistd::getuid())
        .ok()??
        .name;
    let group = nix::unistd::Group::from_name(name).ok()??;
    group.mem.contains(&user).then(|| PendingGroup {
        name: name.to_string(),
        restart: std::env::current_exe()
            .ok()
            .and_then(|exe| restart_command(name, &exe)),
    })
}

#[cfg(not(unix))]
pub fn pending_group(_name: &str) -> Option<PendingGroup> {
    None
}

/// `sg` startet das eigenständige Programm sofort mit der Gruppe. Für den Dienst der
/// Desktop-App und für Pfade, die Anführungszeichen bräuchten, gibt es keinen Vorschlag.
fn restart_command(group: &str, exe: &Path) -> Option<String> {
    let path = exe.to_str()?;
    let plain = path
        .chars()
        .all(|c| c.is_alphanumeric() || "/._-".contains(c));
    (plain && exe.file_name()?.to_str()? == "infvr-server").then(|| format!("sg {group} -c {path}"))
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

#[cfg(test)]
mod tests {
    use super::{pending_group, restart_command};
    use std::path::Path;

    /// START-008/AK10: Vorschlag nur für das eigenständige Programm.
    #[test]
    fn start_008_ak10_start_mit_der_gruppe() {
        assert_eq!(
            restart_command(
                "docker",
                Path::new("/home/a/Programme/infvr-server/infvr-server")
            )
            .as_deref(),
            Some("sg docker -c /home/a/Programme/infvr-server/infvr-server")
        );
        assert_eq!(
            restart_command("docker", Path::new("/usr/bin/infvr-daemon")),
            None
        );
        assert_eq!(
            restart_command("docker", Path::new("/home/a b/infvr-server")),
            None
        );
        assert_eq!(pending_group("diese-gruppe-gibt-es-nicht"), None);
    }
}
