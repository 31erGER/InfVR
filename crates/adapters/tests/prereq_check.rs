//! Prüfbefehle der Voraussetzungen auf einem echten System (ENG-015/AK2, AK4, AK6).
#![cfg(target_os = "linux")]
// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use infvr_adapters::prereq_check::{check_recipe, parse_os_release};
use infvr_core::prereq::{PrereqStatus, Recipe};

#[test]
fn os_release_mit_id_like() {
    let ids = parse_os_release("NAME=\"Pop!_OS\"\nID=pop\nID_LIKE=\"ubuntu debian\"\n");
    assert_eq!(ids, vec!["pop", "ubuntu", "debian"]);
    assert!(parse_os_release("").is_empty());
}

/// ENG-015/AK2, AK6: echte Prüfbefehle ergeben „vorhanden", „fehlt", „veraltet" bzw.
/// „nicht prüfbar"; ENG-015/AK4: geprüft wird nur, nichts installiert.
#[test]
fn eng_015_ak2_ak4_ak6_echte_pruefbefehle() {
    let dir = std::env::temp_dir().join(format!("infvr-prereq-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let tool = dir.join("tool");
    std::fs::write(&tool, "#!/bin/sh\necho 'tool version 2.4.1'\n").unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&tool, std::fs::Permissions::from_mode(0o755)).unwrap();
    let before: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .collect();

    let t = tool.display();
    let recipe = Recipe::from_toml(&format!(
        r#"format = 1
engine = "x"
title = "X"
[[prerequisites]]
id = "ok"
title = "ok"
check = ["{t}"]
minimum = "2.0"
[[prerequisites]]
id = "alt"
title = "alt"
check = ["{t}"]
minimum = "3.0"
[prerequisites.hints]
default = "neuer installieren"
[[prerequisites]]
id = "fehlt"
title = "fehlt"
check = ["/gibt/es/nicht"]
[[prerequisites]]
id = "unklar"
title = "unklar"
check = ["/bin/true"]
minimum = "1.0"
"#
    ))
    .unwrap();
    let results = check_recipe(&recipe);
    let status: Vec<_> = results.iter().map(|r| r.status).collect();
    assert_eq!(
        status,
        vec![
            PrereqStatus::Present,
            PrereqStatus::Outdated,
            PrereqStatus::Missing,
            PrereqStatus::Unverifiable
        ]
    );
    assert_eq!(results[1].found.as_deref(), Some("2.4.1"));
    assert_eq!(results[1].hint.as_deref(), Some("neuer installieren"));
    let after: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .collect();
    assert_eq!(before, after, "nichts wurde angelegt oder verändert");
}
