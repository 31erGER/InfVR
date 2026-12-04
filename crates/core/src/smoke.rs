//! Smoke-Test gegen den laufenden Server (SMK-001): Auswertung der gestreamten Antwort.
//!
//! Format geprüft an vLLM 0.34.0: Server-Sent Events (`data: …`, Ende `data: [DONE]`),
//! Zählung über `stream_options.include_usage`. Die Ein-/Ausgabe liegt im Adapter.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Ergebnis eines Smoke-Tests. Es gibt keinen Verlauf über mehrere Nachrichten (AK4).
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SmokeResult {
    pub model: String,
    /// zusammengesetzter Text der Antwort, unaufbereitet
    pub text: String,
    /// Rohdaten: jede `data:`-Zeile der Antwort (AK2)
    pub raw: Vec<String>,
    pub completion_tokens: u64,
    pub total_ms: f64,
    #[serde(flatten)]
    pub metrics: Metrics,
}

/// Leistungswerte (AK3).
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Metrics {
    /// Zeit bis zum ersten Token in Millisekunden
    pub ttft_ms: Option<f64>,
    /// Zeit je Ausgabetoken nach dem ersten in Millisekunden
    pub tpot_ms: Option<f64>,
    /// Ausgabetokens pro Sekunde nach dem ersten
    pub tokens_per_s: Option<f64>,
}

/// Kennzahlen aus Zeitpunkt des ersten und letzten Tokens (ab Absenden) und Tokenzahl.
pub fn metrics(first_ms: Option<f64>, last_ms: Option<f64>, tokens: u64) -> Metrics {
    let decode = match (first_ms, last_ms) {
        (Some(f), Some(l)) if tokens > 1 && l > f => Some(l - f),
        _ => None,
    };
    let steps = tokens.saturating_sub(1) as f64;
    Metrics {
        ttft_ms: first_ms,
        tpot_ms: decode.map(|d| d / steps),
        tokens_per_s: decode.map(|d| steps / (d / 1_000.0)),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("ungültige Stückkodierung: {0}")]
pub struct ChunkedError(pub String);

/// Dekodiert `Transfer-Encoding: chunked` inkrementell.
#[derive(Debug, Default)]
pub struct ChunkedDecoder {
    buf: Vec<u8>,
    remaining: Option<usize>,
    done: bool,
}

impl ChunkedDecoder {
    pub fn done(&self) -> bool {
        self.done
    }

    pub fn feed(&mut self, data: &[u8]) -> Result<Vec<u8>, ChunkedError> {
        self.buf.extend_from_slice(data);
        let mut out = Vec::new();
        loop {
            if self.done {
                return Ok(out);
            }
            match self.remaining {
                None => {
                    let Some(pos) = self.buf.windows(2).position(|w| w == b"\r\n") else {
                        return Ok(out);
                    };
                    let line = String::from_utf8_lossy(self.buf.get(..pos).unwrap_or_default())
                        .into_owned();
                    let size_text = line
                        .split(';')
                        .next()
                        .unwrap_or_default()
                        .trim()
                        .to_string();
                    let size = usize::from_str_radix(&size_text, 16)
                        .map_err(|_| ChunkedError(format!("Länge {size_text:?}")))?;
                    self.buf.drain(..pos + 2);
                    if size == 0 {
                        self.done = true;
                    } else {
                        self.remaining = Some(size);
                    }
                }
                Some(n) => {
                    if self.buf.len() < n + 2 {
                        return Ok(out);
                    }
                    out.extend(self.buf.drain(..n));
                    self.buf.drain(..2);
                    self.remaining = None;
                }
            }
        }
    }
}

/// Ereignis aus dem SSE-Strom.
#[derive(Debug, Clone, PartialEq)]
pub enum StreamEvent {
    Content {
        text: String,
    },
    /// Zeile ohne Inhalt (z. B. nur Rolle)
    Empty,
    Usage {
        completion_tokens: u64,
    },
    Done,
    Invalid {
        line: String,
    },
}

impl StreamEvent {
    pub fn kind(&self) -> &'static str {
        match self {
            StreamEvent::Content { .. } => "inhalt",
            StreamEvent::Empty => "leer",
            StreamEvent::Usage { .. } => "zählung",
            StreamEvent::Done => "ende",
            StreamEvent::Invalid { .. } => "ungültig",
        }
    }
}

/// Zerlegt Server-Sent Events in Ereignisse.
#[derive(Debug, Default)]
pub struct SseParser {
    pending: String,
    raw: Vec<String>,
}

impl SseParser {
    pub fn raw(&self) -> &[String] {
        &self.raw
    }

    pub fn into_raw(self) -> Vec<String> {
        self.raw
    }

    pub fn feed(&mut self, text: &str) -> Vec<StreamEvent> {
        self.pending.push_str(&text.replace("\r\n", "\n"));
        let mut events = Vec::new();
        while let Some(end) = self.pending.find("\n\n") {
            let block: String = self.pending.drain(..end + 2).collect();
            for line in block.lines() {
                let Some(data) = line.strip_prefix("data:") else {
                    continue;
                };
                let data = data.trim();
                self.raw.push(data.to_string());
                events.push(Self::event(data));
            }
        }
        events
    }

    fn event(data: &str) -> StreamEvent {
        if data == "[DONE]" {
            return StreamEvent::Done;
        }
        let Ok(v) = serde_json::from_str::<Value>(data) else {
            return StreamEvent::Invalid {
                line: data.to_string(),
            };
        };
        if let Some(tokens) = v
            .pointer("/usage/completion_tokens")
            .and_then(Value::as_u64)
        {
            return StreamEvent::Usage {
                completion_tokens: tokens,
            };
        }
        match v
            .pointer("/choices/0/delta/content")
            .and_then(Value::as_str)
        {
            Some(t) if !t.is_empty() => StreamEvent::Content {
                text: t.to_string(),
            },
            _ => StreamEvent::Empty,
        }
    }
}
