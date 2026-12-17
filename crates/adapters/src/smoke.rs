//! Smoke-Test gegen den laufenden Server (SMK-001): eine gestreamte Anfrage an
//! `/v1/chat/completions`, unmittelbar an die Engine (ENG-016/AK3: das Produkt liegt nicht im
//! Anfragepfad der Engine, es sendet nur selbst eine Probe).

use std::time::{Duration, Instant};

use infvr_core::smoke::{ChunkedDecoder, SmokeResult, SseParser, StreamEvent, metrics};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::health::split_url;

#[derive(Debug, thiserror::Error)]
pub enum SmokeError {
    #[error("Adresse: {0}")]
    Url(String),
    #[error("Verbindung: {0}")]
    Io(#[from] std::io::Error),
    #[error("Zeitüberschreitung nach {0} s")]
    Timeout(u64),
    #[error("Antwort des Servers: {0}")]
    Response(String),
}

fn target(endpoint_url: &str) -> Result<(String, u16), SmokeError> {
    let (host, port, _) = split_url(&format!("{}/", endpoint_url.trim_end_matches('/')))
        .map_err(|e| SmokeError::Url(e.to_string()))?;
    let host = match host.as_str() {
        "0.0.0.0" | "::" => "127.0.0.1".to_string(),
        _ => host,
    };
    Ok((host, port))
}

async fn send(
    stream: &mut TcpStream,
    host: &str,
    port: u16,
    method: &str,
    path: &str,
    body: Option<&str>,
) -> Result<(), SmokeError> {
    let mut req = format!(
        "{method} {path} HTTP/1.1\r\nHost: {host}:{port}\r\nConnection: close\r\nAccept: text/event-stream, application/json\r\n"
    );
    if let Some(b) = body {
        req.push_str(&format!(
            "Content-Type: application/json\r\nContent-Length: {}\r\n",
            b.len()
        ));
    }
    req.push_str("\r\n");
    if let Some(b) = body {
        req.push_str(b);
    }
    stream.write_all(req.as_bytes()).await?;
    Ok(())
}

/// Liest den Kopf; liefert Statuscode, ob stückweise kodiert, und bereits gelesene Bytes.
async fn read_head(stream: &mut TcpStream) -> Result<(u16, bool, Vec<u8>), SmokeError> {
    let mut buf = Vec::new();
    let mut tmp = [0u8; 4096];
    loop {
        if let Some(end) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            let head =
                String::from_utf8_lossy(buf.get(..end).unwrap_or_default()).to_ascii_lowercase();
            let status = head
                .lines()
                .next()
                .and_then(|l| l.split_whitespace().nth(1))
                .and_then(|c| c.parse().ok())
                .unwrap_or(0);
            let chunked = head
                .lines()
                .any(|l| l.starts_with("transfer-encoding:") && l.contains("chunked"));
            return Ok((
                status,
                chunked,
                buf.get(end + 4..).unwrap_or_default().to_vec(),
            ));
        }
        let n = stream.read(&mut tmp).await?;
        if n == 0 {
            return Err(SmokeError::Response(
                "Verbindung ohne Antwort geschlossen".into(),
            ));
        }
        buf.extend_from_slice(tmp.get(..n).unwrap_or_default());
    }
}

async fn get_json(host: &str, port: u16, path: &str) -> Result<Value, SmokeError> {
    let mut stream = TcpStream::connect((host, port)).await?;
    send(&mut stream, host, port, "GET", path, None).await?;
    let (status, chunked, mut body) = read_head(&mut stream).await?;
    stream.read_to_end(&mut body).await?;
    if chunked {
        body = ChunkedDecoder::default()
            .feed(&body)
            .map_err(|e| SmokeError::Response(e.to_string()))?;
    }
    if status != 200 {
        return Err(SmokeError::Response(format!("{path}: HTTP {status}")));
    }
    serde_json::from_slice(&body).map_err(|e| SmokeError::Response(format!("{path}: {e}")))
}

/// Grund einer Ablehnung: die Meldung aus dem Fehlerkörper der OpenAI-Schnittstelle, sonst der
/// Anfang des Körpers.
fn refusal(status: u16, chunked: bool, body: &[u8]) -> String {
    let body = if chunked {
        ChunkedDecoder::default().feed(body).unwrap_or_default()
    } else {
        body.to_vec()
    };
    let message = serde_json::from_slice::<Value>(&body)
        .ok()
        .and_then(|v| {
            let m = v.pointer("/error/message").or_else(|| v.get("message"))?;
            m.as_str().map(str::to_string)
        })
        .unwrap_or_else(|| String::from_utf8_lossy(&body).chars().take(500).collect());
    format!("{message} (HTTP {status})")
}

/// Sendet einen einzelnen Prompt gestreamt und misst die Leistungswerte (SMK-001/AK1–AK3).
pub async fn run_smoke(
    endpoint_url: &str,
    model: Option<&str>,
    prompt: &str,
    max_tokens: u32,
    timeout: Duration,
) -> Result<SmokeResult, SmokeError> {
    let work = async {
        let (host, port) = target(endpoint_url)?;
        let model = match model {
            Some(m) => m.to_string(),
            None => get_json(&host, port, "/v1/models")
                .await?
                .pointer("/data/0/id")
                .and_then(Value::as_str)
                .ok_or_else(|| SmokeError::Response("/v1/models nennt kein Modell".into()))?
                .to_string(),
        };
        let body = json!({
            "model": model,
            "messages": [{"role": "user", "content": prompt}],
            "stream": true,
            "stream_options": {"include_usage": true},
            "max_tokens": max_tokens,
        })
        .to_string();

        let mut stream = TcpStream::connect((host.as_str(), port)).await?;
        let start = Instant::now();
        send(
            &mut stream,
            &host,
            port,
            "POST",
            "/v1/chat/completions",
            Some(&body),
        )
        .await?;
        let (status, chunked, first_bytes) = read_head(&mut stream).await?;
        if status != 200 {
            let mut rest = first_bytes;
            stream.read_to_end(&mut rest).await?;
            return Err(SmokeError::Response(refusal(status, chunked, &rest)));
        }
        let mut decoder = ChunkedDecoder::default();
        let mut sse = SseParser::default();
        let (mut text, mut first, mut last, mut deltas, mut usage) =
            (String::new(), None, None, 0u64, None);
        let mut pending = first_bytes;
        let mut tmp = vec![0u8; 16 * 1024];
        'read: loop {
            let data = if chunked {
                decoder
                    .feed(&pending)
                    .map_err(|e| SmokeError::Response(e.to_string()))?
            } else {
                std::mem::take(&mut pending)
            };
            pending.clear();
            let now = start.elapsed().as_secs_f64() * 1_000.0;
            for event in sse.feed(&String::from_utf8_lossy(&data)) {
                match event {
                    StreamEvent::Content { text: t } => {
                        first.get_or_insert(now);
                        last = Some(now);
                        deltas += 1;
                        text.push_str(&t);
                    }
                    StreamEvent::Usage { completion_tokens } => usage = Some(completion_tokens),
                    StreamEvent::Done => break 'read,
                    StreamEvent::Empty | StreamEvent::Invalid { .. } => {}
                }
            }
            let n = stream.read(&mut tmp).await?;
            if n == 0 {
                break;
            }
            pending.extend_from_slice(tmp.get(..n).unwrap_or_default());
        }
        let tokens = usage.unwrap_or(deltas);
        Ok(SmokeResult {
            model,
            text,
            raw: sse.into_raw(),
            completion_tokens: tokens,
            total_ms: start.elapsed().as_secs_f64() * 1_000.0,
            metrics: metrics(first, last, tokens),
        })
    };
    tokio::time::timeout(timeout, work)
        .await
        .map_err(|_| SmokeError::Timeout(timeout.as_secs()))?
}
