//! Höchstbelegung des KV-Caches des laufenden Servers (UI-013/AK7): die Kennzahlen,
//! die der Adapter nennt, gelesen am Server. Nur auf Anfrage, nie selbsttätig –
//! wie die effektive Kontextlänge.

use std::time::Duration;

use infvr_adapters::health::fetch_text;
use infvr_core::kv_cache::{KvCache, parse_kv_cache};
use infvr_core::state::ServerState;

use super::App;

/// Kennzahlen größer als das gelten als ungültige Antwort
const MAX_METRICS_BYTES: usize = 4 << 20;

impl App {
    /// Befehl `server.kv_cache`.
    pub(super) async fn kv_cache(&self) -> KvCache {
        let ServerState::Ready { endpoint_url, .. } = self.inner.supervisor.state() else {
            return KvCache::unavailable("kein bereiter Server");
        };
        let engine = self
            .inner
            .last_preset
            .lock()
            .ok()
            .and_then(|p| p.as_ref().map(|p| p.engine_id));
        let Some(engine) = engine else {
            return KvCache::unavailable("Engine des laufenden Servers unbekannt");
        };
        let app = self.clone();
        let adapter = match super::blocking(move || app.install(engine)).await {
            Ok((_, adapter)) => adapter,
            Err(e) => return KvCache::unavailable(e.message),
        };
        let Some(metric) = adapter.kv_cache_metric() else {
            return KvCache::unavailable("Die Engine meldet keine KV-Cache-Belegung");
        };
        let url = format!("{}{}", endpoint_url.trim_end_matches('/'), metric.path);
        let text = match fetch_text(&url, Duration::from_secs(2), MAX_METRICS_BYTES).await {
            Ok(t) => t,
            Err(e) => {
                return KvCache::unavailable(format!("Kennzahlen unter {url} nicht lesbar: {e}"));
            }
        };
        parse_kv_cache(&text, metric.bytes, metric.tokens, metric.path)
    }
}
