//! Lokale, datenschutzfreundliche Statistik und Auswertung (`STAT-001` bis `STAT-004`).
//!
//! Reine Domänenlogik ohne Ein-/Ausgabe (`DEV-003/AK5`): Datenmodell der zeilengetrennten
//! JSONL-Einträge, passive Extraktion von Token-Zahlen aus JSON- und SSE-Antworten,
//! opt-in-Ergänzung von `stream_options.include_usage`, 60-Sekunden-Verdichtung der
//! GPU-Telemetrie, Zeitraum-Aggregation, Perzentile, Aufbewahrungs-Bereinigung und CSV-Export.
//!
//! Strenger Datenschutz (`GW-014`, `DIST-005`): Keine Struktur dieses Moduls enthält
//! Gesprächsinhalte, Antworten, Zugangsdaten, Client-IPs oder lokale Dateipfade.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::telemetry::GpuSample;

/// Vorgabe für die Aufbewahrungsdauer lokaler Statistikdaten in Tagen (`STAT-002/AK2`).
pub const DEFAULT_RETENTION_DAYS: u64 = 90;
/// Maximale Dateigröße von `analytics.jsonl` in Bytes (`STAT-002/AK2`: 50 MiB).
pub const MAX_FILE_BYTES: u64 = 50 * 1024 * 1024;
/// Höchstlänge einer gepufferten SSE-Zeile beim passiven Lesen von `usage`/`timings`.
pub const MAX_SSE_LINE_BYTES: usize = 64 * 1024;
/// Höchstgröße einer gepufferten nicht-gestreamten JSON-Antwort zum passiven Lesen von `usage`.
pub const MAX_NON_STREAM_SNIFF_BYTES: usize = 256 * 1024;

const HOUR_MS: u64 = 3_600_000;
const DAY_MS: u64 = 86_400_000;

/// Ergebnis einer Anfrage am Modell-Endpunkt (`STAT-001/AK1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum RequestOutcome {
    Ok,
    Error,
    Aborted,
    Rejected,
}

impl RequestOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            RequestOutcome::Ok => "ok",
            RequestOutcome::Error => "error",
            RequestOutcome::Aborted => "aborted",
            RequestOutcome::Rejected => "rejected",
        }
    }
}

/// Grund für das Ende eines Serverlaufs (`STAT-001/AK2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum RunEndReason {
    Stopped,
    Crashed,
    Switched,
    Shutdown,
}

/// Wählbarer Auswertungszeitraum (`STAT-003/AK1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub enum AnalyticsRange {
    #[serde(rename = "24h")]
    Hours24,
    #[default]
    #[serde(rename = "7d")]
    Days7,
    #[serde(rename = "30d")]
    Days30,
    #[serde(rename = "90d")]
    Days90,
    #[serde(rename = "all")]
    All,
}

impl AnalyticsRange {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "24h" => Some(Self::Hours24),
            "7d" => Some(Self::Days7),
            "30d" => Some(Self::Days30),
            "90d" => Some(Self::Days90),
            "all" => Some(Self::All),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Hours24 => "24h",
            Self::Days7 => "7d",
            Self::Days30 => "30d",
            Self::Days90 => "90d",
            Self::All => "all",
        }
    }

    pub fn window_ms(self) -> Option<u64> {
        match self {
            Self::Hours24 => Some(24 * HOUR_MS),
            Self::Days7 => Some(7 * DAY_MS),
            Self::Days30 => Some(30 * DAY_MS),
            Self::Days90 => Some(90 * DAY_MS),
            Self::All => None,
        }
    }

    pub fn bucket_width_ms(self) -> u64 {
        match self {
            Self::Hours24 => HOUR_MS,
            Self::Days7 | Self::Days30 | Self::Days90 | Self::All => DAY_MS,
        }
    }
}

/// Exportformat für `analytics.export` (`STAT-002/AK3`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, ts_rs::TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ExportFormat {
    #[default]
    Json,
    Csv,
}

/// Rückgabe von `analytics.export` (`STAT-002/AK3`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct AnalyticsExport {
    pub filename: String,
    pub mime: String,
    pub content: String,
}

/// Metadaten einer einzelnen Anfrage am Modell-Endpunkt — keinerlei Inhalte (`STAT-001/AK1`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct RequestRecord {
    pub at_ms: u64,
    pub model_alias: String,
    pub preset_id: Option<String>,
    pub preset_name: String,
    pub engine_kind: String,
    pub path: String,
    /// Absender-Kennung aus `X-InfVR-Client` bzw. `User-Agent` (nur geschlossene
    /// Werte wie `pi` oder `paperclip`, niemals der Roh-Header) (`STAT-001/AK1`).
    #[serde(default)]
    pub client: Option<String>,
    /// Anfrageart aus Pfad und Strukturfeldern, z. B. `chat_tools` oder `structured`
    /// (`STAT-001/AK1`). `None` bei alten Einträgen ohne dieses Feld.
    #[serde(default)]
    pub request_kind: Option<String>,
    /// Anzahl der Werkzeuge im `tools`-Array der Anfrage, soweit vorhanden
    /// (`STAT-001/AK1`). Nur die Länge, keine Namen oder Inhalte.
    #[serde(default)]
    pub tool_count: Option<u32>,
    pub stream: bool,
    pub status: u16,
    pub outcome: RequestOutcome,
    pub queue_wait_ms: u64,
    pub ttft_ms: Option<u64>,
    pub duration_ms: u64,
    pub prompt_tokens: Option<u64>,
    pub completion_tokens: Option<u64>,
    pub cached_tokens: Option<u64>,
    pub reasoning_tokens: Option<u64>,
    /// Reasoning-Stufe der Anfrage (`reasoning_effort` bzw. `reasoning.effort` /
    /// `output_config.effort`), soweit angegeben und an die Engine weitergereicht
    /// (`STAT-001/AK1`). `None` bei alten Einträgen ohne dieses Feld.
    #[serde(default)]
    pub reasoning_effort: Option<String>,
    /// Angenommene Draft-Tokens der Anfrage (MTP/DFlash), soweit die Engine sie meldet
    /// (`STAT-001/AK1`). `None` bei alten Einträgen und ohne Spekulation.
    #[serde(default)]
    pub draft_accepted: Option<u64>,
    #[serde(default)]
    pub draft_proposed: Option<u64>,
    /// Akzeptanzrate der Draft-Tokens, 0.0 bis 1.0 (`STAT-001/AK1`).
    #[serde(default)]
    pub draft_acceptance_rate: Option<f64>,
    /// Mittlere Akzeptanzlänge je Verifikationsschritt inkl. Bonus-Token (`STAT-001/AK1`).
    #[serde(default)]
    pub mean_acceptance_length: Option<f64>,
    pub tokens_per_s: Option<f64>,
}

/// Metadaten eines abgeschlossenen Serverlaufs (`STAT-001/AK2`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunRecord {
    pub started_at_ms: u64,
    pub ended_at_ms: u64,
    pub preset_id: Option<String>,
    pub preset_name: String,
    pub engine_kind: String,
    pub load_ms: Option<u64>,
    pub end_reason: RunEndReason,
}

/// Metadaten eines Modellwechsels (`STAT-001/AK2`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SwitchEventRecord {
    pub at_ms: u64,
    pub from: Option<String>,
    pub to: String,
    pub duration_ms: u64,
    pub ok: bool,
}

/// Metadaten eines Stillstands- oder Leitplanken-Ereignisses (`STAT-001/AK2`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GuardEventRecord {
    pub at_ms: u64,
    pub preset_name: String,
    /// `"stall" | "stall_restart" | "loop_cut" | "guard_rewrite" | "guard_reject"`
    pub event_kind: String,
}

/// 60-Sekunden-Verdichtung der GPU-Messwerte während eines bereiten Servers (`STAT-001/AK3`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HardwareRollup {
    pub bucket_ms: u64,
    pub preset_name: String,
    pub samples: u32,
    pub duration_s: f64,
    pub gpu_util_avg: Option<f32>,
    pub gpu_util_max: Option<f32>,
    pub vram_used_avg: Option<u64>,
    pub vram_used_max: Option<u64>,
    pub vram_total: Option<u64>,
    pub temp_avg_c: Option<f32>,
    pub temp_max_c: Option<f32>,
    pub power_avg_w: Option<f32>,
    pub power_max_w: Option<f32>,
    pub energy_wh: f64,
}

/// Eine Zeile in `<Datenverzeichnis>/analytics.jsonl` (`STAT-002/AK1`).
/// `RequestRecord` trägt bewusst alle Kennzahlen je Anfrage; die Varianten-Größe ist
/// hier kein Speicherproblem, da Datensätze zeilenweise geschrieben werden.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AnalyticsRecord {
    Request(RequestRecord),
    Run(RunRecord),
    Switch(SwitchEventRecord),
    Guard(GuardEventRecord),
    Hardware(HardwareRollup),
}

impl AnalyticsRecord {
    pub fn timestamp_ms(&self) -> u64 {
        match self {
            Self::Request(r) => r.at_ms,
            Self::Run(r) => r.ended_at_ms,
            Self::Switch(s) => s.at_ms,
            Self::Guard(g) => g.at_ms,
            Self::Hardware(h) => h.bucket_ms,
        }
    }

    pub fn display_model(&self) -> Option<&str> {
        let name = match self {
            Self::Request(r) => {
                if !r.preset_name.is_empty() {
                    r.preset_name.as_str()
                } else {
                    r.model_alias.as_str()
                }
            }
            Self::Run(r) => r.preset_name.as_str(),
            Self::Switch(s) => s.to.as_str(),
            Self::Guard(g) => g.preset_name.as_str(),
            Self::Hardware(h) => h.preset_name.as_str(),
        };
        let trimmed = name.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        }
    }

    pub fn matches_model(&self, filter: &str) -> bool {
        match self {
            Self::Request(r) => r.preset_name == filter || r.model_alias == filter,
            Self::Run(r) => r.preset_name == filter,
            Self::Switch(s) => s.to == filter || s.from.as_deref() == Some(filter),
            Self::Guard(g) => g.preset_name == filter,
            Self::Hardware(h) => h.preset_name == filter,
        }
    }
}

/// Passiv aus einer Antwort gelesene Token-Zahlen (`STAT-001/AK1`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TokenUsage {
    pub prompt_tokens: Option<u64>,
    pub completion_tokens: Option<u64>,
    pub cached_tokens: Option<u64>,
    pub reasoning_tokens: Option<u64>,
    pub draft_accepted: Option<u64>,
    pub draft_proposed: Option<u64>,
    pub draft_acceptance_rate: Option<f64>,
    pub mean_acceptance_length: Option<f64>,
    pub tokens_per_s: Option<f64>,
}

impl TokenUsage {
    pub fn is_empty(&self) -> bool {
        self.prompt_tokens.is_none()
            && self.completion_tokens.is_none()
            && self.cached_tokens.is_none()
            && self.reasoning_tokens.is_none()
            && self.draft_accepted.is_none()
            && self.draft_proposed.is_none()
            && self.draft_acceptance_rate.is_none()
            && self.mean_acceptance_length.is_none()
            && self.tokens_per_s.is_none()
    }

    pub fn merge(&mut self, other: TokenUsage) {
        if other.prompt_tokens.is_some() {
            self.prompt_tokens = other.prompt_tokens;
        }
        if other.completion_tokens.is_some() {
            self.completion_tokens = other.completion_tokens;
        }
        if other.cached_tokens.is_some() {
            self.cached_tokens = other.cached_tokens;
        }
        if other.reasoning_tokens.is_some() {
            self.reasoning_tokens = other.reasoning_tokens;
        }
        if other.draft_accepted.is_some() {
            self.draft_accepted = other.draft_accepted;
        }
        if other.draft_proposed.is_some() {
            self.draft_proposed = other.draft_proposed;
        }
        if other.draft_acceptance_rate.is_some() {
            self.draft_acceptance_rate = other.draft_acceptance_rate;
        }
        if other.mean_acceptance_length.is_some() {
            self.mean_acceptance_length = other.mean_acceptance_length;
        }
        if other.tokens_per_s.is_some() {
            self.tokens_per_s = other.tokens_per_s;
        }
    }
}

/// Liest OpenAI-`usage` und llama.cpp-/Radiance-`timings` aus einem JSON-Objekt (`STAT-001/AK1`).
/// Speichert niemals Textinhalte.
pub fn extract_usage_json(bytes: &[u8]) -> Option<TokenUsage> {
    let text = std::str::from_utf8(bytes).ok()?;
    if !text.contains("usage")
        && !text.contains("timings")
        && !text.contains("speculative_decoding")
        && !text.contains("draft_n")
    {
        return None;
    }
    let val: Value = serde_json::from_str(text).ok()?;
    extract_usage_value(&val)
}

fn extract_usage_value(val: &Value) -> Option<TokenUsage> {
    let mut out = TokenUsage::default();
    if let Some(u) = val.get("usage").and_then(Value::as_object) {
        out.prompt_tokens = u
            .get("prompt_tokens")
            .or_else(|| u.get("input_tokens"))
            .and_then(Value::as_u64);
        out.completion_tokens = u
            .get("completion_tokens")
            .or_else(|| u.get("output_tokens"))
            .and_then(Value::as_u64);
        out.cached_tokens = u
            .get("prompt_tokens_details")
            .and_then(|d| d.get("cached_tokens"))
            .or_else(|| {
                u.get("input_tokens_details")
                    .and_then(|d| d.get("cached_tokens"))
            })
            .or_else(|| u.get("prompt_cache_hit_tokens"))
            .and_then(Value::as_u64);
        out.reasoning_tokens = u
            .get("completion_tokens_details")
            .and_then(|d| d.get("reasoning_tokens"))
            .or_else(|| {
                u.get("output_tokens_details")
                    .and_then(|d| d.get("reasoning_tokens"))
            })
            .and_then(Value::as_u64);
    }
    if let Some(t) = val.get("timings").and_then(Value::as_object) {
        if out.prompt_tokens.is_none() {
            out.prompt_tokens = t.get("prompt_n").and_then(Value::as_u64);
        }
        if out.completion_tokens.is_none() {
            out.completion_tokens = t.get("predicted_n").and_then(Value::as_u64);
        }
        if out.cached_tokens.is_none() {
            out.cached_tokens = t.get("cache_n").and_then(Value::as_u64);
        }
        if let Some(tps) = t
            .get("predicted_per_second")
            .and_then(Value::as_f64)
            .filter(|v| v.is_finite() && *v > 0.0)
        {
            out.tokens_per_s = Some(tps);
        }
        out.draft_proposed = t.get("draft_n").and_then(Value::as_u64);
        out.draft_accepted = t.get("draft_n_accepted").and_then(Value::as_u64);
    }
    if let Some(m) = val
        .get("metrics")
        .and_then(|m| m.get("speculative_decoding"))
        .and_then(Value::as_object)
    {
        out.draft_accepted = out
            .draft_accepted
            .or_else(|| m.get("num_accepted_draft_tokens").and_then(Value::as_u64));
        out.draft_proposed = out
            .draft_proposed
            .or_else(|| m.get("num_draft_tokens").and_then(Value::as_u64));
        if let Some(rate) = m
            .get("draft_acceptance_rate")
            .and_then(Value::as_f64)
            .filter(|v| v.is_finite() && (0.0..=1.0).contains(v))
        {
            out.draft_acceptance_rate = Some(rate);
        }
        if let Some(len) = m
            .get("mean_acceptance_length")
            .and_then(Value::as_f64)
            .filter(|v| v.is_finite() && *v > 0.0)
        {
            out.mean_acceptance_length = Some(len);
        }
    }
    if out.draft_acceptance_rate.is_none()
        && let (Some(acc), Some(prop)) = (out.draft_accepted, out.draft_proposed)
        && prop > 0
    {
        out.draft_acceptance_rate = Some(acc as f64 / prop as f64);
    }
    if out.is_empty() { None } else { Some(out) }
}

/// Liest die Reasoning-Stufe aus einem JSON-Anfragekörper (`STAT-001/AK1`): oberflächennah
/// `reasoning_effort` (OpenAI-, vLLM-, llama.cpp- und Radiance-Anfragen), sonst
/// `reasoning.effort` oder `output_config.effort` (Anthropic-Form). Speichert niemals
/// Inhalte; nur kurze, plausible Stufe-Bezeichner werden übernommen, alles andere gilt als
/// nicht angegeben. Der Aufrufer gibt den Körper an, der an die Engine weitergereicht wird,
/// sodass eine durch Leitplanken geänderte Stufe so protokolliert wird, wie sie wirkt.
pub fn extract_reasoning_effort(body: &[u8]) -> Option<String> {
    let val: Value = serde_json::from_slice(body).ok()?;
    let raw = val
        .get("reasoning_effort")
        .and_then(Value::as_str)
        .or_else(|| {
            val.get("reasoning")
                .and_then(|r| r.get("effort"))
                .and_then(Value::as_str)
        })
        .or_else(|| {
            val.get("output_config")
                .and_then(|o| o.get("effort"))
                .and_then(Value::as_str)
        })?;
    if raw.is_empty()
        || raw.len() > 32
        || !raw
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
    {
        return None;
    }
    Some(raw.to_string())
}

/// Ordnet eine Anfrage einem Absender zu (`STAT-001/AK1`): zuerst die ausdrückliche
/// Markierung `X-InfVR-Client`, sonst der `User-Agent`. Nur geschlossene Werte werden
/// übernommen; der Roh-Header wird niemals gespeichert. Paperclip startet pi als
/// Unterprozess, seine Anfragen tragen daher die Kennung `pi`, sofern die
/// Anbieterkonfiguration keine Markierung `paperclip` vorgibt.
pub fn client_from_headers(user_agent: Option<&str>, marker: Option<&str>) -> Option<String> {
    if let Some(m) = marker.map(str::trim).map(str::to_ascii_lowercase) {
        if matches!(
            m.as_str(),
            "pi" | "paperclip" | "curl" | "openai" | "anthropic" | "other"
        ) {
            return Some(m);
        }
    }
    let ua = user_agent?.trim();
    if ua == "pi" || ua.starts_with("pi/") {
        Some("pi".to_string())
    } else if ua.starts_with("curl/") {
        Some("curl".to_string())
    } else {
        None
    }
}

/// Ordnet eine Anfrage ihrer Art zu (`STAT-001/AK1`) aus Pfad und oberflächennahen
/// Strukturfeldern (`tools`, `response_format`, `text.format`) — ohne Inhalte zu lesen.
/// Werkzeuglisten gewinnen vor strukturierter Ausgabe; ohne JSON-Körper zählt nur der Pfad.
pub fn classify_request_kind(path: &str, body: &[u8]) -> Option<String> {
    let base = match path {
        "/v1/chat/completions" => "chat",
        "/v1/completions" => "completion",
        "/v1/responses" => "responses",
        "/v1/messages" => "messages",
        "/v1/embeddings" => "embeddings",
        _ => "other",
    };
    let Ok(val) = serde_json::from_slice::<Value>(body) else {
        return Some(base.to_string());
    };
    let Some(obj) = val.as_object() else {
        return Some(base.to_string());
    };
    let has_tools = obj
        .get("tools")
        .and_then(Value::as_array)
        .is_some_and(|a| !a.is_empty());
    if has_tools && base != "embeddings" && base != "other" {
        // Fortsetzung nach Werkzeug-Ergebnis: nur Rollen bzw. Typen der
        // Nachrichten werden geprüft, niemals deren Inhalte.
        let followup = match base {
            "chat" => obj
                .get("messages")
                .and_then(Value::as_array)
                .is_some_and(|msgs| {
                    msgs.iter().any(|m| {
                        m.get("role").and_then(Value::as_str) == Some("tool")
                            || m.get("tool_call_id").is_some()
                    })
                }),
            "responses" => obj
                .get("input")
                .and_then(Value::as_array)
                .is_some_and(|items| {
                    items.iter().any(|i| {
                        i.get("type").and_then(Value::as_str) == Some("function_call_output")
                    })
                }),
            _ => false,
        };
        return Some(if followup {
            format!("{base}_tools_followup")
        } else {
            format!("{base}_tools")
        });
    }
    if base == "chat"
        && (obj.contains_key("response_format")
            || obj.get("text").is_some_and(|t| t.get("format").is_some()))
    {
        return Some("structured".to_string());
    }
    Some(base.to_string())
}

/// Länge des `tools`-Arrays einer Anfrage (`STAT-001/AK1`) — nur die Anzahl,
/// keine Namen oder Inhalte. `None`, wenn kein `tools`-Array im Körper liegt.
pub fn count_tools(body: &[u8]) -> Option<u32> {
    let val: Value = serde_json::from_slice(body).ok()?;
    val.as_object()?
        .get("tools")?
        .as_array()?
        .len()
        .try_into()
        .ok()
}

/// Zustandsautomat zum passiven Lesen von TTFT-Signal und `usage`/`timings` aus SSE-Blöcken.
/// Hält niemals den gesamten Strom im Speicher (höchstens eine Zeile bis [`MAX_SSE_LINE_BYTES`]).
#[derive(Debug, Default)]
pub struct SseUsageSniffer {
    line: Vec<u8>,
    discarding: bool,
    usage: TokenUsage,
}

impl SseUsageSniffer {
    pub fn new() -> Self {
        Self::default()
    }

    /// Verarbeitet einen Block roher Bytes aus dem SSE-Strom.
    /// Liefert `true`, wenn dieser Block mindestens eine nicht-leere `data:`-Nutzlast enthielt.
    pub fn feed(&mut self, chunk: &[u8]) -> bool {
        let mut saw_data = false;
        for &b in chunk {
            if b == b'\n' {
                if !self.discarding && self.process_line() {
                    saw_data = true;
                }
                self.line.clear();
                self.discarding = false;
            } else if !self.discarding {
                if self.line.len() < MAX_SSE_LINE_BYTES {
                    self.line.push(b);
                } else {
                    self.line.clear();
                    self.discarding = true;
                }
            }
        }
        saw_data
    }

    /// Schließt eine eventuelle Restzeile am Stromende ab.
    pub fn finish(&mut self) -> TokenUsage {
        if !self.discarding && !self.line.is_empty() {
            let _ = self.process_line();
            self.line.clear();
        }
        self.usage.clone()
    }

    fn process_line(&mut self) -> bool {
        if self.line.last() == Some(&b'\r') {
            self.line.pop();
        }
        let Ok(text) = std::str::from_utf8(&self.line) else {
            return false;
        };
        let Some(rest) = text.strip_prefix("data:") else {
            return false;
        };
        let payload = rest.trim();
        if payload.is_empty() || payload == "[DONE]" {
            return false;
        }
        if (payload.contains("usage")
            || payload.contains("timings")
            || payload.contains("speculative_decoding")
            || payload.contains("draft_n"))
            && let Some(u) = extract_usage_json(payload.as_bytes())
        {
            self.usage.merge(u);
        }
        true
    }
}

/// Ergänzt bei gestreamten Vervollständigungs-Anfragen `stream_options.include_usage = true`,
/// sofern der Client dieses Feld nicht selbst gesetzt hat (`STAT-001/AK4`).
/// Liefert `None`, wenn die Anfrage unverändert bleibt.
pub fn inject_stream_include_usage(body: &[u8]) -> Option<Vec<u8>> {
    let mut val: Value = serde_json::from_slice(body).ok()?;
    let obj = val.as_object_mut()?;
    if obj.get("stream").and_then(Value::as_bool) != Some(true) {
        return None;
    }
    match obj.get_mut("stream_options") {
        None | Some(Value::Null) => {
            let mut opts = serde_json::Map::new();
            opts.insert("include_usage".into(), Value::Bool(true));
            obj.insert("stream_options".into(), Value::Object(opts));
        }
        Some(Value::Object(opts)) => {
            if opts.contains_key("include_usage") {
                return None;
            }
            opts.insert("include_usage".into(), Value::Bool(true));
        }
        Some(_) => return None,
    }
    serde_json::to_vec(&val).ok()
}

/// Berechnet die Ausgabegeschwindigkeit (`Token/s`) einer Anfrage aus Token-Zahl und Dekodierzeit.
pub fn compute_tokens_per_s(
    completion_tokens: Option<u64>,
    duration_ms: u64,
    ttft_ms: Option<u64>,
    reported_tps: Option<f64>,
) -> Option<f64> {
    if let Some(tps) = reported_tps.filter(|v| v.is_finite() && *v > 0.0) {
        return Some(tps);
    }
    let tokens = completion_tokens.filter(|&n| n > 0)?;
    let decode_ms = match ttft_ms {
        Some(ttft) if duration_ms > ttft => duration_ms - ttft,
        _ => duration_ms,
    };
    if decode_ms == 0 {
        return None;
    }
    let tps = (tokens as f64) * 1000.0 / (decode_ms as f64);
    if tps.is_finite() && tps > 0.0 {
        Some(tps)
    } else {
        None
    }
}

/// Sammler für 60-Sekunden-Verdichtung der GPU-Messwerte während eines bereiten Servers (`STAT-001/AK3`).
#[derive(Debug, Clone, Default)]
pub struct HardwareAccumulator {
    bucket_ms: Option<u64>,
    preset_name: String,
    samples: u32,
    duration_s: f64,
    gpu_util_sum: f64,
    gpu_util_cnt: u32,
    gpu_util_max: Option<f32>,
    vram_used_sum: u128,
    vram_used_cnt: u32,
    vram_used_max: Option<u64>,
    vram_total: Option<u64>,
    temp_sum: f64,
    temp_cnt: u32,
    temp_max: Option<f32>,
    power_sum: f64,
    power_cnt: u32,
    power_max: Option<f32>,
    energy_wh: f64,
}

impl HardwareAccumulator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.samples == 0
    }

    /// Nimmt eine GPU-Messung auf; gibt einen fertigen 60-Sekunden-Abschnitt zurück, sobald
    /// ein neuer Minuten-Eimer oder ein anderes Template beginnt.
    pub fn push(
        &mut self,
        at_ms: u64,
        dt_s: f64,
        preset_name: &str,
        gpus: &[GpuSample],
    ) -> Option<HardwareRollup> {
        let bucket = (at_ms / 60_000) * 60_000;
        let flushed = if self.samples > 0
            && (self.bucket_ms != Some(bucket) || self.preset_name != preset_name)
        {
            self.flush()
        } else {
            None
        };

        let Some(primary) = select_primary_gpu(gpus) else {
            return flushed;
        };

        let dt = if dt_s.is_finite() {
            dt_s.clamp(0.0, 60.0)
        } else {
            0.0
        };
        if self.samples == 0 {
            self.bucket_ms = Some(bucket);
            self.preset_name = preset_name.to_string();
        }
        self.samples = self.samples.saturating_add(1);
        self.duration_s += dt;

        if let Some(u) = primary.utilization_pct.filter(|v| v.is_finite()) {
            self.gpu_util_sum += f64::from(u);
            self.gpu_util_cnt += 1;
            self.gpu_util_max = Some(self.gpu_util_max.map_or(u, |m| m.max(u)));
        }
        if let Some(v) = primary.vram_used_bytes {
            self.vram_used_sum += u128::from(v);
            self.vram_used_cnt += 1;
            self.vram_used_max = Some(self.vram_used_max.map_or(v, |m| m.max(v)));
        }
        if let Some(tot) = primary.vram_total_bytes {
            self.vram_total = Some(self.vram_total.map_or(tot, |m| m.max(tot)));
        }
        if let Some(t) = primary.temperature_c.filter(|v| v.is_finite()) {
            self.temp_sum += f64::from(t);
            self.temp_cnt += 1;
            self.temp_max = Some(self.temp_max.map_or(t, |m| m.max(t)));
        }
        if let Some(p) = active_power_w(gpus, primary).filter(|v| v.is_finite() && *v >= 0.0) {
            self.power_sum += f64::from(p);
            self.power_cnt += 1;
            self.power_max = Some(self.power_max.map_or(p, |m| m.max(p)));
            self.energy_wh += f64::from(p) * dt / 3600.0;
        }
        flushed
    }

    pub fn flush(&mut self) -> Option<HardwareRollup> {
        if self.samples == 0 {
            return None;
        }
        let rollup = HardwareRollup {
            bucket_ms: self.bucket_ms.unwrap_or(0),
            preset_name: std::mem::take(&mut self.preset_name),
            samples: self.samples,
            duration_s: self.duration_s,
            gpu_util_avg: (self.gpu_util_cnt > 0)
                .then(|| (self.gpu_util_sum / f64::from(self.gpu_util_cnt)) as f32),
            gpu_util_max: self.gpu_util_max,
            vram_used_avg: (self.vram_used_cnt > 0)
                .then(|| (self.vram_used_sum / u128::from(self.vram_used_cnt)) as u64),
            vram_used_max: self.vram_used_max,
            vram_total: self.vram_total,
            temp_avg_c: (self.temp_cnt > 0)
                .then(|| (self.temp_sum / f64::from(self.temp_cnt)) as f32),
            temp_max_c: self.temp_max,
            power_avg_w: (self.power_cnt > 0)
                .then(|| (self.power_sum / f64::from(self.power_cnt)) as f32),
            power_max_w: self.power_max,
            energy_wh: self.energy_wh,
        };
        *self = Self::default();
        Some(rollup)
    }
}

/// Wählt die Haupt-GPU (höchste VRAM-Belegung, danach höchste Auslastung), damit eine
/// ruhende integrierte Grafik neben einer dedizierten Karte keine Werte verfälscht.
fn select_primary_gpu(gpus: &[GpuSample]) -> Option<&GpuSample> {
    gpus.iter().max_by(|a, b| {
        a.vram_used_bytes
            .unwrap_or(0)
            .cmp(&b.vram_used_bytes.unwrap_or(0))
            .then_with(|| {
                a.utilization_pct
                    .unwrap_or(-1.0)
                    .total_cmp(&b.utilization_pct.unwrap_or(-1.0))
            })
    })
}

/// Summiert die Leistung aller aktiv beteiligten GPUs (Multi-GPU-Betrieb) und ignoriert eine
/// unbenutzte integrierte Grafik; fällt sonst auf die Haupt-GPU zurück.
fn active_power_w(gpus: &[GpuSample], primary: &GpuSample) -> Option<f32> {
    const ACTIVE_VRAM_THRESHOLD: u64 = 512 * 1024 * 1024;
    let mut sum = 0.0f32;
    let mut any = false;
    for g in gpus {
        let active = g.index == primary.index
            || g.vram_used_bytes.unwrap_or(0) >= ACTIVE_VRAM_THRESHOLD
            || g.utilization_pct.unwrap_or(0.0) > 1.0;
        if active && let Some(p) = g.power_w.filter(|v| v.is_finite() && *v >= 0.0) {
            sum += p;
            any = true;
        }
    }
    if any { Some(sum) } else { primary.power_w }
}

/// Entfernt Datensätze außerhalb der Aufbewahrungsfrist (`STAT-002/AK2`).
/// Bei `retention_days == 0` ist die Aufzeichnung abgeschaltet; bestehende Einträge bleiben
/// unberührt, bis der Benutzer ausdrücklich zurücksetzt.
pub fn prune_records(
    records: &mut VecDeque<AnalyticsRecord>,
    retention_days: u64,
    now_ms: u64,
) -> bool {
    if retention_days == 0 {
        return false;
    }
    let cutoff = now_ms.saturating_sub(retention_days.saturating_mul(DAY_MS));
    let before = records.len();
    records.retain(|r| r.timestamp_ms() >= cutoff);
    records.len() != before
}

/// Gesamtergebnis von `analytics.summary` (`STAT-003/AK1`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct AnalyticsSummary {
    pub range: AnalyticsRange,
    pub model_filter: Option<String>,
    pub generated_at_ms: u64,
    pub available_models: Vec<String>,
    pub overview: OverviewStats,
    pub buckets: Vec<TimeBucket>,
    pub models: Vec<ModelStats>,
    pub hardware: HardwareSummary,
}

/// Wichtigste Kennzahlen im gewählten Zeitraum (`STAT-003/AK1`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct OverviewStats {
    pub requests: u64,
    pub ok_requests: u64,
    pub error_requests: u64,
    pub aborted_requests: u64,
    pub rejected_requests: u64,
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    pub cached_tokens: u64,
    pub reasoning_tokens: u64,
    pub draft_accepted: u64,
    pub draft_proposed: u64,
    pub draft_acceptance_avg: Option<f64>,
    pub mean_acceptance_length_avg: Option<f64>,
    pub cache_hit_pct: Option<f64>,
    pub ttft_avg_ms: Option<f64>,
    pub ttft_p50_ms: Option<u64>,
    pub ttft_p95_ms: Option<u64>,
    pub tps_avg: Option<f64>,
    pub tps_p50: Option<f64>,
    pub tps_p95: Option<f64>,
    pub duration_avg_ms: Option<f64>,
    pub queue_wait_avg_ms: Option<f64>,
    pub switches: u64,
    pub switch_avg_ms: Option<f64>,
    pub stalls: u64,
    pub stall_restarts: u64,
    pub guard_triggers: u64,
    pub active_runtime_s: f64,
    pub energy_wh: f64,
    pub power_avg_w: Option<f64>,
    pub power_max_w: Option<f64>,
    pub vram_peak_bytes: Option<u64>,
    pub temp_peak_c: Option<f64>,
    pub gpu_util_avg_pct: Option<f64>,
}

/// Ein Zeitabschnitt (Stunde bei `24h`, sonst Tag) für Diagramme (`STAT-003/AK1`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct TimeBucket {
    pub bucket_ms: u64,
    pub label: String,
    pub requests: u64,
    pub errors: u64,
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    pub cached_tokens: u64,
    pub tps_avg: Option<f64>,
    pub energy_wh: f64,
    pub gpu_util_avg: Option<f64>,
}

/// Kennzahlen je Template / Modell (`STAT-003/AK1`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct ModelStats {
    pub preset_name: String,
    pub engine_kind: String,
    pub requests: u64,
    pub errors: u64,
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    pub cached_tokens: u64,
    pub ttft_p50_ms: Option<u64>,
    pub tps_p50: Option<f64>,
    pub runtime_s: f64,
    pub energy_wh: f64,
}

/// Verdichtete GPU- und Energiebilanz (`STAT-003/AK1`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct HardwareSummary {
    pub gpu_util_avg: Option<f64>,
    pub gpu_util_max: Option<f64>,
    pub vram_avg_bytes: Option<u64>,
    pub vram_max_bytes: Option<u64>,
    pub vram_total_bytes: Option<u64>,
    pub temp_avg_c: Option<f64>,
    pub temp_max_c: Option<f64>,
    pub power_avg_w: Option<f64>,
    pub power_max_w: Option<f64>,
    pub energy_wh: f64,
    pub sample_seconds: f64,
}

#[derive(Default)]
struct BucketAcc {
    requests: u64,
    errors: u64,
    prompt_tokens: u64,
    completion_tokens: u64,
    cached_tokens: u64,
    tps_sum: f64,
    tps_cnt: u64,
    energy_wh: f64,
    gpu_util_weighted: f64,
    gpu_util_weight: f64,
}

#[derive(Default)]
struct ModelAcc {
    engine_kind: String,
    requests: u64,
    errors: u64,
    prompt_tokens: u64,
    completion_tokens: u64,
    cached_tokens: u64,
    ttfts: Vec<u64>,
    tps_vals: Vec<f64>,
    runtime_s: f64,
    energy_wh: f64,
}

/// Aggregiert Statistik-Datensätze über den gewünschten Zeitraum und optionalen Modellfilter (`STAT-003/AK1`).
pub fn aggregate(
    records: &[AnalyticsRecord],
    range: AnalyticsRange,
    now_ms: u64,
    model_filter: Option<&str>,
    day: Option<u64>,
) -> AnalyticsSummary {
    let filter = model_filter.map(str::trim).filter(|s| !s.is_empty());
    // Tagesansicht: nur der gewählte Kalendertag in Stunden-Eimern, unabhängig
    // vom sonst gewählten Zeitraum.
    let until_ms = day.map(|d| d.saturating_add(DAY_MS));
    let since_ms = day.unwrap_or_else(|| range.window_ms().map_or(0, |w| now_ms.saturating_sub(w)));

    let mut available = BTreeSet::new();
    for r in records {
        if r.timestamp_ms() < since_ms || until_ms.is_some_and(|u| r.timestamp_ms() >= u) {
            continue;
        }
        if let Some(m) = r.display_model() {
            available.insert(m.to_string());
        }
    }

    let width = if day.is_some() {
        HOUR_MS
    } else {
        range.bucket_width_ms()
    };
    let mut bucket_map: BTreeMap<u64, BucketAcc> = BTreeMap::new();
    // Bei festen Zeitfenstern alle Eimer lückenlos vorbesetzen, damit Diagramme eine gleichmäßige Zeitachse haben.
    if let Some(day_start) = day {
        for h in 0..24u64 {
            bucket_map.entry(day_start + h * HOUR_MS).or_default();
        }
    } else if let Some(win) = range.window_ms() {
        let count = win / width;
        let end_bucket = (now_ms / width) * width;
        for i in (0..count).rev() {
            let b = end_bucket.saturating_sub(i * width);
            bucket_map.entry(b).or_default();
        }
    }

    let mut overview = OverviewStats::default();
    let mut ttfts: Vec<u64> = Vec::new();
    let mut tps_vals: Vec<f64> = Vec::new();
    let mut mal_sum = 0.0f64;
    let mut mal_cnt: u64 = 0;
    let mut duration_sum: u128 = 0;
    let mut queue_sum: u128 = 0;
    let mut switch_dur_sum: u128 = 0;
    let mut models_acc: BTreeMap<String, ModelAcc> = BTreeMap::new();

    let mut hw = HardwareSummary::default();
    let mut gpu_util_w_sum = 0.0f64;
    let mut gpu_util_w_den = 0.0f64;
    let mut vram_w_sum = 0.0f64;
    let mut vram_w_den = 0.0f64;
    let mut temp_w_sum = 0.0f64;
    let mut temp_w_den = 0.0f64;
    let mut power_w_sum = 0.0f64;
    let mut power_w_den = 0.0f64;
    let mut run_runtime_s = 0.0f64;

    for r in records {
        let ts = r.timestamp_ms();
        if ts < since_ms || until_ms.is_some_and(|u| ts >= u) {
            continue;
        }
        if let Some(f) = filter
            && !r.matches_model(f)
        {
            continue;
        }

        let bucket_key = (ts / width) * width;

        match r {
            AnalyticsRecord::Request(req) => {
                overview.requests += 1;
                match req.outcome {
                    RequestOutcome::Ok => overview.ok_requests += 1,
                    RequestOutcome::Error => overview.error_requests += 1,
                    RequestOutcome::Aborted => overview.aborted_requests += 1,
                    RequestOutcome::Rejected => overview.rejected_requests += 1,
                }
                let p_tok = req.prompt_tokens.unwrap_or(0);
                let c_tok = req.completion_tokens.unwrap_or(0);
                let cache_tok = req.cached_tokens.unwrap_or(0);
                let reason_tok = req.reasoning_tokens.unwrap_or(0);
                overview.draft_accepted = overview
                    .draft_accepted
                    .saturating_add(req.draft_accepted.unwrap_or(0));
                overview.draft_proposed = overview
                    .draft_proposed
                    .saturating_add(req.draft_proposed.unwrap_or(0));
                if let Some(v) = req.mean_acceptance_length.filter(|v| v.is_finite()) {
                    mal_sum += v;
                    mal_cnt += 1;
                }
                overview.prompt_tokens = overview.prompt_tokens.saturating_add(p_tok);
                overview.completion_tokens = overview.completion_tokens.saturating_add(c_tok);
                overview.cached_tokens = overview.cached_tokens.saturating_add(cache_tok);
                overview.reasoning_tokens = overview.reasoning_tokens.saturating_add(reason_tok);
                duration_sum += u128::from(req.duration_ms);
                queue_sum += u128::from(req.queue_wait_ms);
                if let Some(ttft) = req.ttft_ms {
                    ttfts.push(ttft);
                }
                if let Some(tps) = req.tokens_per_s.filter(|v| v.is_finite() && *v > 0.0) {
                    tps_vals.push(tps);
                }

                let b = bucket_map.entry(bucket_key).or_default();
                b.requests += 1;
                if req.outcome != RequestOutcome::Ok {
                    b.errors += 1;
                }
                b.prompt_tokens = b.prompt_tokens.saturating_add(p_tok);
                b.completion_tokens = b.completion_tokens.saturating_add(c_tok);
                b.cached_tokens = b.cached_tokens.saturating_add(cache_tok);
                if let Some(tps) = req.tokens_per_s.filter(|v| v.is_finite() && *v > 0.0) {
                    b.tps_sum += tps;
                    b.tps_cnt += 1;
                }

                let model_key = if !req.preset_name.is_empty() {
                    req.preset_name.clone()
                } else if !req.model_alias.is_empty() {
                    req.model_alias.clone()
                } else {
                    "Unbekannt".to_string()
                };
                let m = models_acc.entry(model_key).or_default();
                if m.engine_kind.is_empty() && !req.engine_kind.is_empty() {
                    m.engine_kind = req.engine_kind.clone();
                }
                m.requests += 1;
                if req.outcome != RequestOutcome::Ok {
                    m.errors += 1;
                }
                m.prompt_tokens = m.prompt_tokens.saturating_add(p_tok);
                m.completion_tokens = m.completion_tokens.saturating_add(c_tok);
                m.cached_tokens = m.cached_tokens.saturating_add(cache_tok);
                if let Some(ttft) = req.ttft_ms {
                    m.ttfts.push(ttft);
                }
                if let Some(tps) = req.tokens_per_s.filter(|v| v.is_finite() && *v > 0.0) {
                    m.tps_vals.push(tps);
                }
            }
            AnalyticsRecord::Run(run) => {
                let start = run.started_at_ms.max(since_ms);
                let end = run.ended_at_ms.min(now_ms.max(run.ended_at_ms));
                let secs = end.saturating_sub(start) as f64 / 1000.0;
                run_runtime_s += secs;
                if !run.preset_name.is_empty() {
                    let m = models_acc.entry(run.preset_name.clone()).or_default();
                    if m.engine_kind.is_empty() && !run.engine_kind.is_empty() {
                        m.engine_kind = run.engine_kind.clone();
                    }
                    m.runtime_s += secs;
                }
            }
            AnalyticsRecord::Switch(sw) => {
                overview.switches += 1;
                switch_dur_sum += u128::from(sw.duration_ms);
            }
            AnalyticsRecord::Guard(g) => match g.event_kind.as_str() {
                "stall" => overview.stalls += 1,
                "stall_restart" => overview.stall_restarts += 1,
                _ => overview.guard_triggers += 1,
            },
            AnalyticsRecord::Hardware(h) => {
                let w = if h.duration_s > 0.0 {
                    h.duration_s
                } else {
                    f64::from(h.samples.max(1))
                };
                hw.sample_seconds += h.duration_s;
                hw.energy_wh += h.energy_wh;
                if let Some(u) = h.gpu_util_avg {
                    gpu_util_w_sum += f64::from(u) * w;
                    gpu_util_w_den += w;
                }
                if let Some(um) = h.gpu_util_max {
                    let v = f64::from(um);
                    hw.gpu_util_max = Some(hw.gpu_util_max.map_or(v, |c| c.max(v)));
                }
                if let Some(v) = h.vram_used_avg {
                    vram_w_sum += (v as f64) * w;
                    vram_w_den += w;
                }
                if let Some(vm) = h.vram_used_max {
                    hw.vram_max_bytes = Some(hw.vram_max_bytes.map_or(vm, |c| c.max(vm)));
                }
                if let Some(vt) = h.vram_total {
                    hw.vram_total_bytes = Some(hw.vram_total_bytes.map_or(vt, |c| c.max(vt)));
                }
                if let Some(t) = h.temp_avg_c {
                    temp_w_sum += f64::from(t) * w;
                    temp_w_den += w;
                }
                if let Some(tm) = h.temp_max_c {
                    let v = f64::from(tm);
                    hw.temp_max_c = Some(hw.temp_max_c.map_or(v, |c| c.max(v)));
                }
                if let Some(p) = h.power_avg_w {
                    power_w_sum += f64::from(p) * w;
                    power_w_den += w;
                }
                if let Some(pm) = h.power_max_w {
                    let v = f64::from(pm);
                    hw.power_max_w = Some(hw.power_max_w.map_or(v, |c| c.max(v)));
                }

                let b = bucket_map.entry(bucket_key).or_default();
                b.energy_wh += h.energy_wh;
                if let Some(u) = h.gpu_util_avg {
                    b.gpu_util_weighted += f64::from(u) * w;
                    b.gpu_util_weight += w;
                }

                if !h.preset_name.is_empty() {
                    let m = models_acc.entry(h.preset_name.clone()).or_default();
                    m.energy_wh += h.energy_wh;
                }
            }
        }
    }

    if overview.prompt_tokens > 0 || overview.cached_tokens > 0 {
        let denom = overview.prompt_tokens.max(overview.cached_tokens);
        if denom > 0 {
            overview.cache_hit_pct =
                Some(((overview.cached_tokens as f64) * 100.0 / (denom as f64)).min(100.0));
        }
    }

    if !ttfts.is_empty() {
        let sum: u128 = ttfts.iter().map(|&v| u128::from(v)).sum();
        overview.ttft_avg_ms = Some(sum as f64 / ttfts.len() as f64);
        overview.ttft_p50_ms = percentile_u64(&mut ttfts, 50.0);
        overview.ttft_p95_ms = percentile_u64(&mut ttfts, 95.0);
    }
    if !tps_vals.is_empty() {
        let sum: f64 = tps_vals.iter().sum();
        overview.tps_avg = Some(sum / tps_vals.len() as f64);
        overview.tps_p50 = percentile_f64(&mut tps_vals, 50.0);
        overview.tps_p95 = percentile_f64(&mut tps_vals, 95.0);
    }
    if overview.draft_proposed > 0 {
        overview.draft_acceptance_avg =
            Some(overview.draft_accepted as f64 / overview.draft_proposed as f64);
    }
    if mal_cnt > 0 {
        overview.mean_acceptance_length_avg = Some(mal_sum / mal_cnt as f64);
    }
    if overview.requests > 0 {
        overview.duration_avg_ms = Some(duration_sum as f64 / overview.requests as f64);
        overview.queue_wait_avg_ms = Some(queue_sum as f64 / overview.requests as f64);
    }
    if overview.switches > 0 {
        overview.switch_avg_ms = Some(switch_dur_sum as f64 / overview.switches as f64);
    }

    if gpu_util_w_den > 0.0 {
        hw.gpu_util_avg = Some(gpu_util_w_sum / gpu_util_w_den);
    }
    if vram_w_den > 0.0 {
        hw.vram_avg_bytes = Some((vram_w_sum / vram_w_den) as u64);
    }
    if temp_w_den > 0.0 {
        hw.temp_avg_c = Some(temp_w_sum / temp_w_den);
    }
    if power_w_den > 0.0 {
        hw.power_avg_w = Some(power_w_sum / power_w_den);
    }

    overview.active_runtime_s = if run_runtime_s > 0.0 {
        run_runtime_s
    } else {
        hw.sample_seconds
    };
    overview.energy_wh = hw.energy_wh;
    overview.power_avg_w = hw.power_avg_w;
    overview.power_max_w = hw.power_max_w;
    overview.vram_peak_bytes = hw.vram_max_bytes;
    overview.temp_peak_c = hw.temp_max_c;
    overview.gpu_util_avg_pct = hw.gpu_util_avg;

    let buckets = bucket_map
        .into_iter()
        .map(|(bucket_ms, acc)| TimeBucket {
            bucket_ms,
            label: format_bucket_label(
                bucket_ms,
                if day.is_some() {
                    AnalyticsRange::Hours24
                } else {
                    range
                },
            ),
            requests: acc.requests,
            errors: acc.errors,
            prompt_tokens: acc.prompt_tokens,
            completion_tokens: acc.completion_tokens,
            cached_tokens: acc.cached_tokens,
            tps_avg: (acc.tps_cnt > 0).then(|| acc.tps_sum / acc.tps_cnt as f64),
            energy_wh: acc.energy_wh,
            gpu_util_avg: (acc.gpu_util_weight > 0.0)
                .then(|| acc.gpu_util_weighted / acc.gpu_util_weight),
        })
        .collect();

    let mut models: Vec<ModelStats> = models_acc
        .into_iter()
        .map(|(preset_name, mut acc)| ModelStats {
            preset_name,
            engine_kind: acc.engine_kind,
            requests: acc.requests,
            errors: acc.errors,
            prompt_tokens: acc.prompt_tokens,
            completion_tokens: acc.completion_tokens,
            cached_tokens: acc.cached_tokens,
            ttft_p50_ms: percentile_u64(&mut acc.ttfts, 50.0),
            tps_p50: percentile_f64(&mut acc.tps_vals, 50.0),
            runtime_s: acc.runtime_s,
            energy_wh: acc.energy_wh,
        })
        .collect();
    models.sort_by(|a, b| {
        b.requests
            .cmp(&a.requests)
            .then_with(|| b.runtime_s.total_cmp(&a.runtime_s))
            .then_with(|| a.preset_name.cmp(&b.preset_name))
    });

    AnalyticsSummary {
        range,
        model_filter: filter.map(str::to_string),
        generated_at_ms: now_ms,
        available_models: available.into_iter().collect(),
        overview,
        buckets,
        models,
        hardware: hw,
    }
}

/// Exportiert Anfrage-Metadaten als RFC-4180-CSV — strikt ohne Gesprächsinhalte (`STAT-002/AK3`).
pub fn export_csv(
    records: &[AnalyticsRecord],
    range: AnalyticsRange,
    now_ms: u64,
    model_filter: Option<&str>,
) -> String {
    let filter = model_filter.map(str::trim).filter(|s| !s.is_empty());
    let since_ms = range.window_ms().map_or(0, |w| now_ms.saturating_sub(w));
    let mut out = String::from(
        "at_ms,model_alias,preset_name,engine_kind,path,client,request_kind,stream,status,outcome,queue_wait_ms,ttft_ms,duration_ms,prompt_tokens,completion_tokens,cached_tokens,reasoning_tokens,reasoning_effort,draft_accepted,draft_proposed,draft_acceptance_rate,mean_acceptance_length,tokens_per_s\n",
    );
    for r in records {
        let AnalyticsRecord::Request(req) = r else {
            continue;
        };
        if req.at_ms < since_ms {
            continue;
        }
        if let Some(f) = filter
            && !r.matches_model(f)
        {
            continue;
        }
        out.push_str(&req.at_ms.to_string());
        out.push(',');
        push_csv_cell(&mut out, &req.model_alias);
        out.push(',');
        push_csv_cell(&mut out, &req.preset_name);
        out.push(',');
        push_csv_cell(&mut out, &req.engine_kind);
        out.push(',');
        push_csv_cell(&mut out, &req.path);
        out.push(',');
        if let Some(v) = &req.client {
            push_csv_cell(&mut out, v);
        }
        out.push(',');
        if let Some(v) = &req.request_kind {
            push_csv_cell(&mut out, v);
        }
        out.push(',');
        out.push_str(if req.stream { "true" } else { "false" });
        out.push(',');
        out.push_str(&req.status.to_string());
        out.push(',');
        out.push_str(req.outcome.as_str());
        out.push(',');
        out.push_str(&req.queue_wait_ms.to_string());
        out.push(',');
        if let Some(v) = req.ttft_ms {
            out.push_str(&v.to_string());
        }
        out.push(',');
        out.push_str(&req.duration_ms.to_string());
        out.push(',');
        if let Some(v) = req.prompt_tokens {
            out.push_str(&v.to_string());
        }
        out.push(',');
        if let Some(v) = req.completion_tokens {
            out.push_str(&v.to_string());
        }
        out.push(',');
        if let Some(v) = req.cached_tokens {
            out.push_str(&v.to_string());
        }
        out.push(',');
        if let Some(v) = req.reasoning_tokens {
            out.push_str(&v.to_string());
        }
        out.push(',');
        if let Some(v) = &req.reasoning_effort {
            push_csv_cell(&mut out, v);
        }
        out.push(',');
        if let Some(v) = req.draft_accepted {
            out.push_str(&v.to_string());
        }
        out.push(',');
        if let Some(v) = req.draft_proposed {
            out.push_str(&v.to_string());
        }
        out.push(',');
        if let Some(v) = req.draft_acceptance_rate {
            out.push_str(&format!("{v:.3}"));
        }
        out.push(',');
        if let Some(v) = req.mean_acceptance_length {
            out.push_str(&format!("{v:.2}"));
        }
        out.push(',');
        if let Some(v) = req.tokens_per_s {
            out.push_str(&format!("{v:.2}"));
        }
        out.push('\n');
    }
    out
}

fn push_csv_cell(out: &mut String, raw: &str) {
    let needs_quote = raw.contains([',', '"', '\n', '\r']);
    if needs_quote {
        out.push('"');
        for ch in raw.chars() {
            if ch == '"' {
                out.push('"');
            }
            out.push(ch);
        }
        out.push('"');
    } else {
        out.push_str(raw);
    }
}

fn percentile_u64(vals: &mut [u64], pct: f64) -> Option<u64> {
    if vals.is_empty() {
        return None;
    }
    vals.sort_unstable();
    let idx = percentile_index(vals.len(), pct);
    vals.get(idx).copied()
}

fn percentile_f64(vals: &mut [f64], pct: f64) -> Option<f64> {
    if vals.is_empty() {
        return None;
    }
    vals.sort_by(f64::total_cmp);
    let idx = percentile_index(vals.len(), pct);
    vals.get(idx).copied()
}

fn percentile_index(len: usize, pct: f64) -> usize {
    if len <= 1 {
        return 0;
    }
    let rank = ((pct / 100.0) * (len as f64)).ceil() as usize;
    rank.saturating_sub(1).min(len - 1)
}

fn format_bucket_label(bucket_ms: u64, range: AnalyticsRange) -> String {
    let secs = bucket_ms / 1000;
    if range == AnalyticsRange::Hours24 {
        let hour = (secs / 3600) % 24;
        return format!("{hour:02}:00");
    }
    let days = (secs / 86_400) as i64;
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Wandelt Unix-Tage seit 1970-01-01 (UTC) ohne externe Datumsbibliothek in (Jahr, Monat, Tag).
/// Algorithmus nach Howard Hinnant (`civil_from_days`).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + i64::from(m <= 2);
    (year, m as u32, d as u32)
}
