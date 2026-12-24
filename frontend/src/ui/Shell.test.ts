// @vitest-environment jsdom
// Neue Oberfläche als Ganzes: Umschalter (UI-011), Aufbau und Wege (UI-012), Verlauf und
// Schaubilder (UI-013). Geöffnet wird immer `App.svelte`, wie im Betrieb.
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { tick } from 'svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { installBackend } from '../test/backend';
import { handlerFor, makeWorld, preset } from '../test/world';

let world = makeWorld();
const backend = installBackend(handlerFor(() => world), undefined, 'new');
const copied: string[] = [];
Object.defineProperty(navigator, 'clipboard', { configurable: true, value: { writeText: async (t: string) => void copied.push(t) } });
globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
};

// jsdom hat hier keinen Speicher der Web-Ansicht
const kept = new Map<string, string>();
const localStorage = { getItem: (k: string) => kept.get(k) ?? null, setItem: (k: string, v: string) => void kept.set(k, v), removeItem: (k: string) => void kept.delete(k), clear: () => kept.clear() } as unknown as Storage;
Object.defineProperty(window, 'localStorage', { configurable: true, value: localStorage });

const { store } = await import('../lib/store.svelte');
const { default: App } = await import('../App.svelte');
const { ui } = await import('./state.svelte');
const { editor } = await import('./draft.svelte');
const { metrics } = await import('./metrics.svelte');

const READY = { state: 'ready', pid: 7, started_at_ms: Date.now() - 65_000, endpoint_url: 'http://127.0.0.1:8001' } as any;
const RUN = { preset_id: 'p1', label: 'Langer Kontext', command_line: 'engine serve', segments: [], settings: {} } as any;
const nav = () => screen.getByRole('navigation', { name: 'Ansichten' });
const go = (name: string) => fireEvent.click(within(nav()).getByRole('button', { name }));
const rpc = (method: string) => backend.calls.filter((c) => c.method === method);

async function open(setup?: () => void) {
  render(App);
  await waitFor(() => expect(store.loaded && store.connected && store.terminalVersion > 0).toBe(true));
  await waitFor(() => expect(store.allPresets().length).toBe(world.presets.length));
  setup?.();
  await tick();
}

beforeEach(() => {
  cleanup();
  world = makeWorld();
  backend.reset();
  copied.length = 0;
  document.documentElement.dataset.ui = 'new';
  store.ui = 'new';
  store.loaded = false;
  store.connected = false;
  store.terminalVersion = 0;
  store.state = { state: 'idle' };
  store.run = null;
  store.error = null;
  store.notices = [];
  store.catalog = null;
  store.selectedPresetId = null;
  store.setupOpen = false;
  store.presets = [];
  editor.draft = null;
  editor.asking = null;
  ui.view = 'start';
  ui.search = false;
  ui.entry = null;
  ui.settings = 'look';
  metrics.rates = [];
});

describe('Umschalter', () => {
  it('UI-011/AK1, UI-011/AK2, UI-011/AK3: „Bisherig“ wechselt sofort, merkt sich die Wahl beim Dienst und führt zurück', async () => {
    await open(() => {
      store.state = READY;
      store.run = RUN;
    });
    expect(document.documentElement.dataset.ui).toBe('new');
    await go('Einstellungen');
    const choice = within(screen.getByTestId('interface'));
    expect(choice.getByRole('button', { name: 'Neu' }).getAttribute('aria-pressed')).toBe('true');
    const terminal = store.terminal;
    await fireEvent.click(choice.getByRole('button', { name: 'Bisherig' }));

    // dieselbe Seite, andere Oberfläche; Server, Terminal und Auswahl stehen im Speicher unverändert
    await waitFor(() => expect(document.querySelector('nav.tabs')).toBeTruthy());
    expect(screen.queryByTestId('slot')).toBeNull();
    expect(document.documentElement.dataset.ui).toBe('classic');
    expect(rpc('settings.set').at(-1)?.params).toEqual({ key: 'interface', value: 'classic' });
    expect(localStorage.getItem('infvr.interface')).toBe('classic');
    expect(store.state).toEqual(READY);
    expect(store.terminal).toBe(terminal);

    // zurück aus den bisherigen Einstellungen
    await fireEvent.click(within(document.querySelector('nav.tabs') as HTMLElement).getByRole('button', { name: /Einstellungen/ }));
    const back = within(await screen.findByTestId('interface'));
    expect(back.getByRole('button', { name: 'Bisherig' }).getAttribute('aria-pressed')).toBe('true');
    await fireEvent.click(back.getByRole('button', { name: 'Neu' }));
    await waitFor(() => expect(screen.getByTestId('slot')).toBeTruthy());
  });

  it('UI-011/AK2: mit ungespeicherten Änderungen wird vorher gefragt', async () => {
    await open();
    await go('Templates');
    await waitFor(() => expect(editor.draft?.id).toBe('p1'));
    editor.draft!.name = 'Geändert';
    await go('Einstellungen');
    await fireEvent.click(within(screen.getByTestId('interface')).getByRole('button', { name: 'Bisherig' }));
    const ask = screen.getByRole('alertdialog');
    expect(ask.textContent).toContain('Geändert');
    expect(store.ui).toBe('new');
    await fireEvent.click(within(ask).getByRole('button', { name: 'Abbrechen' }));
    expect(store.ui).toBe('new');
    await fireEvent.click(within(screen.getByTestId('interface')).getByRole('button', { name: 'Bisherig' }));
    await fireEvent.click(screen.getByRole('button', { name: 'Speichern und umschalten' }));
    await waitFor(() => expect(store.ui).toBe('classic'));
    expect((rpc('presets.save')[0].params as any).preset.name).toBe('Geändert');
  });

  it('UI-011/AK3: es gilt die Wahl des Dienstes, auch wenn der Browser eine andere gemerkt hat', async () => {
    world.settings.interface = 'classic';
    render(App);
    await waitFor(() => expect(document.querySelector('nav.tabs')).toBeTruthy());
    expect(document.documentElement.dataset.ui).toBe('classic');
  });

  it('UI-011/AK4: das Skript im Kopf setzt die gemerkte Wahl, bevor die Anwendung lädt', () => {
    const script = readFileSync(resolve(__dirname, '../../public/theme-init.js'), 'utf8');
    const run = (stored: string | null) => {
      delete document.documentElement.dataset.ui;
      localStorage.clear();
      if (stored) localStorage.setItem('infvr.interface', stored);
      new Function('window', 'document', 'localStorage', script)({}, document, localStorage);
      return document.documentElement.dataset.ui;
    };
    expect(run('classic')).toBe('classic');
    expect(run('new')).toBe('new');
    // ohne gültige Wahl zeichnet die Anwendung erst, wenn der Dienst geantwortet hat
    expect(run(null)).toBeUndefined();
    expect(run('rosa')).toBeUndefined();
  });

  it('UI-011/AK4: ohne gemerkte Wahl steht vor der Antwort des Dienstes keine der beiden da', async () => {
    delete document.documentElement.dataset.ui;
    store.ui = null;
    render(App);
    expect(document.querySelector('nav')).toBeNull();
    await waitFor(() => expect(screen.getByTestId('slot')).toBeTruthy());
  });
});

describe('Rahmen', () => {
  it('UI-012/AK1: die Leiste führt zu jeder Ansicht und markiert die aktuelle', async () => {
    await open();
    expect(within(nav()).getAllByRole('button').map((b) => b.textContent!.trim()).slice(0, 7)).toEqual(['Start', 'Server', 'Templates', 'Modelle', 'Engines', 'Statistik', 'Einstellungen']);
    for (const name of ['Server', 'Templates', 'Modelle', 'Engines', 'Statistik', 'Einstellungen', 'Start']) {
      await go(name);
      expect(screen.getByRole('heading', { level: 1 }).textContent).toBe(name);
      const marked = within(nav()).getAllByRole('button').filter((b) => b.getAttribute('aria-current') === 'page');
      expect(marked.map((b) => b.textContent!.trim())).toEqual([name]);
      expect(marked[0].querySelector('svg')).toBeTruthy();
    }
  });

  it('UI-012/AK2: der Steckplatz nennt in jeder Ansicht Template und Zustand und öffnet „Server“', async () => {
    await open();
    for (const [state, text] of [
      [{ state: 'idle' }, 'leer'],
      [{ state: 'starting', pid: 7, stage: 'lädt Gewichte', started_at_ms: 0 }, 'lädt'],
      [READY, 'bereit'],
      [{ state: 'crashed', exit_code: 1, signal: null, last_error: 'OOM' }, 'abgestürzt'],
    ] as const) {
      store.state = state as any;
      store.run = state.state === 'idle' ? null : RUN;
      await tick();
      const label = screen.getByTestId('slot').getAttribute('aria-label')!;
      expect(label).toContain(text);
      if (state.state !== 'idle') expect(label).toContain('Langer Kontext');
    }
    store.state = READY;
    for (const name of ['Templates', 'Modelle', 'Engines', 'Einstellungen']) {
      await go(name);
      await fireEvent.click(screen.getByTestId('slot'));
      expect(ui.view).toBe('server');
    }
  });

  it('UI-012/AK3: die Adresse steht in jeder Ansicht, ist kopierbar und sagt, ob sie eingeschaltet ist', async () => {
    await open();
    for (const name of ['Server', 'Templates', 'Modelle', 'Engines', 'Statistik', 'Einstellungen', 'Start']) {
      await go(name);
      expect(screen.getByTestId('address').textContent).toBe('http://127.0.0.1:8788/v1');
    }
    await fireEvent.click(screen.getByRole('button', { name: 'Adresse kopieren' }));
    expect(copied).toEqual(['http://127.0.0.1:8788/v1']);
    store.gateway = { ...store.gateway!, enabled: false, address: null } as any;
    await tick();
    expect(screen.getByTestId('address').textContent).toBe('Adresse ist aus');
    expect(screen.getByTestId('gateway-off').textContent).toContain('Anfragen von Clients erreichen kein Modell');
  });

  it('UI-012/AK4: Strg+K findet jede Art von Ziel, per Tastatur, und startet Templates', async () => {
    await open();
    await waitFor(() => expect(store.catalog).toBeTruthy()).catch(() => store.refreshCatalog(false));
    const search = async (text: string) => {
      await fireEvent.keyDown(window, { key: 'k', ctrlKey: true });
      const input = within(screen.getByRole('dialog', { name: 'Suchen' })).getByRole('combobox');
      expect(document.activeElement).toBe(input);
      await fireEvent.input(input, { target: { value: text } });
      return input;
    };
    await fireEvent.keyDown(await search('verlauf'), { key: 'Enter' });
    expect([ui.view, ui.settings]).toEqual(['settings', 'history']);
    await fireEvent.keyDown(await search('nightly'), { key: 'Enter' });
    expect(ui.view).toBe('engines');
    await fireEvent.keyDown(await search('Qwen3-8B'), { key: 'ArrowDown' });
    const groups = screen.getByRole('dialog', { name: 'Suchen' }).textContent!;
    expect(groups).toContain('Modelle');
    expect(groups).toContain('Templates');
    await fireEvent.keyDown(document.activeElement!, { key: 'Escape' });
    expect(screen.queryByRole('dialog', { name: 'Suchen' })).toBeNull();
    await fireEvent.keyDown(await search('viele anfragen'), { key: 'Enter', shiftKey: true });
    await waitFor(() => expect(rpc('server.start').length).toBe(1));
    expect((rpc('server.start')[0].params as any).preset.id).toBe('p2');
  });

  it('UI-012/AK5: Meldungen und Updates stehen mit Zähler an einer Stelle, ein Fehler lässt sich schließen', async () => {
    await open(() => {
      store.notices = [{ text: 'Der Cache wurde geleert', at: Date.parse('2026-12-20T14:30:00') }];
      store.updates = [{ installation_id: 'e1', installed: '1.0.0', available: '1.1.0', update_available: true } as any];
      store.error = 'Port 8001 ist belegt';
    });
    const bell = screen.getByRole('button', { name: '2 Meldungen' });
    await fireEvent.click(bell);
    const panel = screen.getByTestId('notices');
    expect(panel.textContent).toContain('Der Cache wurde geleert');
    expect(panel.textContent).toContain('1.1.0');
    const time = panel.querySelector('time');
    expect(time?.getAttribute('datetime')).toBe(new Date('2026-12-20T14:30:00').toISOString());
    expect(time?.textContent).toBe(new Date('2026-12-20T14:30:00').toLocaleString('de-DE', { dateStyle: 'medium', timeStyle: 'short' }));
    await fireEvent.keyDown(panel, { key: 'Escape' });
    expect(screen.queryByTestId('notices')).toBeNull();
    expect(screen.getByTestId('error').textContent).toContain('Port 8001 ist belegt');
    await fireEvent.click(screen.getByRole('button', { name: 'Meldung schließen' }));
    expect(screen.queryByTestId('error')).toBeNull();
  });

  it('UI-012/AK6: je Zeile höchstens eine beschriftete Aktion, der Rest im Menü mit Tastatur', async () => {
    await open();
    const rows = within(screen.getByTestId('templates')).getAllByRole('listitem');
    expect(rows.length).toBe(2);
    const labelled = (row: HTMLElement) => [...row.querySelectorAll('button')].filter((b) => b.textContent!.trim());
    for (const row of rows) expect(labelled(row).length).toBe(1);
    await go('Engines');
    for (const id of ['e1', 'e2']) expect(labelled(await screen.findByTestId(`engine-${id}`)).length).toBeLessThanOrEqual(1);
    await go('Start');

    const trigger = screen.getByRole('button', { name: 'Weitere Aktionen für „Viele Anfragen“' });
    await fireEvent.click(trigger);
    const menu = screen.getByRole('menu');
    const items = within(menu).getAllByRole('menuitem');
    await waitFor(() => expect(document.activeElement).toBe(items[0]));
    await fireEvent.keyDown(menu, { key: 'ArrowDown' });
    expect(document.activeElement).toBe(items[1]);
    await fireEvent.keyDown(menu, { key: 'End' });
    expect(document.activeElement).toBe(items.at(-1));
    await fireEvent.keyDown(menu, { key: 'Escape' });
    expect(screen.queryByRole('menu')).toBeNull();
    expect(document.activeElement).toBe(trigger);
  });

  it('UI-009/AK4: endet für einen Start ein laufendes Modell, fragt die Oberfläche vorher', async () => {
    await open(() => {
      store.state = READY;
      store.run = RUN;
    });
    await fireEvent.click(screen.getByRole('button', { name: '„Viele Anfragen“ starten' }));
    const ask = screen.getByRole('alertdialog');
    expect(ask.textContent).toContain('Langer Kontext');
    expect(rpc('server.restart')).toEqual([]);
    await fireEvent.click(within(ask).getByRole('button', { name: 'Beenden und starten' }));
    await waitFor(() => expect(rpc('server.restart').length).toBe(1));
    expect((rpc('server.restart')[0].params as any).preset.id).toBe('p2');
  });
});

describe('Templates', () => {
  const openTemplates = async () => {
    await open();
    await go('Templates');
    await waitFor(() => expect(editor.schema).toBeTruthy());
  };
  const name = () => screen.getByRole('textbox', { name: 'Name des Templates' }) as HTMLInputElement;

  it('UI-012/AK7: Änderungen überleben den Wechsel der Ansicht und stehen in der Leiste', async () => {
    await openTemplates();
    expect(screen.queryByTestId('savebar')).toBeNull();
    await fireEvent.input(name(), { target: { value: 'Neuer Name' } });
    expect(screen.getByTestId('savebar').textContent).toContain('Ungespeicherte Änderungen');
    await go('Start');
    await go('Templates');
    expect(name().value).toBe('Neuer Name');
    await fireEvent.click(screen.getByRole('button', { name: 'Verwerfen' }));
    expect(name().value).toBe('Langer Kontext');
    expect(screen.queryByTestId('savebar')).toBeNull();

    await fireEvent.input(name(), { target: { value: 'Neuer Name' } });
    await fireEvent.click(screen.getByRole('button', { name: 'Speichern' }));
    await waitFor(() => expect(screen.queryByTestId('savebar')).toBeNull());
    expect((rpc('presets.save')[0].params as any).preset).toMatchObject({ id: 'p1', name: 'Neuer Name' });
  });

  it('UI-012/AK7: ein abgelehntes Speichern lässt die Eingaben stehen', async () => {
    await openTemplates();
    world.saveError = 'Den Modellnamen trägt schon ein anderes Template';
    await fireEvent.input(name(), { target: { value: 'Neuer Name' } });
    await fireEvent.click(screen.getByRole('button', { name: 'Speichern' }));
    await waitFor(() => expect(screen.getByTestId('error').textContent).toContain('trägt schon'));
    expect(name().value).toBe('Neuer Name');
    expect(screen.getByTestId('savebar')).toBeTruthy();
  });

  it('UI-012/AK7: wer ein anderes Template wählt, wird vorher gefragt', async () => {
    await openTemplates();
    await fireEvent.input(name(), { target: { value: 'Neuer Name' } });
    const other = () => within(screen.getByRole('complementary', { name: 'Templates' })).getByRole('button', { name: /Viele Anfragen/ });
    await fireEvent.click(other());
    let ask = screen.getByRole('alertdialog');
    await fireEvent.click(within(ask).getByRole('button', { name: 'Abbrechen' }));
    expect(name().value).toBe('Neuer Name');
    expect(store.selectedPresetId).toBe('p1');
    await fireEvent.click(other());
    ask = screen.getByRole('alertdialog');
    await fireEvent.click(within(ask).getByRole('button', { name: 'Verwerfen' }));
    await waitFor(() => expect(name().value).toBe('Viele Anfragen'));
  });

  it('UI-012/AK8: Gruppen-Navigation zeigt je Gruppe nur deren Flags, mit Zahl geänderter Werte, Suche und Filter', async () => {
    await openTemplates();
    await fireEvent.click(screen.getByRole('tab', { name: /Parameter/ }));
    const nav = within(screen.getByRole('navigation', { name: 'Parametergruppen' }));
    const netzBtn = nav.getByRole('button', { name: /Netz/ });
    const speicherBtn = nav.getByRole('button', { name: /Speicher/ });
    expect(netzBtn.textContent).toContain('1 geändert');
    expect(speicherBtn.textContent).not.toContain('geändert');
    const names = () => [...document.querySelectorAll('.param .name')].map((n) => n.textContent);
    // Erste Gruppe ist gewählt: nur deren Flags stehen rechts.
    expect(netzBtn.getAttribute('aria-current')).toBe('true');
    expect(names()).toEqual(['--port', '--host']);

    // Klick auf eine andere Gruppe ersetzt die rechte Liste.
    await fireEvent.click(speicherBtn);
    expect(speicherBtn.getAttribute('aria-current')).toBe('true');
    expect(names()).toEqual(['--max-model-len']);
    await fireEvent.click(netzBtn);
    expect(names()).toEqual(['--port', '--host']);

    // Die Suche filtert innerhalb der gewählten Gruppe; Gruppen ohne Treffer fallen aus der Navigation.
    await fireEvent.input(screen.getByRole('searchbox', { name: 'Parameter suchen' }), { target: { value: 'adresse' } });
    expect(names()).toEqual(['--host']);
    expect(nav.queryByRole('button', { name: /Speicher/ })).toBeNull();
    await fireEvent.input(screen.getByRole('searchbox', { name: 'Parameter suchen' }), { target: { value: '' } });
    await fireEvent.click(screen.getByRole('checkbox', { name: 'nur geänderte' }));
    expect(names()).toEqual(['--port']);
  });

  it('E-051: Favoriten stehen als Duplikat ganz oben in der Navigation und gelten über Templates hinweg', async () => {
    localStorage.removeItem('infvr.favorites');
    await openTemplates();
    await fireEvent.click(screen.getByRole('tab', { name: /Parameter/ }));
    const nav = within(screen.getByRole('navigation', { name: 'Parametergruppen' }));
    const names = () => [...document.querySelectorAll('.param .name')].map((n) => n.textContent);
    expect(nav.queryByRole('button', { name: /Favoriten/ })).toBeNull();
    expect(names()).toEqual(['--port', '--host']);

    // Erstes Flag (Port) markieren: Favoriten erscheinen ganz oben, die Kopfzahl zählt nicht doppelt.
    await fireEvent.click(screen.getAllByRole('button', { name: 'Als Favorit markieren' })[0]);
    await waitFor(() => expect(nav.getByRole('button', { name: /Favoriten/ })).toBeTruthy());
    expect(nav.getAllByRole('button').map((b) => b.textContent)).toHaveLength(3);
    expect(nav.getAllByRole('button')[0].textContent).toContain('Favoriten');
    expect(document.querySelector('.meta-bar')?.textContent).toContain('1 geändert');
    expect(localStorage.getItem('infvr.favorites')).toBe(JSON.stringify(['e1::--port']));

    // Favoriten zeigen nur das markierte Flag; eine Änderung dort gilt im Original.
    await fireEvent.click(nav.getByRole('button', { name: /Favoriten/ }));
    expect(names()).toEqual(['--port']);
    const input = await waitFor(() => screen.getByDisplayValue('8001'));
    await fireEvent.input(input, { target: { value: '9001' } });
    await fireEvent.change(input);
    await waitFor(() => expect(editor.draft?.settings.values['--port']).toBe(9001));
    await fireEvent.click(nav.getByRole('button', { name: /Netz/ }));
    expect(screen.getByDisplayValue('9001')).toBeTruthy();

    // Wechsel ins Template der anderen Engine: die Markierung gilt nur für ihre Engine.
    const other = () => within(screen.getByRole('complementary', { name: 'Templates' })).getByRole('button', { name: /Viele Anfragen/ });
    await fireEvent.click(other());
    await fireEvent.click(within(screen.getByRole('alertdialog')).getByRole('button', { name: 'Verwerfen' }));
    await waitFor(() => expect(editor.draft?.id).toBe('p2'));
    await fireEvent.click(screen.getByRole('tab', { name: /Parameter/ }));
    await waitFor(() => expect(nav.queryByRole('button', { name: /Favoriten/ })).toBeNull());
    // Zurück zum Template der ersten Engine: die Markierung ist wieder da (geteilte Favoriten).
    await fireEvent.click(within(screen.getByRole('complementary', { name: 'Templates' })).getByRole('button', { name: /Langer Kontext/ }));
    await waitFor(() => expect(editor.draft?.id).toBe('p1'));
    await fireEvent.click(screen.getByRole('tab', { name: /Parameter/ }));
    await waitFor(() => expect(nav.getByRole('button', { name: /Favoriten/ })).toBeTruthy());
    await fireEvent.click(nav.getByRole('button', { name: /Favoriten/ }));
    expect(names()).toEqual(['--port']);
    expect(screen.getByRole('button', { name: 'Favorit entfernen' })).toBeTruthy();

    // Entfernen lässt den Abschnitt verschwinden.
    await fireEvent.click(screen.getByRole('button', { name: 'Favorit entfernen' }));
    await waitFor(() => expect(nav.queryByRole('button', { name: /Favoriten/ })).toBeNull());
    expect(localStorage.getItem('infvr.favorites')).toBe('[]');
  });

  it('E-052: Flag-Karte zeigt lesbaren Namen und Ein-Satz-Zusammenfassung; die ?-Erklärung öffnet sich in der Gruppe', async () => {
    await openTemplates();
    await fireEvent.click(screen.getByRole('tab', { name: /Parameter/ }));
    expect(screen.getByText('Port')).toBeTruthy();
    expect(screen.getByText('Port des Servers.')).toBeTruthy();
    expect(screen.getByText('Host')).toBeTruthy();
    expect(screen.getByText('Adresse.')).toBeTruthy();
    await fireEvent.click(screen.getByRole('button', { name: 'Erklärung zu --port' }));
    expect(screen.getByText('Was es bewirkt')).toBeTruthy();
    expect(screen.getByText('16000')).toBeTruthy();
    expect(screen.getByText(/Keine Empfehlung hinterlegt/)).toBeTruthy();
    await fireEvent.click(screen.getByRole('button', { name: 'Erklärung schließen' }));
    expect(screen.queryByText('Was es bewirkt')).toBeNull();
  });

  it('E-053: ?-Erklärung in der Gruppe nennt Gebrauchsfall, Eingabe und Beispielhinweise', async () => {
    await openTemplates();
    await fireEvent.click(screen.getByRole('tab', { name: /Parameter/ }));
    await fireEvent.click(screen.getByRole('button', { name: 'Erklärung zu --port' }));
    expect(screen.getByText('Auf einen Blick')).toBeTruthy();
    expect(screen.getByText('Gebrauchsfall')).toBeTruthy();
    expect(screen.getAllByText('Netz').length).toBeGreaterThan(1);
    expect(screen.getByText('Ganzzahl')).toBeTruthy();
    expect(screen.getByText('Eine Ganzzahl eingeben; ein leeres Feld lässt den Standard der Engine gelten.')).toBeTruthy();
    expect(screen.getByText(/doppelt so groß wie der Standard/)).toBeTruthy();
    expect(screen.getByText(/Der aktuelle Wert weicht vom Standard ab/)).toBeTruthy();
    await fireEvent.click(screen.getByRole('button', { name: 'Erklärung schließen' }));
    expect(screen.queryByText('Auf einen Blick')).toBeNull();
  });

  it('Templates-Seitenleiste gliedert eigene und Standard-Templates in einklappbare Modellkarten', async () => {
    await openTemplates();
    const sidebar = within(screen.getByRole('complementary', { name: 'Templates' }));
    const ownSection = within(sidebar.getByTestId('own-templates'));
    const stdSection = within(sidebar.getByTestId('standards'));

    // Qwen3-8B trägt je Engine eine eigene Karte; jede zeigt nur die Templates ihrer Engine
    const ownGroups = ownSection.getAllByTestId('engine-group');
    expect(ownGroups).toHaveLength(2);
    const firstEngine = within(ownGroups[0]);
    const ownModelToggle = firstEngine.getByRole('button', { name: /Qwen3-8B/ });
    expect(ownModelToggle.getAttribute('aria-expanded')).toBe('true');
    expect(firstEngine.getByRole('button', { name: /Langer Kontext/ })).toBeTruthy();
    expect(within(ownGroups[1]).getByRole('button', { name: /Viele Anfragen/ })).toBeTruthy();

    // Modellkarte einklappen blendet nur die Templates dieser Karte aus und lässt sich wieder öffnen
    await fireEvent.click(ownModelToggle);
    expect(ownModelToggle.getAttribute('aria-expanded')).toBe('false');
    expect(firstEngine.queryByRole('button', { name: /Langer Kontext/ })).toBeNull();
    expect(within(ownGroups[1]).getByRole('button', { name: /Viele Anfragen/ })).toBeTruthy();
    await fireEvent.click(ownModelToggle);
    expect(firstEngine.getByRole('button', { name: /Langer Kontext/ })).toBeTruthy();

    // Standard-Templates stehen getrennt in eigenen einklappbaren Karten
    const stdModelToggle = stdSection.getByRole('button', { name: /Qwen3-8B/ });
    expect(stdModelToggle.getAttribute('aria-expanded')).toBe('true');
    await fireEvent.click(stdModelToggle);
    expect(stdModelToggle.getAttribute('aria-expanded')).toBe('false');
  });

  it('Templates-Seitenleiste fasst die Modellkarten zusätzlich nach Engine zusammen', async () => {
    // Ein zweites Standard-Template auf der zweiten Engine, bevor die Ansicht lädt
    world.standards.push({
      preset: preset('s2', 'Qwen schnell', 'qwen-fast', { engine_id: 'e2' }),
      model: 'Qwen3-8B',
      model_name: 'qwen-fast',
      taken_by: null,
      purpose: 'Für schnelle Antworten.',
      checked: false,
      source: 'Vorlage',
      notes: [],
    });
    await openTemplates();
    const sidebar = within(screen.getByRole('complementary', { name: 'Templates' }));
    const ownSection = within(sidebar.getByTestId('own-templates'));
    const stdSection = within(sidebar.getByTestId('standards'));

    // Eine Gruppe je Engine, beschriftet, in der Reihenfolge der Engines
    const ownGroups = ownSection.getAllByTestId('engine-group');
    expect(ownGroups.map((g) => g.querySelector('.engine-head')?.textContent)).toEqual(['vLLM stabil', 'vLLM Nightly']);

    // Die Gruppe ist nur Kennzeichnung: kein Einklapp-Steuerungsbutton, keine aria-expanded
    for (const g of ownGroups) {
      const head = g.querySelector('.engine-head');
      expect(head?.tagName).toBe('DIV');
      expect(head?.querySelector('button')).toBeNull();
      expect(head?.hasAttribute('aria-expanded')).toBe(false);
    }

    // Ein Standard-Template der zweiten Engine steht in ihrer eigenen Engine-Gruppe
    const stdGroups = stdSection.getAllByTestId('engine-group');
    expect(stdGroups).toHaveLength(2);
    expect(stdGroups.map((g) => g.querySelector('.engine-head')?.textContent)).toEqual(['vLLM stabil', 'vLLM Nightly']);
    expect(within(stdGroups[0]).getByRole('button', { name: /Qwen ausgewogen/ })).toBeTruthy();
    expect(within(stdGroups[0]).queryByRole('button', { name: /Qwen schnell/ })).toBeNull();
    expect(within(stdGroups[1]).getByRole('button', { name: /Qwen schnell/ })).toBeTruthy();
    expect(within(stdGroups[1]).queryByRole('button', { name: /Qwen ausgewogen/ })).toBeNull();

    // Die Suche filtert vor dem Gruppieren: ohne Treffer fällt die Engine-Gruppe weg
    const search = sidebar.getByRole('searchbox', { name: 'Templates suchen' });
    await fireEvent.input(search, { target: { value: 'Langer Kontext' } });
    await waitFor(() => expect(ownSection.queryAllByTestId('engine-group')).toHaveLength(1));
    expect(ownSection.queryByText('vLLM Nightly')).toBeNull();
    expect(ownSection.getByRole('button', { name: /Langer Kontext/ })).toBeTruthy();
    await fireEvent.input(search, { target: { value: '' } });
    await waitFor(() => expect(ownSection.getAllByTestId('engine-group')).toHaveLength(2));
  });

  it('CMD-010/AK3: ein Standard-Template lässt sich nur unter neuem Namen speichern', async () => {
    await openTemplates();
    store.selectedPresetId = 's1';
    await waitFor(() => expect(screen.getByTestId('standard-badge')).toBeTruthy());
    expect(screen.queryByRole('textbox', { name: 'Name des Templates' })).toBeNull();
    editor.set('--port', 9000);
    await tick();
    const bar = within(screen.getByTestId('savebar'));
    expect(bar.queryByRole('button', { name: 'Speichern' })).toBeNull();
    await fireEvent.click(bar.getByRole('button', { name: 'Speichern unter …' }));
    await fireEvent.click(within(screen.getByTestId('save-as')).getByRole('button', { name: 'Speichern' }));
    await waitFor(() => expect(rpc('presets.save').length).toBe(1));
    const saved = (rpc('presets.save')[0].params as any).preset;
    expect(saved.id).not.toBe('s1');
    expect(saved.settings.values['--port']).toBe(9000);
    await waitFor(() => expect(editor.draft?.id).toBe(saved.id));
    expect(editor.dirty).toBe(false);
  });

  it('CMD-010/AK4: die Startseite nennt bei Standard-Templates das Modell', async () => {
    world.standards[0].preset.name = 'Vorgaben der Engine';
    await open();
    const row = within(screen.getByTestId('standard-names')).getByTestId('template-s1');
    expect(row.textContent).toContain('Vorgaben der Engine, Qwen3-8B, vLLM stabil');
    // eigene Templates tragen einen eigenen Namen und bleiben kurz
    expect(screen.getByTestId('template-p1').textContent).toContain('Langer Kontext, vLLM stabil');
  });

  it('CMD-010/AK6: ohne eigenes Template öffnet „Templates“ das erste Standard-Template', async () => {
    world.presets = [];
    await open();
    await go('Templates');
    await waitFor(() => expect(editor.draft?.id).toBe('s1'));
    expect(screen.getByTestId('standard-badge')).toBeTruthy();
  });

  it('MDL-011/AK2, UI-012/AK7: aus einem Modell entsteht ein neues Template mit vorbelegtem Modell', async () => {
    await openTemplates();
    store.newPresetFor('e2', '/m/Anderes', 'c9');
    await waitFor(() => expect(editor.draft?.settings.model_ref).toBe('/m/Anderes'));
    expect(editor.draft?.engine_id).toBe('e2');
    expect(editor.isNew).toBe(true);
    expect(screen.getByTestId('savebar').textContent).toContain('Noch nicht gespeichert');
    // UI-012/AK7: auch das angefangene überlebt den Wechsel der Ansicht
    await go('Start');
    await go('Templates');
    expect(editor.draft?.settings.model_ref).toBe('/m/Anderes');
    expect(screen.queryByRole('alertdialog')).toBeNull();
  });

  it('CMD-011/AK1, AK2, AK4: Templates vergleichen zeigt Unterschiede, filtert, tauscht und schließt mit Escape', async () => {
    world.presets[0].settings.values = { '--port': 8001, '--max-model-len': 160000 };
    world.presets[1].settings.values = { '--port': 8001, '--max-model-len': 81920 };
    await openTemplates();

    await fireEvent.click(screen.getByRole('button', { name: 'Vergleichen' }));
    const dialog = screen.getByRole('dialog', { name: 'Templates vergleichen' });
    const leftSelect = within(dialog).getByLabelText('Linkes Template') as HTMLSelectElement;
    const rightSelect = within(dialog).getByLabelText('Rechtes Template') as HTMLSelectElement;
    expect(leftSelect.value).toBe('p1');
    expect(rightSelect.value).toBe('p2');

    // Vorgabe: nur Unterschiede → --max-model-len sichtbar, gleiches --port ausgeblendet.
    expect(within(dialog).getByTestId('compare-row-param:--max-model-len').textContent).toContain('160000');
    expect(within(dialog).getByTestId('compare-row-param:--max-model-len').textContent).toContain('81920');
    expect(within(dialog).queryByTestId('compare-row-param:--port')).toBeNull();

    // Filter abschalten zeigt auch gleiche Werte.
    await fireEvent.click(within(dialog).getByRole('checkbox', { name: 'nur Unterschiede' }));
    expect(within(dialog).getByTestId('compare-row-param:--port')).toBeTruthy();

    // Suche grenzt auf Treffer ein.
    await fireEvent.input(within(dialog).getByRole('searchbox', { name: 'Parameter filtern' }), { target: { value: 'max-model' } });
    expect(within(dialog).queryByTestId('compare-row-param:--port')).toBeNull();
    expect(within(dialog).getByTestId('compare-row-param:--max-model-len')).toBeTruthy();

    // Tauschen vertauscht links und rechts.
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Links und rechts tauschen' }));
    expect(leftSelect.value).toBe('p2');
    expect(rightSelect.value).toBe('p1');

    // Escape schließt den Vergleich.
    await fireEvent.keyDown(window, { key: 'Escape' });
    expect(screen.queryByRole('dialog', { name: 'Templates vergleichen' })).toBeNull();
  });
});

describe('Einstellungen', () => {
  it('UI-012/AK9: nach Themen, mit festem Modellnamen, Wächter, GPU-Freigabe und Reserve', async () => {
    await open();
    await go('Einstellungen');
    const topic = (n: string) => fireEvent.click(within(screen.getByRole('navigation', { name: 'Themen der Einstellungen' })).getByRole('button', { name: n }));
    const there = async (...keys: string[]) => {
      for (const k of keys) expect(await screen.findByTestId(`setting-${k}`)).toBeTruthy();
    };
    await topic('Modell-Endpunkt');
    await there('gateway_fixed_name', 'gateway_active_name', 'gateway_port', 'gateway_idle_s');
    await topic('Ordner');
    await there('download_reserve_gb');
    await topic('Wächter');
    await there('stall_after_s', 'stall_gpu_idle_percent', 'stall_restart', 'stall_restart_window_s', 'gpu_release_wait_s', 'gpu_release_tolerance_mib', 'gpu_release_on_timeout');

    const field = within(screen.getByTestId('setting-stall_after_s'));
    await fireEvent.change(field.getByRole('spinbutton'), { target: { value: '120' } });
    await waitFor(() => expect(rpc('settings.set').at(-1)?.params).toEqual({ key: 'stall_after_s', value: 120 }));
    await fireEvent.change(field.getByRole('spinbutton'), { target: { value: '1' } });
    await waitFor(() => expect(field.getByRole('alert').textContent).toContain('5 bis 3600'));
    await fireEvent.click(screen.getByRole('button', { name: 'Trotzdem starten' }));
    await waitFor(() => expect(rpc('settings.set').at(-1)?.params).toEqual({ key: 'gpu_release_on_timeout', value: 'start' }));
  });
});

describe('Gestaltung', () => {
  it('UI-013/AK2: ohne geladenes Modell trägt kein Element den Verlauf', async () => {
    await open();
    const live = () => [...document.querySelectorAll('.ready, .live')];
    for (const name of ['Start', 'Server', 'Modelle', 'Engines']) {
      await go(name);
      expect(live(), name).toEqual([]);
    }
    store.state = READY;
    store.run = RUN;
    await go('Start');
    expect(screen.getByTestId('loaded').classList.contains('ready')).toBe(true);
    expect(screen.getByTestId('slot').querySelector('.ready')).toBeTruthy();
    // in der Liste nur die Zeile des geladenen Templates
    const marked = [...screen.getByTestId('templates').querySelectorAll('li')].filter((l) => l.querySelector('.mark.ready'));
    expect(marked.map((l) => l.dataset.testid)).toEqual(['template-p1']);
  });

  it('UI-013/AK4: Schaubilder nennen gemessene Werte als Text und sagen sonst „nicht verfügbar“', async () => {
    await open(() => {
      store.state = READY;
      store.run = RUN;
    });
    await waitFor(() => expect(screen.getByTestId('gpu-memory').textContent).toContain('25'));
    expect(screen.getByTestId('gpu-memory').textContent).toContain('8.0 GiB');
    expect(screen.getByTestId('gpu-load').textContent).toContain('63');
    expect(screen.getByTestId('gpu-load').textContent).toContain('52 °C');
    await waitFor(() => expect(screen.getByTestId('throughput').textContent).toContain('180'), { timeout: 5000 });

    metrics.telemetry = { samples: 1, notes: [], gpus: [{ ...world.telemetry.gpus[0], vram_used_bytes: null, utilization_pct: null, temperature_c: null, power_w: null }] } as any;
    metrics.throughput = { available: false, tokens_per_s: null, metric: null, note: 'die Engine nennt keine Kennzahl' } as any;
    await tick();
    expect(screen.getByTestId('gpu-memory').textContent).toContain('nicht verfügbar');
    expect(screen.getByTestId('gpu-load').textContent).toContain('nicht verfügbar');
    expect(screen.getByTestId('loaded').textContent).toContain('Durchsatz nicht verfügbar: die Engine nennt keine Kennzahl');
  });

  it('UI-013/AK7: mit geladenem Server zerlegt der Ring das Belegte in Modell, Drafter, Vision und Kontext', async () => {
    world.serverInspection.files = [
      { path: '/m/Qwen3-8B-Q4_K_M.gguf', kind: 'model', size_bytes: 4 * 1024 ** 3, source: 'Modell-Datei (geladen)' },
      { path: '/m/draft-0.6B.gguf', kind: 'model', size_bytes: 1 * 1024 ** 3, source: 'Modell-Datei (Parameter)' },
      { path: '/m/mmproj-Qwen3-f16.gguf', kind: 'model', size_bytes: 1 * 1024 ** 3, source: 'Modell-Datei (Parameter)' },
    ];
    await open(() => {
      store.state = READY;
      store.run = {
        ...RUN,
        settings: {
          model_ref: '/m/Qwen3-8B-Q4_K_M.gguf',
          values: { '--model-draft': '/m/draft-0.6B.gguf', '--mmproj': '/m/mmproj-Qwen3-f16.gguf' },
          env: {},
          raw_extra: [],
          secret_env: {},
        },
      };
    });
    const breakdown = await waitFor(() => {
      const el = screen.getByTestId('gpu-breakdown');
      // Der Kontext-Anteil erscheint erst, wenn die gemessene Länge vorliegt
      expect(el.textContent).toContain('Kontext & Puffer');
      return el;
    }, { timeout: 5000 });
    expect(breakdown.textContent).toContain('4.0 GiB');
    expect(breakdown.textContent).toContain('Drafter');
    expect(breakdown.textContent).toContain('Vision');
    expect(breakdown.textContent).toContain('Kontext & Puffer');
    expect(breakdown.textContent).toContain('2.0 GiB');
    expect(breakdown.textContent).toContain('Frei');
    expect(screen.getByTestId('gpu-memory').textContent).toContain('Kontext gemessen');
  });

  it('UI-013/AK7: mit Radiance zerlegt der Ring über models[<id>].model und die gemeldete KV-Cache-Belegung', async () => {
    world.context = { available: true, min_tokens: 81920, max_tokens: 81920, slots: 1, source: '/v1/models', note: null } as any;
    world.kvCache = { available: true, kv_bytes: 2 * 1024 ** 3, kv_tokens: 81920, source: '/metrics', note: null } as any;
    world.serverInspection.files = [
      { path: '/m/qwen3.8-27b.rad', kind: 'model', size_bytes: 5 * 1024 ** 3, source: 'Modell-Datei (geladen)' },
    ];
    await open(() => {
      store.state = READY;
      store.run = {
        ...RUN,
        settings: {
          model_ref: 'owner/qwen3.8-27b',
          values: { 'models[qwen].model': '/m/qwen3.8-27b.rad' },
          env: {},
          raw_extra: [],
          secret_env: {},
        },
      };
    });
    const breakdown = await waitFor(() => {
      const el = screen.getByTestId('gpu-breakdown');
      expect(el.textContent).toContain('KV-Cache');
      return el;
    }, { timeout: 5000 });
    expect(breakdown.textContent).toContain('5.0 GiB');
    expect(breakdown.textContent).toContain('2.0 GiB');
    expect(breakdown.textContent).toContain('Puffer & Treiber');
    expect(breakdown.textContent).toContain('Frei');
    expect(breakdown.textContent).not.toContain('Sonstiges');
    expect(screen.getByTestId('gpu-memory').textContent).toContain('KV-Cache gemeldet');
  });

  it('UI-013/AK4: ein neuer Lauf zeigt keine Werte des vorigen', async () => {
    await open(() => {
      store.state = READY;
      store.run = RUN;
    });
    await waitFor(() => expect(metrics.rates.length).toBeGreaterThan(1), { timeout: 8000 });
    expect(screen.getByTestId('loaded').querySelector('.plot')).toBeTruthy();
    store.state = { ...READY, pid: 8 };
    await tick();
    expect(screen.getByTestId('loaded').querySelector('.plot')).toBeNull();
    expect(screen.getByTestId('throughput').textContent).toContain('wird gemessen');
  });

  it('PROC-005/AK1: Absturzkarte auf Start und Server bietet Template bearbeiten; Server zeigt config_file; Templates zeigt Laufzustand', async () => {
    await open(() => {
      store.state = { state: 'crashed', exit_code: 1, signal: null, last_error: 'E --kv-cache-dtype fp8: unsupported' };
      store.run = { ...RUN, config_file: 'models:\n  qwen3.8-27b:\n    kv-cache-dtype: "i8"\n' };
    });
    const loaded = screen.getByTestId('loaded');
    expect(loaded.textContent).toContain('E --kv-cache-dtype fp8: unsupported');
    expect(within(loaded).getByRole('button', { name: 'Template bearbeiten' })).toBeTruthy();

    // Server zeigt ebenfalls Template bearbeiten im Kopf und config_file unter Parameter
    await go('Server');
    const head = screen.getByTestId('server-head');
    expect(within(head).getByRole('button', { name: 'Template bearbeiten' })).toBeTruthy();
    await fireEvent.click(screen.getByRole('tab', { name: 'Parameter' }));
    expect(screen.getByTestId('server-config').textContent).toContain('kv-cache-dtype: "i8"');

    // Klick auf Template bearbeiten öffnet Templates mit direkter Absturzleiste
    await fireEvent.click(within(head).getByRole('button', { name: 'Template bearbeiten' }));
    await waitFor(() => expect(screen.getByTestId('editor')).toBeTruthy());
    const banner = screen.getByTestId('template-run-status');
    expect(banner.textContent).toContain('E --kv-cache-dtype fp8: unsupported');
    expect(within(banner).getByRole('button', { name: 'Ausgabe ansehen' })).toBeTruthy();
  });

  it('START-008/AK1 (E-044): Systemprüfung klappt Weitere Engines & Varianten ein', async () => {
    await open();
    world.systemCheck = {
      items: [
        {
          area: 'Rechner',
          title: 'Container-Laufzeit docker',
          status: 'info',
          detail: 'Docker Desktop',
          remedy: 'Wechseln',
          fix: { engine: 'rechner', prereq: 'docker-engine', label: 'Zur Docker Engine wechseln', command: 'docker context use default' },
        },
        { area: 'Weitere Engines & Varianten', title: 'Paiton · Kernel 7.0.x meiden', status: 'info', detail: 'passt nicht · Hinweis', remedy: 'Paiton' },
      ],
      text: 'Bericht',
    };
    await go('Einstellungen');
    await fireEvent.click(screen.getByRole('button', { name: 'Systemprüfung' }));
    await fireEvent.click(screen.getByRole('button', { name: 'Prüfen' }));
    const other = await waitFor(() => screen.getByTestId('other-prereqs'));
    expect(other.hasAttribute('open')).toBe(false);
    expect(other.textContent).toContain('Weitere Engines & Varianten');
    expect(other.textContent).toContain('Paiton · Kernel 7.0.x meiden');
  });

  it('DIST-022/AK3: zeigt Projektversion oben unter dem Logo und kopierbar mit Bau-Revision in den Einstellungen', async () => {
    await open();
    const badge = await waitFor(() => screen.getByTestId('app-version-badge'));
    expect(badge.textContent?.trim()).toBe('v0.2.0');
    expect(badge.getAttribute('title')).toContain('InfVR 0.2.0 (0708cdf) · Server-Modus');
    // Direkt oben unter dem Logo, vor dem Steckplatz, damit sie nicht abgeschnitten wird.
    const slot = screen.getByTestId('slot');
    expect(badge.compareDocumentPosition(slot) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();

    await fireEvent.click(badge);
    expect(ui.view).toBe('settings');
    expect(screen.getByTestId('settings-version').textContent).toContain('InfVR 0.2.0 (0708cdf) · Server-Modus');
    const row = await waitFor(() => screen.getByTestId('app-version'));
    expect(row.textContent).toContain('InfVR 0.2.0 (0708cdf) · Server-Modus');
    expect(within(row).getByRole('button', { name: 'Version kopieren' })).toBeTruthy();

    // Auch unter „Updates“ sichtbar und kopierbar
    await fireEvent.click(screen.getByRole('button', { name: 'Updates' }));
    const updatesRow = await waitFor(() => screen.getByTestId('app-version'));
    expect(updatesRow.textContent).toContain('InfVR 0.2.0 (0708cdf) · Server-Modus');
    expect(within(updatesRow).getByRole('button', { name: 'Version kopieren' })).toBeTruthy();
  });
});

vi.setConfig({ testTimeout: 30_000 });
