//! Standard-Templates je Modell im Dienst (CMD-010; E-041): unveränderliche Presets aus
//! Vorlage, Installation und Modell, gebildet bei jeder Abfrage.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::PoisonError;

use infvr_adapters::engines::{self, EngineAdapter};
use infvr_core::catalog::{EntryState, usable_with};
use infvr_core::cmdline::ModelArg;
use infvr_core::engine::{AdapterProfile, Delivery, EngineInstallation};
use infvr_core::gateway::ModelNames;
use infvr_core::preset::ServerPreset;
use infvr_core::schema::ParamSchema;
use infvr_core::standard::{StandardPreset, give_names, matching, standard_id};
use infvr_core::template::{PresetTemplate, TemplateFacts, TemplateResult, instantiate};
use uuid::Uuid;

use super::{App, ErrorKind, RemoteError, err};
use crate::catalog::Item;

/// Nimmt die Engine ein Modell des Katalogs an? Paiton etwa nicht: Dort bringt das Image es mit.
pub(super) fn takes_model(profile: &AdapterProfile) -> bool {
    match &profile.delivery {
        Delivery::Cli { model, .. } => *model != ModelArg::None,
        Delivery::ConfigFile { .. } => matches!(
            profile.model_names,
            ModelNames::Instances { model: Some(_), .. }
        ),
    }
}

/// Preset aus einer Vorlage, noch ohne Modellnamen und nicht gespeichert (CMD-009).
pub(super) fn from_template(
    t: &PresetTemplate,
    facts: &TemplateFacts,
    inst: &EngineInstallation,
    profile: &AdapterProfile,
    schema: &ParamSchema,
    id: Uuid,
    name: String,
) -> (ServerPreset, TemplateResult) {
    let r = instantiate(t, facts, schema);
    let mut preset = ServerPreset::new(id, name, inst.id);
    preset.settings = r.settings.clone();
    if takes_model(profile) {
        preset.settings.model_ref = facts.model_path.clone();
    }
    preset.schema_version_snapshot = inst.detected_version.clone();
    preset.provisional = r.provisional.clone();
    preset.template = Some(t.id.clone());
    preset.guard = r.guard.clone();
    (preset, r)
}

impl App {
    /// Schema nach dem letzten Stand, ohne auf die Engine zu warten. Fehlt es, wird es einmal
    /// im Hintergrund ermittelt; danach meldet sich der Katalog (CMD-010/AK5).
    fn known_schema(
        &self,
        inst: &EngineInstallation,
        adapter: &dyn EngineAdapter,
    ) -> Option<ParamSchema> {
        if let Some(schema) = self.cache().known(inst) {
            return Some(schema);
        }
        let first = self
            .inner
            .schema_asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(inst.id);
        if first {
            let app = self.clone();
            let inst = inst.clone();
            let kind = adapter.profile().kind;
            // Scheitert der Faden, erscheinen die Standard-Presets nach dem ersten Öffnen
            // des Editors; der ermittelt das Schema ebenfalls.
            let _ = std::thread::Builder::new()
                .name("schema".into())
                .spawn(move || {
                    if let Some(adapter) = engines::by_kind(&kind)
                        && app.schema_of(&inst, adapter.as_ref()).is_ok()
                    {
                        app.inner.catalog.changed();
                    }
                });
        }
        None
    }

    /// Alle Standard-Presets, noch ohne Modellnamen am Endpunkt (CMD-010/AK1).
    fn standards_unnamed(&self) -> Vec<StandardPreset> {
        let templates: Vec<PresetTemplate> = self
            .templates()
            .templates
            .into_iter()
            .map(|t| t.template)
            .collect();
        let installations: Vec<EngineInstallation> = self
            .installations()
            .list()
            .unwrap_or_default()
            .into_iter()
            .filter(|i| templates.iter().any(|t| t.engine == i.kind))
            .collect();
        if installations.is_empty() {
            return Vec::new();
        }
        let catalog = &self.inner.catalog;
        if !catalog.scanned() {
            // AK5: auch ohne Oberfläche; danach werden die Namen neu gebildet
            catalog.start_scan(self.catalog_ctx(), false);
        }
        let items: Vec<Item> = catalog
            .items()
            .into_iter()
            .filter(|i| i.state == EntryState::Present)
            .collect();
        let entries = self.recommendation_list().0.entries;
        let loaded = self.loaded_models();
        let (display_on_gpu, display_detail) = self.display_fact(None);

        let mut out = Vec::new();
        for inst in &installations {
            let Some(adapter) = engines::by_kind(&inst.kind) else {
                continue;
            };
            let Some(schema) = self.known_schema(inst, adapter.as_ref()) else {
                continue;
            };
            let profile = adapter.profile();
            let mut add = |t: &PresetTemplate, model: Option<&Item>, title: String| {
                let path = model.map(|i| i.entry.location.text().to_string());
                let facts = TemplateFacts {
                    display_on_gpu,
                    display_detail: display_detail.clone(),
                    model_path: path.clone(),
                };
                let id = standard_id(&t.id, inst.id, model.map_or("", |i| i.key.as_str()));
                let (mut preset, r) =
                    from_template(t, &facts, inst, &profile, &schema, id, t.title.clone());
                preset.settings.model_entry = model.map(|i| i.entry.id);
                let mut notes = r.notes;
                notes.extend(r.decided_by.map(|d| format!("Fassung gewählt nach: {d}")));
                if !r.unset.is_empty() {
                    notes.push(format!(
                        "Nicht gesetzt, weil sich nicht ermitteln ließ, ob an der GPU ein Bildschirm hängt: {}",
                        r.unset.join(", ")
                    ));
                }
                out.push(StandardPreset {
                    model_name: t
                        .name_for(path.as_deref())
                        .map(|n| infvr_core::gateway::slug(&n))
                        .unwrap_or_default(),
                    model: title,
                    preset,
                    taken_by: None,
                    purpose: t.purpose.clone(),
                    checked: t.checked,
                    source: t.source.clone(),
                    notes,
                });
            };
            if takes_model(&profile) {
                let formats: Vec<String> =
                    adapter.model_formats().into_iter().map(|f| f.id).collect();
                for item in &items {
                    let own = item.facts.as_ref().map_or(&[][..], |f| &f.formats);
                    if !usable_with(own, &formats) {
                        continue;
                    }
                    let path = item.entry.location.text();
                    let of_model: BTreeSet<String> = entries
                        .iter()
                        .filter(|e| loaded.get(path) == Some(&e.id) || e.names_file(path))
                        .map(|e| e.id.clone())
                        .collect();
                    for t in matching(&templates, &inst.kind, &of_model) {
                        add(t, Some(item), item.entry.name());
                    }
                }
            } else {
                for t in templates.iter().filter(|t| t.engine == inst.kind) {
                    let entry = entries.iter().find(|e| t.entry.as_ref() == Some(&e.id));
                    let title = entry.map_or_else(|| inst.name.clone(), |e| e.title.clone());
                    add(t, None, title);
                }
            }
        }
        out
    }

    /// Standard-Presets mit ihren Modellnamen; die der eigenen Presets gehen vor (CMD-010/AK4).
    pub(super) fn standards(&self, own: &[ServerPreset]) -> Vec<StandardPreset> {
        let mut list = self.standards_unnamed();
        if list.is_empty() {
            return list;
        }
        let mut own = own.to_vec();
        self.name_presets(&mut own);
        let mut taken: BTreeMap<String, String> = BTreeMap::new();
        for p in &own {
            for n in self.preset_model_names(p).unwrap_or_default() {
                taken.entry(n.name).or_insert_with(|| p.name.clone());
            }
        }
        let s = self.settings();
        for fixed in [s.gateway_fixed_name, s.gateway_active_name] {
            if !fixed.is_empty() {
                taken.insert(fixed, "fester Modellname".into());
            }
        }
        give_names(&mut list, &taken);
        list
    }

    /// Eigenes oder Standard-Preset.
    pub(super) fn find_preset(&self, id: Uuid) -> Option<ServerPreset> {
        let own = self.presets().list().presets;
        if let Some(p) = own.iter().find(|p| p.id == id) {
            return Some(p.clone());
        }
        self.standards(&own)
            .into_iter()
            .map(|s| s.preset)
            .find(|p| p.id == id)
    }

    /// CMD-010/AK2: Unter der Kennung eines Standard-Presets wird nichts gespeichert oder
    /// gelöscht. Ihre Kennungen sind berechnet (Version 5), die eigener Presets zufällig.
    pub(super) fn refuse_standard(&self, id: Uuid, what: &str) -> Result<(), RemoteError> {
        if id.get_version_num() != 5 {
            return Ok(());
        }
        match self
            .standards_unnamed()
            .into_iter()
            .find(|s| s.preset.id == id)
        {
            None => Ok(()),
            Some(s) => Err(err(
                ErrorKind::NotAllowed,
                format!(
                    "„{}“ ist ein Standard-Template und lässt sich nicht {what}. Mit „Speichern unter …“ entsteht daraus ein eigenes.",
                    s.preset.name
                ),
            )),
        }
    }
}
