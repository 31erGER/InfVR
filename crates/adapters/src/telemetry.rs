//! Quellen der GPU-Telemetrie (RES-003): AMD über sysfs, NVIDIA über `nvidia-smi`, dazu
//! eine simulierte Quelle für Tests und den Entwicklungsmodus (AK6). Alle lesen nur;
//! Administratorrechte sind nicht nötig (AK4). Wann abgefragt wird, entscheidet der Dienst
//! (AK3, AK7).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use infvr_core::telemetry::{
    AmdRaw, GpuSample, GpuVendor, NVIDIA_QUERY, amd_sample, parse_nvidia_csv,
};

use crate::run::run_capture;

/// Liefert die aktuellen Werte aller GPUs und Hinweise zu fehlenden Quellen.
pub trait TelemetrySource: Send + Sync {
    fn sample(&self) -> (Vec<GpuSample>, Vec<String>);
}

/// AMD-Hersteller-ID in sysfs
const AMD_VENDOR: &str = "0x1002";
const NVIDIA_TIMEOUT: Duration = Duration::from_secs(3);

/// Echte Quellen des Rechners.
pub struct SystemSource {
    /// üblicherweise `/sys/class/drm`
    pub drm_root: PathBuf,
    /// `nvidia-smi`, falls vorhanden
    pub nvidia_smi: Option<PathBuf>,
}

impl SystemSource {
    pub fn detect() -> Self {
        let nvidia_smi = std::env::var_os("PATH").and_then(|path| {
            std::env::split_paths(&path)
                .map(|dir| dir.join("nvidia-smi"))
                .find(|p| p.is_file())
        });
        SystemSource {
            drm_root: PathBuf::from("/sys/class/drm"),
            nvidia_smi,
        }
    }
}

fn read(path: &Path) -> Option<String> {
    std::fs::read_to_string(path)
        .ok()
        .map(|s| s.trim().to_string())
}

/// Karten `cardN` (ohne Anschlüsse wie `card1-DP-1`), nach N sortiert.
fn cards(root: &Path) -> Vec<(u32, PathBuf)> {
    let mut cards: Vec<(u32, PathBuf)> = std::fs::read_dir(root)
        .map(|entries| {
            entries
                .flatten()
                .filter_map(|e| {
                    let name = e.file_name().to_string_lossy().into_owned();
                    let n = name.strip_prefix("card")?.parse::<u32>().ok()?;
                    Some((n, e.path()))
                })
                .collect()
        })
        .unwrap_or_default();
    cards.sort_by_key(|(n, _)| *n);
    cards
}

fn amd_raw(device: &Path) -> AmdRaw {
    let name = read(&device.join("product_name"))
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| {
            format!(
                "AMD GPU {}",
                read(&device.join("device")).unwrap_or_default()
            )
        });
    let hwmon = std::fs::read_dir(device.join("hwmon"))
        .ok()
        .and_then(|mut d| d.find_map(|e| e.ok().map(|e| e.path())));
    let mut raw = AmdRaw {
        name,
        vram_used: read(&device.join("mem_info_vram_used")),
        vram_total: read(&device.join("mem_info_vram_total")),
        busy_percent: read(&device.join("gpu_busy_percent")),
        ..AmdRaw::default()
    };
    if let Some(hw) = hwmon {
        for n in 1..=8 {
            if let Some(value) = read(&hw.join(format!("temp{n}_input"))) {
                raw.temps
                    .push((read(&hw.join(format!("temp{n}_label"))), value));
            }
        }
        raw.power_average = read(&hw.join("power1_average"));
        raw.power_input = read(&hw.join("power1_input"));
    }
    raw
}

impl TelemetrySource for SystemSource {
    fn sample(&self) -> (Vec<GpuSample>, Vec<String>) {
        let mut gpus = Vec::new();
        let mut notes = Vec::new();
        for (n, card) in cards(&self.drm_root) {
            let device = card.join("device");
            if read(&device.join("vendor")).as_deref() == Some(AMD_VENDOR) {
                gpus.push(amd_sample(n, &amd_raw(&device)));
            }
        }
        if let Some(smi) = &self.nvidia_smi {
            let query = format!("--query-gpu={NVIDIA_QUERY}");
            match run_capture(
                smi,
                &[&query, "--format=csv,noheader,nounits"],
                &BTreeMap::new(),
                NVIDIA_TIMEOUT,
            ) {
                Ok(out) if out.success() => gpus.extend(parse_nvidia_csv(&out.stdout)),
                Ok(out) => notes.push(format!("nvidia-smi meldet: {}", out.last_line())),
                Err(e) => notes.push(format!("nvidia-smi nicht ausführbar: {e}")),
            }
        }
        if gpus.is_empty() && notes.is_empty() {
            notes.push(
                "Keine unterstützte GPU gefunden (AMD über sysfs, NVIDIA über nvidia-smi)".into(),
            );
        }
        (gpus, notes)
    }
}

/// Simulierte GPU mit wechselnden Werten (AK6).
#[derive(Default)]
pub struct SimulatedSource {
    tick: AtomicU64,
}

impl TelemetrySource for SimulatedSource {
    fn sample(&self) -> (Vec<GpuSample>, Vec<String>) {
        let t = self.tick.fetch_add(1, Ordering::Relaxed);
        let wave = (t % 10) as f32;
        let total: u64 = 32 << 30;
        let gpu = GpuSample {
            index: 0,
            vendor: GpuVendor::Simulated,
            name: "Simulierte GPU (32 GiB)".into(),
            vram_used_bytes: Some((6 << 30) + (t % 10) * (256 << 20)),
            vram_total_bytes: Some(total),
            utilization_pct: Some(10.0 + wave * 7.5),
            temperature_c: Some(45.0 + wave),
            power_w: Some(60.0 + wave * 12.0),
        };
        (vec![gpu], vec!["simulierte Telemetrie".into()])
    }
}

/// Keine Abfrage (z. B. auf Wunsch abgeschaltet).
pub struct NoSource;

impl TelemetrySource for NoSource {
    fn sample(&self) -> (Vec<GpuSample>, Vec<String>) {
        (Vec::new(), vec!["Telemetrie abgeschaltet".into()])
    }
}

/// Werte aus einer Datei, bei jeder Abfrage neu gelesen: für Tests der Wächter, die eine
/// Folge von Werten brauchen (PROC-014/AK7, GW-022). Inhalt: JSON-Liste wie
/// `[{"index": 0, "used_mib": 1024, "busy_pct": 3.5}]`; jedes Feld außer `index` darf fehlen.
pub struct FileSource {
    pub path: PathBuf,
}

#[derive(serde::Deserialize)]
struct FileEntry {
    index: u32,
    used_mib: Option<u64>,
    total_mib: Option<u64>,
    busy_pct: Option<f32>,
}

impl TelemetrySource for FileSource {
    fn sample(&self) -> (Vec<GpuSample>, Vec<String>) {
        const MIB: u64 = 1024 * 1024;
        let entries = std::fs::read_to_string(&self.path)
            .ok()
            .and_then(|t| serde_json::from_str::<Vec<FileEntry>>(&t).ok());
        let Some(entries) = entries else {
            return (
                Vec::new(),
                vec![format!(
                    "Telemetriedatei {} fehlt oder ist ungültig",
                    self.path.display()
                )],
            );
        };
        let gpus = entries
            .into_iter()
            .map(|e| GpuSample {
                index: e.index,
                vendor: GpuVendor::Simulated,
                name: format!("Simulierte GPU {} (Datei)", e.index),
                vram_used_bytes: e.used_mib.map(|m| m.saturating_mul(MIB)),
                vram_total_bytes: e.total_mib.map(|m| m.saturating_mul(MIB)),
                utilization_pct: e.busy_pct,
                temperature_c: None,
                power_w: None,
            })
            .collect();
        (
            gpus,
            vec![format!("Telemetrie aus {}", self.path.display())],
        )
    }
}

/// Quelle nach Name: `system`, `simulated`, `none`, `file:<pfad>`.
pub fn source_by_name(name: &str) -> Option<Box<dyn TelemetrySource>> {
    if let Some(path) = name.strip_prefix("file:") {
        return Some(Box::new(FileSource { path: path.into() }));
    }
    match name {
        "system" => Some(Box::new(SystemSource::detect())),
        "simulated" => Some(Box::new(SimulatedSource::default())),
        "none" => Some(Box::new(NoSource)),
        _ => None,
    }
}
