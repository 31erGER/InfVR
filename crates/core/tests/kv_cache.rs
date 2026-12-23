//! Höchstbelegung des KV-Caches aus den Kennzahlen der Engine (UI-013/AK7).
//!
//! Radiance meldet sie unter `GET /metrics` als `radiance:kv_cache_max_bytes`
//! und `radiance:kv_cache_max_tokens` (am Image 2.10.0 erhoben, 23.12.2026).

use infvr_core::kv_cache::{KvCache, parse_kv_cache};

const BYTES: &str = "radiance:kv_cache_max_bytes";
const TOKENS: &str = "radiance:kv_cache_max_tokens";

/// UI-013/AK7: Die gemeldeten Höchstbelegung und die Tokenzahl werden gelesen.
#[test]
fn ui_013_ak7_kv_cache_aus_kennzahlen() {
    let text = "# HELP radiance:kv_cache_max_bytes VRAM the KV cache holds.\n\
                # TYPE radiance:kv_cache_max_bytes gauge\n\
                radiance:kv_cache_max_bytes{model_name=\"tiny\",engine=\"0\"} 189480960\n\
                radiance:kv_cache_max_tokens{model_name=\"tiny\",engine=\"0\"} 8224\n";
    let kv = parse_kv_cache(text, BYTES, TOKENS, "/metrics");
    assert_eq!(kv.kv_bytes, Some(189_480_960));
    assert_eq!(kv.kv_tokens, Some(8_224));
    assert!(kv.available);
    assert_eq!(kv.source.as_deref(), Some("/metrics"));
}

/// UI-013/AK7: Fehlt die Byte-Zahl, gibt es keine KV-Meldung, statt zu raten.
#[test]
fn ui_013_ak7_kv_cache_unvollstaendig() {
    assert_eq!(parse_kv_cache("", BYTES, TOKENS, "/metrics").kv_bytes, None);
    assert!(!parse_kv_cache("", BYTES, TOKENS, "/metrics").available);
    assert_eq!(
        parse_kv_cache(
            "radiance:kv_cache_max_bytes{model_name=\"x\"} 0\n",
            BYTES,
            TOKENS,
            "/metrics"
        )
        .kv_bytes,
        None
    );
    // ein anderer Kennzahlenname liefert nichts
    assert_eq!(
        parse_kv_cache(
            "radiance:kv_cache_bytes{model_name=\"x\"} 42\n",
            BYTES,
            TOKENS,
            "/metrics"
        )
        .kv_bytes,
        None
    );
}

/// UI-013/AK7: Ohne Meldung der Engine steht „nicht verfügbar“ mit Grund.
#[test]
fn ui_013_ak7_kv_cache_unavailable() {
    let kv = KvCache::unavailable("Die Engine meldet keine KV-Cache-Belegung");
    assert!(!kv.available);
    assert_eq!(kv.kv_bytes, None);
    assert_eq!(kv.kv_tokens, None);
    assert_eq!(
        kv.note.as_deref(),
        Some("Die Engine meldet keine KV-Cache-Belegung")
    );
}
