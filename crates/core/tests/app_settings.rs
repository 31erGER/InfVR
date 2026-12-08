//! Einstellungsbereich für Grenzen von Verlauf und Protokollen (RES-006, RES-001/AK1, AK5).
// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use infvr_core::app_settings::{AppSettings, Setting, SettingError};

/// RES-001/AK1: Standard 5 000 Zeilen. RES-006/AK1: alle geforderten Einstellungen.
#[test]
fn res_006_ak1_res_001_ak1_einstellungen_und_standard() {
    let s = AppSettings::default();
    assert_eq!(s.ring_lines, 5_000);
    assert!(!s.session_logs);
    assert_eq!(s.log_sessions_kept, 20);
    assert_eq!(
        s.stop_grace_ms, None,
        "ohne Angabe gilt die Frist des Adapters"
    );
    let names: Vec<&str> = Setting::ALL.iter().map(|s| s.key()).collect();
    assert_eq!(
        names,
        vec![
            "ring_lines",
            "session_logs",
            "log_sessions_kept",
            "stop_grace_ms"
        ]
    );
}

/// RES-006/AK2, RES-001/AK5: Zeilen statt Bytes; zu jeder Grenze der erwartete Bedarf.
#[test]
fn res_006_ak2_bedarf_zur_einstellung() {
    let s = AppSettings::default();
    let est = s.estimate();
    assert_eq!(est.ring_max_bytes, 5_000 * 1_024);
    assert!(est.ring_typical_bytes < est.ring_max_bytes);
    let mut big = s.clone();
    big.ring_lines = 100_000;
    assert!(big.estimate().ring_max_bytes > est.ring_max_bytes);
    assert!(big.estimate().describe_ring().contains("MB"));
}

/// RES-006/AK4: Werte außerhalb des Bereichs werden abgelehnt, der Bereich wird genannt.
#[test]
fn res_006_ak4_bereichspruefung() {
    let mut s = AppSettings::default();
    let err = s
        .set(Setting::RingLines, &serde_json::json!(10))
        .unwrap_err();
    assert!(matches!(err, SettingError::OutOfRange { .. }));
    assert!(
        err.to_string().contains("100") && err.to_string().contains("1000000"),
        "{err}"
    );
    assert!(
        s.set(Setting::LogSessionsKept, &serde_json::json!(0))
            .is_err()
    );
    assert!(s.set(Setting::StopGraceMs, &serde_json::json!(5)).is_err());
    assert!(
        s.set(Setting::SessionLogs, &serde_json::json!("ja"))
            .is_err()
    );
    assert_eq!(s, AppSettings::default(), "abgelehnte Werte ändern nichts");

    s.set(Setting::RingLines, &serde_json::json!(20_000))
        .unwrap();
    s.set(Setting::StopGraceMs, &serde_json::json!(30_000))
        .unwrap();
    s.set(Setting::SessionLogs, &serde_json::json!(true))
        .unwrap();
    assert_eq!(s.ring_lines, 20_000);
    assert_eq!(s.stop_grace_ms, Some(30_000));
}

/// RES-006/AK5: Jede Einstellung lässt sich einzeln zurücksetzen.
#[test]
fn res_006_ak5_einzeln_zuruecksetzen() {
    let mut s = AppSettings::default();
    s.set(Setting::RingLines, &serde_json::json!(20_000))
        .unwrap();
    s.set(Setting::LogSessionsKept, &serde_json::json!(5))
        .unwrap();
    s.reset(Setting::RingLines);
    assert_eq!(s.ring_lines, 5_000);
    assert_eq!(s.log_sessions_kept, 5);
}

#[test]
fn datei_rundreise_und_robustheit() {
    let mut s = AppSettings::default();
    s.set(Setting::RingLines, &serde_json::json!(7_000))
        .unwrap();
    let text = s.to_toml().unwrap();
    assert_eq!(AppSettings::from_toml(&text).unwrap(), s);
    assert_eq!(AppSettings::from_toml("").unwrap(), AppSettings::default());
    assert!(
        AppSettings::from_toml("ring_lines = 1").is_err(),
        "Bereich gilt auch beim Laden"
    );
    assert!(AppSettings::from_toml("ring_lines = [").is_err());
}
