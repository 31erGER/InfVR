// Kleiner Leser für die Farbdefinition (app.css), nur für die Prüfungen der Gestaltung
// (UI-001/AK7, UI-002, UI-004). Er kennt Regeln, verschachtelte @-Blöcke und Deklarationen;
// mehr braucht die Farbdefinition nicht.

export interface CssRule {
  /** Selektor der Regel, Leerraum zusammengefasst */
  selector: string;
  /** umschließende @-Regeln, z. B. `@media (prefers-reduced-motion: reduce)` */
  at: string[];
  declarations: Record<string, string>;
}

function stripComments(css: string): string {
  return css.replace(/\/\*[\s\S]*?\*\//g, '');
}

/** Zerlegt CSS in Regeln; @font-face und ähnliche Blöcke ohne Selektor erscheinen mit ihrem @-Namen. */
export function parseCss(source: string): CssRule[] {
  const css = stripComments(source);
  const rules: CssRule[] = [];
  const walk = (text: string, at: string[]) => {
    let i = 0;
    while (i < text.length) {
      const open = text.indexOf('{', i);
      if (open < 0) break;
      const head = text.slice(i, open).trim();
      let depth = 1;
      let j = open + 1;
      while (j < text.length && depth > 0) {
        if (text[j] === '{') depth++;
        else if (text[j] === '}') depth--;
        j++;
      }
      const body = text.slice(open + 1, j - 1);
      if (/^@(media|supports|layer)/.test(head)) {
        walk(body, [...at, head.replace(/\s+/g, ' ')]);
      } else {
        const declarations: Record<string, string> = {};
        for (const part of body.split(/;(?![^(]*\))/)) {
          const colon = part.indexOf(':');
          if (colon < 0) continue;
          const name = part.slice(0, colon).trim();
          const value = part.slice(colon + 1).trim();
          if (name) declarations[name] = value.replace(/\s+/g, ' ');
        }
        rules.push({ selector: head.replace(/\s+/g, ' '), at, declarations });
      }
      i = j;
    }
  };
  walk(css, []);
  return rules;
}

/** Einzelne Selektoren einer Regel (an Kommas außerhalb von Klammern getrennt). */
export function selectors(rule: CssRule): string[] {
  return rule.selector
    .split(/,(?![^(]*\))/)
    .map((s) => s.trim())
    .filter(Boolean);
}

export type Rgba = { r: number; g: number; b: number; a: number };

/** Farben eines Werts: eine Farbe oder alle Stopps eines Verlaufs. */
export function colors(value: string): Rgba[] {
  const out: Rgba[] = [];
  for (const m of value.matchAll(/#([0-9a-fA-F]{8}|[0-9a-fA-F]{6}|[0-9a-fA-F]{3})\b|rgba?\(([^)]*)\)/g)) {
    if (m[1]) {
      let h = m[1];
      if (h.length === 3) h = [...h].map((c) => c + c).join('');
      const n = (k: number) => parseInt(h.slice(k, k + 2), 16);
      out.push({ r: n(0), g: n(2), b: n(4), a: h.length === 8 ? n(6) / 255 : 1 });
    } else if (m[2]) {
      const p = m[2].split(',').map((s) => parseFloat(s.trim()));
      out.push({ r: p[0], g: p[1], b: p[2], a: p.length > 3 ? p[3] : 1 });
    }
  }
  return out;
}

/** Farbe mit Deckkraft über einem deckenden Untergrund. */
export function over(top: Rgba, base: Rgba): Rgba {
  const mix = (t: number, b: number) => t * top.a + b * (1 - top.a);
  return { r: mix(top.r, base.r), g: mix(top.g, base.g), b: mix(top.b, base.b), a: 1 };
}

function luminance(c: Rgba): number {
  const f = (v: number) => {
    const s = v / 255;
    return s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * f(c.r) + 0.7152 * f(c.g) + 0.0722 * f(c.b);
}

/** Kontrastverhältnis nach WCAG 2.x. */
export function contrast(a: Rgba, b: Rgba): number {
  const la = luminance(a);
  const lb = luminance(b);
  return (Math.max(la, lb) + 0.05) / (Math.min(la, lb) + 0.05);
}
