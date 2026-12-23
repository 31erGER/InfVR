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

// START-008: Punkt mit Knopf „Installieren“
const withFix: SystemReport = {
  items: [
    {
      area: 'Voraussetzungen',
      title: 'Radiance · CMake',
      status: 'warning',
      detail: 'fehlt, verlangt >= 3.21 · nötig für den Bezug über InfVR, nur Variante „Aus dem Quellcode“',
      remedy: 'sudo apt install cmake',
      fix: { engine: 'radiance', prereq: 'cmake', label: 'Installieren', command: 'sudo apt install cmake' },
    },
    {
      area: 'Voraussetzungen',
      title: 'Radiance · Ninja',
      status: 'error',
      detail: 'fehlt · nötig für den Start',
      remedy: 'sudo apt install ninja-build',
      fix: { engine: 'radiance', prereq: 'ninja', label: 'Installieren', command: 'sudo apt install ninja-build', unavailable: 'kein Bildschirm erreichbar' },
    },
    {
      area: 'Rechner',
      title: 'Container-Laufzeit docker',
      status: 'warning',
      detail: 'Version 29.1.3 · Docker Desktop',
      remedy: 'Docker Engine der Distribution verwenden (etwa `docker context use default`); siehe https://docs.docker.com/engine/install/',
      fix: { engine: 'rechner', prereq: 'docker-engine', label: 'Zur Docker Engine wechseln', command: 'docker --context default version && docker context use default' },
    },
    { area: 'Engines', title: 'Installationen', status: 'info', detail: 'noch keine Engine registriert', remedy: null, view: { view: 'engines', label: 'Engine beziehen' } },
    { area: 'Ports', title: '8000', status: 'ok', detail: 'frei', remedy: null },
  ],
  text: '',
};
let current: SystemReport = report;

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
          analytics_retention_days: 90,
          setup_guide: params?.key === 'setup_guide' ? params.value : 'guide',
          appearance: params?.key === 'appearance' ? params.value : 'system',
        },
        describe_ring: 'etwa 1,0 MB',
        analytics_storage_bytes: 2048,
        estimate: { ring_typical_bytes: 1, ring_max_bytes: 2 },
      };
    case 'secrets.list':
      return secrets;
    case 'system.check':
      return current;
    case 'system.fix':
      return { terminal: 'gnome-terminal', command: 'sudo apt install cmake' };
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
  current = report;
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

  it('START-008/AK2, AK4, AK6: „Installieren“ öffnet ein Terminal mit dem Befehl, die Anfrage nennt nur Engine und Voraussetzung; zurück im Fenster wird erneut geprüft', async () => {
    current = withFix;
    render(Settings);
    const card = await waitFor(() => screen.getByTestId('system-check'));
    await fireEvent.click(within(card).getByRole('button', { name: 'Prüfen' }));
    const rows = await waitFor(() => within(card).getAllByTestId('fix'));
    expect(rows[0].textContent).toContain('sudo apt install cmake');
    // Befehl steht einmal, nicht zusätzlich als Abhilfe
    expect(card.textContent?.split('sudo apt install cmake').length).toBe(2);
    await fireEvent.click(within(rows[0]).getByRole('button', { name: 'Installieren' }));
    await waitFor(() => expect(called('system.fix').length).toBe(1));
    expect(called('system.fix')[0].params).toEqual({ engine: 'radiance', prereq: 'cmake' });
    await waitFor(() => expect(within(card).getByRole('status').textContent).toContain('gnome-terminal'));
    expect(called('system.check').length).toBe(1);
    window.dispatchEvent(new Event('focus'));
    await waitFor(() => expect(called('system.check').length).toBe(2));
    // nur einmal je Klick
    window.dispatchEvent(new Event('focus'));
    await new Promise((r) => setTimeout(r, 20));
    expect(called('system.check').length).toBe(2);
  });

  it('START-008/AK5: ohne Terminal ist der Knopf gesperrt und nennt den Grund; der Befehl bleibt sichtbar', async () => {
    current = withFix;
    render(Settings);
    const card = await waitFor(() => screen.getByTestId('system-check'));
    await fireEvent.click(within(card).getByRole('button', { name: 'Prüfen' }));
    const rows = await waitFor(() => within(card).getAllByTestId('fix'));
    const locked = within(rows[1]).getByRole('button', { name: 'Installieren' }) as HTMLButtonElement;
    expect(locked.disabled).toBe(true);
    expect(rows[1].textContent).toContain('kein Bildschirm erreichbar');
    expect(rows[1].textContent).toContain('sudo apt install ninja-build');
  });

  it('START-008/AK8: Zahl je Ergebnis über der Liste, Schalter für nur Mängel und Warnungen, Befehl kopierbar', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true });
    current = withFix;
    render(Settings);
    const card = await waitFor(() => screen.getByTestId('system-check'));
    await fireEvent.click(within(card).getByRole('button', { name: 'Prüfen' }));
    const summary = await waitFor(() => within(card).getByTestId('check-summary'));
    expect(summary.textContent).toContain('1 Mangel');
    expect(summary.textContent).toContain('2 Warnungen');
    expect(summary.textContent).toContain('1 Hinweis');
    expect(summary.textContent).toContain('1 in Ordnung');
    const toggle = within(summary).getByRole('button', { name: 'Nur Mängel und Warnungen' });
    await fireEvent.click(toggle);
    expect(toggle.getAttribute('aria-pressed')).toBe('true');
    expect(card.textContent).not.toContain('noch keine Engine registriert');
    expect(card.textContent).toContain('Radiance · Ninja');
    expect(within(card).getAllByRole('heading', { level: 3 }).map((h) => h.textContent)).toEqual(['Voraussetzungen', 'Rechner']);
    await fireEvent.click(toggle);
    expect(card.textContent).toContain('noch keine Engine registriert');
    const rows = within(card).getAllByTestId('fix');
    await fireEvent.click(within(rows[0]).getByRole('button', { name: 'Kopieren' }));
    expect(writeText).toHaveBeenCalledWith('sudo apt install cmake');
    await waitFor(() => within(rows[0]).getByRole('button', { name: 'Kopiert' }));
    expectDepthOnlyOnControls();
  });

  it('START-008/AK9: Abhilfe des Rechners mit eigener Beschriftung, Verweis auf die Ansicht Engines, Adressen als Link', async () => {
    current = withFix;
    store.navigate = null;
    render(Settings);
    const card = await waitFor(() => screen.getByTestId('system-check'));
    await fireEvent.click(within(card).getByRole('button', { name: 'Prüfen' }));
    const rechner = await waitFor(() => within(card).getByRole('button', { name: 'Zur Docker Engine wechseln' }));
    await fireEvent.click(rechner);
    await waitFor(() => expect(called('system.fix').length).toBe(1));
    expect(called('system.fix')[0].params).toEqual({ engine: 'rechner', prereq: 'docker-engine' });
    const link = within(card).getByRole('link', { name: 'https://docs.docker.com/engine/install/' });
    expect(link.getAttribute('href')).toBe('https://docs.docker.com/engine/install/');
    expect(within(card).getByText('docker context use default').tagName).toBe('CODE');
    await fireEvent.click(within(card).getByRole('button', { name: 'Engine beziehen' }));
    expect(store.navigate).toEqual({ tab: 'engines' });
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

  it('START-003/AK3: ein übersprungener Assistent lässt sich wieder einschalten', async () => {
    store.setupGuide = 'hidden';
    render(Settings);
    const box = (await waitFor(() => screen.getByLabelText('Einrichtungsassistent beim Öffnen zeigen'))) as HTMLInputElement;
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

  it('STAT-004/AK3: an der Aufbewahrungsfrist steht die aktuell belegte Speichergröße der Statistik', async () => {
    render(Settings);
    await waitFor(() => expect(screen.getByLabelText('Statistik aufbewahren (Tage)')).toBeTruthy());
    expect(screen.getByText(/derzeit belegt/)).toBeTruthy();
    expect(screen.getByText(/derzeit belegt/).textContent).toContain('2 KiB');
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
