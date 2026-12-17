//! Standard-Templates je Modell (CMD-010): unveränderliche Presets aus Vorlage, Installation
//! und Modell. Sie werden bei jeder Abfrage gebildet und nie gespeichert.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::preset::ServerPreset;
use crate::template::PresetTemplate;

/// Namensraum der Kennungen; fest, damit ein Standard-Preset nach einem Neustart dasselbe ist
/// (CMD-010/AK2).
const NAMESPACE: Uuid = Uuid::from_u128(0x0c1f_6a57_9d0e_4c53_8b1d_5f0a_41e0_0010);

/// Ein Standard-Preset mit den Angaben für die Oberfläche (CMD-010/AK6).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct StandardPreset {
    pub preset: ServerPreset,
    /// Name des Modells, nach dem gruppiert wird
    pub model: String,
    /// vorgesehener Modellname am Endpunkt; er gilt, wenn er auch in `preset.aliases` steht
    pub model_name: String,
    /// Preset, das diesen Modellnamen schon trägt (CMD-010/AK4)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub taken_by: Option<String>,
    /// wofür die Werte gedacht sind, in einem Satz
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub purpose: Option<String>,
    pub checked: bool,
    pub source: String,
    /// was den Ausschlag gab und was ungesetzt blieb
    pub notes: Vec<String>,
}

/// Feste Kennung je Vorlage, Installation und Ort des Modells.
pub fn standard_id(template: &str, installation: Uuid, model: &str) -> Uuid {
    Uuid::new_v5(
        &NAMESPACE,
        format!("{template}\n{installation}\n{model}").as_bytes(),
    )
}

/// Vorlagen zu einem Modell (CMD-010/AK1): die zu seinen Einträgen der Empfehlungsliste,
/// sonst die der Engine ohne Eintrag.
pub fn matching<'a>(
    templates: &'a [PresetTemplate],
    engine: &str,
    entries: &BTreeSet<String>,
) -> Vec<&'a PresetTemplate> {
    let of_engine = || templates.iter().filter(|t| t.engine == engine);
    let tuned: Vec<&PresetTemplate> = of_engine()
        .filter(|t| t.entry.as_ref().is_some_and(|e| entries.contains(e)))
        .collect();
    if tuned.is_empty() {
        of_engine().filter(|t| t.entry.is_none()).collect()
    } else {
        tuned
    }
}

/// Trägt die Modellnamen ein (CMD-010/AK4). `taken` sind die Namen der eigenen Presets und die
/// festen Namen, je mit ihrem Träger; unter den Standard-Presets gilt der erste.
pub fn give_names(list: &mut [StandardPreset], taken: &BTreeMap<String, String>) {
    let mut taken = taken.clone();
    for s in list {
        s.preset.aliases.clear();
        s.taken_by = None;
        if s.model_name.is_empty() {
            continue;
        }
        match taken.get(&s.model_name) {
            Some(by) => s.taken_by = Some(by.clone()),
            None => {
                taken.insert(s.model_name.clone(), s.preset.name.clone());
                s.preset.aliases = vec![s.model_name.clone()];
            }
        }
    }
}
