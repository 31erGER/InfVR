//! Einstellungsbereich für Grenzen von Verlauf und Protokollen (RES-006, RES-001/AK1, AK5).
// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use infvr_core::app_settings::{
    AppSettings, Appearance, Interface, ReleaseTimeout, Setting, SettingError, SetupGuide,
    UpdateSearch,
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
            "appearance",
            // neue oder bisherige Oberfläche (UI-011)
            "interface",
            // fester Modellname (GW-016, GW-017)
            "gateway_fixed_name",
            "gateway_fixed_target",
            "gateway_active_name",
            // Stillstandswächter (GW-022)
            "stall_after_s",
            "stall_gpu_idle_percent",
            "stall_restart",
            "stall_restart_window_s",
            // Freigabe des GPU-Speichers (PROC-014)
            "gpu_release_tolerance_mib",
            "gpu_release_wait_s",
            "gpu_release_on_timeout",
            // Downloads (DL-004, DL-007)
            "download_dir",
            "download_reserve_gb",
            // Ordner (CMD-005/AK5, MDL-018/AK3)
            "template_dir",
            "engine_model_dirs",
            // Marketplace-Quelle (DL-011/AK1)
            "recommendations_url",
            // Lokale Statistik (STAT-001/AK4, STAT-002/AK2)
            "analytics_retention_days",
            "analytics_include_usage",
        ]
    );
    assert!(s.recommendations_url.starts_with("https://"));
    assert_eq!(s.analytics_retention_days, 90);
    assert!(!s.analytics_include_usage);
}

/// GW-016/AK1: Der feste Name ist `local-default` und ohne Ziel; GW-017/AK1: der Name für den
/// laufenden Server ist `active`, ein leerer Wert schaltet ihn ab. Beide Namen dürfen nicht
/// zusammenfallen (GW-016/AK7, Spec v1.9 §2.3); das Ziel ist eine Preset-Kennung oder leer.
#[test]
fn gw_016_ak1_gw_017_ak1_feste_namen() {
    let mut s = AppSettings::default();
    assert_eq!(s.gateway_fixed_name, "local-default");
    assert_eq!(s.gateway_fixed_target, None);
    assert_eq!(s.gateway_active_name, "active");

    let target = uuid::Uuid::from_u128(7);
    s.set(
        Setting::GatewayFixedTarget,
        &serde_json::json!(target.to_string()),
    )
    .unwrap();
    assert_eq!(s.gateway_fixed_target, Some(target));
    let again = AppSettings::from_toml(&s.to_toml().unwrap()).unwrap();
    assert_eq!(
        again.gateway_fixed_target,
        Some(target),
        "überdauert das Speichern"
    );
    s.set(Setting::GatewayFixedTarget, &serde_json::Value::Null)
        .unwrap();
    assert_eq!(s.gateway_fixed_target, None);
    assert!(
        s.set(
            Setting::GatewayFixedTarget,
            &serde_json::json!("kein-preset")
        )
        .is_err()
    );

    s.set(Setting::GatewayActiveName, &serde_json::json!(""))
        .unwrap();
    assert_eq!(s.gateway_active_name, "", "leer schaltet ab");
    s.reset(Setting::GatewayActiveName);
    assert_eq!(s.gateway_active_name, "active");

    // GW-016/AK7: die beiden festen Namen fallen nicht zusammen; beide Seiten werden genannt
    let err = s
        .set(Setting::GatewayFixedName, &serde_json::json!("active"))
        .unwrap_err();
    let text = err.to_string();
    assert!(
        text.contains("gateway_fixed_name") && text.contains("gateway_active_name"),
        "{text}"
    );
    assert_eq!(s.gateway_fixed_name, "local-default", "unverändert");
    assert!(
        s.set(
            Setting::GatewayActiveName,
            &serde_json::json!("local-default")
        )
        .is_err()
    );
    // leer schaltet den festen Namen ab und kollidiert mit nichts
    s.set(Setting::GatewayFixedName, &serde_json::json!(""))
        .unwrap();
    s.set(Setting::GatewayActiveName, &serde_json::json!(""))
        .unwrap();
    // Einstellungsdateien früherer Versionen kennen die Angaben nicht
    let old = AppSettings::from_toml("ring_lines = 5000\n").unwrap();
    assert_eq!(old.gateway_fixed_name, "local-default");
    assert_eq!(old.gateway_active_name, "active");
}

/// GW-022/AK1, AK4, AK5 und PROC-014/AK2, AK3: Vorgaben der Wächter (Spec v1.9 §5, §6):
/// Frist 60 s, Schwelle 5 %, Neustart aus, höchstens einer in 600 s; Toleranz 512 MiB,
/// Wartefrist 30 s, bei Ablauf scheitert der Start. Alle sind Einstellungen des Dienstes.
#[test]
fn gw_022_proc_014_vorgaben_der_waechter() {
    let mut s = AppSettings::default();
    assert_eq!(s.stall_after_s, 60);
    assert_eq!(s.stall_gpu_idle_percent, 5);
    assert!(!s.stall_restart);
    assert_eq!(s.stall_restart_window_s, 600);
    assert_eq!(s.gpu_release_tolerance_mib, 512);
    assert_eq!(s.gpu_release_wait_s, 30);
    assert_eq!(s.gpu_release_on_timeout, ReleaseTimeout::Fail);

    s.set(Setting::GpuReleaseOnTimeout, &serde_json::json!("start"))
        .unwrap();
    assert_eq!(s.gpu_release_on_timeout, ReleaseTimeout::Start);
    let err = s
        .set(Setting::GpuReleaseOnTimeout, &serde_json::json!("warten"))
        .unwrap_err();
    assert!(err.to_string().contains("fail oder start"), "{err}");
    assert!(
        s.set(Setting::StallGpuIdlePercent, &serde_json::json!(101))
            .is_err()
    );
    assert!(s.set(Setting::StallAfterS, &serde_json::json!(0)).is_err());
    s.set(Setting::StallRestart, &serde_json::json!(true))
        .unwrap();
    s.set(Setting::StallAfterS, &serde_json::json!(4)).unwrap();
    let again = AppSettings::from_toml(&s.to_toml().unwrap()).unwrap();
    assert_eq!(again, s);
    s.reset(Setting::StallRestart);
    assert!(!s.stall_restart);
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

/// UI-011/AK1: „Oberfläche" mit Neu und Bisherig; Vorgabe Neu.
/// UI-011/AK3: Die Wahl liegt beim Dienst und überdauert das Speichern; eine Datei ohne diesen
/// Wert ergibt die Vorgabe, unbekannte Werte ändern nichts.
#[test]
fn ui_011_ak1_ak3_oberflaeche_ist_eine_einstellung() {
    let mut s = AppSettings::default();
    assert_eq!(s.interface, Interface::New);
    for (value, expected) in [
        ("classic", Interface::Classic),
        ("new", Interface::New),
        ("classic", Interface::Classic),
    ] {
        s.set(Setting::Interface, &serde_json::json!(value))
            .unwrap();
        assert_eq!(s.interface, expected);
    }
    let again = AppSettings::from_toml(&s.to_toml().unwrap()).unwrap();
    assert_eq!(again.interface, Interface::Classic);
    for bad in [serde_json::json!("alt"), serde_json::json!(1)] {
        let err = s.set(Setting::Interface, &bad).unwrap_err();
        assert!(err.to_string().contains("new oder classic"), "{err}");
    }
    assert_eq!(s.interface, Interface::Classic, "unverändert");
    s.reset(Setting::Interface);
    assert_eq!(s.interface, Interface::New);
    let old = AppSettings::from_toml("ring_lines = 5000\n").unwrap();
    assert_eq!(old.interface, Interface::New);
    assert_eq!(Setting::from_key("interface"), Some(Setting::Interface));
    assert_eq!(Setting::Interface.range(), None);
}

/// MDL-018/AK3, CMD-005/AK5: Ordner sind absolut oder leer; ein leerer Pfad nimmt die
/// Abweichung einer Engine zurück, und alles überdauert das Speichern.
#[test]
fn mdl_018_ak3_cmd_005_ak5_ordner() {
    let mut s = AppSettings::default();
    s.set(
        Setting::DownloadDir,
        &serde_json::json!(" /home/a/ai/models/ "),
    )
    .unwrap();
    assert_eq!(s.download_dir, "/home/a/ai/models");
    s.set(
        Setting::TemplateDir,
        &serde_json::json!("/home/a/ai/templates"),
    )
    .unwrap();
    s.set(
        Setting::EngineModelDirs,
        &serde_json::json!({ "radiance": "/home/a/rad", "vllm": "" }),
    )
    .unwrap();
    assert_eq!(s.engine_model_dirs.len(), 1);
    assert_eq!(AppSettings::from_toml(&s.to_toml().unwrap()).unwrap(), s);
    for bad in [
        serde_json::json!("ai/templates"),
        serde_json::json!("/a/../b"),
        serde_json::json!(3),
    ] {
        assert!(s.set(Setting::TemplateDir, &bad).is_err(), "{bad}");
        assert!(
            s.set(
                Setting::EngineModelDirs,
                &serde_json::json!({ "radiance": bad })
            )
            .is_err()
        );
    }
    s.reset(Setting::EngineModelDirs);
    assert!(s.engine_model_dirs.is_empty());
}
