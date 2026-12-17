// Abhilfe der Systemprüfung (START-008/AK9): `Befehle` in Backticks werden Code, Adressen
// werden Links; der Rest bleibt Text. Nichts davon wird als HTML gedeutet.
import type { CheckItem } from './types';

/** Ergebnis eines Prüfpunkts in Worten */
export const checkStatus: Record<CheckItem['status'], string> = { ok: 'in Ordnung', info: 'Hinweis', warning: 'Warnung', error: 'Mangel' };

export type Segment = { kind: 'text' | 'code' | 'link'; text: string };

const PATTERN = /`([^`]+)`|(https?:\/\/[^\s<>`]*[^\s<>`.,;:)])/g;

export function segments(text: string): Segment[] {
  const out: Segment[] = [];
  let last = 0;
  for (const m of text.matchAll(PATTERN)) {
    const at = m.index ?? 0;
    if (at > last) out.push({ kind: 'text', text: text.slice(last, at) });
    out.push(m[1] !== undefined ? { kind: 'code', text: m[1] } : { kind: 'link', text: m[2] });
    last = at + m[0].length;
  }
  if (last < text.length) out.push({ kind: 'text', text: text.slice(last) });
  return out;
}
