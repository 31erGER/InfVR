// Gemeinsame Stile der Bedienelemente (Spec v1.7 §4): Tiefe nur an Bedienelementen und in
// app.css, alle Zustände, Fokusrahmen, abschaltbare Bewegung.
import { readFileSync, readdirSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';
import { type CssRule, parseCss, selectors } from './css';

const src = resolve(__dirname, '..');
const rules = parseCss(readFileSync(resolve(src, 'app.css'), 'utf8'));
const themeRule = (r: CssRule) => selectors(r).some((s) => s.startsWith(':root'));

/** Regeln, deren Selektor genau `sel` enthält */
const rulesFor = (sel: string, at: string[] = []) =>
  rules.filter((r) => selectors(r).includes(sel) && r.at.join('|') === at.join('|'));
const decl = (sel: string, prop: string, at: string[] = []) => {
  const found = rulesFor(sel, at).map((r) => r.declarations[prop]).filter((v) => v !== undefined);
  return found.at(-1);
};

const DEPTH_VARS = /var\(--(control|primary|danger|field|track|knob|selected|float)-/;

/** Setzt die Regel Tiefe (Schatten, Verlauf, Unschärfe oder eine Variable dafür)? */
function givesDepth(r: CssRule): boolean {
  return Object.entries(r.declarations).some(([prop, v]) => {
    if (prop === 'box-shadow') return v !== 'none';
    if (prop.endsWith('backdrop-filter')) return v !== 'none';
    if (prop === 'background' || prop === 'background-image') return /gradient\(/.test(v) || DEPTH_VARS.test(v);
    return false;
  });
}

/** Subjekt eines Selektors (letzter Teil ohne Pseudo-Element): bedienbares Element oder schwebende Fläche */
const OPERABLE_OR_FLOATING = /^(button|select|a\.button|input|textarea|\.float)(?![\w-])/;
const subject = (sel: string) => sel.split(/\s*[\s>+~]\s*/).at(-1)!.replace(/::[\w-]+$/, '');

describe('Gemeinsame Stile der Bedienelemente', () => {
  it('UI-002/AK1, UI-002/AK3: Tiefe setzen nur Regeln für Bedienelemente und schwebende Flächen', () => {
    const wrong: string[] = [];
    for (const r of rules.filter((r) => !themeRule(r) && givesDepth(r))) {
      for (const s of selectors(r)) if (!OPERABLE_OR_FLOATING.test(subject(s))) wrong.push(s);
    }
    expect(wrong).toEqual([]);
  });

  it('UI-002/AK1: Schaltfläche und Auswahlliste erhaben, Eingabefeld und Schalterspur eingelassen, Knopf erhaben', () => {
    expect(decl('button', 'box-shadow')).toBe('var(--control-shadow)');
    expect(decl('select', 'background')).toContain('var(--control-bg)');
    expect(decl('button.primary', 'box-shadow')).toBe('var(--primary-shadow)');
    expect(decl('button.danger', 'box-shadow')).toBe('var(--danger-shadow)');
    expect(decl('textarea', 'box-shadow')).toBe('var(--field-shadow)');
    expect(decl("input[type='checkbox']", 'box-shadow')).toBe('var(--track-shadow)');
    expect(decl("input[type='checkbox']::before", 'box-shadow')).toBe('var(--knob-shadow)');
  });

  it('UI-002/AK2: Kacheln, Ausgaben, Anzeigen tragen weder Schatten noch Verlauf', () => {
    for (const sel of ['.card', '.tile', '.output', '.well', '.meter', '.meter > span', '.dot', '.badge', '.label', 'h1', 'h2', 'h3']) {
      for (const r of rules.filter((r) => selectors(r).includes(sel))) {
        expect(givesDepth(r), `${sel}`).toBe(false);
      }
    }
  });

  it('UI-002/AK4: Ruhe, Zeiger darüber, gedrückt, gewählt, deaktiviert unterscheiden sich; deaktiviert ist flach', () => {
    expect(decl('button:hover:not(:disabled)', 'filter')).toBe('brightness(1.04)');
    expect(decl('button:active:not(:disabled)', 'transform')).toBe('translateY(1px)');
    expect(decl('button:active:not(:disabled)', 'filter')).toBe('brightness(0.97)');
    expect(decl("button[aria-pressed='true']", 'box-shadow')).toBe('var(--selected-shadow)');
    for (const sel of ['button:disabled', 'select:disabled', 'button.primary:disabled', 'button.danger:disabled', 'textarea:disabled', "input[type='checkbox']:disabled"]) {
      expect(decl(sel, 'box-shadow'), sel).toBe('none');
    }
    expect(decl('button:disabled', 'background')).toBe('var(--surface-2)');
    expect(decl('button:disabled', 'color')).toBe('var(--muted)');
    expect(decl("input[type='checkbox']:checked", 'background')).toBe('var(--track-on)');
    expect(decl("input[type='checkbox']:hover:not(:disabled)", 'filter')).toBe('brightness(1.04)');
  });

  it('UI-002/AK5: ein gewählter Eintrag ist nur über sein Attribut für Hilfstechnik eingedrückt', () => {
    const selected = rules.filter((r) => r.declarations['box-shadow'] === 'var(--selected-shadow)');
    expect(selected.length).toBeGreaterThan(0);
    for (const s of selected.flatMap(selectors)) expect(s).toMatch(/\[aria-(pressed|current|selected)=/);
  });

  it('UI-004/AK5: Schaltflächen, Auswahllisten und Felder mindestens 40 px hoch, 44 px auf dem Dashboard und in Dialogen', () => {
    for (const sel of ['button', 'select', 'a.button', 'textarea']) expect(decl(sel, 'min-height'), sel).toBe('var(--control-h)');
    const root = rules.find((r) => selectors(r).includes(':root') && r.declarations['--control-h']);
    expect(root?.declarations['--control-h']).toBe('40px');
    expect(decl('.dialog', '--control-h')).toBe('44px');
    const dashboard = parseCss(readFileSync(resolve(src, 'views', 'Dashboard.svelte'), 'utf8').match(/<style[^>]*>([\s\S]*?)<\/style>/)![1]);
    expect(dashboard.find((r) => selectors(r).includes('.bento'))?.declarations['--control-h']).toBe('44px');
    // Schalter: Spur 50 × 30 px (Spec §3.6); Zielfläche zusammen mit der Beschriftung
    expect(decl("input[type='checkbox']", 'height')).toBe('30px');
  });

  it('UI-004/AK5: Schaltflächen nur mit Symbol tragen eine Beschriftung für Hilfstechnik', () => {
    const files = [resolve(src, 'App.svelte'), ...readdirSync(resolve(src, 'views')).filter((f) => f.endsWith('.svelte')).map((f) => resolve(src, 'views', f))];
    const missing: string[] = [];
    let iconOnly = 0;
    for (const f of files) {
      for (const [, attrs, inner] of readFileSync(f, 'utf8').matchAll(/<button\b([^>]*)>([\s\S]*?)<\/button>/g)) {
        const text = inner.replace(/<[^>]*>/g, '');
        if (/[\p{L}\p{N}]/u.test(text)) continue;
        iconOnly++;
        if (!/\baria-label=/.test(attrs)) missing.push(`${f.split(/[\\/]/).pop()}: <button${attrs}>${inner.trim()}`);
      }
    }
    expect(iconOnly).toBeGreaterThan(0);
    expect(missing).toEqual([]);
  });

  it('UI-004/AK3: Fokus ist ein Rahmen von 2 px mit 3 px Abstand; nichts schaltet ihn ab', () => {
    expect(decl(':focus-visible', 'outline')).toBe('2px solid var(--focus)');
    expect(decl(':focus-visible', 'outline-offset')).toBe('3px');
    for (const r of rules) {
      expect(r.declarations.outline ?? '', r.selector).not.toMatch(/^(none|0)$/);
    }
  });

  it('UI-004/AK6: Übergänge höchstens 150 ms; bei verringerter Bewegung keine', () => {
    for (const r of rules) {
      const t = r.declarations.transition;
      if (!t || t.startsWith('none')) continue;
      for (const ms of t.matchAll(/(\d+)ms/g)) expect(Number(ms[1]), r.selector).toBeLessThanOrEqual(150);
      if (t.includes('var(--dur)')) expect(decl(':root', '--dur')).toBe('150ms');
    }
    const reduce = ['@media (prefers-reduced-motion: reduce)'];
    expect(decl('*', 'transition', reduce)).toBe('none !important');
    expect(decl('*', 'animation', reduce)).toBe('none !important');
  });

  it('UI-005/AK2: Unschärfe nur an schwebenden Flächen; ohne Unterstützung deckend', () => {
    const blurred = rules.filter((r) => Object.entries(r.declarations).some(([k, v]) => k.endsWith('backdrop-filter') && v !== 'none'));
    expect(blurred.flatMap(selectors)).toEqual(['.float']);
    const fallback = rules.find((r) => r.at.some((a) => a.startsWith('@supports not')) && selectors(r).includes('.float'));
    expect(fallback?.declarations.background).toBe('var(--surface)');
  });

  it('UI-005/AK2: Dialoge und Menüs deckend, Unschärfe nur an der Leiste der Reiter', () => {
    for (const s of ['.float.dialog', '.float.menu']) {
      const r = rules.find((x) => !x.at.length && selectors(x).includes(s));
      expect(r?.declarations['backdrop-filter'], s).toBe('none');
      expect(r?.declarations.background, s).toBe('var(--surface)');
    }
    // Die Leiste der Reiter ist die einzige schwebende Fläche, die ein Dialog- oder Menüattribut nicht trägt.
    expect(readFileSync(resolve(src, 'views', 'ClassicApp.svelte'), 'utf8')).toMatch(/<nav class="tabs float"/);
  });

  it('UI-002/AK3: keine Ansicht definiert Tiefe selbst', () => {
    const files = [resolve(src, 'App.svelte'), ...readdirSync(resolve(src, 'views')).filter((f) => f.endsWith('.svelte')).map((f) => resolve(src, 'views', f))];
    const wrong: string[] = [];
    for (const f of files) {
      const style = readFileSync(f, 'utf8').match(/<style[^>]*>([\s\S]*?)<\/style>/)?.[1] ?? '';
      for (const r of parseCss(style)) if (givesDepth(r)) wrong.push(`${f.split(/[\\/]/).pop()}: ${r.selector}`);
    }
    expect(wrong).toEqual([]);
  });
});
