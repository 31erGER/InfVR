//! GPU-Telemetrie (RES-003): Datentypen und Auswertung der Rohwerte. Das Lesen von sysfs
//! und das Aufrufen von `nvidia-smi` erledigt der Adapter; hier steht nur, was die Werte
//! bedeuten.
//!
//! AMD (amdgpu, nachgelesen in der Kernel-Dokumentation, docs.kernel.org/gpu/amdgpu):
//! `mem_info_vram_used`/`_total` in Bytes, `gpu_busy_percent` in Prozent,
//! hwmon `temp*_input` in Milligrad Celsius, `power1_average` bzw. `power1_input` in
//! Mikrowatt. Ungeprüft: die Beschriftungen `temp*_label` (z. B. „junction“).
//!
//! NVIDIA (`nvidia-smi --query-gpu`): Feldnamen und Einheiten (Speicher in MiB) sind in
//! der offiziellen Dokumentation nicht aufgeführt und **ungeprüft**; der Nachweis folgt
//! auf echter Hardware (DEV-004). Nicht-numerische Angaben gelten als nicht verfügbar.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum GpuVendor {
    Amd,
    Nvidia,
    Simulated,
}

/// Werte einer GPU; `None` heißt „nicht verfügbar“, nie Null (AK5).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct GpuSample {
    pub index: u32,
    pub vendor: GpuVendor,
    pub name: String,
    pub vram_used_bytes: Option<u64>,
    pub vram_total_bytes: Option<u64>,
    pub utilization_pct: Option<f32>,
    pub temperature_c: Option<f32>,
    pub power_w: Option<f32>,
}

/// Antwort auf `telemetry.read`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct Telemetry {
    pub gpus: Vec<GpuSample>,
    /// wie oft die Quellen seit dem Start des Dienstes abgefragt wurden (AK3, AK7)
    pub samples: u64,
    /// Hinweise, z. B. warum eine Quelle fehlt
    pub notes: Vec<String>,
}

/// Rohwerte einer AMD-GPU aus sysfs, wie gelesen (Text, ohne Zeilenende).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AmdRaw {
    pub name: String,
    pub vram_used: Option<String>,
    pub vram_total: Option<String>,
    pub busy_percent: Option<String>,
    /// (Beschriftung, Wert) je Temperaturkanal in Kanalreihenfolge
    pub temps: Vec<(Option<String>, String)>,
    pub power_average: Option<String>,
    pub power_input: Option<String>,
}

fn number(raw: Option<&str>) -> Option<f64> {
    raw.map(str::trim).and_then(|s| s.parse::<f64>().ok())
}

/// Wertet die Rohwerte einer AMD-GPU aus (AK1).
pub fn amd_sample(index: u32, raw: &AmdRaw) -> GpuSample {
    // Bevorzugt der heißeste relevante Kanal „junction“, sonst der erste.
    let temp = raw
        .temps
        .iter()
        .find(|(label, _)| label.as_deref().map(str::trim) == Some("junction"))
        .or_else(|| raw.temps.first())
        .and_then(|(_, v)| number(Some(v)));
    let power = number(raw.power_average.as_deref()).or_else(|| number(raw.power_input.as_deref()));
    GpuSample {
        index,
        vendor: GpuVendor::Amd,
        name: raw.name.clone(),
        vram_used_bytes: number(raw.vram_used.as_deref()).map(|v| v as u64),
        vram_total_bytes: number(raw.vram_total.as_deref()).map(|v| v as u64),
        utilization_pct: number(raw.busy_percent.as_deref()).map(|v| v as f32),
        temperature_c: temp.map(|v| (v / 1000.0) as f32),
        power_w: power.map(|v| (v / 1_000_000.0) as f32),
    }
}

/// Abfragefelder für `nvidia-smi --query-gpu=… --format=csv,noheader,nounits` (ungeprüft).
pub const NVIDIA_QUERY: &str =
    "index,name,memory.used,memory.total,utilization.gpu,temperature.gpu,power.draw";

/// Wertet die CSV-Ausgabe von `nvidia-smi` aus (AK2); unbrauchbare Zeilen entfallen.
pub fn parse_nvidia_csv(text: &str) -> Vec<GpuSample> {
    const MIB: f64 = 1024.0 * 1024.0;
    text.lines()
        .filter_map(|line| {
            let fields: Vec<&str> = line.split(',').map(str::trim).collect();
            let [index, name, used, total, util, temp, power] = fields.as_slice() else {
                return None;
            };
            Some(GpuSample {
                index: index.parse().ok()?,
                vendor: GpuVendor::Nvidia,
                name: (*name).to_string(),
                vram_used_bytes: number(Some(used)).map(|v| (v * MIB) as u64),
                vram_total_bytes: number(Some(total)).map(|v| (v * MIB) as u64),
                utilization_pct: number(Some(util)).map(|v| v as f32),
                temperature_c: number(Some(temp)).map(|v| v as f32),
                power_w: number(Some(power)).map(|v| v as f32),
            })
        })
        .collect()
}

/// Höchstens eine Abfrage je Intervall (AK3); die Zeit kommt von außen.
#[derive(Debug, Clone)]
pub struct Throttle {
    interval_ms: u64,
    last_ms: Option<u64>,
}

impl Throttle {
    pub fn new(interval_ms: u64) -> Self {
        Throttle {
            interval_ms,
            last_ms: None,
        }
    }

    /// `true`, wenn zum Zeitpunkt `now_ms` neu abgefragt werden darf; merkt sich die Abfrage.
    pub fn due(&mut self, now_ms: u64) -> bool {
        let due = self
            .last_ms
            .is_none_or(|last| now_ms.saturating_sub(last) >= self.interval_ms);
        if due {
            self.last_ms = Some(now_ms);
        }
        due
    }
}
