// @vitest-environment jsdom
import { render, screen, waitFor } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import type { ServerPreset } from '../lib/types';
import { installBackend } from '../test/backend';

const GIB = 1024 ** 3;

// Simulierte Antwort: KV-Cache wächst mit der eingestellten Kontextlänge.
const backend = installBackend((method, params: { preset: ServerPreset }) => {
  if (method !== 'vram.estimate') return null;
  const len = Number(params.preset.settings.values['--max-model-len'] ?? 8192);
  if (params.preset.settings.model_ref === 'ohne/konfiguration') {
    return { estimate: null, reason: 'Konfiguration von ohne/konfiguration nicht gefunden' };
  }
  const kv = len * 131072;
  const total = 15 * GIB + kv + 1.5 * GIB;
  return {
    reason: null,
    estimate: {
      weights_bytes: 15 * GIB,
      kv_cache_bytes: kv,
      overhead_bytes: 1.5 * GIB,
      total_bytes: total,
      kv_bytes_per_token: 131072,
      max_model_len: len,
      weights_source: 'checkpoint',
      budget_bytes: 32 * GIB,
      kv_capacity_tokens: 120000,
      rating: total <= 0.9 * 32 * GIB ? 'uncritical' : total <= 32 * GIB ? 'tight' : 'too_large',
      notes: [],
    },
  };
});

const { default: VramPanel } = await import('./VramPanel.svelte');

function preset(len: number, model = 'org/modell'): ServerPreset {
  return {
    id: 'p1',
    name: 'P',
    engine_id: 'e1',
    settings: { model_ref: model, values: { '--max-model-len': len }, env: {}, raw_extra: [], secret_env: {} },
    schema_version_snapshot: '',
    updated_at: '',
  };
}

describe('VRAM-Schätzung', () => {
  it('RES-004/AK1: Gewichte, KV-Cache und Grundbedarf getrennt', async () => {
    const { container } = render(VramPanel, { preset: preset(8192) });
    await waitFor(() => expect(container.textContent).toContain('Gewichte'));
    expect(container.textContent).toContain('15.0 GiB');
    expect(container.textContent).toContain('KV-Cache');
    expect(container.textContent).toContain('1.0 GiB');
    expect(container.textContent).toContain('Grundbedarf');
    expect(container.textContent).toContain('1.5 GiB');
    expect(container.textContent).toContain('8.192 Tokens');
  });

  it('RES-004/AK2, AK3: eine geänderte Kontextlänge aktualisiert Schätzung und Einordnung', async () => {
    backend.reset();
    const { rerender } = render(VramPanel, { preset: preset(8192) });
    await waitFor(() => expect(screen.getByTestId('vram-rating').textContent).toBe('unkritisch'));
    await rerender({ preset: preset(131072) });
    await waitFor(() => expect(screen.getByTestId('vram-rating').textContent).toBe('voraussichtlich zu groß'));
    expect(screen.getByText(/Start ist trotzdem möglich/)).toBeTruthy();
    expect(backend.calls.filter((c) => c.method === 'vram.estimate').length).toBe(2);
  });

  it('RES-004/AK5: ohne Grundlage „keine Schätzung möglich“ mit Begründung', async () => {
    const { container } = render(VramPanel, { preset: preset(8192, 'ohne/konfiguration') });
    await waitFor(() => expect(container.textContent).toContain('Keine Schätzung möglich'));
    expect(container.textContent).toContain('nicht gefunden');
  });
});
