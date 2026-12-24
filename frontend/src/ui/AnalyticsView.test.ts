// @vitest-environment jsdom
// Start und Statistik auf einer Seite (SOF-213): Tagesüberblick auf Start und Statistik-Einstellungen (STAT-004/AK1, AK2).
import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { installBackend } from '../test/backend';
import { handlerFor, makeWorld, type World } from '../test/world';

let world: World = makeWorld();
const backend = installBackend(handlerFor(() => world), undefined, 'new');
globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
};
const kept = new Map<string, string>();
const localStorageStub = {
  getItem: (k: string) => kept.get(k) ?? null,
  setItem: (k: string, v: string) => void kept.set(k, v),
  removeItem: (k: string) => void kept.delete(k),
  clear: () => kept.clear(),
} as unknown as Storage;
Object.defineProperty(window, 'localStorage', { configurable: true, value: localStorageStub });

const { store } = await import('../lib/store.svelte');
const { ui } = await import('./state.svelte');
const { default: App } = await import('../App.svelte');

const calls = (method: string) =>
  backend.calls
    .filter((c) => c.method === method)
    .map((c) => ({ ...c, params: (c.params ?? {}) as Record<string, unknown> }));
const nav = () => screen.getByRole('navigation', { name: 'Ansichten' });
const go = (name: string) => fireEvent.click(within(nav()).getByRole('button', { name: new RegExp(`^${name}`) }));

async function open() {
  render(App);
  await waitFor(() => expect(store.loaded && store.connected && store.terminalVersion > 0).toBe(true));
  await waitFor(() => expect(screen.getByTestId('slot')).toBeTruthy());
}

beforeEach(() => {
  cleanup();
  kept.clear();
  world = makeWorld();
  backend.reset();
  document.documentElement.dataset.ui = 'new';
  store.ui = 'new';
  store.loaded = false;
  store.connected = false;
  store.terminalVersion = 0;
  store.state = { state: 'idle' };
  store.run = null;
  store.error = null;
  store.notices = [];
  store.setupOpen = false;
  ui.view = 'start';
  ui.settings = 'look';
  ui.toast = null;
});

describe('Start und Statistik', () => {
  it('STAT-004/AK1: zeigt Kennzahlen, SVG-Diagramme, Modell-Tabelle, letzte Anfragen, Filter, Export und Zurücksetzen', async () => {
    const createUrl = vi.fn(() => 'blob:infvr-export');
    const revokeUrl = vi.fn();
    vi.stubGlobal('URL', Object.assign(URL, { createObjectURL: createUrl, revokeObjectURL: revokeUrl }));

    await open();
    // Merged page (SOF-213): Start shows today's card and statistics on the same page.
    await waitFor(() => expect(screen.getByTestId('today-stats')).toBeTruthy());
    await waitFor(() => expect(screen.getByTestId('analytics-view')).toBeTruthy());
    await waitFor(() => expect(screen.getByTestId('kpi-requests').textContent).toBe('12'));

    // Kennzahlen & SVG-Diagramme
    expect(screen.getByTestId('kpi-tokens').textContent).toContain('6.400');
    expect(screen.getByTestId('kpi-tps').textContent).toContain('66,0');
    expect(screen.getByTestId('kpi-energy').textContent).toContain('185,5 Wh');
    expect(screen.getByTestId('chart-activity').querySelector('svg')).toBeTruthy();
    expect(screen.getByTestId('chart-perf').querySelector('svg')).toBeTruthy();

    // Modell-Tabelle
    const models = screen.getByTestId('analytics-models');
    expect(models.textContent).toContain('Langer Kontext');
    expect(models.textContent).toContain('Viele Anfragen');

    // Zeitraum umschalten -> ruft analytics.summary mit neuem Zeitraum auf
    await fireEvent.click(within(screen.getByRole('group', { name: 'Zeitraum' })).getByRole('button', { name: '30 Tage' }));
    await waitFor(() => expect(calls('analytics.summary').some((c) => c.params?.range === '30d')).toBe(true));

    // Modellfilter setzen
    const select = screen.getByLabelText('Modellfilter') as HTMLSelectElement;
    await fireEvent.change(select, { target: { value: 'Langer Kontext' } });
    await waitFor(() => expect(calls('analytics.summary').some((c) => c.params?.model === 'Langer Kontext')).toBe(true));

    // Letzte Anfragen ist standardmäßig aufgeklappt
    expect(screen.getByTestId('analytics-recent').textContent).toContain('/v1/chat/completions');
    await fireEvent.click(within(screen.getByTestId('analytics-recent')).getByRole('button', { name: 'Ausblenden' }));
    expect(screen.getByTestId('analytics-recent').textContent).not.toContain('/v1/chat/completions');
    await fireEvent.click(within(screen.getByTestId('analytics-recent')).getByRole('button', { name: /Anzeigen/ }));
    // STAT-001/AK1: Reasoning-Stufe, Absender und Anfrageart der Anfrage werden mitangezeigt
    expect(screen.getByTestId('analytics-recent').textContent).toContain('high');
    expect(screen.getByTestId('analytics-recent').textContent).toContain('Paperclip');
    expect(screen.getByTestId('analytics-recent').textContent).toContain('Chat · 12 Werkzeuge');
    // Draft-Akzeptanz (MTP/DFlash) wird je Anfrage und in der Übersicht gezeigt
    expect(screen.getByTestId('analytics-recent').textContent).toContain('80,0 %');
    expect(screen.getByTestId('analytics-kpis').textContent).toContain('75,0 %');

    // Spalten lassen sich über die Auswahl mit Häkchen ein- und ausblenden
    await fireEvent.click(within(screen.getByTestId('analytics-recent')).getByRole('button', { name: 'Spalten anzeigen' }));
    await fireEvent.click(screen.getByRole('checkbox', { name: 'Tokens' }));
    expect(screen.getByTestId('analytics-recent').querySelector('thead')?.textContent).not.toContain('Tokens');
    expect(screen.getByTestId('analytics-recent').textContent).not.toContain('420 / 140');
    expect(localStorageStub.getItem('infvr.analytics.recent-columns')).not.toContain('tokens');
    await fireEvent.click(screen.getByRole('checkbox', { name: 'Tokens' }));
    expect(screen.getByTestId('analytics-recent').textContent).toContain('420 / 140');

    // Export (JSON & CSV)
    await fireEvent.click(screen.getByRole('button', { name: 'JSON' }));
    await waitFor(() => expect(createUrl).toHaveBeenCalledTimes(1));
    await fireEvent.click(screen.getByRole('button', { name: 'CSV' }));
    await waitFor(() => expect(createUrl).toHaveBeenCalledTimes(2));
    expect(calls('analytics.export').some((c) => c.params?.format === 'json')).toBe(true);
    expect(calls('analytics.export').some((c) => c.params?.format === 'csv')).toBe(true);

    // Zurücksetzen erst nach Rückfrage
    await fireEvent.click(screen.getByRole('button', { name: 'Zurücksetzen' }));
    const dialog = screen.getByRole('alertdialog');
    expect(dialog.textContent).toContain('Statistik zurücksetzen');
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Alles löschen' }));
    await waitFor(() => expect(calls('analytics.reset').some((c) => c.params?.confirm === true)).toBe(true));
    await waitFor(() => expect(screen.getByTestId('kpi-requests').textContent).toBe('0'));
  });

  it('STAT-004/AK2: Startseite zeigt Heute-Karte mit Sprung zur Statistik; beide Einstellungen sind erreichbar', async () => {
    await open();
    const today = await waitFor(() => screen.getByTestId('today-stats'));
    await waitFor(() => expect(today.textContent).toContain('12'));
    expect(today.textContent).toContain('185,5 Wh');

    // Sprung zu den Statistiken weiter unten auf derselben Seite (SOF-213)
    await fireEvent.click(within(today).getByRole('button', { name: 'Alle Statistiken' }));
    await waitFor(() => expect(screen.getByTestId('analytics-view')).toBeTruthy());
    expect(screen.getByTestId('today-stats')).toBeTruthy();

    // Neue Einstellungen unter Verlauf und Protokolle
    await go('Einstellungen');
    await fireEvent.click(within(screen.getByRole('navigation', { name: 'Themen der Einstellungen' })).getByRole('button', { name: 'Verlauf und Protokolle' }));
    await waitFor(() => expect(screen.getByTestId('setting-analytics_retention_days')).toBeTruthy());
    expect(screen.getByTestId('setting-analytics_include_usage')).toBeTruthy();

    const includeSwitch = within(screen.getByTestId('setting-analytics_include_usage')).getByRole('checkbox');
    await fireEvent.click(includeSwitch);
    await waitFor(() => expect(calls('settings.set').some((c) => c.params?.key === 'analytics_include_usage' && c.params?.value === true)).toBe(true));
  });

  it('STAT-004/AK3: an der Aufbewahrungsfrist steht die aktuell belegte Speichergröße der Statistik', async () => {
    await open();
    await go('Einstellungen');
    await fireEvent.click(within(screen.getByRole('navigation', { name: 'Themen der Einstellungen' })).getByRole('button', { name: 'Verlauf und Protokolle' }));
    const field = await waitFor(() => screen.getByTestId('setting-analytics_retention_days'));
    expect(field.textContent).toContain('Derzeit belegt: 2 KiB');
  });

  it('PROC-015/AK3: Ansicht Server zeigt RAM-Aufteilung (InfVR vs. Engine) und geladene Dateien', async () => {
    await open();
    store.state = { state: 'ready', pid: 2002, started_at_ms: Date.now() - 5000, endpoint_url: 'http://127.0.0.1:8000' };
    await go('Server');
    const head = await waitFor(() => screen.getByTestId('server-head'));
    await waitFor(() => expect(head.textContent).toContain('12.0 GiB'));
    expect(head.textContent).toContain('InfVR (2002)');

    await fireEvent.click(within(screen.getByRole('tablist', { name: 'Werkzeuge' })).getByRole('tab', { name: 'Dateien' }));
    const panel = await waitFor(() => screen.getByTestId('server-files'));
    expect(panel.textContent).toContain('12.0 GiB');
    expect(panel.textContent).toContain('24 MiB');
    expect(panel.textContent).toContain('Qwen3-8B.rad');
    expect(panel.textContent).toContain('server.yaml');
    expect(screen.getByTestId('memory-explanation').textContent).toContain('InfVR selbst nutzt nur ca. 24 MiB RAM');
  });

  it('STAT-003/AK1: Tagesnavigation springt durch die Kalendertage des Zeitraums', async () => {
    await open();
    await waitFor(() => expect(screen.getByTestId('analytics-view')).toBeTruthy());
    await waitFor(() => expect(screen.getByTestId('analytics-day-nav')).toBeTruthy());
    expect(screen.getByTestId('analytics-day-nav').textContent).toContain('Übersicht');
    await fireEvent.click(within(screen.getByTestId('analytics-day-nav')).getByRole('button', { name: 'Vorheriger Tag' }));
    await waitFor(() =>
      expect(calls('analytics.summary').some((c) => typeof c.params?.day === 'number')).toBe(true),
    );
    expect(screen.getByTestId('analytics-day-nav').textContent).toContain('Tag:');
    await fireEvent.click(within(screen.getByTestId('analytics-day-nav')).getByRole('button', { name: 'Zur Übersicht' }));
    await waitFor(() =>
      expect(calls('analytics.summary').some((c) => c.params?.day === undefined)).toBe(true),
    );
  });
});
