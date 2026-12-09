// @vitest-environment jsdom
import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { SecretList, SystemReport } from '../lib/types';
import { installBackend } from '../test/backend';
import { expectDepthOnlyOnControls } from '../test/depth';

const report: SystemReport = {
  items: [
    { area: 'GPU', title: 'Grafikkarten', status: 'warning', detail: 'keine erkannt', remedy: 'Treiber des Herstellers installieren; ohne GPU laufen nur CPU-Varianten.' },
    { area: 'Verzeichnisse', title: 'Konfiguration', status: 'ok', detail: '/home/a/.config/infvr', remedy: null },
    { area: 'Verzeichnisse', title: 'Daten', status: 'error', detail: '/home/a/.local/share/infvr: nicht beschreibbar', remedy: 'Schreibrechte für den Benutzer des Dienstes herstellen.' },
    { area: 'Ports', title: '8000 (Vorgabe der Engine)', status: 'ok', detail: 'frei', remedy: null },
  ],
  text: 'InfVR Systemprüfung\n[Warnung] GPU · Grafikkarten: keine erkannt\n',
};

let secrets: SecretList;
const backend = installBackend((method, params: { key?: string; value?: unknown }) => {
  switch (method) {
    case 'settings.get':
    case 'settings.set':
    case 'settings.reset':
      return {
        settings: {
          ring_lines: 5000,
          session_logs: false,
          log_sessions_kept: 20,
          setup_guide: params?.key === 'setup_guide' ? params.value : 'guide',
          appearance: params?.key === 'appearance' ? params.value : 'system',
        },
        describe_ring: 'etwa 1,0 MB',
        estimate: { ring_typical_bytes: 1, ring_max_bytes: 2 },
      };
    case 'secrets.list':
      return secrets;
    case 'system.check':
      return report;
    default:
      return null;
  }
});

const { store } = await import('../lib/store.svelte');
const { default: Settings } = await import('./Settings.svelte');
const called = (m: string) => backend.calls.filter((c) => c.method === m);

beforeEach(() => {
  backend.reset();
  secrets = { store: 'Schlüsselbund des Betriebssystems', persistent: true, secrets: [] };
  store.setupGuide = 'guide';
  store.info = null;
});

describe('Einstellungen', () => {
  it('START-005/AK1: je geprüftem Punkt ein Ergebnis und bei einem Mangel ein Satz zur Abhilfe', async () => {
    render(Settings);
    const card = await waitFor(() => screen.getByTestId('system-check'));
    // Geprüft wird auf Wunsch, nicht bei jedem Öffnen der Einstellungen.
    expect(called('system.check').length).toBe(0);
    await fireEvent.click(within(card).getByRole('button', { name: 'Prüfen' }));
    await waitFor(() => expect(card.textContent).toContain('Grafikkarten'));
    for (const item of report.items) {
      expect(card.textContent).toContain(item.title);
      expect(card.textContent).toContain(item.detail);
      if (item.remedy) expect(card.textContent).toContain(item.remedy);
    }
    // Punkte stehen unter ihrem Bereich, jeder Bereich einmal.
    expect(within(card).getAllByRole('heading', { level: 3 }).map((h) => h.textContent)).toEqual(['GPU', 'Verzeichnisse', 'Ports']);
    expect(card.textContent).toContain('Mangel');
    expect(card.textContent).toContain('in Ordnung');
  });

  it('START-005/AK3: das Ergebnis ist als Text kopierbar – der Text des Dienstes, unverändert', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true });
    render(Settings);
    const card = await waitFor(() => screen.getByTestId('system-check'));
    await fireEvent.click(within(card).getByRole('button', { name: 'Prüfen' }));
    await fireEvent.click(await waitFor(() => within(card).getByRole('button', { name: 'Als Text kopieren' })));
    expect(writeText).toHaveBeenCalledWith(report.text);
  });

  it('DIST-014/AK5: wo eingegebene Geheimnisse den Neustart nicht überdauern, sagt die Oberfläche das bei der Eingabe', async () => {
    secrets = { store: 'Umgebung des Containers', persistent: false, secrets: [] };
    render(Settings);
    const hint = await waitFor(() => screen.getByTestId('secrets-volatile'));
    expect(hint.textContent).toContain('nur bis zum Neustart');
    expect(screen.getByRole('button', { name: 'Bis zum Neustart übernehmen' })).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'Im Schlüsselbund speichern' })).toBeNull();
  });

  it('DIST-014/AK5: mit Schlüsselbund kein solcher Hinweis', async () => {
    render(Settings);
    await waitFor(() => screen.getByRole('button', { name: 'Im Schlüsselbund speichern' }));
    expect(screen.queryByTestId('secrets-volatile')).toBeNull();
  });

  it('START-003/AK3: eine ausgeblendete Ersteinrichtung lässt sich wieder einblenden', async () => {
    store.setupGuide = 'hidden';
    render(Settings);
    const box = (await waitFor(() => screen.getByLabelText('Erste Schritte auf dem Dashboard zeigen'))) as HTMLInputElement;
    expect(box.checked).toBe(false);
    await fireEvent.click(box);
    await waitFor(() => expect(called('settings.set').at(-1)?.params).toEqual({ key: 'setup_guide', value: 'guide' }));
    await waitFor(() => expect(store.setupGuide).toBe('guide'));
  });

  it('UI-001/AK1: „Erscheinungsbild“ steht an erster Stelle mit System, Hell und Dunkel; Vorgabe System', async () => {
    store.applyAppearance('system');
    render(Settings);
    const card = await waitFor(() => screen.getByTestId('appearance'));
    expect(card.parentElement?.firstElementChild).toBe(card);
    expect(within(card).getByRole('heading', { level: 2 }).textContent).toBe('Erscheinungsbild');
    const choices = within(card).getAllByRole('button');
    expect(choices.map((b) => b.textContent?.trim())).toEqual(['System', 'Hell', 'Dunkel']);
    expect(choices.map((b) => b.getAttribute('aria-pressed'))).toEqual(['true', 'false', 'false']);
    await fireEvent.click(choices[1]);
    expect(document.documentElement.dataset.theme).toBe('light');
    await waitFor(() => expect(called('settings.set').at(-1)?.params).toEqual({ key: 'appearance', value: 'light' }));
    expect(choices.map((b) => b.getAttribute('aria-pressed'))).toEqual(['false', 'true', 'false']);
    expect(store.appearance).toBe('light');
  });

  it('UI-001/AK3: ein Wechsel lässt ungespeicherte Eingaben und die Ansicht stehen', async () => {
    store.applyAppearance('dark');
    render(Settings);
    const value = (await waitFor(() => screen.getByLabelText('Geheimer Wert'))) as HTMLInputElement;
    await fireEvent.input(value, { target: { value: 'noch nicht gespeichert' } });
    await fireEvent.click(within(screen.getByTestId('appearance')).getByRole('button', { name: 'Hell' }));
    expect(document.documentElement.dataset.theme).toBe('light');
    expect(screen.getByLabelText('Geheimer Wert')).toBe(value);
    expect(value.value).toBe('noch nicht gespeichert');
  });

  it('UI-001 Details: meldet das System kein Farbschema, sagt „System“, dass es dunkel zeigt', async () => {
    // jsdom meldet kein Farbschema
    store.applyAppearance('system');
    render(Settings);
    const card = await waitFor(() => screen.getByTestId('appearance'));
    expect(document.documentElement.dataset.theme).toBe('dark');
    expect(card.textContent).toContain('meldet kein Farbschema');
    await fireEvent.click(within(card).getByRole('button', { name: 'Hell' }));
    expect(card.textContent).not.toContain('meldet kein Farbschema');
  });

  it('DIST-010/AK4: ohne AppImage gibt es keinen Menüeintrag zu wählen', async () => {
    render(Settings);
    await waitFor(() => screen.getByTestId('system-check'));
    expect(screen.queryByTestId('menu-entry')).toBeNull();
  });
});

describe('Gestaltung', () => {
  it('UI-002/AK3, UI-002/AK5, UI-003/AK4: Gruppen als Kacheln, gewählte Stufe über das Attribut', async () => {
    render(Settings);
    const card = await waitFor(() => screen.getByTestId('system-check'));
    await fireEvent.click(within(card).getByRole('button', { name: 'Prüfen' }));
    await waitFor(() => expect(card.textContent).toContain('Grafikkarten'));
    expect(screen.getByTestId('appearance').classList.contains('card')).toBe(true);
    expectDepthOnlyOnControls();
  });
});
