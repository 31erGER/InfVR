//! Tests für die reine Statistik- und Auswertungslogik (`STAT-001` bis `STAT-003`).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::VecDeque;

use infvr_core::analytics::{
    AnalyticsRange, AnalyticsRecord, GuardEventRecord, HardwareAccumulator, RequestOutcome,
    RequestRecord, RunEndReason, RunRecord, SseUsageSniffer, SwitchEventRecord, aggregate,
    classify_request_kind, client_from_headers, compute_tokens_per_s, count_tools, export_csv,
    extract_reasoning_effort, extract_usage_json, inject_stream_include_usage, prune_records,
};
use infvr_core::telemetry::{GpuSample, GpuVendor};

/// STAT-001/AK1: Passive Extraktion von OpenAI-`usage` (inkl. Cache- und Denk-Tokens) sowie
/// llama.cpp-/Radiance-`timings` aus JSON und aus gestückelten SSE-Blöcken ohne Inhaltsablage.
#[test]
fn stat_001_ak1_usage_und_sse_extraktion() {
    let json_resp = br#"{
        "id": "chatcmpl-1",
        "choices": [{"message": {"role": "assistant", "content": "GEHEIMER_TEXT"}}],
        "usage": {
            "prompt_tokens": 1200,
            "completion_tokens": 350,
            "prompt_tokens_details": {"cached_tokens": 900},
            "completion_tokens_details": {"reasoning_tokens": 120}
        }
    }"#;
    let u = extract_usage_json(json_resp).unwrap();
    assert_eq!(u.prompt_tokens, Some(1200));
    assert_eq!(u.completion_tokens, Some(350));
    assert_eq!(u.cached_tokens, Some(900));
    assert_eq!(u.reasoning_tokens, Some(120));

    let llama_resp = br#"{
        "choices": [{"message": {"content": "ok"}}],
        "timings": {"prompt_n": 64, "predicted_n": 128, "cache_n": 32, "predicted_per_second": 74.5}
    }"#;
    let u2 = extract_usage_json(llama_resp).unwrap();
    assert_eq!(u2.prompt_tokens, Some(64));
    assert_eq!(u2.completion_tokens, Some(128));
    assert_eq!(u2.cached_tokens, Some(32));
    assert_eq!(u2.tokens_per_s, Some(74.5));

    // Gestückelte SSE-Frames über Chunk-Grenzen hinweg
    let mut sniffer = SseUsageSniffer::new();
    assert!(!sniffer.feed(b": keepalive\n\n"));
    assert!(sniffer.feed(b"data: {\"choices\":[{\"delta\":{\"content\":\"Ha\"}}]}\n\n"));
    assert!(!sniffer.feed(b"data: {\"usage\":{\"prompt_tokens\":50,"));
    assert!(sniffer.feed(b"\"completion_tokens\":20}}\n\ndata: [DONE]\n\n"));
    let final_usage = sniffer.finish();
    assert_eq!(final_usage.prompt_tokens, Some(50));
    assert_eq!(final_usage.completion_tokens, Some(20));

    // Dekodier-Tempo aus Token-Zahl und (Dauer - TTFT)
    let tps = compute_tokens_per_s(Some(100), 2500, Some(500), None).unwrap();
    assert!((tps - 50.0).abs() < 1e-6);
}

/// STAT-001/AK1: Reasoning-Stufe aus dem Anfragekörper (`reasoning_effort`, `reasoning.effort`,
/// `output_config.effort`) ohne Inhalte zu speichern; nur oberflächennah, nur plausible Werte.
#[test]
fn stat_001_ak1_reasoning_effort_extraktion() {
    assert_eq!(
        extract_reasoning_effort(br#"{"model":"qwen","reasoning_effort":"high","messages":[]}"#),
        Some("high".to_string())
    );
    assert_eq!(
        extract_reasoning_effort(br#"{"reasoning":{"effort":"xhigh"}}"#),
        Some("xhigh".to_string())
    );
    assert_eq!(
        extract_reasoning_effort(br#"{"output_config":{"effort":"low"}}"#),
        Some("low".to_string())
    );
    // Oberflächenfeld gewinnt vor den verschachtelten Formen
    assert_eq!(
        extract_reasoning_effort(
            br#"{"reasoning_effort":"medium","reasoning":{"effort":"high"},"output_config":{"effort":"low"}}"#
        ),
        Some("medium".to_string())
    );
    // Keine Angabe, falscher Typ, Leerwert, zu lang oder mit Leerzeichen -> None
    assert_eq!(extract_reasoning_effort(br#"{"model":"qwen"}"#), None);
    assert_eq!(extract_reasoning_effort(br#"{"reasoning_effort":3}"#), None);
    assert_eq!(
        extract_reasoning_effort(br#"{"reasoning_effort":""}"#),
        None
    );
    assert_eq!(
        extract_reasoning_effort(br#"{"reasoning_effort":"high bitte"}"#),
        None
    );
    assert_eq!(
        extract_reasoning_effort(br#"{"reasoning_effort":"123456789012345678901234567890123"}"#),
        None
    );
    // Verschachtelte Vorkommen (z. B. in Nachrichten) zählen nicht
    assert_eq!(
        extract_reasoning_effort(
            br#"{"messages":[{"role":"user","content":"reasoning_effort: high"}]}"#
        ),
        None
    );
    assert_eq!(extract_reasoning_effort(b"[1,2]"), None);
    assert_eq!(extract_reasoning_effort(b"kaputt"), None);
    // Alte JSONL-Zeilen ohne das Feld laden weiterhin (Rückwärtskompatibilität)
    let old = r#"{"kind":"request","at_ms":1,"model_alias":"a","preset_id":null,"preset_name":"A","engine_kind":"mock","path":"/v1/chat/completions","stream":false,"status":200,"outcome":"ok","queue_wait_ms":0,"ttft_ms":null,"duration_ms":1,"prompt_tokens":null,"completion_tokens":null,"cached_tokens":null,"reasoning_tokens":null,"tokens_per_s":null}"#;
    match serde_json::from_str::<AnalyticsRecord>(old).unwrap() {
        AnalyticsRecord::Request(r) => {
            assert_eq!(r.reasoning_effort, None);
            assert_eq!(r.client, None);
            assert_eq!(r.request_kind, None);
        }
        _ => panic!("erwarteter Request-Datensatz"),
    }
}

/// STAT-001/AK1: Absender (nur geschlossene Kennung aus `X-InfVR-Client` bzw. `User-Agent`)
/// und Anfrageart (Pfad plus Strukturfelder `tools`/`response_format`) ohne Inhalte.
#[test]
fn stat_001_ak1_client_und_anfrageart_klassifikation() {
    // Explizite Markierung gewinnt vor dem User-Agent; nur bekannte Werte zählen
    assert_eq!(
        client_from_headers(Some("pi/1.9.0 (linux; node/v22; x64)"), Some("paperclip")),
        Some("paperclip".to_string())
    );
    assert_eq!(
        client_from_headers(Some("curl/8.0"), Some("Beliebig")),
        Some("curl".to_string())
    );
    assert_eq!(
        client_from_headers(Some("pi"), None),
        Some("pi".to_string())
    );
    assert_eq!(
        client_from_headers(Some("pi/1.9.0 (linux; node/v22; x64)"), None),
        Some("pi".to_string())
    );
    assert_eq!(
        client_from_headers(Some("curl/8.12.1"), None),
        Some("curl".to_string())
    );
    // Unbekannte Absender bleiben unbekannt; der Roh-Header wird nie gespeichert
    assert_eq!(client_from_headers(Some("Mozilla/5.0"), None), None);
    assert_eq!(client_from_headers(None, None), None);

    assert_eq!(
        classify_request_kind("/v1/chat/completions", br#"{"model":"q"}"#),
        Some("chat".to_string())
    );
    assert_eq!(
        classify_request_kind(
            "/v1/chat/completions",
            br#"{"tools":[{"type":"function"}]}"#
        ),
        Some("chat_tools".to_string())
    );
    assert_eq!(
        classify_request_kind("/v1/chat/completions", br#"{"tools":[]}"#),
        Some("chat".to_string())
    );
    assert_eq!(
        classify_request_kind(
            "/v1/chat/completions",
            br#"{"response_format":{"type":"json_object"}}"#
        ),
        Some("structured".to_string())
    );
    // Werkzeuge gewinnen vor strukturierter Ausgabe
    assert_eq!(
        classify_request_kind(
            "/v1/chat/completions",
            br#"{"tools":[1],"response_format":{"type":"json_object"}}"#
        ),
        Some("chat_tools".to_string())
    );
    assert_eq!(
        classify_request_kind("/v1/responses", br#"{"tools":[1]}"#),
        Some("responses_tools".to_string())
    );
    assert_eq!(
        classify_request_kind("/v1/messages", br#"{"tools":[1]}"#),
        Some("messages_tools".to_string())
    );
    assert_eq!(
        classify_request_kind("/v1/completions", br#"{"prompt":"x"}"#),
        Some("completion".to_string())
    );
    assert_eq!(
        classify_request_kind("/v1/embeddings", br#"{"input":"x"}"#),
        Some("embeddings".to_string())
    );
    assert_eq!(
        classify_request_kind("/v1/unbekannt", br#"{}"#),
        Some("other".to_string())
    );
    // Nicht-JSON-Körper: nur der Pfad zählt
    assert_eq!(
        classify_request_kind("/v1/chat/completions", b"[1,2]"),
        Some("chat".to_string())
    );
    // Fortsetzung nach Werkzeug-Ergebnis (nur Rollen/Typen, keine Inhalte)
    assert_eq!(
        classify_request_kind(
            "/v1/chat/completions",
            br#"{"tools":[1],"messages":[{"role":"user"},{"role":"tool"}]}"#
        ),
        Some("chat_tools_followup".to_string())
    );
    assert_eq!(
        classify_request_kind(
            "/v1/chat/completions",
            br#"{"tools":[1],"messages":[{"role":"user"},{"role":"assistant"}]}"#
        ),
        Some("chat_tools".to_string())
    );
    assert_eq!(
        classify_request_kind(
            "/v1/responses",
            br#"{"tools":[1],"input":[{"type":"function_call_output"}]}"#
        ),
        Some("responses_tools_followup".to_string())
    );
    assert_eq!(count_tools(br#"{"tools":[1,2,3]}"#), Some(3));
    assert_eq!(count_tools(br#"{"tools":[]}"#), Some(0));
    assert_eq!(count_tools(br#"{"model":"q"}"#), None);
    assert_eq!(count_tools(br#"{"tools":"x"}"#), None);
}

/// STAT-003/AK1: Tagesansicht — mit `day` zeigt die Aggregation nur den gewählten
/// Kalendertag in Stunden-Eimern, unabhängig vom sonst gewählten Zeitraum.
#[test]
fn stat_003_ak1_tagesansicht() {
    let day = 86_400_000u64;
    let today = 1_766_304_000_000u64 - 8 * 3_600_000; // 2025-12-21T00:00:00Z
    let now = today + 10 * 3_600_000;
    let mk = |at_ms: u64| {
        AnalyticsRecord::Request(RequestRecord {
            at_ms,
            model_alias: "qwen".into(),
            preset_id: None,
            preset_name: "Qwen".into(),
            engine_kind: "radiance".into(),
            path: "/v1/chat/completions".into(),
            stream: true,
            status: 200,
            outcome: RequestOutcome::Ok,
            queue_wait_ms: 0,
            ttft_ms: Some(100),
            duration_ms: 1000,
            prompt_tokens: Some(10),
            completion_tokens: Some(5),
            cached_tokens: None,
            reasoning_tokens: None,
            reasoning_effort: None,
            draft_accepted: None,
            draft_proposed: None,
            draft_acceptance_rate: None,
            mean_acceptance_length: None,
            tool_count: None,
            client: None,
            request_kind: None,
            tokens_per_s: Some(50.0),
        })
    };
    let records = vec![
        mk(today + 3 * 3_600_000),
        mk(today + 5 * 3_600_000),
        mk(today.saturating_sub(day) + 3 * 3_600_000),
    ];
    let summary = aggregate(&records, AnalyticsRange::Days7, now, None, Some(today));
    assert_eq!(summary.overview.requests, 2);
    assert_eq!(summary.buckets.len(), 24);
    assert_eq!(summary.buckets[3].requests, 1);
    assert_eq!(summary.buckets[5].requests, 1);
    assert_eq!(summary.buckets[0].bucket_ms, today);
    // Ohne Tagesangabe zählt der 7-Tage-Zeitraum alle drei Anfragen
    let all = aggregate(&records, AnalyticsRange::Days7, now, None, None);
    assert_eq!(all.overview.requests, 3);
    assert_eq!(all.buckets.len(), 7);
}

/// STAT-001/AK1: Draft-Akzeptanz passiv aus llama.cpp-`timings` (`draft_n` /
/// `draft_n_accepted`, MTP/DFlash) und vLLM-`metrics.speculative_decoding` lesen.
#[test]
fn stat_001_ak1_draft_akzeptanz_extraktion() {
    let llama = br#"{"timings":{"prompt_n":64,"predicted_n":128,"draft_n":159,"draft_n_accepted":154,"predicted_per_second":74.5}}"#;
    let u = extract_usage_json(llama).unwrap();
    assert_eq!(u.draft_proposed, Some(159));
    assert_eq!(u.draft_accepted, Some(154));
    assert!((u.draft_acceptance_rate.unwrap() - 154.0 / 159.0).abs() < 1e-9);

    let vllm = br#"{"usage":{"prompt_tokens":10,"completion_tokens":20},"metrics":{"speculative_decoding":{"mean_acceptance_length":2.5,"draft_acceptance_rate":0.75,"num_accepted_draft_tokens":30,"num_draft_tokens":40}}}"#;
    let u2 = extract_usage_json(vllm).unwrap();
    assert_eq!(u2.draft_accepted, Some(30));
    assert_eq!(u2.draft_proposed, Some(40));
    assert_eq!(u2.draft_acceptance_rate, Some(0.75));
    assert_eq!(u2.mean_acceptance_length, Some(2.5));

    // Nur Zähler ohne Rate: Rate wird aus den Zählern abgeleitet; ohne Zähler bleibt sie leer
    let only_rate = br#"{"metrics":{"speculative_decoding":{"draft_acceptance_rate":0.5}}}"#;
    let u3 = extract_usage_json(only_rate).unwrap();
    assert_eq!(u3.draft_acceptance_rate, Some(0.5));
    assert_eq!(u3.draft_proposed, None);

    // Kein Draft-Daten: keine Akzeptanzwerte
    let plain = br#"{"usage":{"prompt_tokens":1,"completion_tokens":2}}"#;
    let u4 = extract_usage_json(plain).unwrap();
    assert_eq!(u4.draft_acceptance_rate, None);
    assert_eq!(u4.draft_proposed, None);
}

/// STAT-001/AK4: `inject_stream_include_usage` ergänzt `stream_options.include_usage = true`
/// nur bei gestreamten Anfragen ohne eigene Angabe des Clients.
#[test]
fn stat_001_ak4_stream_include_usage_injektion() {
    // Nicht gestreamt -> unverändert
    let non_stream = br#"{"model":"qwen","messages":[]}"#;
    assert!(inject_stream_include_usage(non_stream).is_none());

    // stream: false -> unverändert
    let stream_false = br#"{"model":"qwen","stream":false}"#;
    assert!(inject_stream_include_usage(stream_false).is_none());

    // stream: true ohne stream_options -> ergänzt
    let stream_true = br#"{"model":"qwen","stream":true,"messages":[]}"#;
    let patched = inject_stream_include_usage(stream_true).unwrap();
    let v: serde_json::Value = serde_json::from_slice(&patched).unwrap();
    assert_eq!(v["stream_options"]["include_usage"], true);

    // stream_options mit anderem Feld -> ergänzt ohne bestehendes Feld zu verlieren
    let other_opt =
        br#"{"model":"qwen","stream":true,"stream_options":{"continuous_usage_stats":false}}"#;
    let patched2 = inject_stream_include_usage(other_opt).unwrap();
    let v2: serde_json::Value = serde_json::from_slice(&patched2).unwrap();
    assert_eq!(v2["stream_options"]["include_usage"], true);
    assert_eq!(v2["stream_options"]["continuous_usage_stats"], false);

    // Client setzt include_usage explizit (true oder false) -> unverändert!
    let explicit_false =
        br#"{"model":"qwen","stream":true,"stream_options":{"include_usage":false}}"#;
    assert!(inject_stream_include_usage(explicit_false).is_none());
    let explicit_true =
        br#"{"model":"qwen","stream":true,"stream_options":{"include_usage":true}}"#;
    assert!(inject_stream_include_usage(explicit_true).is_none());
}

/// STAT-001/AK3: 60-Sekunden-Verdichtung der GPU-Telemetrie integriert Energie (Wh) und
/// lässt eine ruhende integrierte Grafik neben einer dedizierten Karte außer Acht.
#[test]
fn stat_001_ak3_hardware_verdichtung_und_energie() {
    let mut acc = HardwareAccumulator::new();
    let gpus = vec![
        GpuSample {
            index: 0,
            vendor: GpuVendor::Amd,
            name: "Radeon AI PRO R9700".into(),
            vram_used_bytes: Some(24 * 1024 * 1024 * 1024),
            vram_total_bytes: Some(32 * 1024 * 1024 * 1024),
            utilization_pct: Some(90.0),
            temperature_c: Some(68.0),
            power_w: Some(240.0),
        },
        GpuSample {
            index: 1,
            vendor: GpuVendor::Amd,
            name: "Radeon Graphics".into(),
            vram_used_bytes: Some(128 * 1024 * 1024),
            vram_total_bytes: Some(30 * 1024 * 1024 * 1024),
            utilization_pct: Some(0.0),
            temperature_c: Some(40.0),
            power_w: Some(15.0),
        },
    ];
    // 6 Messungen je 10 s im selben Minuten-Eimer = 60 s bei 240 W = 4.0 Wh
    let base = 1_760_000_040_000u64;
    for i in 0..6u64 {
        assert!(
            acc.push(base + i * 10_000, 10.0, "Qwen3.8", &gpus)
                .is_none()
        );
    }
    let rollup = acc.flush().unwrap();
    assert_eq!(rollup.samples, 6);
    assert_eq!(rollup.preset_name, "Qwen3.8");
    assert_eq!(rollup.vram_used_max, Some(24 * 1024 * 1024 * 1024));
    assert!((rollup.power_avg_w.unwrap() - 240.0).abs() < 0.01);
    assert!((rollup.energy_wh - 4.0).abs() < 1e-6);
}

/// STAT-002/AK2, AK3 und STAT-003/AK1: Bereinigung nach Aufbewahrungsfrist, Zeitraum-Aggregation,
/// Perzentile, Modell-Aufschlüsselung, Hardware-Bilanz und CSV-Export ohne Gesprächsinhalte.
#[test]
fn stat_002_ak2_ak3_stat_003_ak1_aggregation_aufbewahrung_und_csv() {
    let day = 86_400_000u64;
    let now = 1_766_304_000_000u64; // 2025-12-21T08:00:00Z

    let mk_req = |at_ms: u64,
                  preset: &str,
                  outcome: RequestOutcome,
                  ttft: Option<u64>,
                  tps: Option<f64>,
                  pt: u64,
                  ct: u64,
                  cache: u64,
                  effort: Option<&str>| {
        AnalyticsRecord::Request(RequestRecord {
            at_ms,
            model_alias: preset.to_lowercase(),
            preset_id: None,
            preset_name: preset.into(),
            engine_kind: "radiance".into(),
            path: "/v1/chat/completions".into(),
            stream: true,
            status: if outcome == RequestOutcome::Ok {
                200
            } else {
                500
            },
            outcome,
            queue_wait_ms: 20,
            ttft_ms: ttft,
            duration_ms: 1500,
            prompt_tokens: Some(pt),
            completion_tokens: Some(ct),
            cached_tokens: Some(cache),
            client: Some("pi".to_string()),
            request_kind: Some("chat_tools".to_string()),
            tool_count: Some(12),
            reasoning_tokens: Some(10),
            draft_accepted: Some(80),
            draft_proposed: Some(100),
            draft_acceptance_rate: Some(0.8),
            mean_acceptance_length: Some(2.0),
            reasoning_effort: effort.map(str::to_string),
            tokens_per_s: tps,
        })
    };

    let mut records = VecDeque::from(vec![
        // Alt: vor 120 Tagen -> wird bei 90 Tagen Aufbewahrung entfernt
        mk_req(
            now - 120 * day,
            "Alt",
            RequestOutcome::Ok,
            Some(100),
            Some(50.0),
            100,
            50,
            0,
            None,
        ),
        // Innerhalb 24 h
        mk_req(
            now - 3_600_000,
            "Qwen3.8",
            RequestOutcome::Ok,
            Some(200),
            Some(60.0),
            1000,
            200,
            500,
            Some("high"),
        ),
        mk_req(
            now - 1_800_000,
            "Qwen3.8",
            RequestOutcome::Ok,
            Some(400),
            Some(80.0),
            1000,
            400,
            500,
            Some("low"),
        ),
        mk_req(
            now - 900_000,
            "Muse",
            RequestOutcome::Error,
            None,
            None,
            0,
            0,
            0,
            None,
        ),
        AnalyticsRecord::Run(RunRecord {
            started_at_ms: now - 3_600_000,
            ended_at_ms: now - 600_000,
            preset_id: None,
            preset_name: "Qwen3.8".into(),
            engine_kind: "radiance".into(),
            load_ms: Some(12_000),
            end_reason: RunEndReason::Stopped,
        }),
        AnalyticsRecord::Switch(SwitchEventRecord {
            at_ms: now - 1_200_000,
            from: Some("Qwen3.8".into()),
            to: "Muse".into(),
            duration_ms: 8_500,
            ok: true,
        }),
        AnalyticsRecord::Guard(GuardEventRecord {
            at_ms: now - 1_000_000,
            preset_name: "Qwen3.8".into(),
            event_kind: "stall".into(),
        }),
    ]);

    // Bei 0 Tagen bleibt Bestand erhalten (nur Aufzeichnung aus)
    assert!(!prune_records(&mut records, 0, now));
    assert_eq!(records.len(), 7);

    // Bei 90 Tagen fliegt der 120-Tage-Eintrag raus
    assert!(prune_records(&mut records, 90, now));
    assert_eq!(records.len(), 6);

    let slice: Vec<AnalyticsRecord> = records.iter().cloned().collect();
    let summary = aggregate(&slice, AnalyticsRange::Hours24, now, None, None);
    assert_eq!(summary.overview.requests, 3);
    assert_eq!(summary.overview.ok_requests, 2);
    assert_eq!(summary.overview.error_requests, 1);
    assert_eq!(summary.overview.prompt_tokens, 2000);
    assert_eq!(summary.overview.completion_tokens, 600);
    assert_eq!(summary.overview.cached_tokens, 1000);
    assert_eq!(summary.overview.draft_accepted, 240);
    assert_eq!(summary.overview.draft_proposed, 300);
    assert_eq!(summary.overview.draft_acceptance_avg, Some(0.8));
    assert_eq!(summary.overview.mean_acceptance_length_avg, Some(2.0));
    assert!((summary.overview.cache_hit_pct.unwrap() - 50.0).abs() < 1e-6);
    assert_eq!(summary.overview.ttft_p50_ms, Some(200));
    assert_eq!(summary.overview.ttft_p95_ms, Some(400));
    assert_eq!(summary.overview.tps_p50, Some(60.0));
    assert_eq!(summary.overview.tps_p95, Some(80.0));
    assert_eq!(summary.overview.switches, 1);
    assert_eq!(summary.overview.stalls, 1);
    assert!((summary.overview.active_runtime_s - 3000.0).abs() < 1e-6);
    assert_eq!(summary.buckets.len(), 24);
    assert_eq!(summary.models.len(), 2);
    assert_eq!(summary.models[0].preset_name, "Qwen3.8");
    assert_eq!(summary.available_models, vec!["Muse", "Qwen3.8"]);

    // Modellfilter belässt available_models vollständig, filtert aber Kennzahlen
    let filtered = aggregate(&slice, AnalyticsRange::Hours24, now, Some("Qwen3.8"), None);
    assert_eq!(filtered.overview.requests, 2);
    assert_eq!(filtered.available_models, vec!["Muse", "Qwen3.8"]);

    // CSV-Export enthält Kopfzeile + passende Anfragezeilen
    let csv = export_csv(&slice, AnalyticsRange::Hours24, now, Some("Qwen3.8"));
    let lines: Vec<&str> = csv.lines().collect();
    assert_eq!(lines.len(), 3);
    assert!(lines[0].starts_with("at_ms,model_alias,preset_name"));
    assert!(lines[0].contains("reasoning_effort"), "{}", lines[0]);
    assert!(lines[0].contains("client"), "{}", lines[0]);
    assert!(lines[0].contains("request_kind"), "{}", lines[0]);
    assert!(lines[1].contains("pi"), "{}", lines[1]);
    assert!(lines[1].contains("chat_tools"), "{}", lines[1]);
    assert!(lines[0].contains("draft_acceptance_rate"), "{}", lines[0]);
    assert!(lines[1].contains("0.800"), "{}", lines[1]);
    assert!(lines[1].contains("Qwen3.8"));
    assert!(lines[1].contains("high"), "{}", lines[1]);
    assert!(lines[2].contains("low"), "{}", lines[2]);
}
