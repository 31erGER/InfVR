// @vitest-environment jsdom
import { render, screen, waitFor } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import { installBackend } from '../test/backend';

const backend = installBackend((method) => {
  if (method !== 'telemetry.read') return null;
  return {
    samples: 1,
    notes: [],
    gpus: [
      {
        index: 0,
        vendor: 'amd',
        name: 'AMD Radeon AI PRO R9700',
        vram_used_bytes: 8 * 1024 ** 3,
        vram_total_bytes: 32 * 1024 ** 3,
        utilization_pct: 37,
        temperature_c: 63,
        power_w: 212,
      },
      {
        index: 1,
        vendor: 'nvidia',
        name: 'Ohne Sensoren',
        vram_used_bytes: null,
        vram_total_bytes: 16 * 1024 ** 3,
        utilization_pct: null,
        temperature_c: null,
        power_w: null,
      },
    ],
  };
});

const { default: Gpus } = await import('./Gpus.svelte');

const telemetryCalls = () => backend.calls.filter((c) => c.method === 'telemetry.read').length;

describe('GPU-Telemetrie', () => {
  it('RES-003/AK1, AK2: je GPU Speicher, Auslastung, Temperatur und Leistung', async () => {
    render(Gpus);
    const gpu = await waitFor(() => screen.getByTestId('gpu-0'));
    expect(gpu.textContent).toContain('AMD Radeon AI PRO R9700');
    expect(gpu.textContent).toContain('8.0 GiB');
    expect(gpu.textContent).toContain('32.0 GiB');
    expect(gpu.textContent).toContain('37 %');
    expect(gpu.textContent).toContain('63 °C');
    expect(gpu.textContent).toContain('212 W');
  });

  it('RES-003/AK5: fehlende Werte heißen „nicht verfügbar“, nicht Null', async () => {
    render(Gpus);
    const gpu = await waitFor(() => screen.getByTestId('gpu-1'));
    expect(gpu.textContent?.match(/nicht verfügbar/g)?.length).toBe(4);
    expect(gpu.textContent).not.toMatch(/\b0 (%|W|°C)/);
  });

  it('RES-003/AK7: gefragt wird nur, solange die Anzeige sichtbar ist', async () => {
    backend.reset();
    const { unmount } = render(Gpus);
    await waitFor(() => expect(telemetryCalls()).toBe(1));
    unmount();
    await new Promise((r) => setTimeout(r, 1200));
    expect(telemetryCalls()).toBe(1);
  });
});
