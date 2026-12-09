// @vitest-environment jsdom
// Helles und dunkles Farbschema umschalten (UI-001, Spec v1.7 §5).
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { beforeEach, describe, expect, it } from 'vitest';
import { STORAGE_CHOICE, STORAGE_THEME, ThemeController, effectiveTheme, systemReport } from './theme';

/** Nachgestellte Medienabfrage: meldet `dark`, `light` oder nichts und kann umschalten. */
function fakeMedia(initial: 'dark' | 'light' | null) {
  let current = initial;
  const lists: Array<{ query: string; listeners: Array<() => void> }> = [];
  const matchMedia = (query: string) => {
    const entry = { query, listeners: [] as Array<() => void> };
    lists.push(entry);
    return {
      get matches() {
        return query.includes(`prefers-color-scheme: ${current}`);
      },
      media: query,
      addEventListener: (_: string, fn: () => void) => entry.listeners.push(fn),
      removeEventListener: (_: string, fn: () => void) => entry.listeners.splice(entry.listeners.indexOf(fn), 1),
    } as unknown as MediaQueryList;
  };
  return {
    matchMedia,
    change(next: 'dark' | 'light' | null) {
      current = next;
      for (const l of lists) for (const fn of l.listeners) fn();
    },
  };
}

const root = () => document.documentElement;

/** Speicher der Web-Ansicht im Arbeitsspeicher (jsdom ohne Ursprung hat keinen). */
class MemoryStorage {
  private items = new Map<string, string>();
  get length() {
    return this.items.size;
  }
  clear() {
    this.items.clear();
  }
  getItem(key: string) {
    return this.items.get(key) ?? null;
  }
  setItem(key: string, value: string) {
    this.items.set(key, String(value));
  }
  removeItem(key: string) {
    this.items.delete(key);
  }
  key(i: number) {
    return [...this.items.keys()][i] ?? null;
  }
}
const localStorage = new MemoryStorage() as unknown as Storage;

beforeEach(() => {
  localStorage.clear();
  root().removeAttribute('data-theme');
});

describe('Farbschema', () => {
  it('UI-001/AK2: wirksames Schema aus Wahl und Meldung des Systems; ohne Meldung dunkel', () => {
    expect(effectiveTheme('light', 'dark')).toBe('light');
    expect(effectiveTheme('dark', 'light')).toBe('dark');
    expect(effectiveTheme('system', 'light')).toBe('light');
    expect(effectiveTheme('system', 'dark')).toBe('dark');
    expect(effectiveTheme('system', null)).toBe('dark');
    expect(systemReport(fakeMedia('light').matchMedia)).toBe('light');
    expect(systemReport(fakeMedia('dark').matchMedia)).toBe('dark');
    expect(systemReport(fakeMedia(null).matchMedia)).toBeNull();
    expect(systemReport(undefined)).toBeNull();
  });

  it('UI-001/AK2: solange „System“ gewählt ist, wechselt das Schema mit der Meldung, ohne Neuladen', () => {
    const media = fakeMedia('light');
    const theme = new ThemeController(document, localStorage, media.matchMedia);
    theme.setChoice('system');
    expect(root().dataset.theme).toBe('light');
    media.change('dark');
    expect(root().dataset.theme).toBe('dark');
    expect(theme.theme).toBe('dark');
    // Eine feste Wahl hört nicht auf die Meldung.
    theme.setChoice('light');
    media.change('dark');
    expect(root().dataset.theme).toBe('light');
    theme.dispose();
  });

  it('UI-001/AK3: ein Wechsel setzt nur das Attribut am Wurzelelement', () => {
    document.body.innerHTML = '<input id="x" value="ungespeichert">';
    const input = document.getElementById('x') as HTMLInputElement;
    const theme = new ThemeController(document, localStorage, fakeMedia('dark').matchMedia);
    theme.setChoice('light');
    theme.setChoice('dark');
    expect(document.getElementById('x')).toBe(input);
    expect(input.value).toBe('ungespeichert');
    expect(root().dataset.theme).toBe('dark');
    theme.dispose();
  });

  it('UI-001/AK5: Wahl und wirksames Schema werden für den nächsten Start gemerkt', () => {
    const theme = new ThemeController(document, localStorage, fakeMedia('light').matchMedia);
    theme.setChoice('system');
    expect(localStorage.getItem(STORAGE_CHOICE)).toBe('system');
    expect(localStorage.getItem(STORAGE_THEME)).toBe('light');
    theme.setChoice('dark');
    expect(localStorage.getItem(STORAGE_CHOICE)).toBe('dark');
    expect(localStorage.getItem(STORAGE_THEME)).toBe('dark');
    theme.dispose();
  });
});

describe('Skript vor dem Laden', () => {
  const frontend = resolve(__dirname, '../..');
  const script = readFileSync(resolve(frontend, 'public/theme-init.js'), 'utf8');
  const run = (media: ReturnType<typeof fakeMedia> | null) => {
    root().removeAttribute('data-theme');
    new Function('window', 'document', 'localStorage', script)(
      { matchMedia: media?.matchMedia },
      document,
      localStorage,
    );
    return root().dataset.theme;
  };

  it('UI-001/AK5: setzt das Attribut aus der gespeicherten Wahl, bevor die Anwendung lädt', () => {
    localStorage.setItem(STORAGE_CHOICE, 'light');
    expect(run(fakeMedia('dark'))).toBe('light');
    localStorage.setItem(STORAGE_CHOICE, 'dark');
    expect(run(fakeMedia('light'))).toBe('dark');
    localStorage.setItem(STORAGE_CHOICE, 'system');
    expect(run(fakeMedia('light'))).toBe('light');
    expect(run(null)).toBe('dark');
    // ohne Wahl: das zuletzt wirksame Schema, sonst die Meldung, sonst dunkel
    localStorage.removeItem(STORAGE_CHOICE);
    localStorage.setItem(STORAGE_THEME, 'light');
    expect(run(fakeMedia('dark'))).toBe('light');
    localStorage.clear();
    expect(run(fakeMedia('light'))).toBe('light');
    expect(run(null)).toBe('dark');
    // Unsinn im Speicher bricht nichts.
    localStorage.setItem(STORAGE_CHOICE, 'sepia');
    expect(run(null)).toBe('dark');
  });

  it('UI-001/AK5: stimmt für jede Kombination mit der Anwendung überein', () => {
    for (const choice of ['system', 'light', 'dark'] as const) {
      for (const report of ['light', 'dark', null] as const) {
        localStorage.clear();
        localStorage.setItem(STORAGE_CHOICE, choice);
        expect(run(fakeMedia(report)), `${choice}/${report}`).toBe(effectiveTheme(choice, report));
      }
    }
  });

  it('UI-001/AK5: ist eine eigene Datei, die im Kopf vor der Anwendung geladen wird', () => {
    const html = readFileSync(resolve(frontend, 'index.html'), 'utf8');
    const head = html.slice(0, html.indexOf('</head>'));
    expect(head).toMatch(/<script src="\/theme-init\.js"><\/script>/);
    // kein Skript im Seitenquelltext (Inhaltsrichtlinie der Hülle: script-src 'self')
    for (const m of html.matchAll(/<script([^>]*)>([\s\S]*?)<\/script>/g)) {
      expect(m[1]).toContain('src=');
      expect(m[2].trim()).toBe('');
    }
    expect(html.indexOf('theme-init.js')).toBeLessThan(html.indexOf('/src/main.ts'));
  });
});
