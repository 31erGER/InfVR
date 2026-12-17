// Einrichtungsassistent (START-003, Spec v1.12 §4): vier Schritte von der Engine bis zur
// Antwort über den Modell-Endpunkt. Hier steht, was erledigt ist und was ein Schritt anbietet;
// die Darstellung liegt in views/Setup*.svelte.
import { usableFor } from './catalog';
import type {
  CatalogItem,
  EngineInstallation,
  Entry,
  EntryView,
  Runtime,
  ServerPreset,
  SetupGuide,
  SystemInfo,
  TemplateInfo,
} from './types';

export type StepId = 'engine' | 'model' | 'template' | 'connect';

export interface ModelChoice {
  /** Pfad oder Bezeichner, wie das Template ihn speichert */
  ref: string;
  /** Eintrag im Katalog; `null` bei freier Eingabe */
  entry: string | null;
  name: string;
}

/** laufende Installation im Schritt „Engine“ */
export interface Installing {
  kind: string;
  variant: string;
  runtime: Runtime;
  /** Kennung des Auftrags */
  job: string;
  /** Installationen vor dem Auftrag; was danach neu ist, wird gewählt */
  before: string[];
}

/** Was im Assistenten gewählt ist. Es überlebt den Wechsel des Reiters. */
export interface SetupChoice {
  engine: string | null;
  model: ModelChoice | null;
  preset: string | null;
  /** eine Testanfrage unter dem Modellnamen kam über den Endpunkt zurück */
  answered: boolean;
  installing: Installing | null;
  /** Eintrag der Empfehlungsliste, der für den Schritt „Modell“ geladen wird */
  loading: string | null;
}

/** Anfang: Gibt es genau eine Engine, ist sie gewählt (AK1). */
export function startChoice(engines: EngineInstallation[]): SetupChoice {
  return { engine: engines.length === 1 ? engines[0].id : null, model: null, preset: null, answered: false, installing: null, loading: null };
}

/** „Ändern“: zurück zu einem Schritt; was darauf aufbaut, ist wieder offen. */
export function backTo(choice: SetupChoice, step: StepId): SetupChoice {
  const c: SetupChoice = { ...choice, answered: false };
  if (step !== 'connect') c.preset = null;
  if (step === 'engine' || step === 'model') c.model = null;
  if (step === 'engine') c.engine = null;
  return c;
}

export interface SetupStep {
  id: StepId;
  title: string;
  done: boolean;
  /** Ergebnis in einer Zeile */
  result: string | null;
}

/** Die vier Schritte; erledigt ist, wessen Ergebnis vorliegt (AK1). */
export function setupSteps(choice: SetupChoice, engines: EngineInstallation[], presets: ServerPreset[]): SetupStep[] {
  const engine = engines.find((e) => e.id === choice.engine) ?? null;
  const model = engine ? choice.model : null;
  const preset = model ? (presets.find((p) => p.id === choice.preset) ?? null) : null;
  const step = (id: StepId, title: string, result: string | null): SetupStep => ({ id, title, done: result !== null, result });
  return [
    step('engine', 'Engine', engine && `${engine.name}${engine.detected_version ? ` ${engine.detected_version}` : ''}`),
    step('model', 'Modell', model && model.name),
    step('template', 'Template', preset && `${preset.name} · Modellname ${preset.aliases?.[0] ?? ''}`),
    step('connect', 'Verbinden', preset && choice.answered ? 'Antwort erhalten' : null),
  ];
}

/**
 * Zeigt die Startseite den Assistenten (AK3)? Von selbst nur, solange keine Engine da ist und
 * der Benutzer ihn nicht übersprungen hat; sonst, wenn er ihn aufruft.
 */
export function assistantShown(guide: SetupGuide, engines: number, open: boolean): boolean {
  return open || (guide === 'guide' && engines === 0);
}

/** Modelle des Katalogs, die diese Engine lesen kann, und die Zahl der übrigen. */
export function modelsFor(items: CatalogItem[], engineId: string | null): { usable: CatalogItem[]; others: number } {
  const usable = items.filter((i) => i.state === 'present' && usableFor(i, engineId)).sort((a, b) => a.name.localeCompare(b.name, 'de'));
  return { usable, others: items.length - usable.length };
}

/** Einträge der Empfehlungsliste, die sich für diese Engine laden lassen. */
export function loadableFor(entries: EntryView[], kind: string): EntryView[] {
  return entries.filter(
    (v) => v.entry.engine === kind && (v.entry.action === 'hf_download' || v.entry.action === 'git_clone') && v.state.kind !== 'installed',
  );
}

const fileName = (path: string) => path.replace(/\/+$/, '').split('/').pop() ?? path;

/**
 * Mitgelieferte Templates zu diesem Modell: über den Eintrag, aus dem es geladen wurde, sonst
 * über den Dateinamen. Templates für andere Modelle stehen hier nicht zur Wahl.
 */
export function templatesFor(
  templates: TemplateInfo[],
  entries: Pick<Entry, 'id' | 'file' | 'other_names'>[],
  kind: string,
  model: ModelChoice,
  item: CatalogItem | null,
): TemplateInfo[] {
  const name = fileName(model.ref);
  const matching = new Set(entries.filter((e) => e.id === item?.recommendation || [e.file ?? '', ...(e.other_names ?? [])].some((f) => f && fileName(f) === name)).map((e) => e.id));
  return templates.filter((t) => t.template.engine === kind && !!t.template.entry && matching.has(t.template.entry));
}

/** Vorschlag für den Modellnamen, in derselben Form, in der der Dienst ihn vergibt (GW-003/AK6). */
export function suggestName(model: string, taken: string[]): string {
  const base =
    fileName(model)
      .replace(/\.rad$/, '')
      .toLowerCase()
      .replace(/ä/g, 'ae')
      .replace(/ö/g, 'oe')
      .replace(/ü/g, 'ue')
      .replace(/ß/g, 'ss')
      .replace(/[^a-z0-9.]+/g, '-')
      .replace(/^[-.]+|[-.]+$/g, '') || 'modell';
  if (!taken.includes(base)) return base;
  for (let n = 2; ; n++) if (!taken.includes(`${base}-${n}`)) return `${base}-${n}`;
}

/**
 * Im Container (AK5): die eingehängten Modellordner und wie weitere eingehängt werden.
 * Außerhalb eines Containers `null`.
 */
export function mountHint(info: SystemInfo | null): { mounts: string; more: string } | null {
  if (!info?.container) return null;
  const mounts = info.model_mounts.length
    ? info.model_mounts.map((m) => (m.empty ? `${m.path} (leer)` : m.path)).join(', ')
    : `noch keiner unter ${info.model_root}`;
  return {
    mounts: `Im Container eingehängt: ${mounts}.`,
    more: `Weitere Ordner des Rechners kommen über die Compose-Datei dazu: INFVR_MODELLE in der Datei .env auf den Ordner setzen und den Container neu starten; er erscheint nur lesend unter ${info.model_root}.`,
  };
}
