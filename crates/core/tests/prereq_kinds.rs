//! Prüfarten des Rechners als Rezeptdaten (ENG-030; Spec v1.10 §5.1), gegen hinterlegte
//! Tatsachen (ENG-030/AK8).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::BTreeMap;

use infvr_core::prereq::{
    CheckOutcome, DeviceState, HostProbe, PendingGroup, PrereqStatus, Recipe, RecipeError,
    Severity, evaluate_on,
};
use infvr_core::recipe::Purpose;

/// Hinterlegte Tatsachen
#[derive(Default)]
struct Fake {
    files: BTreeMap<String, String>,
    kernel: Option<String>,
    devices: BTreeMap<String, DeviceState>,
    groups: Option<Vec<String>>,
}

impl HostProbe for Fake {
    fn command(&self, _check: &[String]) -> CheckOutcome {
        CheckOutcome::NotFound
    }
    fn file(&self, path: &str) -> Option<String> {
        self.files.get(path).cloned()
    }
    fn kernel(&self) -> Option<String> {
        self.kernel.clone()
    }
    fn device(&self, path: &str) -> DeviceState {
        self.devices
            .get(path)
            .cloned()
            .unwrap_or(DeviceState::Missing)
    }
    fn in_group(&self, name: &str) -> Option<bool> {
        self.groups.as_ref().map(|g| g.iter().any(|x| x == name))
    }
}

const RECIPE: &str = r#"
format = 1
engine = "test"
title = "Test"

[[prerequisites]]
id = "cwsr"
title = "amdgpu: Modulparameter cwsr_enable"
kind = "file"
path = "/sys/module/amdgpu/parameters/cwsr_enable"
expect = ["1", "Y"]
severity = "block"
checked = true
source = "Test"
needed_for = ["start"]

[prerequisites.hints]
default = "Modulparameter amdgpu.cwsr_enable=1 setzen und neu starten."

[[prerequisites]]
id = "kernel"
title = "Kernel 7.0.x meiden"
kind = "kernel"
avoid = [{ minimum = "7.0", below = "7.1" }]
severity = "hint"
checked = false
source = "Steering-Brief vom 13.12.2026"
needed_for = ["start"]

[[prerequisites]]
id = "kfd"
title = "/dev/kfd"
kind = "device"
path = "/dev/kfd"
needed_for = ["start"]

[[prerequisites]]
id = "render"
title = "Gruppe render"
kind = "group"
name = "render"
"#;

fn recipe() -> Recipe {
    Recipe::from_toml(RECIPE).unwrap()
}

fn find<'a>(r: &'a Recipe, id: &str) -> &'a infvr_core::prereq::Prerequisite {
    r.prerequisites.iter().find(|p| p.id == id).unwrap()
}

/// ENG-030/AK4: Datei enthält `0` statt `1`/`Y` → Mangel mit dem Abhilfetext des Rezepts.
#[test]
fn eng_030_ak4_modulparameter_in_datei() {
    let r = recipe();
    let p = find(&r, "cwsr");
    let mut fake = Fake::default();
    fake.files.insert(p.path.clone().unwrap(), "0\n".into());
    let res = evaluate_on(p, &fake, &[]);
    assert_eq!(res.status, PrereqStatus::Missing);
    assert!(res.blocking);
    assert_eq!(res.found.as_deref(), Some("0"));
    assert_eq!(
        res.hint.as_deref(),
        Some("Modulparameter amdgpu.cwsr_enable=1 setzen und neu starten.")
    );
    fake.files.insert(p.path.clone().unwrap(), "Y\n".into());
    assert_eq!(evaluate_on(p, &fake, &[]).status, PrereqStatus::Present);
    // nicht lesbar: nicht prüfbar, blockiert nichts (ENG-015/AK6)
    let res = evaluate_on(p, &Fake::default(), &[]);
    assert_eq!(res.status, PrereqStatus::Unverifiable);
    assert!(!res.blocking);
}

/// ENG-030/AK5: „Kernel 7.0.x meiden“: `7.0.3-12-generic` meldet, `7.3.1` und
/// `6.17.0-14-generic` nicht.
#[test]
fn eng_030_ak5_kernelversion() {
    let r = recipe();
    let p = find(&r, "kernel");
    let check = |release: &str| {
        let fake = Fake {
            kernel: Some(release.into()),
            ..Fake::default()
        };
        evaluate_on(p, &fake, &[])
    };
    let bad = check("7.0.3-12-generic");
    assert_eq!(bad.status, PrereqStatus::Outdated);
    assert_eq!(bad.found.as_deref(), Some("7.0.3-12-generic"));
    assert!(bad.required.unwrap().contains("nicht 7.0 bis vor 7.1"));
    assert_eq!(check("7.3.1").status, PrereqStatus::Present);
    assert_eq!(check("6.17.0-14-generic").status, PrereqStatus::Present);
    let unknown = evaluate_on(p, &Fake::default(), &[]);
    assert_eq!(unknown.status, PrereqStatus::Unverifiable);
}

/// ENG-030/AK2, AK3: „Hinweis“ verweigert nichts; ungeprüftes „blockiert“ wirkt als Hinweis;
/// Quelle und Prüfstand sind am Ergebnis.
#[test]
fn eng_030_ak2_ak3_schwere_und_pruefstand() {
    let r = recipe();
    let kernel = find(&r, "kernel");
    let fake = Fake {
        kernel: Some("7.0.3".into()),
        ..Fake::default()
    };
    let res = evaluate_on(kernel, &fake, &[]);
    assert_eq!(res.severity, Severity::Hint);
    assert!(!res.blocking);
    assert!(!res.checked);
    assert_eq!(res.source, "Steering-Brief vom 13.12.2026");

    let mut unchecked = find(&r, "cwsr").clone();
    unchecked.checked = false;
    let mut fake = Fake::default();
    fake.files
        .insert(unchecked.path.clone().unwrap(), "0".into());
    let res = evaluate_on(&unchecked, &fake, &[]);
    assert_eq!(res.status, PrereqStatus::Missing);
    assert!(!res.blocking, "ungeprüft blockiert nie");
    assert!(res.hint.is_some(), "der Hinweis bleibt");
}

/// ENG-030/AK1: Gerätedatei und Gruppe als Prüfarten.
#[test]
fn eng_030_ak1_geraet_und_gruppe() {
    let r = recipe();
    let kfd = find(&r, "kfd");
    let group = find(&r, "render");
    let mut fake = Fake::default();
    assert_eq!(evaluate_on(kfd, &fake, &[]).status, PrereqStatus::Missing);
    fake.devices
        .insert("/dev/kfd".into(), DeviceState::NoAccess);
    let res = evaluate_on(kfd, &fake, &[]);
    assert_eq!(res.status, PrereqStatus::Missing);
    assert!(res.found.unwrap().contains("ohne Zugriff"));
    // START-008/AK10: Gruppe eingetragen, gilt noch nicht: nächster Schritt, kein Befehl
    fake.devices.insert(
        "/dev/kfd".into(),
        DeviceState::Pending(PendingGroup {
            name: "render".into(),
            restart: None,
        }),
    );
    let res = evaluate_on(kfd, &fake, &["ubuntu".to_string()]);
    assert_eq!(res.status, PrereqStatus::Missing);
    assert!(res.found.unwrap().contains("Gruppe render ist eingetragen"));
    assert!(res.hint.unwrap().contains("neu starten"));
    assert_eq!(res.command, None);
    fake.devices.insert("/dev/kfd".into(), DeviceState::Usable);
    assert_eq!(evaluate_on(kfd, &fake, &[]).status, PrereqStatus::Present);

    assert_eq!(
        evaluate_on(group, &fake, &[]).status,
        PrereqStatus::Unverifiable
    );
    fake.groups = Some(vec!["video".into()]);
    assert_eq!(evaluate_on(group, &fake, &[]).status, PrereqStatus::Missing);
    fake.groups = Some(vec!["video".into(), "render".into()]);
    assert_eq!(evaluate_on(group, &fake, &[]).status, PrereqStatus::Present);

    // Pflichtfelder je Prüfart
    let broken = RECIPE.replace("expect = [\"1\", \"Y\"]\n", "");
    assert!(matches!(
        Recipe::from_toml(&broken),
        Err(RecipeError::Invalid(m)) if m.contains("expect")
    ));
}

/// ENG-030/AK6: Voraussetzungen für den Start gelten nur, wo `needed_for` sie nennt; ohne
/// Angabe gelten sie für Registrieren und Bezug.
#[test]
fn eng_030_ak6_voraussetzungen_fuer_den_start() {
    let r = recipe();
    let start: Vec<&str> = r
        .prerequisites_for(Purpose::Start)
        .map(|p| p.id.as_str())
        .collect();
    assert_eq!(start, ["cwsr", "kernel", "kfd"]);
    let install: Vec<&str> = r
        .prerequisites_for(Purpose::Install)
        .map(|p| p.id.as_str())
        .collect();
    assert_eq!(install, ["render"]);
}

/// ENG-030/AK7: Die Bewertung liest nur Tatsachen; ein Mangel liefert einen kopierbaren
/// Hinweis, geändert wird nichts (die Schnittstelle kennt kein Schreiben).
#[test]
fn eng_030_ak7_nur_hinweise() {
    let r = recipe();
    let p = find(&r, "cwsr");
    let mut fake = Fake::default();
    fake.files.insert(p.path.clone().unwrap(), "0".into());
    let before = fake.files.clone();
    let res = evaluate_on(p, &fake, &[]);
    assert!(res.hint.is_some());
    assert_eq!(fake.files, before);
}
