//! Abschätzung des GPU-Speicherbedarfs vor dem Start (RES-004).
//!
//! Reine Rechnung aus der `config.json` des Modells, der Größe der Gewichte (falls bekannt)
//! und den Einstellungen. Welche Flags welche Eingabe bedeuten, weiß der Adapter der Engine
//! (`VramInputs`); hier steht nur die Rechnung. Alle Angaben gelten je GPU.
//!
//! Nachgelesen in vLLM 0.34.0 (`vllm/v1/kv_cache_interface.py`, `kv_cache_planning.py`):
//! - KV-Cache je Token und Schicht: KV-Köpfe × (Kopfgröße K + V) × Bytes des Datentyps;
//!   MLA speichert einen latenten Vektor der Größe `kv_lora_rank + qk_rope_head_dim`.
//! - vLLM startet nicht, wenn eine Anfrage mit voller Kontextlänge nicht in den
//!   KV-Speicher passt; geschätzt wird deshalb der KV-Bedarf genau einer solchen Anfrage.
//! - Der Grundbedarf (Laufzeit, Aktivierungen, Graphen) ist eine Annahme, keine Messung.

use serde::{Deserialize, Serialize};
use serde_json::Value;

const GIB: f64 = (1u64 << 30) as f64;
/// Annahme: Laufzeitumgebung und Aktivierungen
const RUNTIME_OVERHEAD: f64 = GIB;
/// Annahme: aufgezeichnete Graphen (entfällt mit `enforce_eager`)
const GRAPH_OVERHEAD: f64 = 0.5 * GIB;
/// Bis zu diesem Anteil des verfügbaren Speichers gilt der Bedarf als unkritisch.
const UNCRITICAL_SHARE: f64 = 0.9;

/// Kontextlänge laut Einstellung.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaxModelLen {
    Tokens(u64),
    /// Die Engine wählt die größte Länge, die passt.
    Auto,
}

/// Liest eine Kontextlänge wie vLLM: Zahl, `1k` = 1 000, `1K` = 1 024, `auto` oder -1.
pub fn parse_max_model_len(value: &Value) -> Option<MaxModelLen> {
    match value {
        Value::Number(n) => match n.as_i64() {
            Some(-1) => Some(MaxModelLen::Auto),
            Some(v) if v > 0 => Some(MaxModelLen::Tokens(v.unsigned_abs())),
            _ => None,
        },
        Value::String(s) => {
            let s = s.trim();
            if s.eq_ignore_ascii_case("auto") || s == "-1" {
                return Some(MaxModelLen::Auto);
            }
            let (number, factor) = match s.chars().last()? {
                'k' => (s.get(..s.len() - 1)?, 1e3),
                'm' => (s.get(..s.len() - 1)?, 1e6),
                'g' => (s.get(..s.len() - 1)?, 1e9),
                'K' => (s.get(..s.len() - 1)?, 1024.0),
                'M' => (s.get(..s.len() - 1)?, 1024.0 * 1024.0),
                'G' => (s.get(..s.len() - 1)?, 1024.0 * 1024.0 * 1024.0),
                _ => (s, 1.0),
            };
            let v: f64 = number.parse().ok()?;
            (v > 0.0).then(|| MaxModelLen::Tokens((v * factor).round() as u64))
        }
        _ => None,
    }
}

/// Eingaben aus den Einstellungen, vom Adapter der Engine ermittelt.
#[derive(Debug, Clone, PartialEq)]
pub struct VramInputs {
    /// `None`: aus der Konfiguration des Modells
    pub max_model_len: Option<MaxModelLen>,
    /// Datentyp der Gewichte (`auto`, `bfloat16`, `float16`, `half`, `float32`, `float`)
    pub dtype: String,
    /// Datentyp des KV-Cache (`auto` = wie das Modell)
    pub kv_cache_dtype: String,
    /// Quantisierung beim Laden (z. B. `fp8`), falls nicht schon im Checkpoint
    pub quantization: Option<String>,
    /// Anteil des GPU-Speichers, den die Engine nutzen darf
    pub gpu_memory_utilization: f64,
    pub tensor_parallel_size: u32,
    pub pipeline_parallel_size: u32,
    pub enforce_eager: bool,
    /// fest vorgegebene Größe des KV-Cache je GPU
    pub kv_cache_memory_bytes: Option<u64>,
}

impl Default for VramInputs {
    fn default() -> Self {
        VramInputs {
            max_model_len: None,
            dtype: "auto".into(),
            kv_cache_dtype: "auto".into(),
            quantization: None,
            gpu_memory_utilization: 1.0,
            tensor_parallel_size: 1,
            pipeline_parallel_size: 1,
            enforce_eager: false,
            kv_cache_memory_bytes: None,
        }
    }
}

/// Speicher der GPU (aus der Telemetrie, RES-003).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GpuBudget {
    pub total_bytes: u64,
    /// derzeit von anderen Prozessen belegt; zählt nicht als verfügbar
    pub used_bytes: Option<u64>,
}

/// Einordnung gegen den verfügbaren Speicher (AK3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Rating {
    Uncritical,
    Tight,
    TooLarge,
}

/// Woher die Größe der Gewichte stammt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum WeightsSource {
    /// Größe der Gewichtsdateien im Modellordner
    Checkpoint,
    /// aus der Parameterzahl laut `config.json`
    Config,
}

/// Ergebnis der Schätzung, je GPU (AK1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct VramEstimate {
    pub weights_bytes: u64,
    pub kv_cache_bytes: u64,
    pub overhead_bytes: u64,
    pub total_bytes: u64,
    pub kv_bytes_per_token: u64,
    /// verwendete Kontextlänge; `None` bei `auto`
    pub max_model_len: Option<u64>,
    pub weights_source: WeightsSource,
    /// verfügbarer Speicher für die Engine, falls die GPU bekannt ist
    pub budget_bytes: Option<u64>,
    /// so viele Tokens fasst der KV-Cache im verfügbaren Speicher
    pub kv_capacity_tokens: Option<u64>,
    pub rating: Option<Rating>,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Mla {
    kv_lora_rank: u64,
    qk_rope_head_dim: u64,
    qk_nope_head_dim: u64,
    v_head_dim: u64,
    q_lora_rank: Option<u64>,
}

#[derive(Debug, Clone, PartialEq)]
struct Moe {
    experts: u64,
    intermediate: u64,
    shared_intermediate: u64,
    first_dense: u64,
    sparse_step: u64,
    dense_layers: Vec<u64>,
}

/// Für die Schätzung nötige Angaben aus `config.json`.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelArch {
    layers: u64,
    hidden: u64,
    heads: u64,
    kv_heads: u64,
    head_dim: u64,
    intermediate: u64,
    vocab: u64,
    tied_embeddings: bool,
    /// Bytes je Parameter im Checkpoint (bf16/fp16: 2, fp32: 4)
    checkpoint_dtype_bytes: f64,
    max_position: Option<u64>,
    mla: Option<Mla>,
    moe: Option<Moe>,
    /// Bits je Gewicht quantisierter linearer Schichten, falls der Checkpoint quantisiert ist
    quant_bits: Option<f64>,
    notes: Vec<String>,
}

fn dtype_bytes(name: &str) -> Option<f64> {
    match name.to_ascii_lowercase().as_str() {
        "bfloat16" | "float16" | "half" | "fp16" | "bf16" => Some(2.0),
        "float32" | "float" | "fp32" => Some(4.0),
        _ => None,
    }
}

impl ModelArch {
    /// Liest die Konfiguration; Modelle mit `text_config` (multimodal) über deren Textteil.
    pub fn from_config(config: &Value) -> Result<ModelArch, String> {
        let cfg = match config.get("text_config") {
            Some(text) if config.get("num_hidden_layers").is_none() => text,
            _ => config,
        };
        let num = |key: &str| cfg.get(key).and_then(Value::as_u64);
        let need = |key: &str| num(key).ok_or_else(|| format!("{key} fehlt in config.json"));
        let layers = need("num_hidden_layers")?;
        let hidden = need("hidden_size")?;
        let heads = need("num_attention_heads")?;
        let vocab = need("vocab_size")?;
        let kv_heads = num("num_key_value_heads").unwrap_or(heads);
        let head_dim = num("head_dim").unwrap_or(hidden / heads.max(1));
        let intermediate = num("intermediate_size").unwrap_or(4 * hidden);
        let mut notes = Vec::new();

        let dtype_name = cfg
            .get("torch_dtype")
            .or_else(|| cfg.get("dtype"))
            .and_then(Value::as_str)
            .unwrap_or("bfloat16");
        let checkpoint_dtype_bytes = dtype_bytes(dtype_name).unwrap_or(2.0);

        let mla = match (num("kv_lora_rank"), num("qk_rope_head_dim")) {
            (Some(kv_lora_rank), Some(qk_rope_head_dim)) => Some(Mla {
                kv_lora_rank,
                qk_rope_head_dim,
                qk_nope_head_dim: num("qk_nope_head_dim").unwrap_or(head_dim),
                v_head_dim: num("v_head_dim").unwrap_or(head_dim),
                q_lora_rank: num("q_lora_rank"),
            }),
            _ => None,
        };
        let experts = num("num_experts")
            .or_else(|| num("n_routed_experts"))
            .or_else(|| num("num_local_experts"));
        let moe = experts.filter(|e| *e > 0).map(|experts| {
            let intermediate = num("moe_intermediate_size").unwrap_or(intermediate);
            let shared_intermediate = num("shared_expert_intermediate_size")
                .unwrap_or_else(|| num("n_shared_experts").unwrap_or(0) * intermediate);
            Moe {
                experts,
                intermediate,
                shared_intermediate,
                first_dense: num("first_k_dense_replace").unwrap_or(0),
                sparse_step: num("decoder_sparse_step").unwrap_or(1).max(1),
                dense_layers: cfg
                    .get("mlp_only_layers")
                    .and_then(Value::as_array)
                    .map(|a| a.iter().filter_map(Value::as_u64).collect())
                    .unwrap_or_default(),
            }
        });

        let quant_bits = cfg.get("quantization_config").map(|q| {
            let method = q
                .get("quant_method")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let bits = q.get("bits").and_then(Value::as_f64);
            let group = q.get("group_size").and_then(Value::as_f64).unwrap_or(128.0);
            match (method, bits) {
                (_, Some(b)) if group > 0.0 => b + 20.0 / group,
                (_, Some(b)) => b,
                ("fp8", None) => 8.0,
                _ => {
                    notes.push(format!(
                        "Quantisierung {method:?} unbekannt: Gewichte wie 16 Bit angenommen"
                    ));
                    16.0
                }
            }
        });
        if cfg.get("sliding_window").and_then(Value::as_u64).is_some()
            && cfg.get("use_sliding_window").and_then(Value::as_bool) != Some(false)
        {
            notes.push("Gleitendes Fenster nicht berücksichtigt: KV-Cache eher überschätzt".into());
        }

        Ok(ModelArch {
            layers,
            hidden,
            heads,
            kv_heads,
            head_dim,
            intermediate,
            vocab,
            tied_embeddings: cfg
                .get("tie_word_embeddings")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            checkpoint_dtype_bytes,
            max_position: num("max_position_embeddings"),
            mla,
            moe,
            quant_bits,
            notes,
        })
    }

    fn embedding_params(&self) -> u64 {
        self.vocab * self.hidden * if self.tied_embeddings { 1 } else { 2 }
    }

    fn attention_params(&self) -> u64 {
        let h = self.hidden;
        match self.mla {
            Some(m) => {
                let qk = m.qk_nope_head_dim + m.qk_rope_head_dim;
                let q = match m.q_lora_rank {
                    Some(r) => h * r + r * self.heads * qk,
                    None => h * self.heads * qk,
                };
                q + h * (m.kv_lora_rank + m.qk_rope_head_dim)
                    + m.kv_lora_rank * self.heads * (m.qk_nope_head_dim + m.v_head_dim)
                    + self.heads * m.v_head_dim * h
            }
            None => 2 * h * self.heads * self.head_dim + 2 * h * self.kv_heads * self.head_dim,
        }
    }

    fn mlp_params(&self, layer: u64) -> u64 {
        let dense = 3 * self.hidden * self.intermediate;
        match &self.moe {
            Some(m)
                if layer >= m.first_dense
                    && !m.dense_layers.contains(&layer)
                    && (layer + 1) % m.sparse_step == 0 =>
            {
                m.experts * 3 * self.hidden * m.intermediate
                    + 3 * self.hidden * m.shared_intermediate
                    + self.hidden * m.experts
            }
            _ => dense,
        }
    }

    fn linear_params(&self) -> u64 {
        (0..self.layers)
            .map(|l| self.attention_params() + self.mlp_params(l))
            .sum()
    }

    /// Parameter ohne Normierungen und Biases (vernachlässigbar).
    pub fn parameter_count(&self) -> u64 {
        self.embedding_params() + self.linear_params()
    }

    /// Größe der Gewichte aus der Konfiguration; `dtype_bytes` gilt für nicht quantisierte
    /// Teile, quantisierte lineare Schichten nach Bits des Checkpoints.
    pub fn config_weight_bytes(&self, dtype_bytes: f64) -> u64 {
        let linear_bytes = self.quant_bits.map_or(dtype_bytes, |bits| bits / 8.0);
        (self.embedding_params() as f64 * dtype_bytes + self.linear_params() as f64 * linear_bytes)
            .round() as u64
    }
}

fn kv_dtype_bytes(name: &str, model_bytes: f64, notes: &mut Vec<String>) -> f64 {
    let n = name.to_ascii_lowercase();
    if n == "auto" {
        model_bytes
    } else if let Some(b) = dtype_bytes(&n) {
        b
    } else if n.starts_with("fp8") || n.contains("int8") {
        1.0
    } else if n.contains("int4") || n.contains("fp4") || n.contains("4bit") {
        0.5
    } else {
        notes.push(format!(
            "Datentyp {name:?} des KV-Cache unbekannt: wie das Modell angenommen"
        ));
        model_bytes
    }
}

/// Schätzt den Bedarf je GPU (AK1) und ordnet ihn ein, falls die GPU bekannt ist (AK3).
pub fn estimate(
    arch: &ModelArch,
    checkpoint_bytes: Option<u64>,
    inputs: &VramInputs,
    gpu: Option<GpuBudget>,
) -> VramEstimate {
    let mut notes = arch.notes.clone();
    let tp = f64::from(inputs.tensor_parallel_size.max(1));
    let pp = f64::from(inputs.pipeline_parallel_size.max(1));

    // Datentyp der Gewichte: „auto“ nimmt FP16 für FP32-Modelle, sonst den des Checkpoints.
    let model_bytes = match dtype_bytes(&inputs.dtype) {
        Some(b) => b,
        None => {
            if arch.checkpoint_dtype_bytes > 2.0 {
                2.0
            } else {
                arch.checkpoint_dtype_bytes
            }
        }
    };
    let online_fp8 = arch.quant_bits.is_none()
        && inputs
            .quantization
            .as_deref()
            .is_some_and(|q| q.to_ascii_lowercase().starts_with("fp8"));
    let (weights_total, weights_source) = match checkpoint_bytes {
        Some(bytes) if !online_fp8 => {
            let scale = if arch.quant_bits.is_some() {
                1.0
            } else {
                model_bytes / arch.checkpoint_dtype_bytes
            };
            ((bytes as f64 * scale).round(), WeightsSource::Checkpoint)
        }
        _ => {
            let bytes = if online_fp8 {
                notes.push(
                    "Quantisierung beim Laden (fp8) angenähert: lineare Schichten 1 Byte".into(),
                );
                arch.embedding_params() as f64 * model_bytes + arch.linear_params() as f64
            } else {
                arch.config_weight_bytes(model_bytes) as f64
            };
            if checkpoint_bytes.is_none() {
                notes.push("Gewichte aus der Parameterzahl laut config.json berechnet".into());
            }
            (bytes, WeightsSource::Config)
        }
    };
    let weights = weights_total / (tp * pp);

    // KV-Cache je Token und GPU
    let kv_bytes = kv_dtype_bytes(&inputs.kv_cache_dtype, model_bytes, &mut notes);
    let layers_per_gpu = (arch.layers as f64 / pp).ceil();
    let per_layer = match arch.mla {
        Some(m) => (m.kv_lora_rank + m.qk_rope_head_dim) as f64 * kv_bytes,
        None => {
            let heads_per_gpu = (arch.kv_heads as f64 / tp).ceil().max(1.0);
            heads_per_gpu * (2 * arch.head_dim) as f64 * kv_bytes
        }
    };
    let kv_per_token = (layers_per_gpu * per_layer).round() as u64;

    let max_model_len = match inputs.max_model_len {
        Some(MaxModelLen::Tokens(n)) => Some(n),
        Some(MaxModelLen::Auto) => {
            notes.push("Kontextlänge „auto“: die Engine wählt die größte, die passt".into());
            None
        }
        None => {
            if arch.max_position.is_some() {
                notes.push("Kontextlänge aus config.json (max_position_embeddings)".into());
            }
            arch.max_position
        }
    };
    let kv_cache = max_model_len.map_or(0, |n| n.saturating_mul(kv_per_token));

    let overhead = RUNTIME_OVERHEAD
        + if inputs.enforce_eager {
            0.0
        } else {
            GRAPH_OVERHEAD
        };
    let weights_bytes = weights.round() as u64;
    let overhead_bytes = overhead.round() as u64;
    let total_bytes = weights_bytes + kv_cache + overhead_bytes;

    let mut budget_bytes = None;
    let mut kv_capacity_tokens = None;
    let mut rating = None;
    if let Some(gpu) = gpu {
        let mut budget = match inputs.kv_cache_memory_bytes {
            Some(_) => gpu.total_bytes,
            None => (gpu.total_bytes as f64 * inputs.gpu_memory_utilization.clamp(0.0, 1.0)) as u64,
        };
        if let Some(used) = gpu.used_bytes {
            let free = gpu.total_bytes.saturating_sub(used);
            if free < budget {
                notes.push(format!(
                    "{:.1} GiB des GPU-Speichers sind bereits belegt",
                    used as f64 / GIB
                ));
                budget = free;
            }
        }
        let available_kv = match inputs.kv_cache_memory_bytes {
            Some(fixed) => fixed,
            None => budget.saturating_sub(weights_bytes + overhead_bytes),
        };
        let need = match inputs.kv_cache_memory_bytes {
            Some(fixed) => weights_bytes + overhead_bytes + fixed.max(kv_cache),
            None => total_bytes,
        };
        kv_capacity_tokens = (kv_per_token > 0).then(|| available_kv / kv_per_token);
        rating = Some(if need as f64 <= budget as f64 * UNCRITICAL_SHARE {
            Rating::Uncritical
        } else if need <= budget {
            Rating::Tight
        } else {
            Rating::TooLarge
        });
        budget_bytes = Some(budget);
    }

    VramEstimate {
        weights_bytes,
        kv_cache_bytes: kv_cache,
        overhead_bytes,
        total_bytes,
        kv_bytes_per_token: kv_per_token,
        max_model_len,
        weights_source,
        budget_bytes,
        kv_capacity_tokens,
        rating,
        notes,
    }
}
