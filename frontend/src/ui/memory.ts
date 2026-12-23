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
// Meldet die Engine den Beleg ihres KV-Caches (Radiance: `radiance:kv_cache_max_bytes`
// unter `/metrics`), wird der Rest in KV-Cache und „Puffer & Treiber“ zerlegt; der
// KV-Anteil ist dann die gemeldete Höchstbelegung des Caches, nicht die laufende.
// Ohne KV-Meldung bleibt es beim Kontext-Anteil bzw. „Sonstiges belegt“.

export type MemoryPartKind = 'model' | 'draft' | 'vision' | 'kv' | 'context' | 'other' | 'free';

export interface MemoryPart {
  kind: MemoryPartKind;
  label: string;
  bytes: number;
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
  /** Höchstbelegung des KV-Caches, von der Engine gemeldet (`server.kv_cache`); sonst nichts */
  kvBytes?: number | null;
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
  const { usedBytes, totalBytes, ready, contextAvailable, kvBytes, files, settings } = input;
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
    if (kvBytes && kvBytes > 0 && kvBytes <= rest) {
      parts.push({ kind: 'kv', label: 'KV-Cache', bytes: kvBytes });
      if (rest > kvBytes) parts.push({ kind: 'other', label: 'Puffer & Treiber', bytes: rest - kvBytes });
    } else if (contextAvailable) {
      parts.push({ kind: 'context', label: 'Kontext & Puffer', bytes: rest });
    } else {
      parts.push({ kind: 'other', label: 'Sonstiges belegt', bytes: rest });
    }
  }
  if (totalBytes > usedBytes) parts.push({ kind: 'free', label: 'Frei', bytes: totalBytes - usedBytes });
  return parts;
}
