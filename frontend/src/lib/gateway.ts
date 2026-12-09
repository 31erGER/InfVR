// Modell-Endpunkt (GW-012) und Standard-Preset (CMD-008): Texte und Entscheidungen der
// Oberfläche, ohne Darstellung.
import type { GatewayStatus, ServerPreset, Stage, SwitchResult } from './types';

const stageText: Record<Stage, string> = {
  draining: 'arbeitet laufende Anfragen ab',
  stopping: 'beendet den bisherigen Server',
  starting: 'lädt das Modell',
};

/** Zustand in einem Satzteil (GW-012/AK1). */
export function gatewayStateText(s: GatewayStatus): string {
  let text: string;
  switch (s.state.kind) {
    case 'off':
      text = s.enabled || s.error ? 'nicht verfügbar' : 'aus';
      break;
    case 'idle':
      text = 'bereit, kein Modell geladen';
      break;
    case 'ready':
      text = `bereit mit „${s.state.preset}“`;
      break;
    case 'switching':
      text = `wechselt zu „${s.state.to}“ – ${stageText[s.state.stage]}`;
      break;
  }
  return s.locked && s.state.kind !== 'off' ? `${text} · Wechsel gesperrt` : text;
}

/** Dauer eines Wechsels (GW-012/AK2). */
export function durationText(ms: number | null): string {
  if (ms == null) return '–';
  if (ms < 60_000) return `${(ms / 1000).toLocaleString('de-DE', { maximumFractionDigits: 1, minimumFractionDigits: 1 })} s`;
  const s = Math.round(ms / 1000);
  return `${Math.floor(s / 60)} min ${s % 60} s`;
}

/** Ergebnis eines Wechsels (GW-012/AK2). */
export function resultText(r: SwitchResult): string {
  switch (r.kind) {
    case 'running':
      return 'läuft';
    case 'ok':
      return 'erfolgreich';
    case 'failed':
      return `gescheitert: ${r.message}`;
  }
}

/** Aliase aus einer Eingabe, getrennt durch Komma oder Leerraum (GW-003/AK1). */
export function aliasesFromText(text: string): string[] {
  const out: string[] = [];
  for (const name of text.split(/[\s,]+/)) {
    if (name && !out.includes(name)) out.push(name);
  }
  return out;
}

export function aliasesText(aliases: string[] | undefined): string {
  return (aliases ?? []).join(', ');
}

export type CatalogStart =
  | { kind: 'start'; preset: ServerPreset }
  | { kind: 'choose'; presets: ServerPreset[] }
  | { kind: 'create' };

/** „Starten“ im Katalog: das Standard-Preset, sonst wird eines verlangt (CMD-008/AK3). */
export function catalogStart(presets: ServerPreset[]): CatalogStart {
  const standard = presets.find((p) => p.default_for_model);
  if (standard) return { kind: 'start', preset: standard };
  return presets.length ? { kind: 'choose', presets } : { kind: 'create' };
}

/** Rückfrage vor dem Löschen; beim Standard-Preset mit Hinweis (CMD-008/AK4). */
export function deleteWarning(p: ServerPreset): string {
  if (!p.default_for_model) return `Preset „${p.name}“ löschen?`;
  return `Preset „${p.name}“ löschen? Es ist das Standard-Preset seines Modells: Danach hat das Modell kein Standard-Preset mehr und ist über den Modell-Endpunkt nicht erreichbar, bis ein anderes Preset als Standard markiert ist.`;
}
