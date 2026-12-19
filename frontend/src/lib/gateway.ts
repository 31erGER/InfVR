// Modell-Endpunkt (GW-012) und Standard-Preset (CMD-008): Texte und Entscheidungen der
// Oberfläche, ohne Darstellung.
import type { CatalogItem, EngineInstallation, GatewayStatus, RunInfo, ServerPreset, ServerState, Stage, SwitchResult } from './types';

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

/** Name, unter dem Anfragen dieses Template meinen: der erste eingetragene (GW-003/AK1). */
export function modelName(p: ServerPreset): string {
  return p.aliases?.[0] ?? '';
}

export type Tone = 'ok' | 'warn' | 'error' | 'idle';

/** Was mit einem Template gerade ist (UI-009/AK2, AK6). */
export function templateState(
  p: ServerPreset,
  s: { gateway: GatewayStatus | null; state: ServerState; run: RunInfo | null; engines: EngineInstallation[] },
): { text: string; tone: Tone } {
  if (!s.engines.some((e) => e.id === p.engine_id)) return { text: 'nicht startbar', tone: 'error' };
  const g = s.gateway;
  if (g?.state.kind === 'switching' && g.state.to === p.name) {
    return { text: `wird geladen – ${stageText[g.state.stage]}`, tone: 'warn' };
  }
  if (s.run?.preset_id === p.id) {
    switch (s.state.state) {
      case 'ready':
        return { text: 'läuft', tone: 'ok' };
      case 'crashed':
        return { text: 'abgestürzt', tone: 'error' };
      case 'idle':
        break;
      case 'stopping':
        return { text: 'wird beendet', tone: 'warn' };
      default:
        return { text: 'wird geladen', tone: 'warn' };
    }
  }
  if (!g?.address) return { text: 'aus', tone: 'idle' };
  return g.locked ? { text: 'gesperrt, solange ein Modell gehalten wird', tone: 'idle' } : { text: 'startet bei Anfrage', tone: 'idle' };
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

/** „Starten“ im Katalog: das bevorzugte Template oder das einzige, sonst wird eines verlangt
 *  (CMD-008/AK3). Ohne eigenes gelten die Standard-Templates des Modells (CMD-010/AK4). */
export function catalogStart(presets: ServerPreset[], standards: ServerPreset[] = []): CatalogStart {
  const all = presets.length ? presets : standards;
  const chosen = all.find((p) => p.default_for_model) ?? (all.length === 1 ? all[0] : null);
  if (chosen) return { kind: 'start', preset: chosen };
  return all.length ? { kind: 'choose', presets: all } : { kind: 'create' };
}

/** Rückfrage vor dem Löschen mit den Folgen (CMD-008/AK4). */
export function deleteWarning(p: ServerPreset): string {
  const name = modelName(p);
  const gone = name ? ` Anfragen nach „${name}“ erreichen danach kein Modell mehr.` : '';
  const standard = p.default_for_model ? ' Es ist das bevorzugte Template seines Modells.' : '';
  return `Template „${p.name}“ löschen?${standard}${gone}`;
}

function leafKey(key: string): string {
  const dot = key.lastIndexOf('.');
  const raw = dot >= 0 ? key.slice(dot + 1) : key;
  return raw.replace(/^--+/, '');
}

function formatTokens(n: number): string {
  if (n >= 1000) {
    const k = Math.round(n / 1000);
    return `${k}k Kontext`;
  }
  return `${n} Kontext`;
}

function parseTokenCount(v: unknown): number | null {
  if (typeof v === 'number' && Number.isFinite(v) && v > 0) return Math.round(v);
  if (typeof v === 'string') {
    const s = v.trim();
    const m = /^(\d+(?:\.\d+)?)\s*([kmgKMG])?$/.exec(s);
    if (m) {
      const base = Number(m[1]);
      const unit = m[2];
      const factor = unit === 'k' ? 1e3 : unit === 'K' ? 1024 : unit === 'm' ? 1e6 : unit === 'M' ? 1024 ** 2 : unit === 'g' ? 1e9 : unit === 'G' ? 1024 ** 3 : 1;
      if (base > 0) return Math.round(base * factor);
    }
  }
  return null;
}

/** Bekannte Kontextlänge eines Presets: aus `max-model-len`/`ctx-size` oder dem Katalog. */
export function contextLengthOf(p: ServerPreset, catalog: CatalogItem[] = []): number | null {
  for (const [k, v] of Object.entries(p.settings.values ?? {})) {
    const leaf = leafKey(k);
    if (leaf !== 'max-model-len' && leaf !== 'ctx-size') continue;
    const n = parseTokenCount(v);
    if (n !== null) return n;
  }
  const entryId = p.settings.model_entry;
  if (entryId) {
    const ctx = catalog.find((i) => i.entry.id === entryId)?.facts?.max_context;
    if (typeof ctx === 'number' && ctx > 0) return ctx;
  }
  return null;
}

const MAX_OUTPUT_KEYS = ['max-tokens-cap', 'default-max-tokens', 'n-predict', 'predict', 'max-output-tokens', 'max-completion-tokens'];
const DERIVED_MAX_OUTPUT_CAP = 32768;

/** Maximale Ausgabelänge eines Presets: explizit gesetzt oder konservativ aus der Kontextlänge abgeleitet. */
export function maxOutputTokensOf(p: ServerPreset, catalog: CatalogItem[] = []): number | null {
  const entries = Object.entries(p.settings.values ?? {});
  for (const wanted of MAX_OUTPUT_KEYS) {
    for (const [k, v] of entries) {
      if (leafKey(k) !== wanted) continue;
      const n = parseTokenCount(v);
      if (n !== null) return n;
    }
  }
  const ctx = contextLengthOf(p, catalog);
  if (ctx !== null && ctx > 0) return Math.max(1, Math.min(Math.floor(ctx / 2), DERIVED_MAX_OUTPUT_CAP));
  return null;
}

/**
 * Kurze Übersicht der wichtigsten gesetzten Parameter eines Templates (bis zu 3 Einträge),
 * unabhängig vom Schema-Format der Engine (CLI-Flags oder YAML-Abschnitte).
 */
export function paramSummary(p: ServerPreset): string[] {
  const byLeaf = new Map<string, unknown>();
  for (const [k, v] of Object.entries(p.settings.values ?? {})) {
    const leaf = leafKey(k);
    if (!byLeaf.has(leaf)) byLeaf.set(leaf, v);
  }
  const out: string[] = [];
  const ctx = byLeaf.get('max-model-len') ?? byLeaf.get('ctx-size');
  if (typeof ctx === 'number' && ctx > 0) out.push(formatTokens(ctx));
  const kv = byLeaf.get('kv-cache-dtype') ?? byLeaf.get('kv') ?? byLeaf.get('cache-type-k');
  if (typeof kv === 'string' && kv) out.push(`KV ${kv}`);
  const seqs = byLeaf.get('max-num-seqs') ?? byLeaf.get('parallel');
  if (typeof seqs === 'number' && seqs > 0) out.push(seqs === 1 ? '1 Sitzung' : `${seqs} parallel`);
  const ngram = byLeaf.get('ngram-placement');
  if (typeof ngram === 'string' && ngram) out.push(`N-Gramm ${ngram}`);
  const weights = byLeaf.get('weights');
  if (typeof weights === 'string' && weights) out.push(weights);
  const gpuLayers = byLeaf.get('n-gpu-layers');
  if (gpuLayers !== undefined && gpuLayers !== '') out.push(`GPU ${String(gpuLayers)}`);
  return out.slice(0, 3);
}
