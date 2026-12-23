//! Zähler für den Durchsatz je Adapter (UI-008/AK4).
#![allow(clippy::unwrap_used)]

use infvr_adapters::engines::{KvCacheMetric, ThroughputMetric, by_kind};

fn metric(kind: &str) -> Option<ThroughputMetric> {
    by_kind(kind).unwrap().throughput_metric()
}

/// Nur belegte Zähler: vLLM (an 0.34.0 belegt), Radiance (an 2.10.0 belegt: je
/// Schritt gezählt, Codeberg-Issue #376), die simulierte Engine. Paiton meldet
/// keinen; die Oberfläche zeigt dort „nicht verfügbar“.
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
    assert_eq!(
        metric("radiance"),
        Some(ThroughputMetric {
            path: "/metrics",
            counter: "radiance:decode_tokens_total",
        })
    );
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

/// Modell-Endpunkt der effektiven Kontextlänge je Adapter (UI-008/AK6): Radiance
/// meldet sie je Modell unter `/v1/models` (am Image 2.10.0 erhoben, 23.12.2026).
#[test]
fn ui_008_ak6_kontext_modell_endpunkt_nur_wo_belegt() {
    let path = |kind: &str| by_kind(kind).unwrap().context_models_path();
    assert_eq!(path("radiance"), Some("/v1/models"));
    assert_eq!(path("llamacpp"), None);
    assert_eq!(path("vllm"), None);
    assert_eq!(path("mock"), None);
    assert_eq!(path("paiton"), None);
}

/// Kennzahlen der KV-Cache-Höchstbelegung je Adapter (UI-013/AK7): nur Radiance
/// meldet sie unter `/metrics` (am Image 2.10.0 erhoben, 23.12.2026).
#[test]
fn ui_013_ak7_kv_kennzahlen_nur_wo_belegt() {
    let metric = |kind: &str| by_kind(kind).unwrap().kv_cache_metric();
    assert_eq!(
        metric("radiance"),
        Some(KvCacheMetric {
            path: "/metrics",
            bytes: "radiance:kv_cache_max_bytes",
            tokens: "radiance:kv_cache_max_tokens",
        })
    );
    assert_eq!(metric("llamacpp"), None);
    assert_eq!(metric("vllm"), None);
    assert_eq!(metric("mock"), None);
    assert_eq!(metric("paiton"), None);
}
