// UI-012/AK10: Jede Funktion der bisherigen Oberfläche ist in der neuen erreichbar. Geprüft wird
// am Quelltext: Was die eine über die Bausteine, die sie einbindet, beim Dienst aufruft oder am
// gemeinsamen Speicher auslöst, muss die andere auch. Wo es steht, führt die Spec auf.
// Dazu die Formen der Bedienelemente (UI-013/AK5).
import { existsSync, readFileSync } from 'node:fs';
import { dirname, relative, resolve } from 'node:path';
import { describe, expect, it } from 'vitest';
import { parseCss, selectors } from '../lib/css';

const src = resolve(__dirname, '..');
const read = (f: string) => readFileSync(f, 'utf8');

/** Alle Dateien der Oberfläche, die von hier aus eingebunden sind, ohne die gemeinsame Logik. */
function reachable(start: string): string[] {
  const seen = new Set<string>();
  const todo = [resolve(src, start)];
  while (todo.length) {
    const file = todo.pop()!;
    if (seen.has(file)) continue;
    seen.add(file);
    for (const [, path] of read(file).matchAll(/from\s+'(\.[^']+)'/g)) {
      const base = resolve(dirname(file), path);
      const hit = [base, `${base}.ts`].find((p) => /\.(svelte|ts)$/.test(p) && existsSync(p));
      if (hit && !relative(src, hit).replaceAll('\\', '/').startsWith('lib/')) todo.push(hit);
    }
  }
  return [...seen];
}

function uses(files: string[]): Set<string> {
  const out = new Set<string>();
  for (const f of files) {
    const text = read(f);
    for (const [, m] of text.matchAll(/invoke(?:<[^(]*>)?\(\s*'([\w.]+)'/g)) out.add(m);
    for (const [, m] of text.matchAll(/'((?:catalog|engines|presets|settings|gateway|secrets|jobs|downloads|guards|recipes)\.[\w.]+)'/g)) out.add(m);
    for (const [, m] of text.matchAll(/\bstore\.(\w+)\(/g)) out.add(`store.${m}`);
  }
  return out;
}

describe('Umfang der neuen Oberfläche', () => {
  const classic = uses(reachable('views/ClassicApp.svelte'));
  const fresh = uses(reachable('ui/Shell.svelte'));

  it('UI-012/AK10: ruft alles auf, was die bisherige aufruft', () => {
    expect(classic.size).toBeGreaterThan(40);
    expect([...classic].filter((m) => !fresh.has(m)).sort()).toEqual([]);
  });

  it('UI-012/AK10: jede Einstellung des Dienstes hat einen Platz', () => {
    const type = read(resolve(src, 'lib/generated/AppSettings.ts'));
    const keys = [...type.slice(type.indexOf('export type')).matchAll(/^(\w+)\??:/gm)].map((m) => m[1]);
    expect(keys.length).toBeGreaterThan(25);
    // gesetzt über eigene Wege des Speichers statt über ein Feld
    const own: Record<string, string> = {
      setup_guide: 'setSetupGuide',
      gateway_enabled: 'setGatewayEnabled',
      appearance: 'setAppearance',
      interface: 'setInterface',
      gateway_fixed_target: 'setTarget',
    };
    // veraltet: wird gespeichert, aber nicht angeboten (E-061, GW-006/AK3)
    const deprecated = new Set(['gateway_drain_s']);
    const text = reachable('ui/Shell.svelte').map(read).join('\n');
    expect(keys.filter((k) => !deprecated.has(k) && !text.includes(own[k] ?? k))).toEqual([]);
  });

  it('UI-012/AK10: die Spec führt für jede bisherige Ansicht auf, wo ihre Funktionen stehen', () => {
    const spec = read(resolve(src, '../../spec/infvr-v1.13-neue-oberflaeche.md'));
    const table = spec.slice(spec.indexOf('## 8 —'));
    for (const view of ['Start', 'Templates', 'Modelle', 'Engines', 'Einstellungen', 'Einrichtungsassistent', 'Meldungen']) expect(table, view).toContain(`| ${view}`);
  });
});

describe('Bedienelemente der neuen Oberfläche', () => {
  const rules = parseCss(read(resolve(src, 'app.css')) + read(resolve(src, 'ui.css')));
  const values = (sel: RegExp, prop: string) => rules.filter((r) => selectors(r).some((s) => sel.test(s))).map((r) => r.declarations[prop]).filter(Boolean);

  it('UI-013/AK5: mindestens 40 px hoch', () => {
    const px = (v: string) => Number(/(\d+)px/.exec(v)?.[1]);
    expect(values(/^:root/, '--control-h').map(px).every((h) => h >= 40)).toBe(true);
    expect(values(/^button$/, 'min-height')).toContain('var(--control-h)');
    for (const h of values(/data-ui='new'.*(\.tabline|\.seg) button$/, 'min-height')) expect(px(h)).toBeGreaterThanOrEqual(40);
  });

  it('UI-013/AK5: Ruhe, Zeiger darüber, Fokus und deaktiviert unterscheiden sich', () => {
    const rest = values(/data-ui='new'.*theme='light'/, '--control-bg')[0];
    const hover = values(/data-ui='new'.*theme='light'/, '--control-hover')[0];
    expect(hover).toBeTruthy();
    expect(hover).not.toBe(rest);
    expect(values(/button:where\(:hover:not\(:disabled\)\)$/, 'background')).toContain('var(--control-hover)');
    expect(values(/button\.primary:where\(:hover/, 'background')).toContain('var(--primary-hover)');
    expect(rules.some((r) => selectors(r).some((s) => /:focus-visible/.test(s)) && r.declarations.outline)).toBe(true);
    expect(rules.some((r) => selectors(r).some((s) => /^button:disabled/.test(s)))).toBe(true);
  });
});
