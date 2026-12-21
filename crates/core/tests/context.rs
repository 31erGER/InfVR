//! Effektive Kontextlänge aus der Antwort der Engine (UI-008/AK6).

use infvr_core::context::{EffectiveContext, from_slots, parse_slots_context};

/// UI-008/AK6: Ein Slot meldet seine Kontextlänge als `n_ctx`.
#[test]
fn ui_008_ak6_ein_slot() {
    let values = parse_slots_context(r#"[{"id": 0, "n_ctx": 100000, "is_processing": false}]"#);
    assert_eq!(values, Some(vec![100_000]));
}

/// UI-008/AK6: Mehrere Slots melden je ihre Länge; die kleinste und die größte
/// bilden den Anzeigebereich, die Zahl der Slots bleibt erhalten.
#[test]
fn ui_008_ak6_mehrere_slots() {
    let values =
        parse_slots_context(r#"[{"id": 0, "n_ctx": 65536}, {"id": 1, "n_ctx": 32768}]"#).unwrap();
    let ctx = from_slots(values, "/slots");
    assert!(ctx.available);
    assert_eq!(ctx.min_tokens, Some(32_768));
    assert_eq!(ctx.max_tokens, Some(65_536));
    assert_eq!(ctx.slots, Some(2));
    assert_eq!(ctx.source.as_deref(), Some("/slots"));
    assert_eq!(ctx.note, None);
}

/// UI-008/AK6: Unvollständige oder fremde Antworten liefern keinen Wert, statt
/// eine Länge zu raten.
#[test]
fn ui_008_ak6_unvollstaendige_antwort() {
    assert_eq!(parse_slots_context("[]"), None);
    assert_eq!(parse_slots_context(r#"{"n_ctx": 4096}"#), None);
    assert_eq!(parse_slots_context(r#"[{"id": 0}]"#), None);
    assert_eq!(parse_slots_context(r#"[{"id": 0, "n_ctx": 0}]"#), None);
    assert_eq!(parse_slots_context(r#"[{"id": 0, "n_ctx": "4096"}]"#), None);
    assert_eq!(parse_slots_context(r#"[{"id": 0, "n_ctx": -1}]"#), None);
    assert_eq!(parse_slots_context("kein json"), None);
    assert_eq!(
        parse_slots_context(r#"[{"id": 0, "n_ctx": 4096}, {"id": 1}]"#),
        None
    );
}

/// UI-008/AK6: Ohne Meldung der Engine steht „nicht verfügbar“ mit Grund.
#[test]
fn ui_008_ak6_unavailable() {
    let ctx = EffectiveContext::unavailable("Die Engine meldet keine effektive Kontextlänge");
    assert!(!ctx.available);
    assert_eq!(ctx.min_tokens, None);
    assert_eq!(ctx.max_tokens, None);
    assert_eq!(ctx.slots, None);
    assert_eq!(
        ctx.note.as_deref(),
        Some("Die Engine meldet keine effektive Kontextlänge")
    );
}
