//! Effektive Kontextlänge des laufenden Servers (UI-008/AK6, GW-002/AK4): die Länge,
//! die die Engine nach dem Laden tatsächlich verwendet, gelesen am Endpunkt, den der
//! Adapter nennt. Nur auf Anfrage, nie selbsttätig – wie der Durchsatz.

use std::time::Duration;

use infvr_adapters::health::fetch_text;
use infvr_core::context::{
    EffectiveContext, from_values, parse_models_context, parse_slots_context,
};
use infvr_core::state::ServerState;
use uuid::Uuid;

use super::App;

/// Kennzahlen größer als das gelten als ungültige Antwort
const MAX_CONTEXT_BYTES: usize = 4 << 20;

/// Effektive Kontextlänge des laufenden Presets für `GET /v1/models` (GW-002/AK4):
/// die kleinste gemeldete Slot-Länge – konservativ, damit Clients wie Pi gegen
/// jeden Slot autokompaktieren können – und die daraus abgeleitete Ausgabelänge.
#[derive(Clone)]
pub(super) struct LiveContext {
    pub(super) preset_id: Uuid,
    pub(super) tokens: u64,
    pub(super) max_output_tokens: Option<u64>,
}

impl App {
    /// Befehl `server.context`.
    pub(super) async fn context(&self) -> EffectiveContext {
        let ServerState::Ready { endpoint_url, .. } = self.inner.supervisor.state() else {
            return EffectiveContext::unavailable("kein bereiter Server");
        };
        let engine = self
            .inner
            .last_preset
            .lock()
            .ok()
            .and_then(|p| p.as_ref().map(|p| p.engine_id));
        let Some(engine) = engine else {
            return EffectiveContext::unavailable("Engine des laufenden Servers unbekannt");
        };
        let preset = self.inner.last_preset.lock().ok().and_then(|p| p.clone());
        let ctx = self.fetch_context(&endpoint_url, engine).await;
        if let Some(preset) = preset {
            self.remember(&preset, &ctx);
        }
        ctx
    }

    /// Effektive Kontextlänge des laufenden Presets, wenn die Engine sie meldet.
    pub(super) async fn live_context(&self) -> Option<LiveContext> {
        let ServerState::Ready { endpoint_url, .. } = self.inner.supervisor.state() else {
            return None;
        };
        let preset = self.inner.last_preset.lock().ok()?.clone()?;
        let ctx = self.fetch_context(&endpoint_url, preset.engine_id).await;
        self.remember(&preset, &ctx);
        let tokens = ctx.available.then_some(ctx.min_tokens).flatten()?;
        Some(LiveContext {
            preset_id: preset.id,
            tokens,
            max_output_tokens: infvr_core::gateway::preset_max_output_tokens(
                &preset.settings,
                Some(tokens),
            ),
        })
    }

    /// Zuletzt gemeldete effektive Kontextlänge eines Presets (GW-002/AK4).
    pub(super) fn cached_context(&self, preset_id: Uuid) -> Option<LiveContext> {
        self.inner
            .effective_contexts
            .lock()
            .ok()
            .and_then(|c| c.get(&preset_id).cloned())
    }

    /// Merkt eine gemeldete effektive Länge für das Preset, falls sie verfügbar ist.
    fn remember(&self, preset: &infvr_core::preset::ServerPreset, ctx: &EffectiveContext) {
        let Some(tokens) = ctx.available.then_some(ctx.min_tokens).flatten() else {
            return;
        };
        if let Ok(mut cache) = self.inner.effective_contexts.lock() {
            cache.insert(
                preset.id,
                LiveContext {
                    preset_id: preset.id,
                    tokens,
                    max_output_tokens: infvr_core::gateway::preset_max_output_tokens(
                        &preset.settings,
                        Some(tokens),
                    ),
                },
            );
        }
    }

    /// Liest die gemeldeten Slot-Längen am Endpunkt des Adapters.
    async fn fetch_context(&self, endpoint_url: &str, engine: Uuid) -> EffectiveContext {
        let app = self.clone();
        let adapter = match super::blocking(move || app.install(engine)).await {
            Ok((_, adapter)) => adapter,
            Err(e) => return EffectiveContext::unavailable(e.message),
        };
        // Slot-Endpunkt vor Modell-Endpunkt: je Slot ist die kleinste Länge
        // die konservativste Angabe, je Modell die einzige verfügbare (Radiance).
        let Some((path, by_model)) = adapter
            .context_path()
            .map(|p| (p, false))
            .or_else(|| adapter.context_models_path().map(|p| (p, true)))
        else {
            return EffectiveContext::unavailable("Die Engine meldet keine effektive Kontextlänge");
        };
        let url = format!("{}{}", endpoint_url.trim_end_matches('/'), path);
        let text = match fetch_text(&url, Duration::from_secs(2), MAX_CONTEXT_BYTES).await {
            Ok(t) => t,
            Err(e) => {
                return EffectiveContext::unavailable(format!(
                    "Kontextlänge unter {url} nicht lesbar: {e}"
                ));
            }
        };
        let values = if by_model {
            parse_models_context(&text)
        } else {
            parse_slots_context(&text)
        };
        match values {
            Some(values) => from_values(values, path),
            None => {
                EffectiveContext::unavailable(format!("unter {url} keine Kontextlängen gemeldet"))
            }
        }
    }
}
