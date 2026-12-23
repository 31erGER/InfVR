// Anzeige der Parameter: Suche, Filter, gestufte Anzeige (FLAG-003, FLAG-013) und
// typgerechte Eingabe mit Prüfung (FLAG-002).
import type { GroupedParam, Grouping, ParamDef, ParamSchema, ValueType } from './types';

export interface FilterOptions {
  query: string;
  changedOnly: boolean;
  expert: boolean;
}

export interface VisibleParam extends GroupedParam {
  def: ParamDef;
}

export interface VisibleGroup {
  id: string;
  title: string;
  /** Wirkung der Gruppe in einem Satz; leer, wenn die Zuordnung keinen Hinweis nennt. */
  hint: string;
  params: VisibleParam[];
}

/** Schlüssel eines Parameters in den Werten eines Presets (Textform von ParamPath). */
export function pathKey(section: string, name: string, instance?: string): string {
  if (!section) return name;
  return instance ? `${section}[${instance}].${name}` : `${section}.${name}`;
}

function index(schema: ParamSchema): Map<string, ParamDef> {
  const map = new Map<string, ParamDef>();
  for (const s of schema.sections) for (const p of s.params) map.set(pathKey(s.key, p.name), p);
  return map;
}

const cache = new WeakMap<ParamSchema, { defs: Map<string, ParamDef>; haystack: Map<string, string> }>();

function prepared(schema: ParamSchema) {
  let entry = cache.get(schema);
  if (!entry) {
    const defs = index(schema);
    const haystack = new Map<string, string>();
    for (const [k, d] of defs) haystack.set(k, [d.name, ...d.aliases, d.help].join('\n').toLowerCase());
    entry = { defs, haystack };
    cache.set(schema, entry);
  }
  return entry;
}

export function differsFromDefault(def: ParamDef, value: unknown): boolean {
  return JSON.stringify(value) !== JSON.stringify(def.default ?? null);
}

/**
 * Sichtbare Parameter je Gruppe.
 * - Suche über Name, Alias und Beschreibung, findet auch ausgeblendete (FLAG-003/AK1, AK4)
 * - „nur geänderte" zeigt Werte, die vom Standard abweichen (FLAG-003/AK3)
 * - ohne Experten-Umschalter nur Basis-Parameter, gesetzte immer (FLAG-013)
 */
export function filterGroups(
  grouping: Grouping,
  schema: ParamSchema,
  values: Record<string, unknown>,
  opts: FilterOptions,
): VisibleGroup[] {
  const { defs, haystack } = prepared(schema);
  const repeated = new Set(repeatableSections(schema).map((s) => s.key));
  const query = opts.query.trim().toLowerCase();
  // Ohne Zuordnungsdatei gibt es keine Basis-Flags; dann ist alles sichtbar statt nichts.
  const staged = !opts.expert && grouping.groups.some((g) => g.params.some((p) => p.basic));
  const out: VisibleGroup[] = [];
  for (const g of grouping.groups) {
    const params: VisibleParam[] = [];
    for (const p of g.params) {
      const def = defs.get(p.key);
      if (!def) continue;
      // Parameter wiederholbarer Abschnitte stehen in ihren Exemplar-Blöcken.
      if (repeated.has(p.section)) continue;
      const set = Object.prototype.hasOwnProperty.call(values, p.key);
      if (query && !(haystack.get(p.key) ?? '').includes(query)) continue;
      if (opts.changedOnly && !(set && differsFromDefault(def, values[p.key]))) continue;
      if (!query && staged && !p.basic && !set) continue;
      params.push({ ...p, def });
    }
    if (params.length) out.push({ id: g.id, title: g.title, hint: g.hint, params });
  }
  return out;
}

/** Kennung der Gruppe für Einstellungen des ganzen Prozesses (E-049). */
export const SERVER_GROUP_ID = 'server';

/** Kennung der synthetischen Favoriten-Gruppe in der Navigation (E-051). */
export const FAVORITES_GROUP_ID = 'favorites';

/** Speicher-Schlüssel einer Favoriten-Markierung: Engine und voller Flag-Schlüssel. */
export function favoriteKey(engineId: string, key: string): string {
  return `${engineId}::${key}`;
}

/** Gespeicherte Favoriten parsen; beschädigter Speicher gilt als keine Markierungen. */
export function parseFavorites(raw: string | null): string[] {
  if (!raw) return [];
  try {
    const parsed: unknown = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    return parsed.filter((x): x is string => typeof x === 'string');
  } catch {
    return [];
  }
}

/** Markierung setzen oder entfernen; gibt eine neue Liste zurück. */
export function toggleFavoriteKey(stored: string[], engineId: string, key: string): string[] {
  const entry = favoriteKey(engineId, key);
  return stored.includes(entry) ? stored.filter((x) => x !== entry) : [...stored, entry];
}

/** Schlüssel aller Parameter der Server-Gruppe, in der Reihenfolge der Zuordnung. */
export function serverSettingKeys(grouping: Grouping): string[] {
  return grouping.groups.find((g) => g.id === SERVER_GROUP_ID)?.params.map((p) => p.key) ?? [];
}

/**
 * Server-Schlüssel, deren Wert im Entwurf vom laufenden Server abweicht.
 * Ein gesetzter gegen einen ungesetzten Wert zählt als Abweichung; Modell-Schlüssel
 * gehören nie dazu. Leere Liste: der Entwurf ändert nichts am Server des laufenden Prozesses.
 */
export function differingServerSettings(
  grouping: Grouping,
  running: Record<string, unknown>,
  draft: Record<string, unknown>,
): string[] {
  return serverSettingKeys(grouping).filter(
    (k) => JSON.stringify(running[k] ?? null) !== JSON.stringify(draft[k] ?? null),
  );
}

export type Widget = 'switch' | 'select' | 'number' | 'list' | 'json' | 'text';

export function widgetFor(t: ValueType): Widget {
  switch (t.kind) {
    case 'bool':
      return 'switch';
    case 'enum':
      return 'select';
    case 'integer':
    case 'float':
      return 'number';
    case 'string_list':
      return 'list';
    case 'json_object':
      return 'json';
    default:
      return 'text';
  }
}

// --- Flag-Karten (E-052): lesbarer Name, Ein-Satz-Zusammenfassung, Beispiele ---
// Alles wird nur aus dem ParamDef der Engine abgeleitet (Name, Werttyp, Standard,
// Hilftext); nichts wird erfunden. Empfehlungen gibt es ohne geprüfte Quelle nicht:
// `recommendation` ist daher immer null und die Karte nennt den Standard statt einer Empfehlung.

/** Lesbarer Name aus dem Flag-Token: `--max-model-len` wird zu „Max Model Len“. */
export function humanizeFlagName(name: string): string {
  const tokens = name.replace(/^-+/, '').split(/[-_]+/).filter(Boolean);
  if (!tokens.length) return name;
  return tokens.map((t) => t.charAt(0).toUpperCase() + t.slice(1)).join(' ');
}

const TYPE_SUMMARY: Record<ValueType['kind'], string> = {
  bool: 'Ein- oder Ausschalter.',
  enum: 'Auswahl aus festen Werten.',
  integer: 'Ganzzahl.',
  float: 'Dezimalzahl.',
  string: 'Textwert.',
  string_list: 'Liste von Textwerten.',
  json_object: 'JSON-Objekt.',
  any: 'Beliebiger Wert.',
};

/** Erster Satz des Hilftexts; ohne Hilftext eine typbezogene Angabe. */
export function flagSummary(def: ParamDef): string {
  const help = def.help.trim();
  if (!help) return `Die Engine beschreibt dieses Flag nicht. ${TYPE_SUMMARY[def.value_type.kind]}`;
  const match = help.match(/^[^.!?\n]*[.!?](?=\s|$)|^[^\n]*/);
  const first = (match?.[0] ?? help).trim();
  return first || help.split('\n')[0].trim();
}

/** Beispiele aus Werttyp und Standard – ausdrücklich keine Empfehlungen. */
export function flagExamples(def: ParamDef): string[] {
  const t = def.value_type;
  switch (t.kind) {
    case 'enum':
      return [...t.choices];
    case 'bool':
      return t.negation ? [`ein (${def.name})`, `aus (${t.negation})`] : ['ein', 'aus'];
    case 'integer':
    case 'float': {
      if (typeof def.default === 'number' && Number.isFinite(def.default)) {
        if (def.default === 0) return ['0'];
        return [...new Set([def.default, def.default * 2, def.default / 2].map((n) => String(n)))];
      }
      return t.kind === 'integer' ? ['1', '10'] : ['0.5', '1.0'];
    }
    case 'string':
      return ['ein Textwert'];
    case 'string_list':
      return ['ein Eintrag je Zeile'];
    case 'json_object':
      return ['{"schlüssel": "wert"}'];
    default:
      return ['Text oder JSON'];
  }
}

/** Werttyp auf Deutsch, z. B. „Auswahl aus 3 Werten“. */
export function flagTypeLabel(def: ParamDef): string {
  const t = def.value_type;
  switch (t.kind) {
    case 'bool':
      return 'Ein- oder Ausschalter';
    case 'enum':
      return t.choices.length === 1 ? 'Auswahl aus 1 Wert' : `Auswahl aus ${t.choices.length} Werten`;
    case 'integer':
      return 'Ganzzahl';
    case 'float':
      return 'Dezimalzahl';
    case 'string':
      return 'Text';
    case 'string_list':
      return 'Liste von Textwerten';
    case 'json_object':
      return 'JSON-Objekt';
    default:
      return 'Beliebiger Wert (Text oder JSON)';
  }
}

/** Wie der Wert eingegeben wird; ein leeres Feld lässt immer den Standard gelten. */
export function flagInputHint(def: ParamDef): string {
  const verb: Record<ValueType['kind'], string> = {
    bool: 'Ein oder aus wählen',
    enum: 'Einen der aufgeführten Werte wählen',
    integer: 'Eine Ganzzahl eingeben',
    float: 'Eine Dezimalzahl eingeben',
    string: 'Einen Text eingeben',
    string_list: 'Einen Eintrag je Zeile eingeben',
    json_object: 'Ein gültiges JSON-Objekt eingeben',
    any: 'Text oder JSON eingeben',
  };
  return `${verb[def.value_type.kind]}; ein leeres Feld lässt den Standard der Engine gelten.`;
}

/** Hilftext in Absätze zerlegt; der Wortlaut jedes Absatzes bleibt unverändert. */
export function flagHelpParagraphs(def: ParamDef): string[] {
  return def.help
    .trim()
    .split(/\n\s*\n/)
    .map((p) => p.trim())
    .filter(Boolean);
}

export interface FlagExampleNote {
  value: string;
  note: string;
}

/** Beispiele mit Hinweis, der sie nur dem Standard oder dem Werttyp zuordnet – nie eine Empfehlung. */
export function flagExampleNotes(def: ParamDef): FlagExampleNote[] {
  const t = def.value_type;
  const values = flagExamples(def);
  if (t.kind === 'enum') return values.map((value) => ({ value, note: 'gültiger Auswahlwert' }));
  if (t.kind === 'bool')
    return values.map((value, i) => ({ value, note: i === 0 ? 'schaltet das Flag ein' : 'schaltet das Flag aus' }));
  if (t.kind === 'integer' || t.kind === 'float') {
    if (typeof def.default === 'number' && Number.isFinite(def.default)) {
      const d = def.default;
      return values.map((value) => ({
        value,
        note: value === String(d) ? 'Standard der Engine' : value === String(d * 2) ? 'doppelt so groß wie der Standard' : 'halb so groß wie der Standard',
      }));
    }
    return values.map((value) => ({ value, note: 'Beispielwert' }));
  }
  const note: Record<string, string> = {
    string: 'Beispieltext',
    string_list: 'Format: ein Eintrag je Zeile',
    json_object: 'Beispiel-JSON',
    any: 'Text oder JSON',
  };
  return values.map((value) => ({ value, note: note[t.kind] ?? 'Beispiel' }));
}

export interface FlagInfo {
  name: string;
  summary: string;
  help: string;
  typeLabel: string;
  inputHint: string;
  helpParagraphs: string[];
  aliases: string[];
  deprecated: boolean;
  changed: boolean;
  standard: unknown;
  hasStandard: boolean;
  set: boolean;
  current: unknown;
  examples: string[];
  exampleNotes: FlagExampleNote[];
  recommendation: string | null;
}

/** Alles, was die Flag-Karte und ihr Popover zeigen: aus dem ParamDef abgeleitet. */
export function flagInfo(def: ParamDef, value: unknown): FlagInfo {
  return {
    name: humanizeFlagName(def.name),
    summary: flagSummary(def),
    help: def.help,
    typeLabel: flagTypeLabel(def),
    inputHint: flagInputHint(def),
    helpParagraphs: flagHelpParagraphs(def),
    aliases: [...def.aliases],
    deprecated: def.deprecated,
    changed: value !== undefined && differsFromDefault(def, value),
    standard: def.default ?? null,
    hasStandard: def.default !== null && def.default !== undefined,
    set: value !== undefined,
    current: value ?? null,
    examples: flagExamples(def),
    exampleNotes: flagExampleNotes(def),
    recommendation: null,
  };
}

export type Parsed = { ok: true; value: unknown } | { ok: false; error: string };

/** Prüft eine Eingabe gegen den Werttyp; Fehlerhaftes wird nicht übernommen (FLAG-002/AK2). */
export function parseInput(t: ValueType, input: string): Parsed {
  const s = input.trim();
  switch (t.kind) {
    case 'integer':
      return /^-?\d+$/.test(s) ? { ok: true, value: Number(s) } : { ok: false, error: 'Ganzzahl erwartet' };
    case 'float': {
      const n = Number(s);
      return s !== '' && Number.isFinite(n) ? { ok: true, value: n } : { ok: false, error: 'Zahl erwartet' };
    }
    case 'enum':
      return t.choices.includes(s) ? { ok: true, value: s } : { ok: false, error: `einer von ${t.choices.join(', ')}` };
    case 'json_object':
      try {
        const v = JSON.parse(s);
        // JSON-Objekt oder -Liste (vLLM 0.34 liest z. B. --allowed-origins als Liste)
        return v && typeof v === 'object' ? { ok: true, value: v } : { ok: false, error: 'JSON-Objekt oder -Liste erwartet' };
      } catch (e) {
        return { ok: false, error: `kein gültiges JSON: ${(e as Error).message}` };
      }
    case 'string_list': {
      const items = input.split('\n').map((x) => x.trim()).filter((x) => x);
      return items.length ? { ok: true, value: items } : { ok: false, error: 'mindestens ein Eintrag' };
    }
    case 'bool':
      return s === 'true' || s === 'false' ? { ok: true, value: s === 'true' } : { ok: false, error: 'Wahrheitswert erwartet' };
    case 'any': {
      // Werte in mehreren Formen (ENG-012/AK5): gültiges JSON gilt als JSON, alles andere als Text
      if (s === '' || s === 'null') return { ok: false, error: 'Wert erwartet' };
      try {
        return { ok: true, value: JSON.parse(s) };
      } catch {
        return { ok: true, value: input };
      }
    }
    default:
      return { ok: true, value: input };
  }
}

// --- Wiederholbare Abschnitte (ENG-013) ----------------------------------------------

export interface InstanceRef {
  section: string;
  instance: string;
}

export interface InstanceBlock extends InstanceRef {
  params: { key: string; def: ParamDef }[];
}

export interface FilteredInstanceParam {
  key: string;
  def: ParamDef;
  is_new: boolean;
}

export interface FilteredInstanceBlock extends InstanceRef {
  params: FilteredInstanceParam[];
}

export interface FilteredInstanceGroup {
  id: string;
  title: string;
  hint: string;
  params: FilteredInstanceParam[];
}

/** Abschnitte, von denen sich Exemplare hinzufügen lassen; leer, wenn das Schema keine hat. */
export function repeatableSections(schema: ParamSchema) {
  return schema.sections.filter((s) => s.repeatable);
}

/** Erlaubte Kennung eines Exemplars (Teil des Parameterpfads `abschnitt[kennung].name`). */
export function validInstanceId(id: string): boolean {
  return /^[A-Za-z0-9._-]+$/.test(id);
}

/** Exemplare aus den gesetzten Werten und den neu angelegten, je mit allen Parametern. */
export function instanceBlocks(schema: ParamSchema, values: Record<string, unknown>, added: InstanceRef[]): InstanceBlock[] {
  const blocks: InstanceBlock[] = [];
  for (const section of repeatableSections(schema)) {
    const ids = new Set<string>();
    const prefix = `${section.key}[`;
    for (const key of Object.keys(values)) {
      if (key.startsWith(prefix)) ids.add(key.slice(prefix.length, key.indexOf(']')));
    }
    for (const a of added) if (a.section === section.key) ids.add(a.instance);
    for (const instance of [...ids].sort()) {
      blocks.push({
        section: section.key,
        instance,
        params: section.params.map((def) => ({ key: pathKey(section.key, def.name, instance), def })),
      });
    }
  }
  return blocks;
}

/**
 * Filtert und ordnet Parameter wiederholbarer Abschnitte nach Suche, „nur geänderte“ und
 * Zuordnung (FLAG-003/AK1, AK3, FLAG-013, ENG-013).
 */
export function filterInstanceBlocks(
  schema: ParamSchema,
  grouping: Grouping,
  values: Record<string, unknown>,
  added: InstanceRef[],
  opts: FilterOptions,
): FilteredInstanceBlock[] {
  const { haystack } = prepared(schema);
  const meta = new Map<string, { basic: boolean; priority: number | null; is_new: boolean }>();
  for (const g of grouping.groups) {
    for (const p of g.params) {
      meta.set(p.key, { basic: p.basic, priority: p.priority, is_new: p.is_new });
    }
  }
  const query = opts.query.trim().toLowerCase();
  const out: FilteredInstanceBlock[] = [];
  for (const block of instanceBlocks(schema, values, added)) {
    const hasBasic = block.params.some((p) => meta.get(pathKey(block.section, p.def.name))?.basic);
    const staged = !opts.expert && hasBasic;
    const instanceMatches = query !== '' && block.instance.toLowerCase().includes(query);
    const indexed = block.params.map((p, idx) => {
      const schemaKey = pathKey(block.section, p.def.name);
      const m = meta.get(schemaKey);
      return { p, idx, schemaKey, m };
    });
    indexed.sort((a, b) => {
      const ab = a.m?.basic ? 0 : 1;
      const bb = b.m?.basic ? 0 : 1;
      if (ab !== bb) return ab - bb;
      const ap = a.m?.priority ?? Number.MAX_SAFE_INTEGER;
      const bp = b.m?.priority ?? Number.MAX_SAFE_INTEGER;
      if (ap !== bp) return ap - bp;
      return a.idx - b.idx;
    });
    const params: FilteredInstanceParam[] = [];
    for (const { p, schemaKey, m } of indexed) {
      const set = Object.prototype.hasOwnProperty.call(values, p.key);
      if (query && !instanceMatches && !(haystack.get(schemaKey) ?? '').includes(query)) continue;
      if (opts.changedOnly && !(set && differsFromDefault(p.def, values[p.key]))) continue;
      if (!query && staged && !m?.basic && !set) continue;
      params.push({ key: p.key, def: p.def, is_new: m?.is_new ?? false });
    }
    if ((query || opts.changedOnly) && params.length === 0) continue;
    out.push({ section: block.section, instance: block.instance, params });
  }
  return out;
}

/** Zahl der geänderten Parameter in allen Exemplaren eines wiederholbaren Abschnitts. */
export function sectionChangedCount(sectionKey: string, schema: ParamSchema, values: Record<string, unknown>): number {
  const { defs } = prepared(schema);
  const prefix = `${sectionKey}[`;
  let n = 0;
  for (const [key, val] of Object.entries(values)) {
    if (!key.startsWith(prefix)) continue;
    const dot = key.indexOf('].');
    if (dot < 0) continue;
    const name = key.slice(dot + 2);
    const def = defs.get(pathKey(sectionKey, name));
    if (def && differsFromDefault(def, val)) n++;
  }
  return n;
}

/** Werte ohne die des Exemplars. */
export function removeInstance(values: Record<string, unknown>, section: string, instance: string): Record<string, unknown> {
  const prefix = `${section}[${instance}].`;
  return Object.fromEntries(Object.entries(values).filter(([k]) => !k.startsWith(prefix)));
}

/** Gliedert die gefilterten Parameter eines Exemplars nach den Gruppen der Zuordnung. */
export function groupInstanceBlock(block: FilteredInstanceBlock, grouping: Grouping): FilteredInstanceGroup[] {
  const groupOf = new Map<string, { id: string; title: string; hint: string; order: number }>();
  grouping.groups.forEach((g, order) => {
    for (const p of g.params) {
      groupOf.set(p.key, { id: g.id, title: g.title, hint: g.hint, order });
    }
  });
  const buckets = new Map<string, { id: string; title: string; hint: string; order: number; params: FilteredInstanceParam[] }>();
  for (const p of block.params) {
    const schemaKey = pathKey(block.section, p.def.name);
    const info = groupOf.get(schemaKey) ?? { id: 'uncategorized', title: 'Nicht zugeordnet', hint: '', order: grouping.groups.length };
    let bucket = buckets.get(info.id);
    if (!bucket) {
      bucket = { ...info, params: [] };
      buckets.set(info.id, bucket);
    }
    bucket.params.push(p);
  }
  return [...buckets.values()]
    .sort((a, b) => a.order - b.order)
    .map(({ id, title, hint, params }) => ({ id, title, hint, params }));
}

/** Ein Eintrag der Gruppen-Navigation: eine Gruppe mit Zählwerten für die Anzeige. */
export interface NavEntry {
  id: string;
  title: string;
  hint: string;
  /** sichtbare Parameter (flache Gruppe plus alle Exemplare) */
  count: number;
  /** davon vom Standard abweichend */
  changed: number;
}

/** Abschnitt der Navigation: Favoriten, Prozess-Einstellungen oder Modelleinstellungen. */
export interface NavSection {
  id: 'favorites' | 'server' | 'model';
  title: string;
  entries: NavEntry[];
}

/**
 * Gruppen-Navigation (E-050): die Server-Gruppe steht in einem eigenen Abschnitt,
 * alle übrigen Gruppen (flache und Exemplar-Gruppen) im Modell-Abschnitt, in der
 * Reihenfolge der Zuordnung. Gruppen ohne sichtbare Parameter tauchen nicht auf.
 */
export function buildGroupNav(
  grouping: Grouping,
  flat: VisibleGroup[],
  blocks: FilteredInstanceBlock[],
  values: Record<string, unknown>,
  /** Markierte Flag-Schlüssel der aktuellen Engine; aus den bereits gefilterten Eingaben abgeleitet. */
  favorites: ReadonlySet<string> = new Set(),
): NavSection[] {
  const countChanged = (params: { key: string; def: ParamDef }[]) =>
    params.filter((p) => p.key in values && differsFromDefault(p.def, values[p.key])).length;
  const byId = new Map<string, NavEntry>();
  const order = new Map<string, number>();
  grouping.groups.forEach((g, i) => order.set(g.id, i));
  const add = (id: string, title: string, hint: string, params: { key: string; def: ParamDef }[]) => {
    if (!params.length) return;
    const entry = byId.get(id) ?? { id, title, hint, count: 0, changed: 0 };
    entry.count += params.length;
    entry.changed += countChanged(params);
    byId.set(id, entry);
  };
  for (const g of flat) add(g.id, g.title, g.hint, g.params);
  for (const b of blocks) {
    for (const sg of groupInstanceBlock(b, grouping)) add(sg.id, sg.title, sg.hint, sg.params);
  }
  const sorted = [...byId.values()].sort((a, b) => (order.get(a.id) ?? 0) - (order.get(b.id) ?? 0));
  const server = sorted.filter((e) => e.id === SERVER_GROUP_ID);
  const model = sorted.filter((e) => e.id !== SERVER_GROUP_ID);
  const sections: NavSection[] = [];
  // Favoriten (E-051): Duplikat der markierten, sichtbaren Flags als eigener Abschnitt ganz oben;
  // ohne sichtbare Markierung taucht der Abschnitt nicht auf.
  const favParams: { key: string; def: ParamDef }[] = [];
  for (const g of flat) for (const p of g.params) if (favorites.has(p.key)) favParams.push(p);
  for (const b of blocks) {
    for (const sg of groupInstanceBlock(b, grouping)) for (const p of sg.params) if (favorites.has(p.key)) favParams.push(p);
  }
  if (favParams.length) {
    sections.push({
      id: 'favorites',
      title: 'Favoriten',
      entries: [
        {
          id: FAVORITES_GROUP_ID,
          title: 'Favoriten',
          hint: 'Von dir markierte Flags – Duplikat der Gruppen unten.',
          count: favParams.length,
          changed: countChanged(favParams),
        },
      ],
    });
  }
  if (server.length) sections.push({ id: 'server', title: 'Server', entries: server });
  if (model.length) sections.push({ id: 'model', title: 'Modell', entries: model });
  return sections;
}
