// @vitest-environment jsdom
import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { ControlEvent, GatewayStatus, GuardInfo, GuardRef, SystemReport, Throughput } from '../lib/types';
import { installBackend } from '../test/backend';

const guards: GuardInfo[] = [
  { id: 'lokal-sicher', title: 'Lokal sicher', origin: 'bundled', checked: true, source: 'Spec v1.9', location: 'mitgeliefert', error: null, rules: 4, stream: true },
  { id: 'eigen', title: 'Eigene Regeln', origin: 'own', checked: false, source: 'selbst', location: '/daten/leitplanken/eigen.toml', error: null, rules: 1, stream: false },
];
const RULES = '[[rules]]\nfield = "max_tokens"\nmax = 4096\n';
const gateway = { enabled: true, address: 'http://127.0.0.1:8788/v1', error: null, state: { kind: 'idle' }, locked: false, running: 0, waiting: 0, models: [], history: [] } as unknown as GatewayStatus;
let throughput: Throughput;
let report: SystemReport;

let saved: string | null = null;
const backend = installBackend((method, params: { id?: string; text?: string }) => {
  switch (method) {
    case 'guards.list':
      // wie der Dienst: eine gespeicherte eigene Fassung geht der mitgelieferten vor
      return guards.map((g) => (g.id === 'lokal-sicher' && saved !== null ? { ...g, origin: 'own_override' } : g));
    case 'guards.get':
      return { info: guards.find((g) => g.id === params.id), text: saved ?? RULES };
    case 'guards.save':
      if (params.text?.includes('unbekannt')) throw new Error('Regel 1: unbekannte Regelart „unbekannt“');
      saved = params.text ?? '';
      return { info: { ...guards.find((g) => g.id === params.id)!, origin: 'own_override' }, text: saved };
    case 'guards.reset':
      saved = null;
      return { info: guards.find((g) => g.id === params.id), text: RULES };
    case 'guards.events':
      return [];
    case 'gateway.status':
      return gateway;
    case 'engines.list':
      return [];
    case 'presets.list':
      return { groups: [], errors: [] };
    case 'server.throughput':
      return throughput;
    case 'system.check':
      return report;
    case 'telemetry.read':
      return { gpus: [], samples: 0, notes: [] };
    case 'settings.get':
    case 'settings.set':
    case 'settings.reset':
      return {
        settings: {
          ring_lines: 5000, session_logs: false, log_sessions_kept: 20, setup_guide: 'hidden', gateway_enabled: true, gateway_port: 8788,
          gateway_drain_s: 60, gateway_load_s: 600, gateway_min_hold_s: 0, gateway_retry_after: false, gateway_autostart: false, gateway_max_body_mib: 256,
        },
        describe_ring: 'etwa 1,0 MB',
        estimate: { ring_typical_bytes: 1, ring_max_bytes: 2 },
      };
    case 'secrets.list':
      return { store: 'Schlüsselbund', persistent: true, secrets: [] };
    default:
      return null;
  }
});

// Die Terminalansicht misst ihre Höhe; jsdom kennt ResizeObserver nicht.
globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
} as unknown as typeof ResizeObserver;

const { store, CONTROL_EVENTS } = await import('../lib/store.svelte');
const { default: GuardPicker } = await import('./GuardPicker.svelte');
const { default: Dashboard } = await import('./Dashboard.svelte');
const { default: Settings } = await import('./Settings.svelte');
const called = (m: string) => backend.calls.filter((c) => c.method === m);

const guardEvent = (i: number): ControlEvent => ({
  kind: 'guard',
  at: '2026-12-13T10:00:00Z',
  preset: 'Qwen schnell',
  rule_set: 'lokal-sicher',
  effect: { rule: 'max-tokens', field: 'max_tokens', kind: 'begrenzt', old: 100000 + i, new: 4096, note: null },
});
const stall: ControlEvent = { kind: 'stall', at: '2026-12-13T10:01:00Z', preset: 'Qwen schnell', open: 2, silent_ms: 95_000, gpu_busy_pct: 3, note: null, restart: true };

beforeEach(() => {
  backend.reset();
  store.controlEvents = [];
  store.gateway = gateway;
  store.run = null;
  store.state = { state: 'idle' };
  throughput = { tokens_per_s: 87.25, metric: 'vllm:generation_tokens_total', note: null, available: true };
});

describe('Steuerungsebene in der Oberfläche', () => {
  it('UI-008/AK1: am Template lässt sich ein Regelsatz wählen, anwenden und abschalten; die Regeln sind lesbar', async () => {
    let guard: GuardRef | undefined;
    const r = render(GuardPicker, { props: { guard, onchange: (g: GuardRef | undefined) => (guard = g) } });
    const picker = screen.getByTestId('guard-picker');
    const select = within(picker).getByRole('combobox') as HTMLSelectElement;
    await waitFor(() => expect(select.options.length).toBe(3));
    expect(select.options[2]!.textContent).toContain('ungeprüft');
    // wählen: angewandt
    await fireEvent.change(select, { target: { value: 'lokal-sicher' } });
    expect(guard).toEqual({ id: 'lokal-sicher', enabled: true });
    await r.rerender({ guard, onchange: (g: GuardRef | undefined) => (guard = g) });
    // abschalten, ohne den Regelsatz zu verlieren
    const apply = within(picker).getByRole('checkbox', { name: 'anwenden' }) as HTMLInputElement;
    expect(apply.checked).toBe(true);
    await fireEvent.click(apply);
    expect(guard).toEqual({ id: 'lokal-sicher', enabled: false });
    await r.rerender({ guard, onchange: (g: GuardRef | undefined) => (guard = g) });
    expect(picker.textContent).toContain('abgeschaltet');
    // Regeln als Text
    await fireEvent.click(within(picker).getByRole('button', { name: 'Regeln anzeigen' }));
    await waitFor(() => expect(within(picker).getByTestId('guard-rules').textContent).toBe(RULES));
    expect(called('guards.get')[0]!.params).toEqual({ id: 'lokal-sicher' });
    // keiner: kein Regelsatz am Template
    await fireEvent.change(select, { target: { value: '' } });
    expect(guard).toBeUndefined();
  });

  it('UI-008/AK5: Regelsatz als Text bearbeiten; Fehlerhaftes wird abgewiesen, die mitgelieferte Fassung ist wiederherstellbar', async () => {
    saved = null;
    render(GuardPicker, { props: { guard: { id: 'lokal-sicher', enabled: true }, onchange: () => {} } });
    const picker = screen.getByTestId('guard-picker');
    await waitFor(() => expect(within(picker).getByRole('combobox')).toBeTruthy());
    await fireEvent.click(within(picker).getByRole('button', { name: 'Bearbeiten' }));
    const area = (await waitFor(() => within(picker).getByLabelText('Regelsatz lokal-sicher (TOML)'))) as HTMLTextAreaElement;
    expect(area.value).toBe(RULES);
    // mitgeliefert und noch nicht geändert: nichts wiederherzustellen
    expect(within(picker).queryByRole('button', { name: 'Mitgelieferte Fassung wiederherstellen' })).toBeNull();
    await fireEvent.input(area, { target: { value: '[[rules]]\nkind = "unbekannt"\n' } });
    await fireEvent.click(within(picker).getByRole('button', { name: 'Speichern' }));
    await waitFor(() => expect(within(picker).getByRole('alert').textContent).toContain('unbekannte Regelart'));
    const neu = '[[rules]]\nfield = "max_tokens"\nmax = 2048\n';
    await fireEvent.input(area, { target: { value: neu } });
    await fireEvent.click(within(picker).getByRole('button', { name: 'Speichern' }));
    await waitFor(() => expect(called('guards.save')[1]?.params).toEqual({ id: 'lokal-sicher', text: neu }));
    window.confirm = vi.fn(() => true);
    await fireEvent.click(await waitFor(() => within(picker).getByRole('button', { name: 'Mitgelieferte Fassung wiederherstellen' })));
    await waitFor(() => expect(called('guards.reset')[0]?.params).toEqual({ id: 'lokal-sicher' }));
    await waitFor(() => expect(area.value).toBe(RULES));
  });

  it('UI-008/AK2: Ereignisse der Leitplanken und Wächter als begrenzte Liste, ohne Inhalte von Anfragen', async () => {
    // Ereignisse des Dienstes erreichen den Zustand über die Verbindung
    store.start();
    render(Dashboard);
    const tile = await waitFor(() => screen.getByTestId('control-events'));
    expect(tile.textContent).toContain('Noch keine Ereignisse');
    for (let i = 0; i < CONTROL_EVENTS + 10; i++) await backend.emit({ kind: 'control', event: guardEvent(i) });
    await backend.emit({ kind: 'control', event: stall });
    await waitFor(() => expect(within(tile).getAllByRole('listitem').length).toBe(CONTROL_EVENTS));
    const items = within(tile).getAllByRole('listitem');
    // neueste zuerst: der Wächter mit seinen Zählwerten
    expect(items[0]!.textContent).toContain('Wächter');
    expect(items[0]!.textContent).toContain('2 offene Anfragen seit 95 s ohne Ausgabe');
    expect(items[0]!.textContent).toContain('Neustart ausgelöst');
    // Leitplanke: Regel, Feld und Wirkung
    expect(items[1]!.textContent).toContain('Leitplanke lokal-sicher');
    expect(items[1]!.textContent).toContain('begrenzt: max_tokens (100059 → 4096)');
    // die ältesten sind aus der Liste gefallen
    expect(tile.textContent).not.toContain('100000 →');
  });

  it('UI-008/AK3: die Systemprüfung zeigt die Tatsachen des Rechners', async () => {
    report = {
      items: [
        { area: 'Rechner', title: 'Kernel', status: 'ok', detail: '7.0.3-arch1', remedy: null },
        { area: 'Rechner', title: 'Modulparameter amdgpu', status: 'info', detail: 'cwsr_enable=0', remedy: null },
        { area: 'Rechner', title: 'Bildschirme an card1', status: 'warning', detail: 'DP-1 verbunden', remedy: 'Vorlage mit Bildschirm wählen.' },
        { area: 'Rechner', title: 'Freier Platz Downloads', status: 'ok', detail: '512 GB frei', remedy: null },
        { area: 'Rechner', title: 'Container-Laufzeit docker', status: 'ok', detail: '29.1.0', remedy: null },
      ],
      text: 'Rechner …',
    } as unknown as SystemReport;
    render(Settings);
    const card = await waitFor(() => screen.getByTestId('system-check'));
    await fireEvent.click(within(card).getByRole('button', { name: 'Prüfen' }));
    await waitFor(() => expect(card.textContent).toContain('Kernel'));
    for (const item of report.items) {
      expect(card.textContent).toContain(item.title);
      expect(card.textContent).toContain(item.detail);
    }
    expect(within(card).getAllByRole('heading', { level: 3 }).map((h) => h.textContent)).toContain('Rechner');
  });

  it('UI-008/AK4: Durchsatz in Token je Sekunde, soweit die Engine ihn meldet; sonst „nicht verfügbar“', async () => {
    store.state = { state: 'ready', pid: 7, started_at_ms: 1, endpoint_url: 'http://127.0.0.1:8000' } as typeof store.state;
    const r = render(Dashboard);
    await waitFor(() => expect(screen.getByTestId('throughput').textContent).toContain('87.3 Token/s'));
    r.unmount();
    throughput = { tokens_per_s: null, metric: null, note: 'Die Engine meldet keinen Durchsatz', available: false };
    render(Dashboard);
    const t = await waitFor(() => screen.getByTestId('throughput'));
    await waitFor(() => expect(t.textContent).toContain('nicht verfügbar'));
    expect(t.textContent).toContain('Die Engine meldet keinen Durchsatz');
  });
});
