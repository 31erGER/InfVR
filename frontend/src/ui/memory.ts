// Aufteilung des GPU-Speichers auf der Startseite (UI-013/AK7).
//
// Gemessen wird nur das Belegte insgesamt (Telemetrie, RES-003) und die
// Kontextlänge je Slot (Server-Ansicht oben). Die Anteile der Modelldateien
// kommen aus den Dateigrößen der geladenen Dateien (`server.inspect`); der
// Kontext-Anteil ist der Rest des gemessenen Belegten nach ihrem Abzug und
// enthält deshalb KV-Cache, Puffer und Treiber – er wird als solcher benannt,
// nicht als exakte KV-Cache-Größe ausgegeben. Passt die Summe der Dateien
// nicht ins Belegte (Teile des Modells auf der CPU), gibt es keine Aufteilung.

export type MemoryPartKind = 'model' | 'draft' | 'vision' | 'context' | 'other' | 'free';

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
  const { usedBytes, totalBytes, ready, contextAvailable, files, settings } = input;
  if (!ready || usedBytes === null || totalBytes === null || totalBytes <= 0 || usedBytes < 0) return null;

  const model = sizeOf(files, settings?.model_ref ?? settingPath(settings, MODEL_KEYS));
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
    parts.push(
      contextAvailable
        ? { kind: 'context', label: 'Kontext & Puffer', bytes: rest }
        : { kind: 'other', label: 'Sonstiges belegt', bytes: rest },
    );
  }
  if (totalBytes > usedBytes) parts.push({ kind: 'free', label: 'Frei', bytes: totalBytes - usedBytes });
  return parts;
}
