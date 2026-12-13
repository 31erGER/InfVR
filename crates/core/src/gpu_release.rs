//! Freigabe des GPU-Speichers vor dem nächsten Start (PROC-014, Spec v1.9 §6).
//!
//! Unmittelbar bevor der Dienst einen Engine-Prozess startet, merkt er sich je GPU den
//! belegten Speicher (Grundlast). Soll danach ein anderer Server starten, wartet er, bis
//! jede GPU höchstens Grundlast + Toleranz belegt. Hier steht nur die Auswertung; Abfrage,
//! Takt und Frist erledigt der Dienst.

use crate::telemetry::GpuSample;

const MIB: u64 = 1024 * 1024;

/// Belegter Speicher einer GPU in MiB.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GpuMem {
    pub index: u32,
    pub used_mib: u64,
}

/// Belegung und Schwelle einer GPU.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GpuLevel {
    pub index: u32,
    pub used_mib: u64,
    pub threshold_mib: u64,
}

/// Ergebnis einer Prüfung.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Check {
    /// kein Wert vergleichbar: keine GPU, kein Wert oder keine Grundlast (AK5)
    Unknown,
    /// alle GPUs höchstens an der Schwelle
    Free(Vec<GpuLevel>),
    /// diese GPUs liegen über der Schwelle (AK1)
    Busy(Vec<GpuLevel>),
}

/// Belegter Speicher je GPU aus der Telemetrie; GPUs ohne Wert fehlen.
pub fn readings(samples: &[GpuSample]) -> Vec<GpuMem> {
    samples
        .iter()
        .filter_map(|g| {
            g.vram_used_bytes.map(|b| GpuMem {
                index: g.index,
                used_mib: b / MIB,
            })
        })
        .collect()
}

/// Vergleicht die Belegung mit der Grundlast zuzüglich Toleranz (AK2); verglichen werden
/// nur GPUs mit beiden Werten.
pub fn check(baseline: &[GpuMem], now: &[GpuMem], tolerance_mib: u64) -> Check {
    let levels: Vec<GpuLevel> = baseline
        .iter()
        .filter_map(|base| {
            let current = now.iter().find(|n| n.index == base.index)?;
            Some(GpuLevel {
                index: base.index,
                used_mib: current.used_mib,
                threshold_mib: base.used_mib.saturating_add(tolerance_mib),
            })
        })
        .collect();
    if levels.is_empty() {
        return Check::Unknown;
    }
    let over: Vec<GpuLevel> = levels
        .iter()
        .copied()
        .filter(|l| l.used_mib > l.threshold_mib)
        .collect();
    if over.is_empty() {
        Check::Free(levels)
    } else {
        Check::Busy(over)
    }
}

/// Zahl mit Tausendertrennung durch Leerzeichen, wie in der Spec („1 080 MiB“).
fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

/// „belegt 612 MiB, Schwelle 1 080 MiB“; bei mehreren GPUs mit deren Nummer.
pub fn describe(levels: &[GpuLevel]) -> String {
    let many = levels.len() > 1;
    levels
        .iter()
        .map(|l| {
            let prefix = if many {
                format!("GPU {}: ", l.index)
            } else {
                String::new()
            };
            format!(
                "{prefix}belegt {} MiB, Schwelle {} MiB",
                grouped(l.used_mib),
                grouped(l.threshold_mib)
            )
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// Sekunden mit einer Nachkommastelle und Komma („1,4 s“).
pub fn seconds(ms: u64) -> String {
    format!("{},{} s", ms / 1000, (ms % 1000) / 100)
}

/// Zeile nach erfolgreichem Warten (AK6).
pub fn freed_line(waited_ms: u64, levels: &[GpuLevel]) -> String {
    format!(
        "GPU-Speicher frei nach {} ({})",
        seconds(waited_ms),
        describe(levels)
    )
}

/// Zeile zu Beginn des Wartens (AK6).
pub fn waiting_line(levels: &[GpuLevel], wait_s: u64) -> String {
    format!(
        "wartet auf GPU-Speicher: {} – höchstens {wait_s} s (gpu_release_wait_s)",
        describe(levels)
    )
}

/// Meldung bei Ablauf der Frist (AK3); `start` für „trotzdem starten“.
pub fn timeout_message(levels: &[GpuLevel], wait_s: u64, start: bool) -> String {
    let what = describe(levels);
    if start {
        format!(
            "Warnung: GPU-Speicher nach {wait_s} s nicht frei ({what}); es wird trotzdem gestartet (gpu_release_on_timeout = start)"
        )
    } else {
        format!(
            "GPU-Speicher nach {wait_s} s nicht frei ({what}). Der Start unterbleibt. Einstellungen: gpu_release_wait_s (Wartefrist), gpu_release_tolerance_mib (Toleranz), gpu_release_on_timeout = start (trotzdem starten)."
        )
    }
}

/// Zeile, wenn die Belegung nicht ermittelbar ist (AK5).
pub fn unknown_line(notes: &[String]) -> String {
    let why = if notes.is_empty() {
        String::new()
    } else {
        format!(" ({})", notes.join("; "))
    };
    format!("GPU-Speicher nicht ermittelbar{why}: Prüfung der Freigabe vor dem Start entfällt")
}
