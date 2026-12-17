// Farbdefinition beider Schemata (Spec v1.7 §3): Kontraste nachgerechnet bei jedem Lauf
// (UI-004/AK1, AK2) und `color-scheme` je Schema (UI-001/AK7).
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';
import { type Rgba, colors, contrast, over, parseCss } from './css';

const css = readFileSync(resolve(__dirname, '../app.css'), 'utf8');
const rules = parseCss(css);

function themeBlock(theme: 'light' | 'dark') {
  const rule = rules.find((r) => r.at.length === 0 && r.selector.split(',').some((s) => s.trim() === `:root[data-theme='${theme}']`));
  if (!rule) throw new Error(`kein Block für ${theme}`);
  return rule.declarations;
}

const themes = { light: themeBlock('light'), dark: themeBlock('dark') };

/** Gruppen aus Spec §3.4. `over` nennt den deckenden Untergrund für halbdurchsichtige Flächen. */
type Pair = { group: string; fg: string[]; bg: string[]; min: number; over?: string };

const TEXT = 4.5;
const GRAPHIC = 3;
const PAIRS: Pair[] = [
  { group: '--text auf Grund, Kachel, Ausgabe, Schaltfläche', fg: ['--text'], bg: ['--bg', '--surface', '--surface-2', '--control-bg', '--field-bg'], min: TEXT },
  { group: '--muted auf Grund, Kachel, Ausgabe, Schaltfläche, gewähltem Eintrag', fg: ['--muted'], bg: ['--bg', '--surface', '--surface-2', '--control-bg', '--selected-bg', '--field-bg'], min: TEXT },
  { group: '--blue-text auf Grund, Kachel, Schaltfläche', fg: ['--blue-text'], bg: ['--bg', '--surface', '--control-bg'], min: TEXT },
  { group: 'Farbiger Text in einer Ausgabe (Befehlsvorschau)', fg: ['--blue-text', '--green-text', '--amber-text'], bg: ['--surface-2'], min: TEXT },
  { group: '--selected-text auf gewähltem Eintrag', fg: ['--selected-text'], bg: ['--selected-bg'], min: TEXT },
  { group: 'Zustandstexte auf Kachel und Grund', fg: ['--green-text', '--amber-text', '--red-text'], bg: ['--surface', '--bg'], min: TEXT },
  { group: 'Text auf Hauptaktion', fg: ['--on-primary'], bg: ['--primary-bg'], min: TEXT },
  { group: 'Text auf zerstörender Aktion', fg: ['--on-danger'], bg: ['--danger-bg'], min: TEXT },
  { group: 'Text auf --amber (Zähler am Reiter)', fg: ['--on-amber'], bg: ['--amber'], min: TEXT },
  {
    group: 'Text im Terminal',
    fg: ['--well-text', '--term-ok', '--term-warn', '--term-red', '--term-blue', '--term-magenta', '--term-cyan', '--term-dim'],
    bg: ['--well'],
    min: TEXT,
  },
  {
    group: 'Fundstelle im Terminal',
    fg: ['--well-text', '--term-ok', '--term-warn', '--term-red', '--term-blue', '--term-magenta', '--term-cyan', '--term-dim'],
    bg: ['--term-hit'],
    over: '--well',
    min: TEXT,
  },
  { group: 'Rand des Eingabefelds gegen Kachel und Feld', fg: ['--field-border'], bg: ['--surface', '--field-bg'], min: GRAPHIC },
  { group: 'Füllung gegen Spur bei Balken und Ring', fg: ['--blue', '--amber', '--green', '--red'], bg: ['--meter-track'], min: GRAPHIC },
  { group: 'Knopf gegen Spur, aus', fg: ['--knob-bg'], bg: ['--track-off'], min: GRAPHIC },
  { group: 'Knopf gegen Spur, an', fg: ['--knob-bg'], bg: ['--track-on'], min: GRAPHIC },
  { group: 'Statuspunkt gegen Kachel und Grund', fg: ['--green', '--amber', '--red', '--blue'], bg: ['--surface', '--bg'], min: GRAPHIC },
  { group: 'Statuspunkt „läuft“ gegen Eintrag der Template-Leiste', fg: ['--green'], bg: ['--control-bg', '--selected-bg'], min: GRAPHIC },
  { group: 'Symbol auf getönter Fläche', fg: ['--blue-text'], bg: ['--blue-tint'], min: GRAPHIC },
  { group: 'Fokusrahmen gegen Grund, Kachel, Schaltfläche', fg: ['--focus'], bg: ['--bg', '--surface', '--control-bg'], min: GRAPHIC },
];

/**
 * Werte ohne eigene Kontrastforderung, je mit Grund. Ein neuer Farbwert, der weder hier
 * noch in einem Paar steht, lässt den Test scheitern (Spec §3.4).
 */
const WITHOUT_PAIR: Record<string, string> = {
  '--line': 'Haarlinie; Kacheln trennen sich zusätzlich durch Fläche und Abstand',
  '--control-border': 'Schaltflächen erkennt man an Beschriftung und Schatten (Spec §3.4)',
  '--control-shadow': 'Schatten',
  '--primary-border': 'Rand einer gefüllten Fläche',
  '--primary-shadow': 'Schatten',
  '--danger-border': 'Rand einer gefüllten Fläche',
  '--danger-shadow': 'Schatten',
  '--field-shadow': 'Schatten; der Rand trägt den Kontrast',
  '--track-off-border': 'Rand der Spur; Knopf gegen Spur ist geprüft',
  '--track-on-border': 'Rand der Spur; Knopf gegen Spur ist geprüft',
  '--track-shadow': 'Schatten',
  '--knob-border': 'Rand des Knopfs',
  '--knob-shadow': 'Schatten',
  '--selected-border': 'Rand; der Text des Eintrags ist geprüft',
  '--selected-shadow': 'Schatten',
  '--float-bg': 'schwebende Fläche; ihr Inhalt steht auf Bedienelementen und ist dort geprüft',
  '--float-border': 'Lichtkante',
  '--float-shadow': 'Schatten',
  '--ok-halo': 'Hof um den geprüften Statuspunkt',
  '--scrim': 'abgedunkelter Grund hinter Dialogen',
};

function value(theme: 'light' | 'dark', name: string): Rgba[] {
  const v = themes[theme][name];
  if (v === undefined) throw new Error(`${theme}: ${name} fehlt in der Farbdefinition`);
  const c = colors(v);
  if (!c.length) throw new Error(`${theme}: ${name} ist kein Farbwert: ${v}`);
  return c;
}

/** schwächstes Paar einer Gruppe */
function weakest(theme: 'light' | 'dark', pair: Pair): { ratio: number; what: string } {
  let best = { ratio: Infinity, what: '' };
  for (const f of pair.fg) {
    for (const b of pair.bg) {
      for (const fc of value(theme, f)) {
        for (const raw of value(theme, b)) {
          const base = pair.over ? value(theme, pair.over)[0] : null;
          const bc = base ? over(raw, base) : raw;
          if (bc.a < 1) throw new Error(`${theme}: ${b} ist durchsichtig; Untergrund fehlt`);
          const fg = fc.a < 1 ? over(fc, bc) : fc;
          const r = contrast(fg, bc);
          if (r < best.ratio) best = { ratio: r, what: `${f} auf ${b}` };
        }
      }
    }
  }
  return best;
}

const colorVars = (theme: 'light' | 'dark') =>
  Object.entries(themes[theme])
    .filter(([k, v]) => k.startsWith('--') && colors(v).length > 0)
    .map(([k]) => k);

describe('Farbdefinition', () => {
  it('UI-001/AK7: je Schema ein Block mit color-scheme, damit Auswahllisten und Bildlaufleisten folgen', () => {
    expect(themes.light['color-scheme']).toBe('light');
    expect(themes.dark['color-scheme']).toBe('dark');
    // Ohne Attribut (vor dem Vorlade-Skript) gilt dunkel (Spec §5.2 Punkt 5).
    const dark = rules.find((r) => r.declarations === themes.dark)!;
    expect(dark.selector.split(',').map((s) => s.trim())).toContain(':root');
  });

  it('UI-004/AK1: beide Schemata definieren dieselben Farben', () => {
    expect(colorVars('light').sort()).toEqual(colorVars('dark').sort());
  });

  for (const theme of ['light', 'dark'] as const) {
    it(`UI-004/AK1, UI-004/AK2: Kontraste im Schema ${theme} (Spec §3.4)`, () => {
      const failures: string[] = [];
      for (const pair of PAIRS) {
        const w = weakest(theme, pair);
        if (w.ratio < pair.min) failures.push(`${pair.group}: ${w.what} ${w.ratio.toFixed(2)} < ${pair.min}`);
      }
      expect(failures).toEqual([]);
    });

    it(`UI-004/AK1: jeder Farbwert im Schema ${theme} ist geprüft oder begründet ausgenommen`, () => {
      const checked = new Set(PAIRS.flatMap((p) => [...p.fg, ...p.bg, ...(p.over ? [p.over] : [])]));
      const unchecked = colorVars(theme).filter((k) => !checked.has(k) && !(k in WITHOUT_PAIR));
      expect(unchecked).toEqual([]);
    });
  }

  it('UI-004/AK1: Werte der Spec §3.4 (schwächstes Paar je Gruppe, zur Nachführung der Tabelle)', () => {
    // Die Tabelle der Spec nennt diese Zahlen; weicht eine um mehr als 0,05 ab, ist die
    // Farbdefinition geändert worden, ohne die Spec nachzuziehen.
    const spec: Record<string, [number, number]> = {
      'Text auf Hauptaktion': [4.79, 7.59],
      'Text auf zerstörender Aktion': [4.71, 5.93],
      'Text auf --amber (Zähler am Reiter)': [4.59, 8.89],
      'Rand des Eingabefelds gegen Kachel und Feld': [3.29, 3.75],
      'Knopf gegen Spur, aus': [3.14, 10.6],
      'Knopf gegen Spur, an': [4.34, 3.42],
      'Fokusrahmen gegen Grund, Kachel, Schaltfläche': [5.9, 5.69],
    };
    for (const [group, [light, dark]] of Object.entries(spec)) {
      const pair = PAIRS.find((p) => p.group === group)!;
      expect(weakest('light', pair).ratio, `${group} hell`).toBeCloseTo(light, 1);
      expect(weakest('dark', pair).ratio, `${group} dunkel`).toBeCloseTo(dark, 1);
    }
  });
});
