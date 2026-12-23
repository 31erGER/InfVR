// Farbdefinition der neuen Oberfläche (Spec v1.13 §5): Kontraste beider Schemata, gerechnet
// aus ui.css (UI-013/AK1), und der Verlauf nur an dem, was geladen ist (UI-013/AK2).
import { readFileSync, readdirSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';
import { parseCss } from '../lib/css';
import { colorVars, failures, GRAPHIC, type Pair, TEXT, unchecked } from '../test/contrast';

const css = readFileSync(resolve(__dirname, '../ui.css'), 'utf8');
const rules = parseCss(css);

function block(theme: 'light' | 'dark') {
  const rule = rules.find((r) => r.selector === `:root[data-ui='new'][data-theme='${theme}']`);
  if (!rule) throw new Error(`kein Block für ${theme}`);
  return rule.declarations;
}
const themes = { light: block('light'), dark: block('dark') };

const PAIRS: Pair[] = [
  { group: 'Text auf allen Flächen', fg: ['--text'], bg: ['--bg', '--surface', '--surface-2', '--control-bg', '--control-hover', '--field-bg', '--selected-bg', '--float-bg', '--blue-tint', '--ok-tint', '--warn-tint', '--error-tint'], min: TEXT },
  { group: 'Nebentext auf allen Flächen', fg: ['--muted'], bg: ['--bg', '--surface', '--surface-2', '--control-bg', '--field-bg', '--selected-bg', '--float-bg'], min: TEXT },
  { group: 'Verweise und gewählter Reiter', fg: ['--blue-text'], bg: ['--bg', '--surface', '--surface-2', '--control-bg', '--float-bg'], min: TEXT },
  { group: 'Zustandstexte auf Flächen', fg: ['--green-text', '--amber-text', '--red-text'], bg: ['--bg', '--surface', '--surface-2', '--float-bg'], min: TEXT },
  { group: 'Marke „bereit“', fg: ['--green-text'], bg: ['--ok-tint'], min: TEXT },
  { group: 'Marke „lädt“, „geändert“', fg: ['--amber-text'], bg: ['--warn-tint'], min: TEXT },
  { group: 'Marke „abgestürzt“', fg: ['--red-text'], bg: ['--error-tint'], min: TEXT },
  { group: 'Symbolkachel', fg: ['--rose-ink'], bg: ['--blue-tint'], min: TEXT },
  { group: 'Gewählter Eintrag', fg: ['--selected-text'], bg: ['--selected-bg'], min: TEXT },
  { group: 'Hauptaktion', fg: ['--on-primary'], bg: ['--primary-bg', '--primary-hover'], min: TEXT },
  { group: 'Zerstörende Aktion', fg: ['--on-danger'], bg: ['--danger-bg'], min: TEXT },
  { group: 'Zähler', fg: ['--on-amber'], bg: ['--amber'], min: TEXT },
  { group: 'Leiste', fg: ['--rail-text', '--rail-on-text'], bg: ['--rail-bg', '--rail-on'], min: TEXT },
  { group: 'Text auf dem Verlauf', fg: ['--live-text'], bg: ['--live-bg'], min: TEXT },
  { group: 'Text im Terminal', fg: ['--well-text', '--term-ok', '--term-warn', '--term-red', '--term-blue', '--term-magenta', '--term-cyan', '--term-dim'], bg: ['--well'], min: TEXT },
  { group: 'Fundstelle im Terminal', fg: ['--well-text', '--term-ok', '--term-warn', '--term-red', '--term-blue', '--term-magenta', '--term-cyan', '--term-dim'], bg: ['--term-hit'], over: '--well', min: TEXT },
  { group: 'Rand des Eingabefelds', fg: ['--field-border'], bg: ['--surface', '--field-bg', '--float-bg'], min: GRAPHIC },
  { group: 'Füllung gegen Spur', fg: ['--blue', '--amber', '--green', '--red', '--live-from', '--live-to', '--bar'], bg: ['--meter-track'], min: GRAPHIC },
  { group: 'Segmente gegen Spur', fg: ['--seg-model', '--seg-draft', '--seg-vision', '--seg-kv', '--seg-context', '--seg-other'], bg: ['--meter-track'], min: GRAPHIC },
  { group: 'Segmente gegen Karte', fg: ['--seg-model', '--seg-draft', '--seg-vision', '--seg-kv', '--seg-context', '--seg-other'], bg: ['--surface', '--bg'], min: GRAPHIC },
  { group: 'Balken und Statuspunkte gegen Karte und Grund', fg: ['--bar', '--green', '--amber', '--red', '--blue', '--live-from', '--live-to'], bg: ['--surface', '--bg'], min: GRAPHIC },
  { group: 'Knopf gegen Spur, aus', fg: ['--knob-bg'], bg: ['--track-off'], min: GRAPHIC },
  { group: 'Knopf gegen Spur, an', fg: ['--knob-on'], bg: ['--track-on'], min: GRAPHIC },
  { group: 'Fokusrahmen', fg: ['--focus'], bg: ['--bg', '--surface', '--control-bg', '--float-bg'], min: GRAPHIC },
];

const WITHOUT_PAIR: Record<string, string> = {
  '--line': 'Haarlinie; Zeilen trennen sich zusätzlich durch Abstand',
  '--primary-border': 'Rand einer gleichfarbigen Fläche',
  '--ok-halo': 'Hof um den geprüften Statuspunkt',
  '--float-border': 'Lichtkante; die Fläche hebt sich durch Schatten ab',
  '--float-shadow': 'Schatten',
  '--scrim': 'abgedunkelter Grund hinter Dialogen',
  '--rail-line': 'Trennlinie der Leiste',
  '--live-line': 'gepunktete Trennlinie auf dem Verlauf',
  '--live-veil': 'Aufhellung auf dem Verlauf; der Text darauf ist dunkel',
};

describe('Farbdefinition der neuen Oberfläche', () => {
  it('UI-013/AK1: beide Schemata definieren dieselben Farben und melden sie dem System', () => {
    expect(colorVars(themes.light).sort()).toEqual(colorVars(themes.dark).sort());
    expect(themes.light['color-scheme']).toBe('light');
    expect(themes.dark['color-scheme']).toBe('dark');
  });

  for (const theme of ['light', 'dark'] as const) {
    it(`UI-013/AK1: Kontraste im Schema ${theme}, auch auf dem Verlauf`, () => {
      expect(failures(themes[theme], PAIRS)).toEqual([]);
      expect(unchecked(themes[theme], PAIRS, WITHOUT_PAIR)).toEqual([]);
    });
  }

  it('UI-013/AK1: Schrift in Terminalfarben steht nur auf dem Grund des Terminals', () => {
    const dir = __dirname;
    for (const f of readdirSync(dir).filter((f) => f.endsWith('.svelte'))) {
      const css = readFileSync(resolve(dir, f), 'utf8').split('<style>')[1] ?? '';
      if (/(?<![\w-])color:\s*var\(--term-/.test(css)) expect(css, f).toMatch(/background:\s*var\(--well\)/);
    }
  });

  it('UI-013/AK1: jede Regel hängt an der neuen Oberfläche; die bisherige bleibt unberührt', () => {
    const loose = rules.filter((r) => !r.selector.startsWith('@') && !r.selector.split(/,(?![^(]*\))/).every((s) => s.includes("[data-ui='new']")));
    expect(loose.map((r) => r.selector)).toEqual([]);
  });

  it('UI-013/AK2: den Verlauf verwenden nur Bausteine für das geladene Modell', () => {
    // Steckplatz, große Karte, jüngster Messwert und Ring; sonst nichts.
    const allowed = ['LiveMark.svelte', 'Slot.svelte', 'Loaded.svelte', 'Ring.svelte', 'Bars.svelte'];
    const users = readdirSync(__dirname)
      .filter((f) => f.endsWith('.svelte'))
      .filter((f) => /--live-/.test(readFileSync(resolve(__dirname, f), 'utf8')));
    expect(users.filter((f) => !allowed.includes(f))).toEqual([]);
    const shared = rules.filter((r) => !r.selector.startsWith(':root') && Object.values(r.declarations).some((v) => v.includes('--live-')));
    expect(shared.map((r) => r.selector)).toEqual([]);
  });
});
