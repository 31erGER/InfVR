//! Eintrag im Anwendungsmenü für das AppImage (DIST-010/AK4), ohne Fenster geprüft.
#![cfg(target_os = "linux")]
// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::path::{Path, PathBuf};

use infvr_app::menu_entry::MenuEntry;
use infvr_daemon::protocol::{ErrorKind, MenuStatus};
use serde_json::{Value, json};

fn temp(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("infvr-menu-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    root
}

fn files(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else {
                out.push(p.strip_prefix(dir).unwrap().display().to_string());
            }
        }
    }
    out.sort();
    out
}

fn status(menu: &MenuEntry) -> MenuStatus {
    serde_json::from_value(menu.rpc("app.menu.status", &Value::Null).unwrap().unwrap()).unwrap()
}

/// DIST-010/AK4: Ohne die Wahl des Benutzers schreibt die Anwendung nichts; auf Wunsch
/// trägt sie sich in das Anwendungsmenü ein und wieder aus.
#[test]
fn dist_010_ak4_menueeintrag_nur_auf_wahl() {
    let root = temp("wahl");
    let appimage = root.join("Programme/InfVR-x86_64.AppImage");
    let data = root.join("share");
    let menu = MenuEntry::new(Some(appimage.clone()), data.clone());

    let before = status(&menu);
    assert!(before.available && !before.installed, "{before:?}");
    assert!(files(&root).is_empty(), "ohne Wahl wird nichts geschrieben");

    let on = menu
        .rpc("app.menu.set", &json!({ "enabled": true }))
        .unwrap()
        .unwrap();
    let on: MenuStatus = serde_json::from_value(on).unwrap();
    assert!(on.installed && on.current, "{on:?}");
    assert_eq!(
        files(&data),
        [
            "applications/infvr-appimage.desktop",
            "icons/hicolor/128x128/apps/infvr-appimage.png"
        ]
    );
    let entry = std::fs::read_to_string(data.join("applications/infvr-appimage.desktop")).unwrap();
    assert!(entry.starts_with("[Desktop Entry]\n"), "{entry}");
    for line in [
        "Type=Application".to_string(),
        "Name=InfVR".to_string(),
        "Terminal=false".to_string(),
        format!("Exec=\"{}\"", appimage.display()),
        format!(
            "Icon={}",
            data.join("icons/hicolor/128x128/apps/infvr-appimage.png")
                .display()
        ),
    ] {
        assert!(
            entry.lines().any(|l| l == line),
            "{line} fehlt in:\n{entry}"
        );
    }
    assert_eq!(
        on.file,
        data.join("applications/infvr-appimage.desktop")
            .display()
            .to_string()
    );

    let off = menu
        .rpc("app.menu.set", &json!({ "enabled": false }))
        .unwrap()
        .unwrap();
    let off: MenuStatus = serde_json::from_value(off).unwrap();
    assert!(!off.installed, "{off:?}");
    assert!(
        files(&data).is_empty(),
        "wieder ausgetragen: {:?}",
        files(&data)
    );
}

/// DIST-010/AK4: Wurde die Datei verschoben, zeigt der Eintrag nicht mehr auf sie; ein
/// erneutes Eintragen richtet ihn. Sonderzeichen im Pfad sind nach den Regeln für
/// Menüeinträge geschützt.
#[test]
fn dist_010_ak4_eintrag_folgt_der_datei() {
    let root = temp("verschoben");
    let data = root.join("share");
    let old = MenuEntry::new(Some(root.join("alt/InfVR.AppImage")), data.clone());
    old.rpc("app.menu.set", &json!({ "enabled": true }))
        .unwrap()
        .unwrap();

    let moved = root.join("Meine $Programme/100% \"neu\"/InfVR.AppImage");
    let menu = MenuEntry::new(Some(moved), data.clone());
    let stale = status(&menu);
    assert!(stale.installed && !stale.current, "{stale:?}");
    menu.rpc("app.menu.set", &json!({ "enabled": true }))
        .unwrap()
        .unwrap();
    assert!(status(&menu).current);
    let entry = std::fs::read_to_string(data.join("applications/infvr-appimage.desktop")).unwrap();
    let exec = entry.lines().find(|l| l.starts_with("Exec=")).unwrap();
    assert!(
        exec.ends_with("/Meine \\$Programme/100%% \\\"neu\\\"/InfVR.AppImage\""),
        "{exec}"
    );
}

/// DIST-010/AK4: Nur das AppImage trägt sich ein; das `.deb` bringt seinen Menüeintrag mit.
/// Andere Aufrufe gehören nicht dem Menüeintrag.
#[test]
fn dist_010_ak4_nur_fuer_das_appimage() {
    let root = temp("deb");
    let menu = MenuEntry::new(None, root.join("share"));
    let s = status(&menu);
    assert!(!s.available && !s.installed, "{s:?}");
    let err = menu
        .rpc("app.menu.set", &json!({ "enabled": true }))
        .unwrap()
        .unwrap_err();
    assert_eq!(err.kind, ErrorKind::NotAllowed);
    assert!(files(&root).is_empty());
    assert!(menu.rpc("status", &Value::Null).is_none());
}
