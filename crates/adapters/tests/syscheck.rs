//! Erhebung der Fakten für die Systemprüfung gegen echte Sonden (START-005).
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use infvr_adapters::syscheck::{
    SystemEnv, card_of_render, device_facts, dir_fact, model_mounts, mount_points, port_fact,
};

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("infvr-syscheck-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn is_root() -> bool {
    nix::unistd::getuid().is_root()
}

/// START-005/AK5: Ein nicht beschreibbares Verzeichnis wird erkannt; ein fehlendes,
/// aber anlegbares gilt als in Ordnung und bleibt ohne Rückstände.
#[test]
fn start_005_ak5_verzeichnis_nicht_beschreibbar() {
    let root = temp("dir");
    let ok = dir_fact("Daten", "INFVR_DATA_DIR", &root.join("neu/unter"));
    assert!(ok.writable, "{ok:?}");
    assert_eq!(
        std::fs::read_dir(root.join("neu/unter")).unwrap().count(),
        0
    );

    let locked = root.join("gesperrt");
    std::fs::create_dir_all(&locked).unwrap();
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o555)).unwrap();
    let fact = dir_fact("Konfiguration", "INFVR_CONFIG_DIR", &locked);
    // root darf alles; die Prüfumgebung läuft als gewöhnlicher Benutzer.
    assert!(!is_root(), "Test braucht einen gewöhnlichen Benutzer");
    assert!(!fact.writable);
    assert!(fact.error.is_some());
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
    let _ = std::fs::remove_dir_all(&root);
}

/// START-005/AK5: Ein belegter Port wird mit seinem Besitzer gemeldet, ohne selbst
/// einen Port zu öffnen.
#[test]
fn start_005_ak5_belegter_port() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let fact = port_fact("Probe", port, false);
    let owner = fact.occupied_by.clone().unwrap();
    assert!(
        owner.contains(&format!("PID {}", std::process::id())),
        "{owner}"
    );
    assert!(!fact.own);
    assert!(port_fact("Probe", port, true).own);
    drop(listener);
    let free = port_fact("Probe", port, true);
    assert!(free.occupied_by.is_none());
    assert!(!free.own);
}

/// START-005/AK2: Nachgebildete Gerätedateien: vorhandene werden gefunden, und es wird
/// geprüft, ob der Benutzer sie öffnen darf.
#[test]
fn start_005_ak2_geraetedateien() {
    let dev = temp("dev");
    assert!(device_facts(&dev).is_empty());
    std::fs::create_dir_all(dev.join("dri")).unwrap();
    for name in [
        "kfd",
        "dri/renderD128",
        "dri/card0",
        "nvidia0",
        "nvidiactl",
        "null",
    ] {
        std::fs::write(dev.join(name), b"").unwrap();
    }
    std::fs::set_permissions(
        dev.join("dri/renderD128"),
        std::fs::Permissions::from_mode(0o000),
    )
    .unwrap();
    let facts = device_facts(&dev);
    let root = dev.display().to_string();
    let names: Vec<&str> = facts
        .iter()
        .map(|f| f.path.trim_start_matches(root.as_str()))
        .collect();
    assert_eq!(
        names,
        vec!["/kfd", "/dri/renderD128", "/nvidia0", "/nvidiactl"]
    );
    assert!(!is_root(), "Test braucht einen gewöhnlichen Benutzer");
    assert!(facts[0].accessible);
    assert!(!facts[1].accessible, "gesperrtes Gerät gilt als zugänglich");
    let _ = std::fs::remove_dir_all(&dev);
}

/// START-003/AK5: Die eingehängten Modellordner stammen aus der Liste der Einhängepunkte;
/// leere werden als leer gemeldet.
#[test]
fn start_003_ak5_eingehaengte_modellordner() {
    let text = "\
36 25 0:32 / / rw,relatime - overlay overlay rw\n\
40 36 8:1 /srv/a /modelle/gross rw - ext4 /dev/sda1 rw\n\
41 36 8:1 /srv/b /modelle/mit\\040leer ro - ext4 /dev/sda1 rw\n\
42 36 8:1 /x /hf ro - ext4 /dev/sda1 rw\n";
    assert_eq!(
        mount_points(text),
        vec!["/", "/modelle/gross", "/modelle/mit leer", "/hf"]
    );

    let root = temp("mounts");
    let models = root.join("modelle");
    std::fs::create_dir_all(models.join("voll")).unwrap();
    std::fs::create_dir_all(models.join("leer")).unwrap();
    std::fs::write(models.join("voll/config.json"), b"{}").unwrap();
    let m = models.display();
    let mountinfo = root.join("mountinfo");
    std::fs::write(
        &mountinfo,
        format!(
            "1 0 0:1 / / rw - overlay overlay rw\n\
2 1 8:1 /a {m}/voll ro - ext4 /dev/sda1 rw\n\
3 1 8:1 /b {m}/leer ro - ext4 /dev/sda1 rw\n\
4 1 8:1 /c {m}-andere ro - ext4 /dev/sda1 rw\n"
        ),
    )
    .unwrap();
    let env = SystemEnv {
        container: true,
        dev_root: root.join("dev"),
        model_root: models.clone(),
        mountinfo,
        sys_root: PathBuf::from("/nicht-vorhanden/sys"),
        osrelease: PathBuf::from("/nicht-vorhanden/osrelease"),
        container_programs: Vec::new(),
        terminal: Default::default(),
        docker_contexts_meta: root.join("docker-contexts"),
    };
    let mounts = model_mounts(&env);
    assert_eq!(mounts.len(), 2, "{mounts:?}");
    assert_eq!(mounts[0].path, format!("{m}/leer"));
    assert!(mounts[0].empty);
    assert_eq!(mounts[1].path, format!("{m}/voll"));
    assert!(!mounts[1].empty);
    let _ = std::fs::remove_dir_all(&root);
}

/// ENG-031/AK2, CMD-009/AK3: Das Card-Gerät zum Render-Gerät über `/dev/dri/by-path`; fehlt
/// das Verzeichnis, wie in einem Container, über `<sys>/class/drm`.
#[test]
fn eng_031_ak2_card_geraet() {
    let dir = temp("card");
    let (dev, sys) = (dir.join("dev"), dir.join("sys"));
    let dri = dev.join("dri");
    std::fs::create_dir_all(&dri).unwrap();
    for n in ["renderD128", "renderD129", "card0", "card1"] {
        std::fs::write(dri.join(n), b"").unwrap();
    }
    let env = SystemEnv {
        dev_root: dev,
        sys_root: sys.clone(),
        ..SystemEnv::detect()
    };
    assert_eq!(card_of_render(&env, 0), None);
    let drm = sys.join("class/drm/renderD128/device/drm");
    for n in ["card1", "renderD128"] {
        std::fs::create_dir_all(drm.join(n)).unwrap();
    }
    let found = |card: &str, render: &str| Some((card.to_string(), render.to_string()));
    assert_eq!(card_of_render(&env, 0), found("card1", "renderD128"));
    assert_eq!(card_of_render(&env, 1), None);
    std::fs::create_dir_all(dri.join("by-path")).unwrap();
    for (name, to) in [
        ("pci-0000:7b:00.0-card", "../card0"),
        ("pci-0000:7b:00.0-render", "../renderD129"),
    ] {
        std::os::unix::fs::symlink(to, dri.join("by-path").join(name)).unwrap();
    }
    assert_eq!(card_of_render(&env, 1), found("card0", "renderD129"));
    assert_eq!(card_of_render(&env, 0), found("card1", "renderD128"));
    std::fs::remove_dir_all(&dir).unwrap();
}
