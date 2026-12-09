// @vitest-environment jsdom
// Nur Desktop-App: Dienst einer anderen Version ersetzen (DIST-017) und der Eintrag des
// AppImage im Anwendungsmenü (DIST-010/AK4). Beides beantwortet die Anwendungshülle.
import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it } from 'vitest';
import type { DaemonInfo, MenuStatus } from '../lib/types';
import { installBackend, RpcFailure } from '../test/backend';
import { expectDepthOnlyOnControls } from '../test/depth';

const old: DaemonInfo = { protocol: 3, version: '0.0.9', daemon_pid: 4242, server_running: false, server_label: null };
let foreign: DaemonInfo | null = null;
let replaceFails = false;
let menu: MenuStatus;

const backend = installBackend((method, params: { enabled?: boolean }) => {
  switch (method) {
    case 'daemon.foreign':
      return foreign;
    case 'daemon.replace':
      if (replaceFails) throw new RpcFailure({ kind: 'io', message: 'der alte Dienst endet nicht' });
      foreign = null;
      return { version: '0.1.0' };
    case 'app.menu.status':
      return menu;
    case 'app.menu.set':
      menu = { ...menu, installed: !!params.enabled, current: !!params.enabled };
      return menu;
    case 'settings.get':
      return { settings: { ring_lines: 5000, session_logs: false, log_sessions_kept: 20, setup_guide: 'hidden' }, describe_ring: '', estimate: { ring_typical_bytes: 1, ring_max_bytes: 2 } };
    case 'secrets.list':
      return { store: 'Schlüsselbund', persistent: true, secrets: [] };
    case 'presets.list':
      return { groups: [], errors: [] };
    case 'engines.list':
      return [];
    default:
      return null;
  }
});

const { store } = await import('../lib/store.svelte');
const { default: DaemonDialog } = await import('./DaemonDialog.svelte');
const { default: Settings } = await import('./Settings.svelte');
const called = (m: string) => backend.calls.filter((c) => c.method === m);

beforeEach(() => {
  backend.reset();
  foreign = null;
  replaceFails = false;
  store.foreignDaemon = null;
  menu = { available: true, installed: false, current: false, file: '/home/a/.local/share/applications/infvr-appimage.desktop' };
});

describe('Dienst einer anderen Version', () => {
  it('DIST-017/AK1: die Oberfläche bietet an, den Dienst der älteren Version zu ersetzen', async () => {
    foreign = old;
    store.start();
    render(DaemonDialog);
    // Der Dienst lief schon vor der Oberfläche: Die Hülle gibt beim Start Auskunft.
    const dialog = await waitFor(() => screen.getByRole('alertdialog'));
    expect(dialog.textContent).toContain('0.0.9');
    expect(screen.queryByTestId('daemon-server')).toBeNull();
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Dienst ersetzen' }));
    await waitFor(() => expect(called('daemon.replace')[0]?.params).toEqual({ stop_server: false }));
    await waitFor(() => expect(screen.queryByRole('alertdialog')).toBeNull());
    // Danach kommt alles neu vom neuen Dienst.
    expect(called('presets.list').length).toBeGreaterThanOrEqual(1);
  });

  it('DIST-017/AK1: auch ein Dienst, der sich erst später meldet, führt zum Angebot', async () => {
    store.start();
    render(DaemonDialog);
    await waitFor(() => expect(store.connected).toBe(true));
    expect(screen.queryByRole('alertdialog')).toBeNull();
    await backend.emit({ kind: 'foreign_daemon', daemon: old });
    await waitFor(() => expect(screen.getByRole('alertdialog')).toBeTruthy());
  });

  it('DIST-017/AK2: läuft ein Server, nennt der Dialog ihn; er endet nur mit der ausdrücklichen Bestätigung', async () => {
    store.foreignDaemon = { ...old, server_running: true, server_label: 'Langer Kontext' };
    render(DaemonDialog);
    const dialog = await waitFor(() => screen.getByRole('alertdialog'));
    expect(screen.getByTestId('daemon-server').textContent).toContain('„Langer Kontext“');
    // Es gibt keine Schaltfläche, die ersetzt, ohne das Ende des Servers zu nennen.
    expect(within(dialog).queryByRole('button', { name: 'Dienst ersetzen' })).toBeNull();
    expect(called('daemon.replace').length).toBe(0);
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Server beenden und Dienst ersetzen' }));
    await waitFor(() => expect(called('daemon.replace')[0]?.params).toEqual({ stop_server: true }));
  });

  it('DIST-017/AK3: wer ablehnt, behält den alten Dienst; nichts wird ersetzt', async () => {
    store.foreignDaemon = { ...old, server_running: true, server_label: 'Langer Kontext' };
    render(DaemonDialog);
    const dialog = await waitFor(() => screen.getByRole('alertdialog'));
    // Die Wahl ohne Folgen hat den Fokus.
    const later = within(dialog).getByRole('button', { name: 'Später' });
    await waitFor(() => expect(document.activeElement).toBe(later));
    await fireEvent.click(later);
    await waitFor(() => expect(screen.queryByRole('alertdialog')).toBeNull());
    expect(called('daemon.replace').length).toBe(0);
    expect(store.foreignDaemon?.daemon_pid).toBe(4242);
  });

  it('DIST-017/AK1: scheitert das Ersetzen, bleibt der Dialog und nennt den Grund', async () => {
    replaceFails = true;
    store.foreignDaemon = old;
    render(DaemonDialog);
    const dialog = await waitFor(() => screen.getByRole('alertdialog'));
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Dienst ersetzen' }));
    await waitFor(() => expect(dialog.textContent).toContain('der alte Dienst endet nicht'));
    expect(store.foreignDaemon).not.toBeNull();
  });
});

describe('Eintrag im Anwendungsmenü', () => {
  it('DIST-010/AK4: das AppImage trägt sich nur auf Wahl des Benutzers ein und auf Wunsch wieder aus', async () => {
    render(Settings);
    const row = await waitFor(() => screen.getByTestId('menu-entry'));
    const box = within(row).getByLabelText('Im Anwendungsmenü anzeigen') as HTMLInputElement;
    // Ohne Wahl: nicht eingetragen, und nichts wurde verändert.
    expect(box.checked).toBe(false);
    expect(called('app.menu.set').length).toBe(0);
    expect(row.textContent).toContain('nichts außerhalb seiner eigenen Verzeichnisse');
    await fireEvent.click(box);
    await waitFor(() => expect(called('app.menu.set').at(-1)?.params).toEqual({ enabled: true }));
    await waitFor(() => expect(row.textContent).toContain('infvr-appimage.desktop'));
    await fireEvent.click(within(row).getByLabelText('Im Anwendungsmenü anzeigen'));
    await waitFor(() => expect(called('app.menu.set').at(-1)?.params).toEqual({ enabled: false }));
  });

  it('DIST-010/AK4: das .deb bringt seinen Eintrag mit – dort gibt es nichts zu wählen', async () => {
    menu = { ...menu, available: false };
    render(Settings);
    await waitFor(() => screen.getByTestId('system-check'));
    await waitFor(() => expect(called('app.menu.status').length).toBe(1));
    expect(screen.queryByTestId('menu-entry')).toBeNull();
  });
});

describe('Gestaltung', () => {
  it('UI-003/AK4, UI-002/AK3: Dialog des Dienstes schwebend, Hauptaktion rechts', async () => {
    foreign = old;
    store.start();
    render(DaemonDialog);
    const dialog = await waitFor(() => screen.getByRole('alertdialog'));
    expect(dialog.classList.contains('float')).toBe(true);
    const buttons = [...dialog.querySelectorAll('.actions button')].map((b) => b.textContent?.trim());
    expect(buttons.at(-1)).toBe('Dienst ersetzen');
    expectDepthOnlyOnControls();
  });
});
