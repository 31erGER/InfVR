//! Empfehlungsliste (DL-001, DL-002, DL-004, DL-005, DL-007; Spec v1.10 §7, §8).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use infvr_core::recommend::{
    ActionKind, LayerProgress, RateWindow, RecommendationList, RecommendationState, Recorded,
    SpaceVerdict, command, entry_state, local_path, space_check, target,
};

const SHIPPED: &str = include_str!("../../adapters/assets/empfehlungen.toml");

fn shipped() -> RecommendationList {
    RecommendationList::from_toml(SHIPPED, "empfehlungen.toml").unwrap()
}

/// DL-001/AK1, AK2, AK4, AK5: Die mitgelieferte Vorlage ist gültig, nennt je Eintrag die
/// Pflichtangaben und den Prüfvermerk; `manual_only` hat keinen Bezug.
#[test]
fn dl_001_ak1_ak2_ak4_ak5_mitgelieferte_liste() {
    let list = shipped();
    let ids: Vec<&str> = list.entries.iter().map(|e| e.id.as_str()).collect();
    // Radiance vorn, solange es die Vorgabe ist (E-030)
    assert_eq!(
        ids,
        [
            "radiance-qwen4-iq4r-v4",
            "radiance-qwen38-iq5r-v4",
            "radiance-qwen4-iq4r-l-v4",
            "radiance-qwen4-iq5r-s-v4",
            "radiance-qwen4-iq4r-rkcth",
            "paiton-image-qwen4",
            "paiton-repository",
        ]
    );
    for e in &list.entries {
        if e.action == ActionKind::ManualOnly {
            assert!(command(&list, e, "/d", "docker").is_err(), "{}", e.id);
        } else {
            assert!(e.disk_bytes.is_some(), "{}", e.id);
        }
        if e.action == ActionKind::HfDownload {
            assert!(e.vram_mib.is_some(), "{}", e.id);
            // an der Dateiliste auf Hugging Face belegt (E-037); sonst liefe das Laden ins Leere
            for field in ["repo", "file", "disk_bytes"] {
                assert!(e.checked.iter().any(|c| c == field), "{}: {field}", e.id);
            }
        }
    }
    let paiton = list.entry("paiton-image-qwen4").unwrap();
    assert_eq!(paiton.checked, ["image", "disk_bytes"]);
}

const BASE: &str = r#"
version = 1
[actions.git_clone]
tool = "git"
run = ["clone", "{url}", "{target}"]

[[entries]]
id = "a"
group = "A"
title = "A"
action = "git_clone"
url = "https://example.org/a.git"
source_url = "https://example.org/a"
engine = "x"
why = "weil"
disk_bytes = 1
"#;

/// DL-001/AK3: Fehlerhafte Listen nennen Datei, Eintrag und Grund.
#[test]
fn dl_001_ak3_fehlerhafte_listen() {
    assert!(RecommendationList::from_toml(BASE, "liste.toml").is_ok());
    let entry = &BASE[BASE.find("[[entries]]").unwrap()..];
    let cases = [
        (
            BASE.replace("why = \"weil\"\n", ""),
            "Eintrag „a“: Pflichtfeld why fehlt",
        ),
        (
            BASE.replace("disk_bytes = 1\n", ""),
            "Eintrag „a“: Pflichtfeld disk_bytes fehlt",
        ),
        (
            BASE.replace("action = \"git_clone\"", "action = \"torrent\""),
            "torrent",
        ),
        (format!("{BASE}{entry}"), "Eintrag „a“: Kennung doppelt"),
        (
            BASE.replace("{target}", "{ziel}"),
            "unbekannter Platzhalter {ziel}",
        ),
        (
            BASE.replace("https://example.org/a.git", "-uhttps://x"),
            "url",
        ),
        (
            BASE.replace("[actions.git_clone]", "[actions.git_klon]"),
            "unbekannte Art des Ladens „git_klon“",
        ),
        (
            BASE.replace("disk_bytes = 1", "disk_bytes = 1\nchecked = [\"groesse\"]"),
            "unbekanntes Feld „groesse“",
        ),
    ];
    for (text, want) in cases {
        let e = RecommendationList::from_toml(&text, "liste.toml")
            .unwrap_err()
            .to_string();
        assert!(e.starts_with("liste.toml: "), "{e}");
        assert!(e.contains(want), "{want} fehlt in: {e}");
    }
}

/// DL-007/AK1: Modelle nach Herausgeber und Repository, Repositories unter `_quellen`,
/// Images bei der Laufzeit. DL-003/AK1: Befehl aus der Vorlage, jedes Argument einzeln.
#[test]
fn dl_007_ak1_dl_003_ak1_ablage_und_befehl() {
    let list = shipped();
    let model = list.entry("radiance-qwen4-iq4r-v4").unwrap();
    assert_eq!(
        target(model, "/d/modelle/").as_deref(),
        Some("/d/modelle/StillDeadcode/qwen4-35b-a3b-iqr-v4")
    );
    assert_eq!(
        local_path(model, "/d/modelle").as_deref(),
        Some("/d/modelle/StillDeadcode/qwen4-35b-a3b-iqr-v4/qwen4-35b-a3b-iq4r-v4-df2-1215.rad")
    );
    let c = command(&list, model, "/d/modelle", "docker").unwrap();
    assert_eq!(c.program, "hf");
    assert_eq!(
        c.args,
        [
            "download",
            "StillDeadcode/qwen4-35b-a3b-iqr-v4",
            "qwen4-35b-a3b-iq4r-v4-df2-1215.rad",
            "--local-dir",
            "/d/modelle/StillDeadcode/qwen4-35b-a3b-iqr-v4"
        ]
    );
    assert_eq!(c.secret_env["HF_TOKEN"], "hf_token");
    let repo = RecommendationList::from_toml(BASE, "l").unwrap();
    assert_eq!(
        target(repo.entry("a").unwrap(), "/d").as_deref(),
        Some("/d/_quellen/a")
    );
    let image = list.entry("paiton-image-qwen4").unwrap();
    assert_eq!(target(image, "/d"), None);
    let c = command(&list, image, "/d", "/usr/bin/podman").unwrap();
    assert_eq!(c.program, "/usr/bin/podman");
    assert_eq!(
        c.args,
        ["pull", image.image.as_deref().unwrap()],
        "Befehlsvorlage der Liste"
    );
    assert!(c.hint.contains("installiert die Container-Laufzeit nicht"));
}

/// DL-002/AK1, AK2, AK5: Zustände aus Auftrag, Vermerk und Ablage.
#[test]
fn dl_002_ak1_ak2_ak5_zustaende() {
    let list = shipped();
    let e = list.entry("radiance-qwen4-iq4r-v4").unwrap();
    assert_eq!(
        entry_state(e, false, None, false),
        RecommendationState::NotInstalled
    );
    assert_eq!(
        entry_state(e, false, None, true),
        RecommendationState::Installed
    );
    assert_eq!(
        entry_state(e, true, None, true),
        RecommendationState::Downloading
    );
    let partial = Recorded {
        partial: true,
        ..Recorded::default()
    };
    assert_eq!(
        entry_state(e, false, Some(&partial), true),
        RecommendationState::Partial
    );
    // nach einem Neustart: ein laufender Auftrag ist unvollständig
    let running = Recorded {
        running: true,
        ..Recorded::default()
    };
    assert_eq!(
        entry_state(e, false, Some(&running), false),
        RecommendationState::Partial
    );
    let failed = Recorded {
        error: Some("kein Netz".into()),
        ..Recorded::default()
    };
    assert_eq!(
        entry_state(e, false, Some(&failed), false),
        RecommendationState::Error {
            reason: "kein Netz".into()
        }
    );
    let manual = list.entry("paiton-repository").unwrap();
    assert_eq!(
        entry_state(manual, false, None, false),
        RecommendationState::Manual
    );
}

/// DL-004/AK1, AK2, AK3: Bedarf abzüglich vorhandener Teile zuzüglich Reserve.
#[test]
fn dl_004_ak1_ak2_ak3_platz() {
    const GB: u64 = 1_000_000_000;
    assert_eq!(
        space_check(Some(51 * GB), 40 * GB, 0, 10, "/d"),
        SpaceVerdict::Ok
    );
    match space_check(Some(49 * GB), 40 * GB, 0, 10, "/d") {
        SpaceVerdict::Block(m) => {
            assert!(
                m.contains("/d") && m.contains("benötigt 50.0 GB") && m.contains("frei 49.0 GB"),
                "{m}"
            );
        }
        other => panic!("{other:?}"),
    }
    // 5 GB liegen schon vor
    assert_eq!(
        space_check(Some(46 * GB), 40 * GB, 5 * GB, 10, "/d"),
        SpaceVerdict::Ok
    );
    assert!(matches!(
        space_check(None, 40 * GB, 0, 10, "/var/lib/docker"),
        SpaceVerdict::Hint(m) if m.contains("nicht ermittelbar")
    ));
}

/// DL-005/AK2, AK4: Schichten aus den Zeilen der Laufzeit; unlesbar bleibt unbestimmt.
/// Geschwindigkeit als gleitendes Mittel, Restzeit unbekannt ohne Geschwindigkeit.
#[test]
fn dl_005_ak2_ak4_schichten_und_geschwindigkeit() {
    let mut p = LayerProgress::default();
    p.feed("qwen4-35b-a3b-rocm10: Pulling from eliovp/paiton-vllm-plugin");
    assert_eq!(p.layers(), None);
    for line in [
        "3f4ca61aafcd: Pulling fs layer",
        "a1b2c3d4e5f6: Already exists",
        "0123456789ab: Waiting",
        "3f4ca61aafcd: Downloading  10.5MB/40.2MB",
        "3f4ca61aafcd: Pull complete",
    ] {
        p.feed(line);
    }
    assert_eq!(p.layers(), Some((2, 3)));
    p.feed("Digest: sha256:00ff");
    assert_eq!(p.digest.as_deref(), Some("sha256:00ff"));

    let mut r = RateWindow::default();
    assert_eq!(r.speed(), None);
    assert_eq!(r.eta(0, Some(100)), None);
    r.push(0, 0);
    r.push(1_000, 1_000);
    r.push(2_000, 3_000);
    assert_eq!(r.speed(), Some(1_500));
    assert_eq!(r.eta(3_000, Some(6_000)), Some(2));
    assert_eq!(r.eta(3_000, None), None);
    // älter als 10 s fällt heraus
    r.push(11_500, 3_000);
    assert_eq!(r.speed(), Some(0));
}
