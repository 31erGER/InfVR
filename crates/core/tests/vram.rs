//! Abschätzung des GPU-Speicherbedarfs vor dem Start (RES-004) gegen echte
//! Modellkonfigurationen verschiedener Architekturen (tests/fixtures/models, von Hugging
//! Face; `*.index.json` enthält nur `total_size` der Gewichte).
// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use infvr_core::vram::{
    GpuBudget, MaxModelLen, ModelArch, Rating, VramInputs, WeightsSource, estimate,
    parse_max_model_len,
};
use serde_json::{Value, json};

const GIB: u64 = 1 << 30;

fn config(name: &str) -> Value {
    let path = format!(
        "{}/tests/fixtures/models/{name}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn arch(name: &str) -> ModelArch {
    ModelArch::from_config(&config(name)).unwrap()
}

/// Gewichte laut Index (`metadata.total_size`), wie sie im Hugging-Face-Cache stehen.
fn checkpoint(name: &str) -> u64 {
    let v = config(&format!("{name}.index"));
    v["metadata"]["total_size"].as_u64().unwrap()
}

fn inputs(max_model_len: u64) -> VramInputs {
    VramInputs {
        max_model_len: Some(MaxModelLen::Tokens(max_model_len)),
        ..VramInputs::default()
    }
}

fn within(actual: f64, expected: f64, tolerance: f64) -> bool {
    (actual - expected).abs() <= expected * tolerance
}

/// RES-004/AK4: Die Parameterzählung aus der Konfiguration trifft die tatsächliche Größe
/// der Gewichte für dichte (GQA), MoE- und MLA-Architekturen auf 3 % genau; damit ist die
/// Schätzung auch ohne heruntergeladene Gewichte belastbar.
#[test]
fn res_004_ak4_parameter_aus_konfiguration() {
    for name in [
        "llama-3.1-8b",
        "qwen3-8b",
        "qwen3-30b-a3b",
        "deepseek-v2-lite",
    ] {
        let bytes = arch(name).config_weight_bytes(2.0) as f64;
        let real = checkpoint(name) as f64;
        assert!(
            within(bytes, real, 0.03),
            "{name}: aus config.json {:.2} GB, Gewichte {:.2} GB",
            bytes / 1e9,
            real / 1e9
        );
    }
    // Gebundene Einbettung (tie_word_embeddings): veröffentlicht 0,49 Mrd. Parameter
    let small = arch("qwen2.5-0.5b").parameter_count() as f64;
    assert!(within(small, 0.494e9, 0.03), "{small}");
    // AWQ, 4 Bit mit Gruppenskalen; Einbettungen bleiben 16 Bit
    let awq = arch("qwen3-8b-awq");
    let bytes = awq.config_weight_bytes(2.0) as f64;
    let real = checkpoint("qwen3-8b-awq") as f64;
    assert!(
        within(bytes, real, 0.05),
        "AWQ {:.2} GB gegen {:.2} GB",
        bytes / 1e9,
        real / 1e9
    );
}

/// RES-004/AK1: Gewichte, KV-Cache und Grundbedarf getrennt; KV-Cache nach vLLM 0.34.0
/// (`FullAttentionSpec`: KV-Köpfe × (K + V) × Bytes je Schicht) für eine Anfrage voller
/// Länge. Llama 3.1 8B, bf16, 8 192 Tokens: 32 × 8 × 2 × 128 × 2 = 128 KiB je Token,
/// also genau 1 GiB.
#[test]
fn res_004_ak1_bestandteile() {
    let e = estimate(
        &arch("llama-3.1-8b"),
        Some(checkpoint("llama-3.1-8b")),
        &inputs(8192),
        None,
    );
    assert_eq!(e.kv_bytes_per_token, 131_072);
    assert_eq!(e.kv_cache_bytes, GIB);
    assert_eq!(e.weights_bytes, checkpoint("llama-3.1-8b"));
    assert_eq!(e.weights_source, WeightsSource::Checkpoint);
    // Grundbedarf (Annahme): Laufzeit 1 GiB + Graphen 0,5 GiB
    assert_eq!(e.overhead_bytes, GIB + GIB / 2);
    assert_eq!(
        e.total_bytes,
        e.weights_bytes + e.kv_cache_bytes + e.overhead_bytes
    );
    assert_eq!(e.max_model_len, Some(8192));
    assert!(e.rating.is_none(), "ohne bekannte GPU keine Einordnung");
}

/// RES-004/AK1: MLA (DeepSeek) speichert einen latenten Vektor je Schicht:
/// 27 × (512 + 64) × 2 Bytes; ohne Gewichtsdateien kommen die Gewichte aus der Konfiguration.
#[test]
fn res_004_ak1_mla_und_gewichte_aus_konfiguration() {
    let e = estimate(&arch("deepseek-v2-lite"), None, &inputs(4096), None);
    assert_eq!(e.kv_bytes_per_token, 27 * 576 * 2);
    assert_eq!(e.weights_source, WeightsSource::Config);
    assert!(
        e.notes.iter().any(|n| n.contains("config.json")),
        "{:?}",
        e.notes
    );
}

/// RES-004/AK2: Kontextlänge, Datentyp, Quantisierung, Datentyp des KV-Cache und Anteil des
/// GPU-Speichers wirken sich unmittelbar aus.
#[test]
fn res_004_ak2_einstellungen_wirken() {
    let a = arch("qwen3-8b");
    let ck = Some(checkpoint("qwen3-8b"));
    let base = estimate(&a, ck, &inputs(8192), None);

    let longer = estimate(&a, ck, &inputs(32768), None);
    assert_eq!(longer.kv_cache_bytes, 4 * base.kv_cache_bytes);

    let fp8_kv = estimate(
        &a,
        ck,
        &VramInputs {
            kv_cache_dtype: "fp8".into(),
            ..inputs(8192)
        },
        None,
    );
    assert_eq!(fp8_kv.kv_bytes_per_token, 36 * 8 * 2 * 128);
    assert_eq!(fp8_kv.kv_cache_bytes * 2, base.kv_cache_bytes);

    let fp32 = estimate(
        &a,
        ck,
        &VramInputs {
            dtype: "float32".into(),
            ..inputs(8192)
        },
        None,
    );
    assert_eq!(fp32.weights_bytes, 2 * base.weights_bytes);

    let online_fp8 = estimate(
        &a,
        ck,
        &VramInputs {
            quantization: Some("fp8".into()),
            ..inputs(8192)
        },
        None,
    );
    assert!(
        online_fp8.weights_bytes < base.weights_bytes * 6 / 10,
        "{}",
        online_fp8.weights_bytes
    );

    let gpu = Some(GpuBudget {
        total_bytes: 32 * GIB,
        used_bytes: None,
    });
    let full = estimate(&a, ck, &inputs(8192), gpu);
    let half = estimate(
        &a,
        ck,
        &VramInputs {
            gpu_memory_utilization: 0.5,
            ..inputs(8192)
        },
        gpu,
    );
    assert_eq!(full.budget_bytes, Some(32 * GIB));
    assert_eq!(half.budget_bytes, Some(16 * GIB));
    assert!(half.kv_capacity_tokens < full.kv_capacity_tokens);

    let tp2 = estimate(
        &arch("qwen3-30b-a3b"),
        Some(checkpoint("qwen3-30b-a3b")),
        &VramInputs {
            tensor_parallel_size: 2,
            ..inputs(8192)
        },
        None,
    );
    assert_eq!(
        tp2.weights_bytes,
        checkpoint("qwen3-30b-a3b") / 2,
        "Gewichte je GPU"
    );
    assert_eq!(
        tp2.kv_bytes_per_token,
        48 * 2 * 2 * 128 * 2,
        "4 KV-Köpfe auf 2 GPUs"
    );
}

/// RES-004/AK3: dreistufige Einordnung gegen den verfügbaren GPU-Speicher; von anderen
/// Prozessen belegter Speicher zählt nicht als verfügbar.
#[test]
fn res_004_ak3_einordnung() {
    let a = arch("qwen3-8b");
    let ck = Some(checkpoint("qwen3-8b"));
    let rate = |total: u64, used: Option<u64>| {
        estimate(
            &a,
            ck,
            &inputs(8192),
            Some(GpuBudget {
                total_bytes: total,
                used_bytes: used,
            }),
        )
        .rating
    };
    // Bedarf ≈ 16,4 GB + 1,1 GiB + 1,5 GiB ≈ 18,1 GiB
    assert_eq!(rate(32 * GIB, None), Some(Rating::Uncritical));
    assert_eq!(rate(19 * GIB, None), Some(Rating::Tight));
    assert_eq!(rate(16 * GIB, None), Some(Rating::TooLarge));
    assert_eq!(
        rate(32 * GIB, Some(15 * GIB)),
        Some(Rating::TooLarge),
        "15 GiB belegt"
    );
}

/// RES-004/AK4: Gleiche Eingaben ergeben dieselbe Schätzung.
#[test]
fn res_004_ak4_deterministisch() {
    for name in [
        "llama-3.1-8b",
        "qwen3-30b-a3b",
        "deepseek-v2-lite",
        "qwen3-8b-awq",
    ] {
        let a = arch(name);
        let i = inputs(16384);
        assert_eq!(
            estimate(&a, None, &i, None),
            estimate(&a, None, &i, None),
            "{name}"
        );
    }
}

/// RES-004/AK5: Ohne verwertbare Konfiguration keine Schätzung, mit Begründung.
#[test]
fn res_004_ak5_keine_schaetzung_moeglich() {
    assert!(ModelArch::from_config(&json!({})).is_err());
    let err = ModelArch::from_config(&json!({ "hidden_size": 4096 })).unwrap_err();
    assert!(err.contains("num_hidden_layers"), "{err}");
}

/// Kontextlänge: Zahlen, Angaben wie „32k“ und „auto“ wie bei vLLM.
#[test]
fn kontextlaenge_lesen() {
    assert_eq!(
        parse_max_model_len(&json!(8192)),
        Some(MaxModelLen::Tokens(8192))
    );
    assert_eq!(
        parse_max_model_len(&json!("32k")),
        Some(MaxModelLen::Tokens(32_000))
    );
    assert_eq!(
        parse_max_model_len(&json!("32K")),
        Some(MaxModelLen::Tokens(32_768))
    );
    assert_eq!(
        parse_max_model_len(&json!("25.6k")),
        Some(MaxModelLen::Tokens(25_600))
    );
    assert_eq!(parse_max_model_len(&json!("auto")), Some(MaxModelLen::Auto));
    assert_eq!(parse_max_model_len(&json!(-1)), Some(MaxModelLen::Auto));
    assert_eq!(parse_max_model_len(&json!("viel")), None);
    // ohne Angabe: aus der Konfiguration (max_position_embeddings)
    let e = estimate(&arch("qwen3-8b"), None, &VramInputs::default(), None);
    assert_eq!(e.max_model_len, Some(40960));
}
