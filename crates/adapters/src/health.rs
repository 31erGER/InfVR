//! Bereitschaftsprüfung per HTTP (PROC-003/AK2).
//!
//! Bewusst minimal: ein GET auf den Bereitschafts-Endpunkt der Engine über die
//! Loopback-Verbindung, ausgewertet wird nur der Statuscode. Keine Verbindungen nach außen.

use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

#[derive(Debug, thiserror::Error)]
pub enum HealthError {
    #[error("Adresse {0:?} wird nicht unterstützt (nur http://host:port/pfad)")]
    BadUrl(String),
    #[error("keine Verbindung: {0}")]
    Connect(String),
    #[error("Zeitüberschreitung")]
    Timeout,
    #[error("ungültige Antwort")]
    BadResponse,
    #[error("Antwort mit Status {0}")]
    Status(u16),
}

/// Zerlegt `http://host:port/pfad` in Host, Port und Pfad.
pub fn split_url(url: &str) -> Result<(String, u16, String), HealthError> {
    let bad = || HealthError::BadUrl(url.to_string());
    let rest = url.strip_prefix("http://").ok_or_else(bad)?;
    let (authority, path) = match rest.find('/') {
        Some(i) => rest.split_at(i),
        None => (rest, "/"),
    };
    let (host, port) = authority.rsplit_once(':').ok_or_else(bad)?;
    let host = host.trim_start_matches('[').trim_end_matches(']');
    let port = port.parse::<u16>().map_err(|_| bad())?;
    if host.is_empty() {
        return Err(bad());
    }
    Ok((host.to_string(), port, path.to_string()))
}

/// Fragt den Endpunkt ab und liefert den HTTP-Statuscode.
pub async fn probe(url: &str, timeout: Duration) -> Result<u16, HealthError> {
    let (host, port, path) = split_url(url)?;
    let work = async {
        let mut stream = TcpStream::connect((host.as_str(), port))
            .await
            .map_err(|e| HealthError::Connect(e.to_string()))?;
        let request =
            format!("GET {path} HTTP/1.1\r\nHost: {host}:{port}\r\nConnection: close\r\n\r\n");
        stream
            .write_all(request.as_bytes())
            .await
            .map_err(|e| HealthError::Connect(e.to_string()))?;
        let mut head = Vec::with_capacity(64);
        let mut buf = [0u8; 256];
        while !head.contains(&b'\n') && head.len() < 4096 {
            let n = stream
                .read(&mut buf)
                .await
                .map_err(|e| HealthError::Connect(e.to_string()))?;
            if n == 0 {
                break;
            }
            head.extend_from_slice(buf.get(..n).unwrap_or_default());
        }
        let line = String::from_utf8_lossy(&head);
        line.split_whitespace()
            .nth(1)
            .and_then(|code| code.parse::<u16>().ok())
            .ok_or(HealthError::BadResponse)
    };
    tokio::time::timeout(timeout, work)
        .await
        .map_err(|_| HealthError::Timeout)?
}

/// Liest den Text einer Antwort, etwa die Kennzahlen unter `/metrics` (UI-008/AK4).
/// HTTP/1.0, damit der Server ohne Stückelung antwortet; höchstens `max` Bytes.
pub async fn fetch_text(url: &str, timeout: Duration, max: usize) -> Result<String, HealthError> {
    let (host, port, path) = split_url(url)?;
    let work = async {
        let mut stream = TcpStream::connect((host.as_str(), port))
            .await
            .map_err(|e| HealthError::Connect(e.to_string()))?;
        let request = format!("GET {path} HTTP/1.0\r\nHost: {host}:{port}\r\n\r\n");
        stream
            .write_all(request.as_bytes())
            .await
            .map_err(|e| HealthError::Connect(e.to_string()))?;
        let mut data = Vec::new();
        let mut buf = [0u8; 8192];
        loop {
            let n = stream
                .read(&mut buf)
                .await
                .map_err(|e| HealthError::Connect(e.to_string()))?;
            if n == 0 {
                break;
            }
            data.extend_from_slice(buf.get(..n).unwrap_or_default());
            if data.len() > max {
                return Err(HealthError::BadResponse);
            }
        }
        let text = String::from_utf8_lossy(&data);
        let (head, body) = text
            .split_once("\r\n\r\n")
            .ok_or(HealthError::BadResponse)?;
        let code = head
            .split_whitespace()
            .nth(1)
            .and_then(|c| c.parse::<u16>().ok())
            .ok_or(HealthError::BadResponse)?;
        if code != 200 {
            return Err(HealthError::Status(code));
        }
        Ok(body.to_string())
    };
    tokio::time::timeout(timeout, work)
        .await
        .map_err(|_| HealthError::Timeout)?
}
