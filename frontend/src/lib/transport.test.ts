// @vitest-environment jsdom
// Läuft in beiden vitest-Projekten: einmal über HTTP/WebSocket, einmal über Tauri-IPC.
import { describe, expect, it, vi } from 'vitest';
import { installBackend, mode, RpcFailure } from '../test/backend';
import type { ServerEvent } from './types';

const backend = installBackend((method, params) => {
  if (method === 'kaputt') throw new RpcFailure({ kind: 'not_allowed', message: 'geht nicht' });
  return { method, params };
});

const { ApiError, HttpTransport, TauriTransport, transport } = await import('./transport');

describe(`Transportschicht (${mode})`, () => {
  it('DEV-002/AK2: dieselben Abnahmetests laufen gegen die Umsetzung des jeweiligen Modus', () => {
    expect(transport).toBeInstanceOf(mode === 'desktop' ? TauriTransport : HttpTransport);
  });

  it('DEV-002/AK1: Aufrufe kommen unverändert bei der Anwendungslogik an', async () => {
    await expect(transport.invoke('presets.list', { a: 1 })).resolves.toEqual({ method: 'presets.list', params: { a: 1 } });
    await expect(transport.invoke('status')).resolves.toEqual({ method: 'status', params: null });
  });

  it('DEV-002/AK1: Fehler der Anwendungslogik kommen als ApiError mit Art und Meldung', async () => {
    const err = await transport.invoke('kaputt').catch((e: unknown) => e);
    expect(err).toBeInstanceOf(ApiError);
    expect((err as InstanceType<typeof ApiError>).remote).toEqual({ kind: 'not_allowed', message: 'geht nicht' });
  });

  it('PROC-011/AK3: zuerst Verbindung und vollständiger Stand, danach live; Abmelden beendet den Empfang', async () => {
    const seen: string[] = [];
    const stop = transport.subscribe(
      (e: ServerEvent) => seen.push(e.kind === 'output' ? `output:${e.text}` : e.kind),
      (c) => seen.push(c ? 'verbunden' : 'getrennt'),
    );
    await vi.waitFor(() => expect(seen).toEqual(['verbunden', 'resync']));
    await backend.emit({ kind: 'output', text: 'hallo' });
    await vi.waitFor(() => expect(seen).toContain('output:hallo'));
    stop();
    await backend.emit({ kind: 'output', text: 'danach' });
    await new Promise((r) => setTimeout(r, 20));
    expect(seen).not.toContain('output:danach');
  });

  // Nur im Browser: In der Desktop-App gibt es keinen Zugangsschlüssel.
  it.runIf(mode === 'entwicklung')('DIST-015/AK2: gilt die Sitzung nicht mehr, lädt die Oberfläche neu und landet bei der Anmeldung', async () => {
    const reload = vi.fn();
    const fetchBefore = globalThis.fetch;
    const locationBefore = globalThis.location;
    vi.stubGlobal('location', { href: 'http://127.0.0.1:8787/', reload });
    vi.stubGlobal('fetch', vi.fn(async () => ({ ok: false, status: 401, json: async () => ({}) })));
    try {
      const err = await new HttpTransport().invoke('status').catch((e: unknown) => e);
      expect(err).toBeInstanceOf(ApiError);
      expect((err as InstanceType<typeof ApiError>).remote.kind).toBe('not_allowed');
      expect(reload).toHaveBeenCalledTimes(1);
    } finally {
      vi.stubGlobal('fetch', fetchBefore);
      vi.stubGlobal('location', locationBefore);
    }
  });
});
