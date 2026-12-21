//! Zähler für den Durchsatz je Adapter (UI-008/AK4).
#![allow(clippy::unwrap_used)]

use infvr_adapters::engines::{ThroughputMetric, by_kind};

fn metric(kind: &str) -> Option<ThroughputMetric> {
    by_kind(kind).unwrap().throughput_metric()
}

/// Nur belegte Zähler: vLLM (an 0.34.0 belegt), die simulierte Engine. Radiance und Paiton
/// melden keinen; die Oberfläche zeigt dort „nicht verfügbar“.
#[test]
fn ui_008_ak4_zaehler_nur_wo_belegt() {
    assert_eq!(
        metric("vllm"),
        Some(ThroughputMetric {
            path: "/metrics",
            counter: "vllm:generation_tokens_total",
        })
    );
    assert_eq!(
        metric("mock").unwrap().counter,
        "mock:generation_tokens_total"
    );
    // am Image ghcr.io/ggml-org/llama.cpp:server-vulkan-v1.2.0 abgefragt (17.12.2026)
    assert_eq!(
        metric("llamacpp").unwrap().counter,
        "llamacpp:tokens_predicted_total"
    );
    assert_eq!(metric("radiance"), None);
    assert_eq!(metric("paiton"), None);
}

/// Endpunkt der effektiven Kontextlänge je Adapter (UI-008/AK6): nur llama.cpp
/// meldet sie je Slot unter `/slots` (tools/server/README.md, gelesen 21.12.2026).
#[test]
fn ui_008_ak6_kontext_endpunkt_nur_wo_belegt() {
    let path = |kind: &str| by_kind(kind).unwrap().context_path();
    assert_eq!(path("llamacpp"), Some("/slots"));
    assert_eq!(path("vllm"), None);
    assert_eq!(path("mock"), None);
    assert_eq!(path("radiance"), None);
    assert_eq!(path("paiton"), None);
}
