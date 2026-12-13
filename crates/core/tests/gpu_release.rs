//! Auswertung der Freigabe des GPU-Speichers (PROC-014, Spec v1.9 §6), ohne E/A.

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use infvr_core::gpu_release::{
    Check, GpuLevel, GpuMem, check, describe, freed_line, readings, timeout_message, unknown_line,
    waiting_line,
};
use infvr_core::telemetry::{GpuSample, GpuVendor};

fn mem(index: u32, used_mib: u64) -> GpuMem {
    GpuMem { index, used_mib }
}

fn sample(index: u32, used_mib: Option<u64>) -> GpuSample {
    GpuSample {
        index,
        vendor: GpuVendor::Simulated,
        name: format!("GPU {index}"),
        vram_used_bytes: used_mib.map(|m| m * 1024 * 1024 + 4095),
        vram_total_bytes: Some(32 << 30),
        utilization_pct: None,
        temperature_c: None,
        power_w: None,
    }
}

/// PROC-014/AK1, AK2: Die Schwelle ist je GPU die Grundlast zuzüglich Toleranz; darüber
/// wird gewartet, an der Schwelle und darunter ist frei.
#[test]
fn proc_014_ak1_ak2_schwelle_je_gpu() {
    let base = [mem(0, 1024), mem(1, 300)];
    assert_eq!(
        check(&base, &[mem(0, 1537), mem(1, 300)], 512),
        Check::Busy(vec![GpuLevel {
            index: 0,
            used_mib: 1537,
            threshold_mib: 1536
        }])
    );
    // an der Schwelle frei
    assert_eq!(
        check(&base, &[mem(0, 1536), mem(1, 812)], 512),
        Check::Free(vec![
            GpuLevel {
                index: 0,
                used_mib: 1536,
                threshold_mib: 1536
            },
            GpuLevel {
                index: 1,
                used_mib: 812,
                threshold_mib: 812
            },
        ])
    );
    // jede GPU für sich: GPU 1 über ihrer eigenen Schwelle
    match check(&base, &[mem(0, 0), mem(1, 813)], 512) {
        Check::Busy(over) => assert_eq!(over.iter().map(|l| l.index).collect::<Vec<_>>(), [1]),
        other => panic!("{other:?}"),
    }
    // Toleranz 0
    assert!(matches!(
        check(&base, &[mem(0, 1025), mem(1, 0)], 0),
        Check::Busy(_)
    ));
}

/// PROC-014/AK5: Ohne vergleichbaren Wert entfällt die Prüfung.
#[test]
fn proc_014_ak5_nicht_ermittelbar() {
    assert_eq!(check(&[], &[mem(0, 10)], 512), Check::Unknown);
    assert_eq!(check(&[mem(0, 10)], &[], 512), Check::Unknown);
    // andere GPU als bei der Grundlast
    assert_eq!(check(&[mem(0, 10)], &[mem(1, 10)], 512), Check::Unknown);
    // GPUs ohne Wert fehlen in den Messwerten; Bytes werden abgerundet
    assert_eq!(
        readings(&[sample(0, Some(20)), sample(1, None)]),
        vec![mem(0, 20)]
    );
    let line = unknown_line(&["keine GPU gefunden".into()]);
    assert!(
        line.contains("nicht ermittelbar") && line.contains("keine GPU gefunden"),
        "{line}"
    );
}

/// PROC-014/AK3, AK6: Meldungen nennen Belegung, Schwelle, Dauer und die Einstellungen.
#[test]
fn proc_014_ak3_ak6_meldungen() {
    let one = [GpuLevel {
        index: 0,
        used_mib: 612,
        threshold_mib: 1080,
    }];
    assert_eq!(describe(&one), "belegt 612 MiB, Schwelle 1 080 MiB");
    assert_eq!(
        freed_line(1_400, &one),
        "GPU-Speicher frei nach 1,4 s (belegt 612 MiB, Schwelle 1 080 MiB)"
    );
    let two = [
        GpuLevel {
            index: 0,
            used_mib: 20_480,
            threshold_mib: 1_536,
        },
        GpuLevel {
            index: 1,
            used_mib: 5,
            threshold_mib: 600,
        },
    ];
    assert_eq!(
        describe(&two),
        "GPU 0: belegt 20 480 MiB, Schwelle 1 536 MiB; GPU 1: belegt 5 MiB, Schwelle 600 MiB"
    );
    let w = waiting_line(&two, 30);
    assert!(w.starts_with("wartet auf GPU-Speicher"), "{w}");
    let fail = timeout_message(&one, 30, false);
    for part in [
        "612 MiB",
        "1 080 MiB",
        "30 s",
        "gpu_release_wait_s",
        "gpu_release_tolerance_mib",
        "gpu_release_on_timeout",
    ] {
        assert!(fail.contains(part), "{part}: {fail}");
    }
    let warn = timeout_message(&one, 30, true);
    assert!(
        warn.starts_with("Warnung") && warn.contains("trotzdem"),
        "{warn}"
    );
}
