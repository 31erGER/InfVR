// Simulierter Dienst für die Abnahmetests der Oberfläche (DEV-002/AK2).
//
// Er wird auf der Ebene des jeweiligen Modus eingehängt – fetch und WebSocket für den
// Entwicklungsserver, Tauri-IPC für die Desktop-App –, sodass dieselben Tests unverändert
// durch die echte Transportschicht beider Modi laufen. Den Modus legt das vitest-Projekt
// fest (vite.config.ts, Umgebungsvariable INFVR_MODE).
import { emit } from '@tauri-apps/api/event';
import { mockIPC } from '@tauri-apps/api/mocks';
import { vi } from 'vitest';
import type { Interface, RemoteError, ServerEvent, Snapshot } from '../lib/types';

export type Mode = 'entwicklung' | 'desktop';
export const mode: Mode = process.env.INFVR_MODE === 'desktop' ? 'desktop' : 'entwicklung';

export type Handler = (method: string, params: any) => unknown;

/** Vom Handler geworfen: Der Dienst antwortet mit diesem Fehler. */
export class RpcFailure {
  constructor(public readonly error: RemoteError) {}
}

export interface Backend {
  /** Alle Aufrufe der Anwendungslogik in Reihenfolge. */
  calls: Array<{ method: string; params: unknown }>;
  /** Hat die Oberfläche sich beendet (PROC-013/AK2)? */
  exited: () => boolean;
  /** Aufrufe und Beenden vergessen (zwischen Tests). */
  reset(): void;
  /** Ereignis des Dienstes an die Oberfläche. */
  emit(event: ServerEvent): Promise<void>;
  /** Das Fenster soll geschlossen werden, während `label` läuft (nur Desktop-App). */
  requestClose(label: string): Promise<void>;
  /** Adressen, die die Hülle im Browser des Systems öffnen sollte (nur Desktop-App, DIST-020/AK4). */
  opened: string[];
}

export const idleSnapshot: Snapshot = {
  state: { state: 'idle' },
  run: null,
  lines: [],
  partial: '',
  dropped: 0,
  ring_capacity: 5000,
  job: null,
  job_lines: [],
};

function settle<T>(fn: () => T): Promise<{ ok: true; value: T } | { ok: false; error: RemoteError }> {
  return Promise.resolve()
    .then(fn)
    .then(
      (value) => ({ ok: true as const, value }),
      (e: unknown) => {
        if (e instanceof RpcFailure) return { ok: false as const, error: e.error };
        throw e;
      },
    );
}

/**
 * Hängt den simulierten Dienst ein; vor dem ersten Import der Transportschicht aufrufen. Ohne
 * Angabe zeigt `App.svelte` die bisherige Oberfläche, wie mit gemerkter Wahl (UI-011); Tests
 * unter `src/ui` verlangen die neue.
 */
export function installBackend(handler: Handler, snapshot: Snapshot = idleSnapshot, ui: Interface = 'classic'): Backend {
  if (typeof document !== 'undefined') document.documentElement.dataset.ui = ui;
  const calls: Backend['calls'] = [];
  const opened: string[] = [];
  let exited = false;
  let resyncTimer: ReturnType<typeof setTimeout> | undefined;
  const reset = () => {
    clearTimeout(resyncTimer);
    calls.length = 0;
    opened.length = 0;
    exited = false;
  };
  const record = (method: string, params: unknown) => {
    calls.push({ method, params });
    return handler(method, params);
  };

  if (mode === 'desktop') {
    mockIPC(
      async (cmd, args) => {
        const a = (args ?? {}) as { method?: string; params?: unknown };
        switch (cmd) {
          case 'rpc': {
            const r = await settle(() => record(a.method ?? '', a.params ?? null));
            if (!r.ok) throw r.error;
            return r.value ?? null;
          }
          case 'resync':
            clearTimeout(resyncTimer);
            resyncTimer = setTimeout(() => {
              void emit('infvr-connection', true);
              void emit('infvr-event', { kind: 'resync', snapshot });
            });
            return null;
          case 'exit_app':
            exited = true;
            return null;
          case 'open_url':
            opened.push(String((args as { url?: unknown }).url));
            return null;
          default:
            throw new Error(`unbekannter Befehl ${cmd}`);
        }
      },
      { shouldMockEvents: true },
    );
    return {
      calls,
      opened,
      exited: () => exited,
      reset,
      emit: (event) => emit('infvr-event', event),
      requestClose: (label) => emit('infvr-close-requested', label),
    };
  }

  const sockets: FakeSocket[] = [];
  class FakeSocket {
    onopen: (() => void) | null = null;
    onmessage: ((m: { data: string }) => void) | null = null;
    onclose: (() => void) | null = null;
    constructor() {
      sockets.push(this);
      setTimeout(() => {
        this.onopen?.();
        this.onmessage?.({ data: JSON.stringify({ kind: 'resync', snapshot }) });
      });
    }
    close() {
      sockets.splice(sockets.indexOf(this), 1);
      setTimeout(() => this.onclose?.());
    }
  }
  vi.stubGlobal('WebSocket', FakeSocket);
  vi.stubGlobal(
    'fetch',
    vi.fn(async (_url: string, init: { body: string }) => {
      const body = JSON.parse(init.body) as { method: string; params: unknown };
      const r = await settle(() => record(body.method, body.params));
      const payload = r.ok ? { Ok: r.value ?? null } : { Err: r.error };
      return { ok: true, status: 200, json: async () => payload };
    }),
  );
  window.close = () => {
    exited = true;
  };
  return {
    calls,
    opened,
    exited: () => exited,
    reset,
    emit: async (event) => {
      for (const s of sockets) s.onmessage?.({ data: JSON.stringify(event) });
    },
    requestClose: async () => {},
  };
}
