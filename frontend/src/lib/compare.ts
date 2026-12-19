// Vergleich zweier Templates (CMD-011): Grundlagen, Parameter (mit Abgleich einzelner
// wiederholbarer Abschnitte), Umgebungsvariablen (Geheimnisse nur als Verweis) und Freitext.
import { displayName } from './folders';
import type { ServerPreset } from './types';

export type DiffKind = 'changed' | 'only-left' | 'only-right' | 'same';

export interface CompareRow {
  key: string;
  label: string;
  groupTag?: string;
  left: string | null;
  right: string | null;
  kind: DiffKind;
  mono?: boolean;
}

export interface CompareSection {
  id: 'basics' | 'params' | 'extra';
  title: string;
  rows: CompareRow[];
  diffCount: number;
}

export interface CompareResult {
  sections: CompareSection[];
  diffCount: number;
  sameCount: number;
  totalCount: number;
}

export interface CompareContext {
  engineName?: (id: string) => string;
  modelLabel?: (preset: ServerPreset) => string;
}

const INSTANCE_RE = /^([^.[]+)\[([^\]]+)\]\.(.+)$/;
const SECTION_RE = /^([^.]+)\.(.+)$/;

interface ParsedKey {
  section: string;
  instance?: string;
  name: string;
}

function parseKey(key: string): ParsedKey {
  const inst = INSTANCE_RE.exec(key);
  if (inst) return { section: inst[1], instance: inst[2], name: inst[3] };
  const sec = SECTION_RE.exec(key);
  if (sec && !key.startsWith('-')) return { section: sec[1], name: sec[2] };
  return { section: '', name: key };
}

/** Kanonisches JSON für verlässlichen Wertvergleich unabhängig von Objekt-Schlüsselfolge. */
function stableJson(v: unknown): string {
  if (v === null || typeof v !== 'object') return JSON.stringify(v);
  if (Array.isArray(v)) return `[${v.map(stableJson).join(',')}]`;
  const entries = Object.entries(v as Record<string, unknown>).sort(([a], [b]) => a.localeCompare(b));
  return `{${entries.map(([k, val]) => `${JSON.stringify(k)}:${stableJson(val)}`).join(',')}}`;
}

export function formatCompareValue(v: unknown): string {
  if (v === undefined || v === null) return '';
  if (typeof v === 'string') return v;
  if (typeof v === 'number' || typeof v === 'boolean') return String(v);
  if (Array.isArray(v)) return v.every((x) => typeof x === 'string' || typeof x === 'number') ? v.join(', ') : JSON.stringify(v);
  return JSON.stringify(v);
}

function classify(left: string | null, right: string | null, equal = left === right): DiffKind {
  if (left === null && right === null) return 'same';
  if (left === null) return 'only-right';
  if (right === null) return 'only-left';
  return equal ? 'same' : 'changed';
}

function makeRow(key: string, label: string, left: string | null, right: string | null, opts: { groupTag?: string; mono?: boolean; equal?: boolean } = {}): CompareRow {
  const norm = (s: string | null) => (s === null || s === '' ? null : s);
  const l = norm(left);
  const r = norm(right);
  return {
    key,
    label,
    groupTag: opts.groupTag,
    left: l,
    right: r,
    kind: classify(l, r, opts.equal ?? l === r),
    mono: opts.mono,
  };
}

/**
 * Wählt einen sinnvollen Vergleichspartner (CMD-011/AK1): bevorzugt ein anderes Template
 * desselben Modells (gleicher Katalogeintrag oder gleicher Pfad), dann derselben Engine,
 * sonst das erste andere Template.
 */
export function pickComparePartner(current: ServerPreset, candidates: ServerPreset[]): ServerPreset | null {
  const others = candidates.filter((c) => c.id !== current.id);
  if (!others.length) return null;
  const entry = current.settings.model_entry;
  if (entry) {
    const byEntry = others.find((c) => c.settings.model_entry === entry);
    if (byEntry) return byEntry;
  }
  const ref = current.settings.model_ref;
  if (ref) {
    const byRef = others.find((c) => c.settings.model_ref === ref);
    if (byRef) return byRef;
  }
  return others.find((c) => c.engine_id === current.engine_id) ?? others[0];
}

function modelText(p: ServerPreset, ctx?: CompareContext): string | null {
  const custom = ctx?.modelLabel?.(p);
  if (custom) return custom;
  return p.settings.model_ref ? displayName(p.settings.model_ref) : null;
}

function guardText(p: ServerPreset): string | null {
  if (!p.guard) return null;
  return `${p.guard.id} (${p.guard.enabled ? 'aktiv' : 'aus'})`;
}

/** Vergleicht zwei Templates strukturiert in Grundlagen, Parameter sowie Umgebung & Freitext (CMD-011/AK2, AK3). */
export function comparePresets(left: ServerPreset, right: ServerPreset, ctx?: CompareContext): CompareResult {
  const engineOf = (p: ServerPreset) => (ctx?.engineName?.(p.engine_id) || p.engine_id) || null;

  // --- Wiederholbare Abschnitte analysieren (CMD-011/AK3) ---
  const leftInst = new Map<string, Set<string>>();
  const rightInst = new Map<string, Set<string>>();
  for (const k of Object.keys(left.settings.values ?? {})) {
    const p = parseKey(k);
    if (p.instance) {
      let s = leftInst.get(p.section);
      if (!s) leftInst.set(p.section, (s = new Set()));
      s.add(p.instance);
    }
  }
  for (const k of Object.keys(right.settings.values ?? {})) {
    const p = parseKey(k);
    if (p.instance) {
      let s = rightInst.get(p.section);
      if (!s) rightInst.set(p.section, (s = new Set()));
      s.add(p.instance);
    }
  }
  const sectionsSeen = new Set([...leftInst.keys(), ...rightInst.keys()]);
  const alignable = new Set<string>();
  for (const sec of sectionsSeen) {
    const lSize = leftInst.get(sec)?.size ?? 0;
    const rSize = rightInst.get(sec)?.size ?? 0;
    if (lSize <= 1 && rSize <= 1) alignable.add(sec);
  }

  // --- Grundlagen ---
  const basicsRows: CompareRow[] = [
    makeRow('basic:engine', 'Engine', engineOf(left), engineOf(right)),
    makeRow('basic:model', 'Modell', modelText(left, ctx), modelText(right, ctx)),
    makeRow('basic:aliases', 'Modellnamen', (left.aliases ?? []).join(', ') || null, (right.aliases ?? []).join(', ') || null, { mono: true }),
    makeRow('basic:default', 'Bevorzugt', left.default_for_model ? 'ja' : 'nein', right.default_for_model ? 'ja' : 'nein'),
    makeRow('basic:single', 'Einzelmodell', left.single_model ? 'ja' : 'nein', right.single_model ? 'ja' : 'nein'),
    makeRow('basic:guard', 'Leitplanke', guardText(left), guardText(right)),
  ];
  for (const sec of [...alignable].sort((a, b) => a.localeCompare(b))) {
    const lName = [...(leftInst.get(sec) ?? [])][0] ?? null;
    const rName = [...(rightInst.get(sec) ?? [])][0] ?? null;
    basicsRows.push(makeRow(`basic:section:${sec}`, `Abschnitt ${sec}`, lName, rName, { mono: true }));
  }

  // --- Parameter ---
  interface Entry {
    label: string;
    groupTag?: string;
    leftRaw?: unknown;
    hasLeft: boolean;
    rightRaw?: unknown;
    hasRight: boolean;
  }
  const paramMap = new Map<string, Entry>();
  const put = (rawKey: string, side: 'left' | 'right', val: unknown) => {
    const p = parseKey(rawKey);
    let canon: string;
    let groupTag: string | undefined;
    if (p.instance && alignable.has(p.section)) {
      canon = `${p.section}.${p.name}`;
      groupTag = p.section;
    } else if (p.instance) {
      canon = rawKey;
      groupTag = `${p.section}[${p.instance}]`;
    } else if (p.section) {
      canon = rawKey;
      groupTag = p.section;
    } else {
      canon = rawKey;
      groupTag = undefined;
    }
    let e = paramMap.get(canon);
    if (!e) {
      e = { label: p.name, groupTag, hasLeft: false, hasRight: false };
      paramMap.set(canon, e);
    }
    if (side === 'left') {
      e.hasLeft = true;
      e.leftRaw = val;
    } else {
      e.hasRight = true;
      e.rightRaw = val;
    }
  };
  for (const [k, v] of Object.entries(left.settings.values ?? {})) put(k, 'left', v);
  for (const [k, v] of Object.entries(right.settings.values ?? {})) put(k, 'right', v);

  const paramRows: CompareRow[] = [...paramMap.entries()]
    .sort(([, a], [, b]) => (a.groupTag ?? '').localeCompare(b.groupTag ?? '') || a.label.localeCompare(b.label))
    .map(([canon, e]) => {
      const l = e.hasLeft ? formatCompareValue(e.leftRaw) : null;
      const r = e.hasRight ? formatCompareValue(e.rightRaw) : null;
      const equal = e.hasLeft && e.hasRight && stableJson(e.leftRaw) === stableJson(e.rightRaw);
      return makeRow(`param:${canon}`, e.label, l, r, { groupTag: e.groupTag, mono: true, equal });
    });

  // --- Umgebung & Freitext ---
  const extraRows: CompareRow[] = [];
  const envKeys = new Set([
    ...Object.keys(left.settings.env ?? {}),
    ...Object.keys(right.settings.env ?? {}),
    ...Object.keys(left.settings.secret_env ?? {}),
    ...Object.keys(right.settings.secret_env ?? {}),
  ]);
  for (const k of [...envKeys].sort((a, b) => a.localeCompare(b))) {
    const envVal = (p: ServerPreset): string | null => {
      if (Object.prototype.hasOwnProperty.call(p.settings.secret_env ?? {}, k)) return `@geheim:${p.settings.secret_env[k]}`;
      if (Object.prototype.hasOwnProperty.call(p.settings.env ?? {}, k)) return p.settings.env[k];
      return null;
    };
    extraRows.push(makeRow(`env:${k}`, k, envVal(left), envVal(right), { groupTag: 'Umgebung', mono: true }));
  }
  const lRaw = (left.settings.raw_extra ?? []).join(' ') || null;
  const rRaw = (right.settings.raw_extra ?? []).join(' ') || null;
  if (lRaw !== null || rRaw !== null) {
    extraRows.push(makeRow('extra:raw', 'Freitext-Argumente', lRaw, rRaw, { mono: true }));
  }

  const buildSection = (id: CompareSection['id'], title: string, rows: CompareRow[]): CompareSection => ({
    id,
    title,
    rows,
    diffCount: rows.filter((r) => r.kind !== 'same').length,
  });

  const sections = [
    buildSection('basics', 'Grundlagen', basicsRows),
    buildSection('params', 'Parameter', paramRows),
    ...(extraRows.length ? [buildSection('extra', 'Umgebung & Freitext', extraRows)] : []),
  ];
  const allRows = sections.flatMap((s) => s.rows);
  const diffCount = allRows.filter((r) => r.kind !== 'same').length;
  return {
    sections,
    diffCount,
    sameCount: allRows.length - diffCount,
    totalCount: allRows.length,
  };
}

/** Filtert Vergleichszeilen nach Unterschieden und Suchtext (CMD-011/AK4). */
export function filterCompare(result: CompareResult, opts: { onlyDiffs: boolean; query: string }): CompareSection[] {
  const q = opts.query.trim().toLowerCase();
  const out: CompareSection[] = [];
  for (const s of result.sections) {
    const rows = s.rows.filter((r) => {
      if (opts.onlyDiffs && r.kind === 'same') return false;
      if (!q) return true;
      const hay = `${r.label} ${r.groupTag ?? ''} ${r.left ?? ''} ${r.right ?? ''}`.toLowerCase();
      return hay.includes(q);
    });
    if (rows.length) {
      out.push({ ...s, rows, diffCount: rows.filter((r) => r.kind !== 'same').length });
    }
  }
  return out;
}
