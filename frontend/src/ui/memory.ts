// Aufteilung des GPU-Speichers auf der Startseite (UI-013/AK7).
//
// Gemessen wird nur das Belegte insgesamt (Telemetrie, RES-003) und die
// Kontextlänge je Slot (Server-Ansicht oben). Die Anteile der Modelldateien
// kommen aus den Dateigrößen der geladenen Dateien (`server.inspect`); der
// Kontext-Anteil ist der Rest des gemessenen Belegten nach ihrem Abzug und
// enthält deshalb KV-Cache, Puffer und Treiber – er wird als solcher benannt,
// nicht als exakte KV-Cache-Größe ausgegeben. Passt die Summe der Dateien
// nicht ins Belegte (Teile des Modells auf der CPU), gibt es keine Aufteilung.
//
// Meldet die Engine keine effektive Kontextlänge (Radiance), darf der Rest
// trotzdem „Kontext & Puffer“ heißen, wenn das Preset eine Kontextgrenze
// trägt (`max-model-len`): Die Bytes bleiben gemessen, nur die Grundlage
// der Benennung ist dann das Preset – der Anteil trägt sie als `boundTokens`
// und die Ansicht nennt sie als solche, statt sie als gemessen auszugeben.

export type MemoryPartKind = 'model' | 'draft' | 'vision' | 'context' | 'other' | 'free';

export interface MemoryPart {
  kind: MemoryPartKind;
  label: string;
  bytes: number;
  /** Kontextgrenze aus dem Preset, nur am Kontext-Anteil ohne gemessene Länge */
  boundTokens?: number;
}

export interface MemoryFile {
  path: string;
  size_bytes: number | null;
}

export interface MemoryBreakdownInput {
  usedBytes: number | null;
  totalBytes: number | null;
  ready: boolean;
  contextAvailable: boolean;
  /** Kontextgrenze aus dem Preset (`max-model-len`); nur Benennungsgrundlage, nie gemessen */
  contextBoundTokens?: number | null;
  files: MemoryFile[];
  settings: { model_ref?: string | null; values: Record<string, unknown> } | null;
}

const MODEL_KEYS = ['--model', '-m'];
const DRAFT_KEYS = ['--model-draft', '--spec-draft-model', '-md'];
const VISION_KEYS = ['--mmproj', '-mm'];

function settingPath(settings: MemoryBreakdownInput['settings'], keys: string[]): string | null {
  if (!settings) return null;
  const values = settings.values ?? {};
  for (const key of keys) {
    const value = values[key];
    if (typeof value === 'string' && value.trim()) return value;
  }
  return null;
}

/** Schlüssel aller Teile einer geteilten Datei: `…-00002-of-00003.gguf` → Stamm ohne Nummer. */
function shardKey(path: string): string | null {
  const match = /^(.*)-000\d+-of-000\d+(\..*)$/.exec(path);
  return match ? `${match[1]}-of${match[2]}` : null;
}

function sizeOf(files: MemoryFile[], path: string | null): number {
  if (!path) return 0;
  const key = shardKey(path);
  let sum = 0;
  for (const f of files) {
    if (f.size_bytes === null) continue;
    const matches = key ? shardKey(f.path) === key : f.path === path;
    if (matches) sum += f.size_bytes;
  }
  return sum;
}

/** Zerlegt einen Schlüsselnamen wie `models[qwen].max-model-len` oder `memory.gpu-memory-mib`. */
function splitKey(key: string): { section: string; instance: string | null; leaf: string } | null {
  const match = /^([^\[.]+)(?:\[([^\]]+)\])?\.([^.]+)$/.exec(key);
  return match ? { section: match[1], instance: match[2] ?? null, leaf: match[3] } : null;
}

/** Tokenzahl aus Zahl oder Kurzform („128k“); 0 und Ungültiges liefern nichts. */
function parseBound(value: unknown): number | null {
  if (typeof value === 'number' && Number.isFinite(value) && value > 0) return Math.round(value);
  if (typeof value === 'string') {
    const match = /^(\d+(?:\.\d+)?)\s*([kmgKMG])?$/.exec(value.trim());
    if (!match) return null;
    const factor = { k: 1e3, K: 1024, m: 1e6, M: 1024 ** 2, g: 1e9, G: 1024 ** 3 }[match[2] ?? ''] ?? 1;
    const n = Math.round(parseFloat(match[1]) * factor);
    return n > 0 ? n : null;
  }
  return null;
}

/** Modelldateien aller benannten Orte: `model_ref`, CLI-Flag und Radiance-Instanz `models[<id>].model`. */
function modelSize(files: MemoryFile[], settings: MemoryBreakdownInput['settings']): number {
  const paths = new Set<string>();
  if (settings?.model_ref) paths.add(settings.model_ref);
  for (const key of MODEL_KEYS) {
    const path = settingPath(settings, [key]);
    if (path) paths.add(path);
  }
  for (const [key, value] of Object.entries(settings?.values ?? {})) {
    const parsed = splitKey(key);
    if (parsed?.section === 'models' && parsed.leaf === 'model' && typeof value === 'string' && value.trim()) {
      paths.add(value);
    }
  }
  const counted = new Set<string>();
  let sum = 0;
  for (const path of paths) {
    const key = shardKey(path) ?? path;
    if (counted.has(key)) continue;
    const size = sizeOf(files, path);
    if (size > 0) {
      counted.add(key);
      sum += size;
    }
  }
  return sum;
}

/**
 * Kontextgrenze des Presets (`max-model-len`), etwa Radiance `models[<id>].max-model-len`.
 * Vorrang hat die Instanz, deren Modelldatei geladen ist; sonst gilt eine einzige
 * Instanzgrenze, sonst eine einzige allgemeine Grenze (`defaults.` oder oberste Ebene).
 * `0` bedeutet bei Radiance den Trainingskontext und liefert keine Grenze.
 * Die Grenze ist eine Preset-Angabe, nie eine Messung.
 */
export function configuredContextBound(
  settings: MemoryBreakdownInput['settings'],
  files: MemoryFile[],
): number | null {
  if (!settings) return null;
  const instances = new Map<string, { model?: string; bound?: number }>();
  const entry = (instance: string | null) => {
    const key = instance ?? '';
    let e = instances.get(key);
    if (!e) instances.set(key, (e = {}));
    return e;
  };
  const generic: number[] = [];
  for (const [key, value] of Object.entries(settings.values ?? {})) {
    const parsed = splitKey(key);
    if (!parsed) {
      if (key.replace(/^--+/, '') === 'max-model-len') {
        const bound = parseBound(value);
        if (bound !== null) generic.push(bound);
      }
      continue;
    }
    if (parsed.section === 'models' && parsed.leaf === 'model' && typeof value === 'string' && value.trim()) {
      entry(parsed.instance).model = value;
    } else if (parsed.leaf === 'max-model-len') {
      const bound = parseBound(value);
      if (bound === null) continue;
      if (parsed.section === 'models') entry(parsed.instance).bound = bound;
      else if (parsed.section === 'defaults') generic.push(bound);
    }
  }
  const loaded = new Set(files.map((f) => shardKey(f.path) ?? f.path));
  const preferred = [...instances.values()]
    .filter(
      (e) =>
        e.bound !== undefined &&
        e.model !== undefined &&
        (loaded.has(shardKey(e.model) ?? e.model) || e.model === settings.model_ref),
    )
    .map((e) => e.bound as number);
  if (preferred.length) return Math.max(...preferred);
  const bounds = [...instances.values()].map((e) => e.bound).filter((b): b is number => b !== undefined);
  if (bounds.length === 1) return bounds[0];
  if (bounds.length === 0 && generic.length) {
    const distinct = [...new Set(generic)];
    if (distinct.length === 1) return distinct[0];
  }
  return null;
}

/** Erkennt Drafter/Vision am Dateinamen, wenn die Einstellung nicht im Lauf steht. */
function sizeByName(files: MemoryFile[], test: (base: string) => boolean): number {
  let sum = 0;
  for (const f of files) {
    if (f.size_bytes === null) continue;
    const base = f.path.split('/').pop()?.toLowerCase() ?? '';
    if (test(base)) sum += f.size_bytes;
  }
  return sum;
}

export function memoryBreakdown(input: MemoryBreakdownInput): MemoryPart[] | null {
  const { usedBytes, totalBytes, ready, contextAvailable, contextBoundTokens, files, settings } = input;
  if (!ready || usedBytes === null || totalBytes === null || totalBytes <= 0 || usedBytes < 0) return null;

  const model = modelSize(files, settings);
  const draft = sizeOf(files, settingPath(settings, DRAFT_KEYS)) || sizeByName(files, (b) => b.includes('draft'));
  const vision =
    sizeOf(files, settingPath(settings, VISION_KEYS)) || sizeByName(files, (b) => b.startsWith('mmproj'));
  const known = model + draft + vision;
  if (known <= 0 || known > usedBytes) return null;

  const parts: MemoryPart[] = [];
  if (model > 0) parts.push({ kind: 'model', label: 'Modell', bytes: model });
  if (draft > 0) parts.push({ kind: 'draft', label: 'Drafter', bytes: draft });
  if (vision > 0) parts.push({ kind: 'vision', label: 'Vision', bytes: vision });
  const rest = usedBytes - known;
  if (rest > 0) {
    if (contextAvailable) {
      parts.push({ kind: 'context', label: 'Kontext & Puffer', bytes: rest });
    } else if (contextBoundTokens && contextBoundTokens > 0) {
      parts.push({ kind: 'context', label: 'Kontext & Puffer', bytes: rest, boundTokens: contextBoundTokens });
    } else {
      parts.push({ kind: 'other', label: 'Sonstiges belegt', bytes: rest });
    }
  }
  if (totalBytes > usedBytes) parts.push({ kind: 'free', label: 'Frei', bytes: totalBytes - usedBytes });
  return parts;
}
