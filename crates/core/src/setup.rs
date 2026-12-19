//! Wahl der Engine im Einrichtungsassistenten (START-003/AK6, AK7; Spec v1.12 §4).
//!
//! Aus den Rezepten und den Tatsachen des Rechners entsteht eine Liste: zuerst, was zur
//! erkannten GPU passt, genau eine Variante empfohlen und begründet, fehlende
//! Voraussetzungen mit Abhilfe an ihrer Variante. Was eine Variante braucht und welchen Rang
//! sie hat, steht im Rezept; hier steht keine Engine.

use serde::{Deserialize, Serialize};

use crate::container::Runtime;
use crate::prereq::{PrereqResult, Recipe};
use crate::recipe::{Purpose, Variant};
use crate::syscheck::{
    CheckItem, CheckStatus, RuntimeFact, gib, missing_item, runtime_item, vendor_name,
};
use crate::telemetry::{GpuSample, GpuVendor};

/// Ein Weg zu einer Engine: eine Variante eines Rezepts auf diesem Rechner.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct EngineOption {
    /// Art des Adapters
    pub kind: String,
    /// Bezeichnung der Engine
    pub engine: String,
    pub variant: String,
    pub title: String,
    pub description: String,
    /// woher geladen wird
    pub source: String,
    pub runtime: Runtime,
    /// passt zur erkannten GPU; ohne erkannte GPU bei allen wahr
    pub fits: bool,
    /// höchstens eine Variante der Liste
    pub recommended: bool,
    /// warum empfohlen bzw. warum nicht passend
    pub reason: String,
    /// was vor der Installation fehlt, mit Abhilfe wie in der Systemprüfung (AK7)
    pub needs: Vec<CheckItem>,
    /// ein Mangel verhindert die Installation
    pub blocked: bool,
}

/// Antwort auf `setup.engines`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct EngineOptions {
    /// erkannte GPUs als Text; leer heißt keine erkannt
    pub gpus: Vec<String>,
    pub options: Vec<EngineOption>,
}

/// Tatsachen des Rechners für die Wahl.
#[derive(Debug, Clone, PartialEq)]
pub struct HostForSetup {
    pub gpus: Vec<GpuSample>,
    /// der Dienst läuft selbst im Container und startet dort keine Engine-Container
    pub container: bool,
    /// die Container-Laufzeit, die ein Bezug verwendet
    pub runtime: RuntimeFact,
    /// Grund, warum kein Terminal geöffnet werden kann (START-008/AK5)
    pub fix_unavailable: Option<String>,
}

/// Ein Rezept mit den Ergebnissen aller seiner Voraussetzungen.
#[derive(Debug, Clone, PartialEq)]
pub struct RecipeForSetup {
    /// Art des Adapters
    pub kind: String,
    pub recipe: Recipe,
    pub results: Vec<PrereqResult>,
}

/// Name der Laufzeit für Menschen
fn runtime_name(program: &str) -> String {
    match program.rsplit('/').next().unwrap_or(program) {
        "docker" => "Docker".into(),
        "podman" => "Podman".into(),
        other => other.to_string(),
    }
}

/// Was der Container-Laufzeit fehlt, um eine Engine mit GPU zu starten (ENG-032/AK3, ENG-014/AK2).
pub fn runtime_need(host: &HostForSetup) -> Option<CheckItem> {
    if host.container {
        return Some(CheckItem {
            area: "Rechner".into(),
            title: runtime_name(&host.runtime.program),
            status: CheckStatus::Error,
            detail: "InfVR läuft selbst in einem Container und startet von dort keine weiteren"
                .into(),
            remedy: Some(
                "InfVR als eigenständiges Programm auf dem Rechner starten oder eine Variante ohne Docker wählen."
                    .into(),
            ),
            fix: None,
            view: None,
        });
    }
    let mut item = runtime_item(&host.runtime, true, host.fix_unavailable.as_deref());
    if item.status == CheckStatus::Ok {
        return None;
    }
    item.title = runtime_name(&host.runtime.program);
    item.status = CheckStatus::Error;
    Some(item)
}

fn needs(host: &HostForSetup, r: &RecipeForSetup, v: &Variant) -> Vec<CheckItem> {
    let mut out: Vec<CheckItem> = v
        .is_container()
        .then(|| runtime_need(host))
        .flatten()
        .into_iter()
        .collect();
    for p in r.recipe.prerequisites_for_variant(Purpose::Install, &v.id) {
        if let Some(result) = r.results.iter().find(|x| x.id == p.id && x.status.blocks()) {
            out.push(missing_item(
                &r.kind,
                result,
                host.fix_unavailable.as_deref(),
            ));
        }
    }
    out
}

/// Ordnet und begründet die Varianten aller Rezepte (START-003/AK6).
pub fn engine_options(host: &HostForSetup, recipes: &[RecipeForSetup]) -> EngineOptions {
    let mut vendors: Vec<GpuVendor> = Vec::new();
    for g in &host.gpus {
        if g.vendor != GpuVendor::Simulated && !vendors.contains(&g.vendor) {
            vendors.push(g.vendor);
        }
    }
    let found = vendors
        .iter()
        .map(|v| vendor_name(*v))
        .collect::<Vec<_>>()
        .join(" und ");
    let mut list: Vec<(u32, bool, EngineOption)> = Vec::new();
    for r in recipes {
        for v in &r.recipe.variants {
            let fits = vendors.is_empty() || v.gpu.is_none_or(|g| vendors.contains(&g));
            let needs = needs(host, r, v);
            let reason = match v.gpu {
                Some(g) if !fits => format!("Für {}-GPUs; erkannt ist {found}.", vendor_name(g)),
                _ => String::new(),
            };
            list.push((
                v.rank,
                v.gpu.is_some(),
                EngineOption {
                    kind: r.kind.clone(),
                    engine: r.recipe.title.clone(),
                    variant: v.id.clone(),
                    title: v.title.clone(),
                    description: v.description.clone(),
                    source: v.source.clone(),
                    runtime: v.runtime,
                    fits,
                    recommended: false,
                    reason,
                    blocked: needs.iter().any(|n| n.status == CheckStatus::Error),
                    needs,
                },
            ));
        }
    }
    // Ohne GPU gehen Varianten vor, die keine brauchen
    let no_gpu = vendors.is_empty();
    list.sort_by_key(|(rank, needs_gpu, o)| (!o.fits, no_gpu && *needs_gpu, *rank));

    // empfohlen: die erste passende ohne Hindernis, sonst die erste passende; ohne GPU zuerst
    // unter denen, die keine brauchen
    let first = |f: &dyn Fn(bool, &EngineOption) -> bool| {
        list.iter().position(|(_, needs_gpu, o)| f(*needs_gpu, o))
    };
    let pick = first(&|needs_gpu, o| no_gpu && !needs_gpu && !o.blocked)
        .or_else(|| first(&|needs_gpu, _| no_gpu && !needs_gpu))
        .or_else(|| first(&|_, o| o.fits && !o.blocked))
        .or_else(|| first(&|_, o| o.fits));
    let docker = runtime_name(&host.runtime.program);
    let skipped_container = pick.is_some_and(|at| {
        list.iter()
            .take(at)
            .any(|(_, _, o)| o.runtime == Runtime::Container && o.blocked)
    });
    if let Some((_, needs_gpu, o)) = pick.and_then(|at| list.get_mut(at)) {
        o.recommended = true;
        o.reason = if no_gpu {
            if *needs_gpu {
                "Es ist keine GPU erkannt.".into()
            } else {
                "Es ist keine GPU erkannt; diese Variante rechnet auf dem Prozessor.".into()
            }
        } else if !*needs_gpu {
            "Läuft ohne GPU; für die erkannte gibt es keine Variante.".into()
        } else if o.runtime == Runtime::Container {
            format!("Passt zur erkannten {found}-GPU und läuft in {docker}.")
        } else if skipped_container {
            format!("Passt zur erkannten {found}-GPU; {docker} ist gerade nicht nutzbar.")
        } else {
            format!("Passt zur erkannten {found}-GPU.")
        };
    }
    let options = if let Some(at) = pick {
        let mut options: Vec<EngineOption> = list.into_iter().map(|(_, _, o)| o).collect();
        if at > 0 && at < options.len() {
            let chosen = options.remove(at);
            options.insert(0, chosen);
        }
        options
    } else {
        list.into_iter().map(|(_, _, o)| o).collect()
    };
    EngineOptions {
        // simulierte GPUs des Entwicklungsmodus zählen auch oben nicht
        gpus: host
            .gpus
            .iter()
            .filter(|g| g.vendor != GpuVendor::Simulated)
            .map(|g| match g.vram_total_bytes {
                Some(b) => format!("{} · {}", g.name, gib(b)),
                None => g.name.clone(),
            })
            .collect(),
        options,
    }
}
