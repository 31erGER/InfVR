//! GPU-Telemetrie: Auswertung der Rohwerte (RES-003).
// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use infvr_core::telemetry::{AmdRaw, GpuVendor, Throttle, amd_sample, parse_nvidia_csv};

fn some(s: &str) -> Option<String> {
    Some(s.into())
}

/// RES-003/AK1: AMD – Speicher in Bytes, Auslastung in Prozent, Temperatur in Milligrad,
/// Leistung in Mikrowatt; bevorzugt der Kanal „junction“.
#[test]
fn res_003_ak1_amd_werte() {
    let raw = AmdRaw {
        name: "AMD Radeon AI PRO R9700".into(),
        vram_used: some("4294967296\n"),
        vram_total: some("34359738368"),
        busy_percent: some("37"),
        temps: vec![
            (some("edge"), "51000".into()),
            (some("junction"), "63000".into()),
            (some("mem"), "58000".into()),
        ],
        power_average: some("212000000"),
        power_input: None,
    };
    let s = amd_sample(0, &raw);
    assert_eq!(s.vendor, GpuVendor::Amd);
    assert_eq!(s.vram_used_bytes, Some(4 << 30));
    assert_eq!(s.vram_total_bytes, Some(32 << 30));
    assert_eq!(s.utilization_pct, Some(37.0));
    assert_eq!(s.temperature_c, Some(63.0));
    assert_eq!(s.power_w, Some(212.0));
    // ohne Beschriftung: erster Kanal; ohne Durchschnitt: Momentanwert
    let plain = AmdRaw {
        temps: vec![(None, "48000".into())],
        power_average: None,
        power_input: some("95500000"),
        ..raw
    };
    let s = amd_sample(1, &plain);
    assert_eq!(s.temperature_c, Some(48.0));
    assert_eq!(s.power_w, Some(95.5));
}

/// RES-003/AK5: Fehlt ein Wert oder ist er unlesbar, ist er „nicht verfügbar“, nicht Null.
#[test]
fn res_003_ak5_nicht_verfuegbar() {
    let s = amd_sample(
        0,
        &AmdRaw {
            name: "AMD GPU".into(),
            vram_used: some("kaputt"),
            ..AmdRaw::default()
        },
    );
    assert_eq!(s.vram_used_bytes, None);
    assert_eq!(s.vram_total_bytes, None);
    assert_eq!(s.utilization_pct, None);
    assert_eq!(s.temperature_c, None);
    assert_eq!(s.power_w, None);
    let nv = parse_nvidia_csv("0, Tesla T4, 1024, 15360, [N/A], 45, [Not Supported]\n");
    assert_eq!(nv[0].utilization_pct, None);
    assert_eq!(nv[0].power_w, None);
    assert_eq!(nv[0].temperature_c, Some(45.0));
}

/// RES-003/AK2: NVIDIA – eine Zeile je GPU, Speicher in MiB.
#[test]
fn res_003_ak2_nvidia_werte() {
    let out = "0, NVIDIA GeForce RTX 4090, 2048, 24564, 12, 41, 63.27\n\
               1, NVIDIA GeForce RTX 4090, 0, 24564, 0, 35, 21.10\n\
               Fehlermeldung ohne Felder\n";
    let gpus = parse_nvidia_csv(out);
    assert_eq!(gpus.len(), 2);
    assert_eq!(gpus[0].vendor, GpuVendor::Nvidia);
    assert_eq!(gpus[0].name, "NVIDIA GeForce RTX 4090");
    assert_eq!(gpus[0].vram_used_bytes, Some(2048 << 20));
    assert_eq!(gpus[0].vram_total_bytes, Some(24564 << 20));
    assert_eq!(gpus[0].utilization_pct, Some(12.0));
    assert_eq!(gpus[0].temperature_c, Some(41.0));
    assert!((gpus[0].power_w.unwrap() - 63.27).abs() < 0.01);
    assert_eq!(gpus[1].index, 1);
}

/// RES-003/AK3: höchstens eine Abfrage je Sekunde.
#[test]
fn res_003_ak3_hoechstens_einmal_pro_sekunde() {
    let mut t = Throttle::new(1000);
    assert!(t.due(10_000));
    assert!(!t.due(10_400));
    assert!(!t.due(10_999));
    assert!(t.due(11_000));
    assert!(!t.due(11_500));
}
