// Prüfhelfer für Farbdefinitionen (UI-004/AK1, AK2, UI-013/AK1): Kontraste aller Paare eines
// Schemas, gerechnet aus den Werten der Farbdefinition.
import { type Rgba, colors, contrast, over } from '../lib/css';

export type Block = Record<string, string>;
/** `over` nennt den deckenden Untergrund für halbdurchsichtige Flächen. */
export type Pair = { group: string; fg: string[]; bg: string[]; min: number; over?: string };

export const TEXT = 4.5;
export const GRAPHIC = 3;

function value(block: Block, name: string): Rgba[] {
  const v = block[name];
  if (v === undefined) throw new Error(`${name} fehlt in der Farbdefinition`);
  const c = colors(v);
  if (!c.length) throw new Error(`${name} ist kein Farbwert: ${v}`);
  return c;
}

/** schwächstes Paar einer Gruppe */
export function weakest(block: Block, pair: Pair): { ratio: number; what: string } {
  let best = { ratio: Infinity, what: '' };
  for (const f of pair.fg) {
    for (const b of pair.bg) {
      for (const fc of value(block, f)) {
        for (const raw of value(block, b)) {
          const base = pair.over ? value(block, pair.over)[0] : null;
          const bc = base ? over(raw, base) : raw;
          if (bc.a < 1) throw new Error(`${b} ist durchsichtig; Untergrund fehlt`);
          const fg = fc.a < 1 ? over(fc, bc) : fc;
          const r = contrast(fg, bc);
          if (r < best.ratio) best = { ratio: r, what: `${f} auf ${b}` };
        }
      }
    }
  }
  return best;
}

/** Paare unter ihrer Grenze, je mit Wert */
export function failures(block: Block, pairs: Pair[]): string[] {
  return pairs.flatMap((pair) => {
    const w = weakest(block, pair);
    return w.ratio < pair.min ? [`${pair.group}: ${w.what} ${w.ratio.toFixed(2)} < ${pair.min}`] : [];
  });
}

export const colorVars = (block: Block) =>
  Object.entries(block)
    .filter(([k, v]) => k.startsWith('--') && colors(v).length > 0)
    .map(([k]) => k);

/** Farbwerte, die weder in einem Paar stehen noch begründet ausgenommen sind */
export function unchecked(block: Block, pairs: Pair[], without: Record<string, string>): string[] {
  const checked = new Set(pairs.flatMap((p) => [...p.fg, ...p.bg, ...(p.over ? [p.over] : [])]));
  return colorVars(block).filter((k) => !checked.has(k) && !(k in without));
}
