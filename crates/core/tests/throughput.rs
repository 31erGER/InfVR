//! Durchsatz aus einem Zähler der Engine (UI-008/AK4).
#![allow(clippy::unwrap_used, clippy::float_cmp)]

use infvr_core::throughput::{MAX_INTERVAL_MS, Meter, Throughput, counter_sum};

/// Ausgabe von vLLM 0.34.0 (prometheus_client): Zähler `vllm:generation_tokens` erscheint als
/// `…_total` mit Labels, daneben `…_created` als Messwert.
const VLLM: &str = r#"# HELP vllm:generation_tokens_total Number of generation tokens processed.
# TYPE vllm:generation_tokens_total counter
vllm:generation_tokens_total{engine="0",model_name="m"} 120.0
vllm:generation_tokens_total{engine="1",model_name="m"} 30.0
# HELP vllm:generation_tokens_created Number of generation tokens processed.
# TYPE vllm:generation_tokens_created gauge
vllm:generation_tokens_created{engine="0",model_name="m"} 1.7971730984619765e+09
vllm:generation_tokens_total_other 5
"#;

#[test]
fn ui_008_ak4_zaehler_ueber_alle_labels() {
    assert_eq!(
        counter_sum(VLLM, "vllm:generation_tokens_total"),
        Some(150.0)
    );
    assert_eq!(counter_sum(VLLM, "vllm:prompt_tokens_total"), None);
    // ohne Labels, mit Zeitstempel
    assert_eq!(
        counter_sum("x_total 7 1700000000000\n", "x_total"),
        Some(7.0)
    );
    // Klammer und Anführungszeichen in einem Labelwert
    let text = "x_total{model_name=\"a}b\\\"c\"} 3\nx_total{model_name=\"d\"} NaN\n";
    assert_eq!(counter_sum(text, "x_total"), Some(3.0));
    // kaputte Zeilen zählen nicht
    assert_eq!(
        counter_sum("x_total{model_name=\"a\" 3\nx_total abc\n", "x_total"),
        None
    );
}

#[test]
fn ui_008_ak4_rate_aus_zwei_staenden() {
    let mut m = Meter::default();
    assert_eq!(
        m.sample(10_000, 100.0),
        None,
        "erster Stand: noch keine Rate"
    );
    assert_eq!(m.sample(12_000, 300.0), Some(100.0));
    // zu kurz nach dem vorigen: letzte Rate, Messpunkt bleibt
    assert_eq!(m.sample(12_400, 900.0), Some(100.0));
    assert_eq!(m.sample(13_000, 400.0), Some(100.0));
    // Zähler zurückgegangen: Engine neu gestartet
    assert_eq!(m.sample(14_000, 10.0), None);
    assert_eq!(m.sample(15_000, 60.0), Some(50.0));
    // lange Pause: neu beginnen statt mitteln
    assert_eq!(m.sample(15_000 + MAX_INTERVAL_MS + 1, 70.0), None);
    assert_eq!(m.sample(15_000 + MAX_INTERVAL_MS + 1001, 70.0), Some(0.0));
}

#[test]
fn ui_008_ak4_nicht_verfuegbar_mit_grund() {
    let t = Throughput::unavailable("Die Engine meldet keinen Durchsatz");
    assert!(!t.available);
    assert_eq!(t.tokens_per_s, None);
    assert_eq!(
        t.note.as_deref(),
        Some("Die Engine meldet keinen Durchsatz")
    );
}
