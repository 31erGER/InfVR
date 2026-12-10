//! Einstellungsbereich für Grenzen von Verlauf und Protokollen (RES-006, RES-001/AK1, AK5).
// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use infvr_core::app_settings::{
    AppSettings, Appearance, Setting, SettingError, SetupGuide, UpdateSearch,
};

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
            "stop_grace_ms",
            "setup_guide",
            "update_search",
            // Modell-Endpunkt (GW-012/AK3)
            "gateway_enabled",
            "gateway_port",
            "gateway_drain_s",
            "gateway_load_s",
            "gateway_min_hold_s",
            "gateway_idle_s",
            "gateway_retry_after",
            "gateway_autostart",
            "gateway_max_body_mib",
            "gateway_allowed_origins",
            // Erscheinungsbild (UI-001/AK1)
            "appearance"
        ]
    );
}

/// ENG-019/AK2: Ohne Antwort gilt Nein – die Vorgabe ist „noch nicht gefragt“, und nur
/// eine ausdrückliche Zustimmung erlaubt die selbsttätige Suche. ENG-019/AK6: Die
/// Entscheidung ist eine Einstellung, jederzeit umstellbar, und überdauert das Speichern.
#[test]
fn eng_019_ak2_ak6_zustimmung_zur_suche_ist_eine_einstellung() {
    let mut s = AppSettings::default();
    assert_eq!(s.update_search, UpdateSearch::Unasked);
    s.set(Setting::UpdateSearch, &serde_json::json!("allowed"))
        .unwrap();
    assert_eq!(s.update_search, UpdateSearch::Allowed);
    let again = AppSettings::from_toml(&s.to_toml().unwrap()).unwrap();
    assert_eq!(again.update_search, UpdateSearch::Allowed);
    s.set(Setting::UpdateSearch, &serde_json::json!("denied"))
        .unwrap();
    assert_eq!(s.update_search, UpdateSearch::Denied);
    let err = s
        .set(Setting::UpdateSearch, &serde_json::json!("vielleicht"))
        .unwrap_err();
    assert!(matches!(err, SettingError::WrongType { .. }), "{err}");
    assert_eq!(s.update_search, UpdateSearch::Denied, "unverändert");
    s.reset(Setting::UpdateSearch);
    assert_eq!(s.update_search, UpdateSearch::Unasked);
    // Einstellungsdateien aus früheren Versionen kennen die Angabe nicht.
    let old = AppSettings::from_toml(
        "ring_lines = 5000
",
    )
    .unwrap();
    assert_eq!(old.update_search, UpdateSearch::Unasked);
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

/// START-003/AK3: Die Ersteinrichtung ist überspringbar und ausblendbar; die Wahl bleibt
/// über Neustarts erhalten. Ohne Wahl führt sie.
#[test]
fn start_003_ak3_ersteinrichtung_ueberspringen_und_ausblenden() {
    let mut s = AppSettings::default();
    assert_eq!(s.setup_guide, SetupGuide::Guide);
    assert_eq!(Setting::from_key("setup_guide"), Some(Setting::SetupGuide));

    // überspringen: Die Schritte bleiben als Liste.
    s.set(Setting::SetupGuide, &serde_json::json!("list"))
        .unwrap();
    assert_eq!(s.setup_guide, SetupGuide::List);
    // ausblenden
    s.set(Setting::SetupGuide, &serde_json::json!("hidden"))
        .unwrap();
    assert_eq!(s.setup_guide, SetupGuide::Hidden);
    let text = s.to_toml().unwrap();
    assert_eq!(
        AppSettings::from_toml(&text).unwrap().setup_guide,
        SetupGuide::Hidden
    );

    // Ein unbekannter Wert ändert nichts und nennt die zulässigen.
    let err = s
        .set(Setting::SetupGuide, &serde_json::json!("vielleicht"))
        .unwrap_err();
    assert!(err.to_string().contains("guide, list oder hidden"), "{err}");
    assert_eq!(s.setup_guide, SetupGuide::Hidden);

    // wieder einblenden
    s.reset(Setting::SetupGuide);
    assert_eq!(s.setup_guide, SetupGuide::Guide);
    // Eine Einstellungsdatei älteren Stands kennt den Wert nicht: Die Ersteinrichtung führt.
    assert_eq!(
        AppSettings::from_toml("ring_lines = 7000")
            .unwrap()
            .setup_guide,
        SetupGuide::Guide
    );
}

/// UI-001/AK1: „Erscheinungsbild" mit System, Hell und Dunkel; Vorgabe System.
/// UI-001/AK4: Die Wahl liegt beim Dienst und überdauert das Speichern; unbekannte Werte
/// werden abgelehnt und ändern nichts.
#[test]
fn ui_001_ak1_ak4_erscheinungsbild_ist_eine_einstellung() {
    let mut s = AppSettings::default();
    assert_eq!(s.appearance, Appearance::System);
    for (value, expected) in [
        ("light", Appearance::Light),
        ("dark", Appearance::Dark),
        ("system", Appearance::System),
        ("dark", Appearance::Dark),
    ] {
        s.set(Setting::Appearance, &serde_json::json!(value))
            .unwrap();
        assert_eq!(s.appearance, expected);
    }
    let again = AppSettings::from_toml(&s.to_toml().unwrap()).unwrap();
    assert_eq!(
        again.appearance,
        Appearance::Dark,
        "AK4: überdauert das Speichern"
    );
    for bad in [serde_json::json!("sepia"), serde_json::json!(true)] {
        let err = s.set(Setting::Appearance, &bad).unwrap_err();
        assert!(matches!(err, SettingError::WrongType { .. }), "{err}");
        assert!(err.to_string().contains("system, light oder dark"), "{err}");
    }
    assert_eq!(s.appearance, Appearance::Dark, "unverändert");
    s.reset(Setting::Appearance);
    assert_eq!(s.appearance, Appearance::System);
    // Einstellungsdateien aus früheren Versionen kennen die Angabe nicht.
    let old = AppSettings::from_toml("ring_lines = 5000\n").unwrap();
    assert_eq!(old.appearance, Appearance::System);
    assert_eq!(Setting::from_key("appearance"), Some(Setting::Appearance));
    assert_eq!(Setting::Appearance.range(), None);
}
