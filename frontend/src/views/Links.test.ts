// @vitest-environment jsdom
// Läuft in beiden vitest-Projekten: im Browser öffnet der Browser Links in einen neuen Tab
// selbst, in der Desktop-App öffnet sie die Hülle im Standardbrowser des Systems.
import { readdirSync, readFileSync } from 'node:fs';
import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { EntryView, Recommendations } from '../lib/types';
import { idleSnapshot, installBackend, mode } from '../test/backend';

globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
} as unknown as typeof ResizeObserver;

const QUELLE = 'https://huggingface.co/org/qwen';
const list: Recommendations = {
  origin: 'shipped',
  version: 1,
  notes: [],
  entries: [
    {
      entry: { id: 'qwen', group: 'Modelle', title: 'Qwen', action: 'manual_only', source_url: QUELLE, engine: 'paiton', tier: '', why: 'Begründung', checked: [] },
      state: { kind: 'manual' },
    } as unknown as EntryView,
  ],
};

const backend = installBackend((method) => {
  switch (method) {
    case 'recommendations.list':
      return list;
    case 'templates.list':
      return { templates: [], errors: [] };
    case 'downloads.list':
    case 'engines.list':
      return [];
    case 'presets.list':
      return { groups: [], errors: [] };
    case 'status':
      return idleSnapshot;
    case 'settings.get':
      return { settings: { setup_guide: 'hidden' } };
    case 'telemetry.read':
      return { gpus: [], samples: 0, notes: [] };
    default:
      return null;
  }
});

const { store } = await import('../lib/store.svelte');
const { externalLinks } = await import('../lib/links');
const { default: App } = await import('../App.svelte');

beforeEach(() => {
  backend.reset();
  Object.assign(store, { loaded: false, connected: false, navigate: null, error: null });
});

describe(`Links in einen neuen Tab (${mode})`, () => {
  it('DIST-020/AK4: „Quelle öffnen“ öffnet in der Desktop-App den Browser des Systems, im Browser einen neuen Tab', async () => {
    render(App);
    await waitFor(() => expect(store.loaded).toBe(true));
    await fireEvent.click(within(document.querySelector('nav')!).getByRole('button', { name: 'Modelle' }));
    await fireEvent.click(await waitFor(() => screen.getByRole('button', { name: 'Modelle laden' })));
    const link = await waitFor(() => within(screen.getByTestId('entry-qwen')).getByRole('link', { name: 'Quelle öffnen' }));
    const click = new MouseEvent('click', { bubbles: true, cancelable: true, button: 0 });
    link.dispatchEvent(click);
    if (mode === 'desktop') {
      // Die Web-Ansicht der Hülle öffnete kein Fenster; die Hülle übergibt die Adresse.
      expect(click.defaultPrevented).toBe(true);
      await waitFor(() => expect(backend.opened).toEqual([QUELLE]));
    } else {
      expect(click.defaultPrevented).toBe(false);
      expect(backend.opened).toEqual([]);
    }
  });

  it('DIST-020/AK4: nur Adressen über HTTP(S) und nur Links in einen neuen Tab gehen an die Hülle', () => {
    const open = vi.fn();
    const stop = externalLinks(document, open);
    document.body.innerHTML = `
      <a id="web" href="https://example.org/x" target="_blank" rel="noopener noreferrer"><span id="innen">Web</span></a>
      <a id="datei" href="file:///etc/passwd" target="_blank">Datei</a>
      <a id="gleich" href="https://example.org/y">gleicher Tab</a>`;
    const klick = (id: string, button = 0) => {
      const e = new MouseEvent('click', { bubbles: true, cancelable: true, button });
      document.getElementById(id)!.dispatchEvent(e);
      return e.defaultPrevented;
    };
    expect(klick('innen')).toBe(true);
    expect(open).toHaveBeenCalledWith('https://example.org/x');
    expect(klick('datei')).toBe(false);
    expect(klick('gleich')).toBe(false);
    expect(klick('web', 1)).toBe(false);
    expect(open).toHaveBeenCalledTimes(1);
    stop();
    expect(klick('web')).toBe(false);
    // ohne Hülle (Browser) fängt nichts die Links ab
    const ohne = externalLinks(document, undefined);
    expect(klick('web')).toBe(false);
    ohne();
  });

  it('DIST-020/AK1: die Abnahmetests der Ansichten der Phasen 9 bis 11 laufen unverändert gegen die Hülle', () => {
    const config = readFileSync('vite.config.ts', 'utf8');
    expect(config).toMatch(/name: 'desktop'.*include: \[[^\]]*'src\/views\/\*\*\/\*\.test\.ts'/);
    const tests = readdirSync('src/views');
    for (const t of ['TargetSwitch.test.ts', 'Recommendations.test.ts', 'ControlLayer.test.ts']) expect(tests).toContain(t);
  });
});
