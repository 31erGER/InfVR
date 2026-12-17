// @vitest-environment jsdom
import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it } from 'vitest';
import type { GatewayStatus } from '../lib/types';
import { installBackend } from '../test/backend';

const settings = {
  ring_lines: 5000,
  session_logs: false,
  log_sessions_kept: 20,
  setup_guide: 'guide',
  gateway_enabled: true,
  gateway_port: 8788,
  gateway_drain_s: 60,
  gateway_load_s: 600,
  gateway_min_hold_s: 0,
  gateway_retry_after: false,
  gateway_autostart: false,
  gateway_max_body_mib: 256,
};

let status: GatewayStatus;
const backend = installBackend((method, params: { locked?: boolean; key?: string }) => {
  switch (method) {
    case 'gateway.status':
      return status;
    case 'gateway.lock':
      status = { ...status, locked: !!params.locked };
      return status;
    case 'settings.get':
    case 'settings.set':
    case 'settings.reset':
      return { settings, describe_ring: 'etwa 1,0 MB', estimate: { ring_typical_bytes: 1, ring_max_bytes: 2 } };
    case 'secrets.list':
      return { store: 'Schlüsselbund', persistent: true, secrets: [] };
    case 'smoke.run':
      return { model: 'qwen', text: 'Hallo', raw: [], completion_tokens: 1, total_ms: 1, ttft_ms: 1, tpot_ms: null, tokens_per_s: null };
    default:
      return null;
  }
});

const { store } = await import('../lib/store.svelte');
const { default: Endpoint } = await import('./Endpoint.svelte');
const { default: Switches } = await import('./Switches.svelte');
const { default: Settings } = await import('./Settings.svelte');
const { default: Smoke } = await import('./Smoke.svelte');
const called = (m: string) => backend.calls.filter((c) => c.method === m);

beforeEach(() => {
  backend.reset();
  status = {
    enabled: true,
    address: 'http://127.0.0.1:8788/v1',
    error: null,
    state: { kind: 'switching', to: 'Qwen Coder', stage: 'starting' },
    locked: false,
    running: 2,
    waiting: 3,
    models: ['llama', 'qwen-coder'],
    history: [
      { at: '2026-12-09T10:00:00Z', trigger: 'llama', from: null, to: 'Llama', duration_ms: 12_000, result: { kind: 'ok' } },
      { at: '2026-12-09T10:05:00Z', trigger: 'qwen-coder', from: 'Llama', to: 'Qwen Coder', duration_ms: null, result: { kind: 'running' } },
      { at: '2026-12-09T09:00:00Z', trigger: 'alt', from: null, to: 'Alt', duration_ms: 900, result: { kind: 'failed', message: 'simulierter Absturz' } },
    ],
  };
  store.gateway = status;
});

describe('Modell-Endpunkt in der Oberfläche', () => {
  it('GW-012/AK1: ein/aus, Adresse zum Kopieren, Zustand mit Stufe, laufende und wartende Anfragen', async () => {
    render(Endpoint);
    const card = screen.getByTestId('gateway');
    expect((within(card).getByRole('checkbox', { name: /eingeschaltet/ }) as HTMLInputElement).checked).toBe(true);
    expect(screen.getByTestId('gateway-address').textContent).toBe('http://127.0.0.1:8788/v1');
    expect(within(card).getByRole('button', { name: 'Adresse kopieren' })).toBeTruthy();
    expect(screen.getByTestId('gateway-state').textContent).toBe('wechselt zu „Qwen Coder“ – lädt das Modell');
    expect(screen.getByTestId('gateway-counts').textContent).toBe('2 laufend · 3 wartend');
  });

  it('GW-012/AK1, GW-011/AK1: „Modell halten“ sperrt, der Zustand nennt die Sperre', async () => {
    render(Endpoint);
    render(Switches);
    await fireEvent.click(screen.getByRole('button', { name: 'Modell halten' }));
    await waitFor(() => expect(screen.getByTestId('gateway-state').textContent).toContain('Wechsel gesperrt'));
    expect(called('gateway.lock')[0].params).toEqual({ locked: true });
    expect(screen.getByRole('button', { name: 'Sperre aufheben' })).toBeTruthy();
  });

  it('GW-001/AK1: Ausschalten setzt die Einstellung; aus zeigt keine Adresse', async () => {
    render(Endpoint);
    await fireEvent.click(screen.getByRole('checkbox', { name: /eingeschaltet/ }));
    await waitFor(() => expect(called('settings.set').length).toBe(1));
    expect(called('settings.set')[0].params).toEqual({ key: 'gateway_enabled', value: false });
    store.gateway = { ...status, enabled: false, address: null, state: { kind: 'off' } };
    await waitFor(() => expect(screen.queryByTestId('gateway-address')).toBeNull());
    expect(screen.getByTestId('gateway-state').textContent).toBe('aus');
  });

  it('GW-001/AK5: belegter Port wird mit Grund angezeigt', async () => {
    store.gateway = { ...status, address: null, state: { kind: 'off' }, error: 'Port 8788 ist belegt' };
    render(Endpoint);
    expect(screen.getByTestId('gateway').textContent).toContain('Port 8788 ist belegt');
  });

  it('GW-012/AK2: die letzten Wechsel mit Zeitpunkt, Auslöser, Dauer und Ergebnis, neueste zuerst', async () => {
    render(Switches);
    const rows = within(screen.getByTestId('gateway-history')).getAllByRole('row').slice(1);
    expect(rows.length).toBe(3);
    expect(rows[0].textContent).toContain('alt');
    expect(rows[0].textContent).toContain('0,9 s');
    expect(rows[0].textContent).toContain('gescheitert: simulierter Absturz');
    expect(rows[1].textContent).toContain('qwen-coder');
    expect(rows[1].textContent).toContain('Llama → Qwen Coder');
    expect(rows[1].textContent).toContain('läuft');
    expect(rows[2].textContent).toContain('12,0 s');
    expect(rows[2].textContent).toContain('erfolgreich');
    expect(rows[2].textContent).toMatch(/\d{2}:\d{2}:\d{2}/);
  });

  it('GW-012/AK3: Port, Fristen, Leerlauf, Verhalten im Wechsel einstellbar, jede einzeln zurücksetzbar', async () => {
    store.info = { version: '1', mode: 'desktop', container: false } as never;
    render(Settings);
    const card = await waitFor(() => screen.getByTestId('gateway-settings'));
    for (const label of ['Port', 'Abarbeitungsfrist', 'Ladefrist', 'Mindesthaltezeit', 'Leerlaufzeit', 'Während des Wechsels sofort ablehnen', 'Mit der Anmeldung starten']) {
      expect(within(card).getByLabelText(new RegExp(label))).toBeTruthy();
    }
    const resets = within(card).getAllByRole('button', { name: 'Standard' });
    expect(resets.length).toBe(9);
    await fireEvent.click(resets[1]);
    await waitFor(() => expect(called('settings.reset').length).toBe(1));
    expect(called('settings.reset')[0].params).toEqual({ key: 'gateway_drain_s' });
    const idle = within(card).getByLabelText(/Leerlaufzeit/) as HTMLInputElement;
    expect(idle.value).toBe('');
    idle.value = '900';
    await fireEvent.change(idle);
    await waitFor(() => expect(called('settings.set').at(-1)?.params).toEqual({ key: 'gateway_idle_s', value: 900 }));
  });

  it('GW-015/AK6: erlaubte Herkünfte einstellbar und einzeln zurücksetzbar', async () => {
    store.info = { version: '1', mode: 'desktop', container: false } as never;
    render(Settings);
    const card = await waitFor(() => screen.getByTestId('gateway-settings'));
    const field = within(card).getByLabelText(/Erlaubte Herkünfte/) as HTMLInputElement;
    expect(field.value).toBe('');
    field.value = 'http://localhost:3000, https://chat.example';
    await fireEvent.change(field);
    await waitFor(() =>
      expect(called('settings.set').at(-1)?.params).toEqual({
        key: 'gateway_allowed_origins',
        value: ['http://localhost:3000', 'https://chat.example'],
      }),
    );
    const row = field.closest('.setting') as HTMLElement;
    await fireEvent.click(within(row).getByRole('button', { name: 'Standard' }));
    await waitFor(() => expect(called('settings.reset').at(-1)?.params).toEqual({ key: 'gateway_allowed_origins' }));
  });

  it('GW-010/AK3: „Mit der Anmeldung starten“ nur in der Desktop-App', async () => {
    store.info = { version: '1', mode: 'server', container: true } as never;
    render(Settings);
    const card = await waitFor(() => screen.getByTestId('gateway-settings'));
    expect(within(card).queryByLabelText(/Mit der Anmeldung starten/)).toBeNull();
  });

  it('GW-012/AK5: der Testanfrage läuft wahlweise über den Modell-Endpunkt', async () => {
    store.state = { state: 'ready', pid: 1, started_at_ms: 0, endpoint_url: 'http://127.0.0.1:8000' };
    render(Smoke);
    await fireEvent.click(screen.getByRole('checkbox', { name: /über den Modell-Endpunkt/ }));
    await fireEvent.click(screen.getByText('Senden'));
    await waitFor(() => expect(called('smoke.run').length).toBe(1));
    expect(called('smoke.run')[0].params).toMatchObject({ via_gateway: true });
  });
});
