// Standard-Templates je Modell (CMD-010): gruppieren, Vorschläge für „Speichern unter …“.
import type { ServerPreset, StandardPreset } from './types';

export interface StandardGroup {
  model: string;
  /** voller Pfad oder Kennung des Modells */
  ref: string | null;
  standards: StandardPreset[];
}

/** Nach Modell gruppiert; gleichnamige Modelle an verschiedenen Orten bleiben getrennt. */
export function groupStandards(standards: StandardPreset[]): StandardGroup[] {
  const groups = new Map<string, StandardGroup>();
  for (const s of standards) {
    const ref = s.preset.settings.model_ref ?? null;
    const key = `${s.model}\n${s.preset.settings.model_entry ?? ref ?? ''}`;
    const g = groups.get(key);
    if (g) g.standards.push(s);
    else groups.set(key, { model: s.model, ref, standards: [s] });
  }
  return [...groups.values()].sort((a, b) => a.model.localeCompare(b.model, 'de'));
}

export interface SaveAs {
  name: string;
  /** leer: Der Dienst vergibt einen */
  modelName: string;
}

/**
 * Vorschlag für „Speichern unter …“. Aus einem Standard-Template behält die eigene Fassung
 * dessen Modellnamen, sofern ihn noch kein eigenes trägt: Clients fragen ihn weiter an und
 * bekommen die eigene (CMD-010/AK4). Ein zweites eigenes braucht einen anderen.
 */
export function suggestSaveAs(preset: ServerPreset, standard: StandardPreset | null, own: ServerPreset[]): SaveAs {
  const taken = new Set(own.map((p) => p.name));
  const base = `${preset.name} (${standard ? 'angepasst' : 'Kopie'})`;
  let name = base;
  for (let n = 2; taken.has(name); n++) name = `${base} ${n}`;
  return { name, modelName: standard && !standard.taken_by ? standard.model_name : '' };
}

/** Neues eigenes Template aus dem angezeigten Stand; das Original bleibt unberührt (CMD-004/AK2). */
export function savedAs(draft: ServerPreset, as: SaveAs, id: string): ServerPreset {
  const modelName = as.modelName.trim();
  return { ...draft, id, name: as.name.trim(), aliases: modelName ? [modelName] : [], default_for_model: false };
}
