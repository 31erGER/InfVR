//! Durchsatz des laufenden Servers (UI-008/AK4): der Zähler, den der Adapter nennt, gelesen
//! am Server und als Rate je Sekunde. Nur auf Anfrage, nie selbsttätig.

use std::time::Duration;

use infvr_adapters::health::fetch_text;
use infvr_core::state::ServerState;
use infvr_core::throughput::{Meter, Throughput, counter_sum};

use super::App;

/// Kennzahlen größer als das gelten als ungültige Antwort
const MAX_METRICS_BYTES: usize = 4 << 20;

/// Messpunkte des laufenden Servers; eine andere Adresse beginnt neu.
#[derive(Default)]
pub(super) struct ThroughputState {
    endpoint: String,
    meter: Meter,
}

impl App {
    /// Befehl `server.throughput`.
    pub(super) async fn throughput(&self) -> Throughput {
        let ServerState::Ready { endpoint_url, .. } = self.inner.supervisor.state() else {
            return Throughput::unavailable("kein bereiter Server");
        };
        let preset = self
            .inner
            .last_preset
            .lock()
            .ok()
            .and_then(|p| p.as_ref().map(|p| p.engine_id));
        let Some(engine) = preset else {
            return Throughput::unavailable("Engine des laufenden Servers unbekannt");
        };
        let app = self.clone();
        let adapter = match super::blocking(move || app.install(engine)).await {
            Ok((_, adapter)) => adapter,
            Err(e) => return Throughput::unavailable(e.message),
        };
        let Some(metric) = adapter.throughput_metric() else {
            return Throughput::unavailable("Die Engine meldet keinen Durchsatz");
        };
        let url = format!("{}{}", endpoint_url.trim_end_matches('/'), metric.path);
        let failed = |note: String| Throughput {
            tokens_per_s: None,
            metric: Some(metric.counter.to_string()),
            note: Some(note),
            available: false,
        };
        let text = match fetch_text(&url, Duration::from_secs(2), MAX_METRICS_BYTES).await {
            Ok(t) => t,
            Err(e) => return failed(format!("Kennzahlen unter {url} nicht lesbar: {e}")),
        };
        let Some(total) = counter_sum(&text, metric.counter) else {
            return failed(format!("Zähler {} fehlt unter {url}", metric.counter));
        };
        let now = u64::try_from(self.inner.started.elapsed().as_millis()).unwrap_or(u64::MAX);
        let rate = {
            let Ok(mut s) = self.inner.throughput.lock() else {
                return failed("Messung nicht verfügbar".into());
            };
            if s.endpoint != endpoint_url {
                *s = ThroughputState {
                    endpoint: endpoint_url,
                    meter: Meter::default(),
                };
            }
            s.meter.sample(now, total)
        };
        Throughput {
            tokens_per_s: rate,
            metric: Some(metric.counter.to_string()),
            note: rate.is_none().then(|| "wird gemessen".to_string()),
            available: true,
        }
    }
}
