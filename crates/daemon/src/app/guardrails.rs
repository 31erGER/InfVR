//! Leitplanken im Dienst (GW-018 bis GW-020, Spec v1.9 §3): Regelsätze lesen, speichern,
//! zurücksetzen; der Regelsatz des gestarteten Presets wird vor dem Start geprüft und gilt für
//! dessen Laufzeit.

use std::sync::Arc;

use infvr_adapters::guardrail_store::{GuardrailDoc, GuardrailStore, Origin};
use infvr_core::guardrail::RuleSet;
use infvr_core::preset::ServerPreset;
use serde::Deserialize;
use serde_json::Value;
use uuid::Uuid;

use super::{App, RemoteError, bad, blocking, err, params, to_value};
use crate::protocol::{ErrorKind, GuardDoc, GuardInfo, GuardOrigin};

/// Regelsatz des laufenden Presets.
#[derive(Clone)]
pub(super) struct ActiveGuard {
    pub preset: Uuid,
    pub preset_name: String,
    pub set: Arc<RuleSet>,
}

fn info(doc: &GuardrailDoc) -> GuardInfo {
    let (title, checked, source, rules, stream, error) = match &doc.parsed {
        Ok(set) => (
            set.title.clone(),
            set.checked,
            set.source.clone(),
            u32::try_from(set.rules.len()).unwrap_or(u32::MAX),
            set.stream.is_some(),
            None,
        ),
        Err(e) => (
            doc.id.clone(),
            false,
            String::new(),
            0,
            false,
            Some(e.clone()),
        ),
    };
    GuardInfo {
        id: doc.id.clone(),
        title,
        origin: match doc.origin {
            Origin::Bundled => GuardOrigin::Bundled,
            Origin::Own => GuardOrigin::Own,
            Origin::OwnOverride => GuardOrigin::OwnOverride,
        },
        checked,
        source,
        location: doc.location.clone(),
        error,
        rules,
        stream,
    }
}

fn doc_value(doc: &GuardrailDoc) -> GuardDoc {
    GuardDoc {
        info: info(doc),
        text: doc.text.clone(),
    }
}

impl App {
    pub(super) fn guardrails(&self) -> GuardrailStore {
        GuardrailStore::new(self.inner.dirs.data.join("leitplanken"))
    }

    /// Lädt den angewandten Regelsatz eines Presets; `Ok(None)` ohne.
    async fn load_guard(&self, preset: &ServerPreset) -> Result<Option<ActiveGuard>, String> {
        let Some(g) = preset.guard.as_ref().filter(|g| g.enabled) else {
            return Ok(None);
        };
        let store = self.guardrails();
        let id = g.id.clone();
        let set = blocking(move || Ok(store.load(&id)))
            .await
            .map_err(|e| e.message)??;
        Ok(Some(ActiveGuard {
            preset: preset.id,
            preset_name: preset.name.clone(),
            set: Arc::new(set),
        }))
    }

    fn set_active_guard(&self, active: Option<ActiveGuard>) {
        if let Ok(mut a) = self.inner.active_guard.lock() {
            *a = active;
        }
    }

    /// Prüft den Regelsatz eines Presets vor dem Start und merkt ihn für dessen Laufzeit
    /// (GW-018/AK6).
    pub(super) async fn prepare_guard(&self, preset: &ServerPreset) -> Result<(), RemoteError> {
        match self.load_guard(preset).await {
            Ok(active) => {
                self.set_active_guard(active);
                Ok(())
            }
            Err(e) => {
                self.set_active_guard(None);
                let message = format!(
                    "Prüfung vor dem Start: {e}. „{}“ startet nicht; den Regelsatz korrigieren oder am Template abschalten.",
                    preset.name
                );
                self.supervisor().announce(message.clone());
                Err(err(ErrorKind::NotAllowed, message))
            }
        }
    }

    /// Nach dem Speichern eines Presets: Läuft es, gilt sein Regelsatz sofort, auch das
    /// Abschalten (GW-018/AK7).
    pub(super) async fn preset_saved_guard(&self, preset: &ServerPreset) {
        let running = self.supervisor().snapshot().run.and_then(|r| r.preset_id);
        if running.as_deref() != Some(preset.id.to_string().as_str()) {
            return;
        }
        match self.load_guard(preset).await {
            Ok(active) => self.set_active_guard(active),
            Err(e) => {
                self.set_active_guard(None);
                self.supervisor()
                    .announce(format!("Leitplanken für „{}“ ausgesetzt: {e}", preset.name));
            }
        }
    }

    /// Regelsatz, der für Anfragen an dieses Preset gilt.
    pub(super) fn active_guard(&self, preset: Uuid) -> Option<ActiveGuard> {
        self.inner
            .active_guard
            .lock()
            .ok()
            .and_then(|a| a.clone())
            .filter(|a| a.preset == preset)
    }

    /// Übernimmt eine geänderte Fassung für das laufende Preset, wenn sie gültig ist.
    fn refresh_active_guard(&self, id: &str) {
        let Ok(mut active) = self.inner.active_guard.lock() else {
            return;
        };
        if let Some(a) = active.as_mut()
            && a.set.id == id
            && let Ok(set) = self.guardrails().load(id)
        {
            a.set = Arc::new(set);
        }
    }

    /// Befehle `guards.*` (Spec v1.9 §3.5, E-017).
    pub(super) async fn guards_command(
        &self,
        method: &str,
        p: Value,
    ) -> Result<Value, RemoteError> {
        #[derive(Deserialize)]
        struct Id {
            id: String,
        }
        #[derive(Deserialize)]
        struct Save {
            id: String,
            text: String,
        }
        let store = self.guardrails();
        match method {
            "guards.list" => {
                blocking(move || {
                    let list: Vec<GuardInfo> = store
                        .ids()
                        .iter()
                        .filter_map(|id| store.get(id))
                        .map(|d| info(&d))
                        .collect();
                    to_value(list)
                })
                .await
            }
            "guards.get" => {
                let Id { id } = params(p)?;
                blocking(move || match store.get(&id) {
                    Some(doc) => to_value(doc_value(&doc)),
                    None => Err(bad(format!("Regelsatz „{id}“ gibt es nicht"))),
                })
                .await
            }
            "guards.save" => {
                let Save { id, text } = params(p)?;
                let key = id.clone();
                let doc = blocking(move || store.save(&id, &text).map_err(bad)).await?;
                self.refresh_active_guard(&key);
                to_value(doc_value(&doc))
            }
            "guards.reset" => {
                let Id { id } = params(p)?;
                let key = id.clone();
                let doc = blocking(move || store.reset(&id).map_err(bad)).await?;
                self.refresh_active_guard(&key);
                to_value(doc.as_ref().map(doc_value))
            }
            "guards.events" => to_value(self.gw_control_events()),
            other => Err(bad(format!("unbekannte Methode {other:?}"))),
        }
    }
}
