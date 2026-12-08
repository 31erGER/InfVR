//! Prüfung der Voraussetzungen gegen eine simulierte Systemumgebung (ENG-015).
// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::cmp::Ordering;

use infvr_core::prereq::{
    CheckOutcome, PrereqStatus, Recipe, compare_versions, evaluate, extract_version,
};

const RECIPE: &str = r#"
format = 1
engine = "test"
title = "Test-Engine"

[[prerequisites]]
id = "python"
title = "Python"
check = ["python3", "--version"]
minimum = "3.10"
below = "3.14"
[prerequisites.hints]
ubuntu = "sudo apt install python3.12 python3.12-venv"
default = "Python 3.10 bis 3.13 installieren"

[[prerequisites]]
id = "git"
title = "git"
check = ["git", "--version"]
[prerequisites.hints]
default = "git installieren"
"#;

fn recipe() -> Recipe {
    Recipe::from_toml(RECIPE).unwrap()
}

fn out(text: &str) -> CheckOutcome {
    CheckOutcome::Output {
        code: Some(0),
        text: text.into(),
    }
}

/// ENG-015/AK2: Zustände „vorhanden", „fehlt", „veraltet" mit gefundener und geforderter
/// Version. ENG-015/AK7: geprüft gegen eine simulierte Systemumgebung.
#[test]
fn eng_015_ak2_ak7_zustaende() {
    let r = recipe();
    let python = &r.prerequisites[0];
    let ok = evaluate(python, &out("Python 3.12.3"), &["ubuntu".into()]);
    assert_eq!(ok.status, PrereqStatus::Present);
    assert_eq!(ok.found.as_deref(), Some("3.12.3"));
    assert_eq!(ok.required.as_deref(), Some(">= 3.10, < 3.14"));
    assert!(ok.hint.is_none());

    let old = evaluate(python, &out("Python 3.9.18"), &["ubuntu".into()]);
    assert_eq!(old.status, PrereqStatus::Outdated);
    let too_new = evaluate(python, &out("Python 3.14.0"), &["ubuntu".into()]);
    assert_eq!(too_new.status, PrereqStatus::Outdated);

    let missing = evaluate(python, &CheckOutcome::NotFound, &["fedora".into()]);
    assert_eq!(missing.status, PrereqStatus::Missing);
    assert_eq!(missing.found, None);
}

/// ENG-015/AK3: Für „fehlt" und „veraltet" ein Hinweis passend zur Distribution, sonst der
/// allgemeine.
#[test]
fn eng_015_ak3_hinweis_je_distribution() {
    let r = recipe();
    let python = &r.prerequisites[0];
    let ubuntu = evaluate(
        python,
        &CheckOutcome::NotFound,
        &["ubuntu".into(), "debian".into()],
    );
    assert_eq!(
        ubuntu.hint.as_deref(),
        Some("sudo apt install python3.12 python3.12-venv")
    );
    let derivative = evaluate(
        python,
        &CheckOutcome::NotFound,
        &["pop".into(), "ubuntu".into()],
    );
    assert_eq!(derivative.hint, ubuntu.hint, "ID_LIKE wird berücksichtigt");
    let other = evaluate(python, &out("Python 3.8.0"), &["arch".into()]);
    assert_eq!(
        other.hint.as_deref(),
        Some("Python 3.10 bis 3.13 installieren")
    );
}

/// ENG-015/AK6: Nicht prüfbare Voraussetzungen blockieren nichts.
#[test]
fn eng_015_ak6_nicht_pruefbar() {
    let r = recipe();
    let python = &r.prerequisites[0];
    let garbled = evaluate(python, &out("command produced nonsense"), &[]);
    assert_eq!(garbled.status, PrereqStatus::Unverifiable);
    let error = evaluate(
        python,
        &CheckOutcome::Error("Zeitüberschreitung".into()),
        &[],
    );
    assert_eq!(error.status, PrereqStatus::Unverifiable);
    assert!(!PrereqStatus::Unverifiable.blocks());
    assert!(PrereqStatus::Missing.blocks() && PrereqStatus::Outdated.blocks());

    let git = &r.prerequisites[1];
    let present = evaluate(git, &out("git version 2.47.1"), &[]);
    assert_eq!(
        present.status,
        PrereqStatus::Present,
        "ohne Mindestversion genügt Vorhandensein"
    );
    let failing = evaluate(
        git,
        &CheckOutcome::Output {
            code: Some(127),
            text: String::new(),
        },
        &[],
    );
    assert_eq!(failing.status, PrereqStatus::Missing);
}

/// ENG-015/AK5: Voraussetzungen stehen in der Rezeptdatei, nicht im Programm; ungültige
/// Rezepte werden abgewiesen.
#[test]
fn eng_015_ak5_aus_rezeptdatei() {
    assert_eq!(recipe().prerequisites.len(), 2);
    assert!(
        Recipe::from_toml(
            "format = 1\nengine = \"x\"\ntitle = \"X\"\n[[prerequisites]]\nid = \"a\"\n"
        )
        .is_err()
    );
    assert!(Recipe::from_toml("format = 2\nengine = \"x\"\ntitle = \"X\"\n").is_err());
}

#[test]
fn versionen() {
    assert_eq!(extract_version("Python 3.12.3"), Some("3.12.3".into()));
    assert_eq!(
        extract_version("cmake version 3.28.1-dirty"),
        Some("3.28.1".into())
    );
    assert_eq!(extract_version("nichts"), None);
    assert_eq!(compare_versions("3.10", "3.9"), Ordering::Greater);
    assert_eq!(compare_versions("3.10.0", "3.10"), Ordering::Equal);
    assert_eq!(compare_versions("6.3", "6.10"), Ordering::Less);
}
