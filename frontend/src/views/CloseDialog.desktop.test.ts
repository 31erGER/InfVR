// @vitest-environment jsdom
// Nur Desktop-App: Im Browser entspricht das Schließen des Tabs dem Schließen der
// Oberfläche ohne Rückfrage (PROC-012, Details).
import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { beforeEach, describe, expect, it } from 'vitest';
import { installBackend } from '../test/backend';
import { expectDepthOnlyOnControls } from '../test/depth';

let stopResolve: (() => void) | null = null;
const backend = installBackend((method) => {
  if (method === 'stop') return new Promise<unknown>((r) => (stopResolve = () => r({ escalated: false })));
  return null;
});

const { store } = await import('../lib/store.svelte');
const { default: CloseDialog } = await import('./CloseDialog.svelte');

beforeEach(() => {
  backend.reset();
  store.state = { state: 'ready', pid: 42, started_at_ms: Date.now() - 2 * 3600_000 - 14 * 60_000, endpoint_url: 'http://127.0.0.1:8000' };
  store.run = {
    label: 'Langer Kontext',
    command_line: '',
    segments: [],
    endpoint_url: 'http://127.0.0.1:8000',
    stop_grace_ms: 10000,
    config_file: null,
    settings: { model_ref: 'org/modell-a', values: {}, env: {}, raw_extra: [], secret_env: {} },
    preset_id: 'p1',
    session_log: null,
  };
});

async function openDialog() {
  render(CloseDialog);
  // Die Hülle meldet sich erst, wenn die Oberfläche lauscht.
  await waitFor(async () => {
    await backend.requestClose('Langer Kontext');
    expect(screen.getByRole('alertdialog')).toBeTruthy();
  });
}

describe('Schließen bei laufendem Server', () => {
  it('PROC-013/AK1: Warnung nennt den Server und bietet die drei Wege', async () => {
    await openDialog();
    expect(screen.getByText('org/modell-a · Langer Kontext')).toBeTruthy();
    expect(screen.getByText(/seit 2 h 14 min/)).toBeTruthy();
    for (const name of ['Server weiterlaufen lassen', 'Server beenden', 'Abbrechen']) {
      expect(screen.getByRole('button', { name })).toBeTruthy();
    }
    expect(document.activeElement?.textContent).toBe('Server weiterlaufen lassen');
  });

  it('PROC-013/AK2: „weiterlaufen lassen" beendet nur die Oberfläche', async () => {
    await openDialog();
    await fireEvent.click(screen.getByRole('button', { name: 'Server weiterlaufen lassen' }));
    await waitFor(() => expect(backend.exited()).toBe(true));
    expect(backend.calls.map((c) => c.method)).not.toContain('stop');
  });

  it('PROC-013/AK3: „beenden" stoppt den Server ordnungsgemäß, bevor die Oberfläche endet', async () => {
    await openDialog();
    await fireEvent.click(screen.getByRole('button', { name: 'Server beenden' }));
    await waitFor(() => expect(backend.calls.map((c) => c.method)).toContain('stop'));
    expect(backend.exited()).toBe(false);
    stopResolve?.();
    await waitFor(() => expect(backend.exited()).toBe(true));
  });

  it('PROC-013/AK1: „Abbrechen" schließt nur den Dialog', async () => {
    await openDialog();
    await fireEvent.click(screen.getByRole('button', { name: 'Abbrechen' }));
    expect(screen.queryByRole('alertdialog')).toBeNull();
    expect(backend.exited()).toBe(false);
    expect(backend.calls).toEqual([]);
  });
});

describe('Gestaltung', () => {
  it('UI-003/AK4, UI-002/AK3: schwebender Dialog vor abgedunkeltem Grund, Hauptaktion rechts', async () => {
    await openDialog();
    const dialog = screen.getByRole('alertdialog');
    expect(dialog.classList.contains('float')).toBe(true);
    expect(dialog.parentElement?.classList.contains('scrim')).toBe(true);
    const buttons = [...dialog.querySelectorAll('.actions button')].map((b) => b.textContent?.trim());
    expect(buttons.at(-1)).toBe('Server weiterlaufen lassen');
    expectDepthOnlyOnControls();
  });
});
