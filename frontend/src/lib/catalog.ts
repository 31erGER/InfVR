// Modellkatalog in der Oberfläche (MDL-008, MDL-010, MDL-011): Suche, Filter, Sortierung
// und die Reihenfolge der Modellauswahl. Reine Funktionen, testbar ohne Ansicht.
import type { CatalogItem, ModelLocation } from './types';

export type CatalogSort = 'name' | 'size' | 'modified' | 'used';

export interface CatalogFilter {
  query: string;
  /** Formatkennung, „unbekannt“ oder leer */
  format: string;
  /** Kennung einer Engine: nur damit verwendbare Einträge */
  engine: string;
  /** Bezeichnung der Quelle */
  source: string;
  /** present | missing | unreadable */
  state: string;
  /** nur Einträge mit mindestens einer passenden eingerichteten Engine (MDL-010/AK8) */
  usableOnly?: boolean;
  sort: CatalogSort;
}

export const emptyFilter: CatalogFilter = { query: '', format: '', engine: '', source: '', state: '', usableOnly: false, sort: 'name' };

export const UNKNOWN_FORMAT = 'unbekannt';

const FORMAT_TITLES: Record<string, string> = { 'hf-ordner': 'Hugging-Face-Ordner' };

/** Bezeichnung eines Formats; die Adapter liefern ihre Titel mit der Liste. */
export function formatTitle(id: string, known: { id: string; title: string }[] = []): string {
  return known.find((f) => f.id === id)?.title ?? FORMAT_TITLES[id] ?? id;
}

export function formatsOf(item: CatalogItem): string[] {
  const f = item.facts?.formats ?? [];
  return f.length ? f : [UNKNOWN_FORMAT];
}

export function locationText(location: ModelLocation): string {
  return location.kind === 'path' ? location.path : location.id;
}

function haystack(item: CatalogItem): string {
  return [item.name, locationText(item.entry.location), item.facts?.architecture ?? '', ...(item.entry.tags ?? [])]
    .join('\n')
    .toLowerCase();
}

export function hasUsableEngine(item: CatalogItem): boolean {
  return item.engines.some((e) => e.usable);
}

/** Suche über Name, Pfad, Architektur und Schlagworte; Filter; Sortierung (MDL-010/AK2, AK3, AK8). */
export function filterCatalog(items: CatalogItem[], f: CatalogFilter): CatalogItem[] {
  const q = f.query.trim().toLowerCase();
  const out = items.filter(
    (i) =>
      (!q || haystack(i).includes(q)) &&
      (!f.format || formatsOf(i).includes(f.format)) &&
      (!f.engine || i.engines.some((e) => e.engine_id === f.engine && e.usable)) &&
      (!f.usableOnly || hasUsableEngine(i)) &&
      (!f.source || i.source === f.source) &&
      (!f.state || i.state === f.state),
  );
  const desc = (a: string | number | null | undefined, b: string | number | null | undefined) =>
    a == null ? (b == null ? 0 : 1) : b == null ? -1 : a < b ? 1 : a > b ? -1 : 0;
  switch (f.sort) {
    case 'size':
      return out.sort((a, b) => desc(a.facts?.size_bytes, b.facts?.size_bytes));
    case 'modified':
      return out.sort((a, b) => desc(a.facts?.modified, b.facts?.modified));
    case 'used':
      return out.sort((a, b) => desc(a.last_used, b.last_used));
    default:
      return out.sort((a, b) => a.name.localeCompare(b.name, 'de'));
  }
}

/** Für die Engine verwendbar? Ohne Engine: unbekannt, also nein. */
export function usableFor(item: CatalogItem, engineId: string | null | undefined): boolean {
  return !!engineId && item.engines.some((e) => e.engine_id === engineId && e.usable);
}

/** Modellauswahl: verwendbare Einträge vorn, sonst nach Name (MDL-008/AK2). */
export function pickerOrder(items: CatalogItem[], engineId: string | null | undefined, query = ''): CatalogItem[] {
  const q = query.trim().toLowerCase();
  return items
    .filter((i) => !q || haystack(i).includes(q))
    .sort((a, b) => Number(usableFor(b, engineId)) - Number(usableFor(a, engineId)) || a.name.localeCompare(b.name, 'de'));
}
