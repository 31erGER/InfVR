// Transportschnittstelle (DEV-002/AK1): Die Oberfläche spricht ausschließlich hierüber mit
// der Anwendungslogik. Je Modus genau eine Umsetzung: HTTP/WebSocket zum
// Entwicklungsserver (DEV-001) und Tauri-IPC zur Anwendungshülle (DIST-001).
import { invoke as tauriInvoke } from '@tauri-apps/api/core';
import { listen as tauriListen, type UnlistenFn } from '@tauri-apps/api/event';
import type { RemoteError, ServerEvent } from './types';

export type { RemoteError };

export class ApiError extends Error {
  constructor(public readonly remote: RemoteError) {
    super(remote.message);
  }
}

export interface ApiTransport {
  invoke<T = unknown>(method: string, params?: unknown): Promise<T>;
  /** Ereignisse des Dienstes; beim (Wieder-)Verbinden zuerst ein `resync`. */
  subscribe(handler: (event: ServerEvent) => void, onConnection?: (connected: boolean) => void): () => void;
  /**
   * Das Fenster soll geschlossen werden, während ein Server läuft (PROC-013/AK1); `label`
   * nennt den Server. Nur in der Desktop-App; im Browser entspricht das Schließen des Tabs
   * dem Schließen der Oberfläche ohne Rückfrage.
   */
  onCloseRequested(handler: (label: string) => void): () => void;
  /** Beendet die Oberfläche vollständig; der Server läuft weiter (PROC-013/AK2). */
  exitApp(): Promise<void>;
  /** Ort im Dateimanager zeigen (MDL-010/AK6); nur in der Desktop-App, im Browser fehlt es. */
  showInFileManager?: (path: string) => Promise<void>;
  /**
   * Adresse über HTTP(S) im Standardbrowser des Systems öffnen (DIST-020/AK4); nur in der
   * Desktop-App, deren Web-Ansicht keine weiteren Fenster öffnet. Im Browser fehlt es.
   */
  openExternal?: (url: string) => Promise<void>;
}

export class HttpTransport implements ApiTransport {
  constructor(private readonly base = '') {}

  async invoke<T>(method: string, params: unknown = null): Promise<T> {
    const response = await fetch(`${this.base}/api/rpc`, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ method, params }),
    });
    if (response.status === 401) {
      // DIST-015/AK2: Die Sitzung gilt nicht mehr (etwa nach einem Neustart des Servers).
      // Neu laden führt zur Anmeldung, die der Server anstelle der Oberfläche liefert.
      window.location.reload();
      throw new ApiError({ kind: 'not_allowed', message: 'Anmeldung nötig – die Seite wird neu geladen' });
    }
    if (!response.ok) throw new ApiError({ kind: 'io', message: `HTTP ${response.status}` });
    const body = (await response.json()) as { Ok?: T; Err?: RemoteError };
    if (body.Err) throw new ApiError(body.Err);
    return body.Ok as T;
  }

  subscribe(handler: (event: ServerEvent) => void, onConnection?: (connected: boolean) => void): () => void {
    let socket: WebSocket | null = null;
    let closed = false;
    let retry: ReturnType<typeof setTimeout> | undefined;
    const connect = () => {
      const url = new URL(`${this.base}/api/events`, window.location.href);
      url.protocol = url.protocol === 'https:' ? 'wss:' : 'ws:';
      socket = new WebSocket(url);
      socket.onopen = () => {
        if (!closed) onConnection?.(true);
      };
      socket.onmessage = (m) => {
        if (!closed) handler(JSON.parse(m.data as string) as ServerEvent);
      };
      socket.onclose = () => {
        if (closed) return;
        onConnection?.(false);
        retry = setTimeout(connect, 1000);
      };
    };
    connect();
    return () => {
      closed = true;
      clearTimeout(retry);
      socket?.close();
    };
  }

  onCloseRequested(): () => void {
    return () => {};
  }

  async exitApp(): Promise<void> {
    window.close();
  }
}

function remoteError(e: unknown): RemoteError {
  if (e && typeof e === 'object' && 'kind' in e && 'message' in e) return e as RemoteError;
  return { kind: 'io', message: String(e) };
}

/** Desktop-App: Befehle und Ereignisse der Hülle (`crates/app-tauri/src/shell.rs`). */
export class TauriTransport implements ApiTransport {
  async invoke<T>(method: string, params: unknown = null): Promise<T> {
    try {
      return await tauriInvoke<T>('rpc', { method, params });
    } catch (e) {
      throw new ApiError(remoteError(e));
    }
  }

  private listenAll(entries: Array<[string, (payload: unknown) => void]>, then?: () => void): () => void {
    let closed = false;
    const unlisten: UnlistenFn[] = [];
    void (async () => {
      for (const [name, fn] of entries) {
        const u = await tauriListen(name, (e) => fn(e.payload));
        if (closed) u();
        else unlisten.push(u);
      }
      if (!closed) then?.();
    })();
    return () => {
      closed = true;
      for (const u of unlisten) u();
    };
  }

  subscribe(handler: (event: ServerEvent) => void, onConnection?: (connected: boolean) => void): () => void {
    // Erst lauschen, dann den vollständigen Stand anfordern: kein Ereignis geht verloren.
    return this.listenAll(
      [
        ['infvr-event', (p) => handler(p as ServerEvent)],
        ['infvr-connection', (p) => onConnection?.(p as boolean)],
      ],
      () => void tauriInvoke('resync'),
    );
  }

  onCloseRequested(handler: (label: string) => void): () => void {
    return this.listenAll([['infvr-close-requested', (p) => handler(String(p))]]);
  }

  async exitApp(): Promise<void> {
    await tauriInvoke('exit_app');
  }

  showInFileManager = async (path: string): Promise<void> => {
    await tauriInvoke('show_in_folder', { path });
  };

  openExternal = async (url: string): Promise<void> => {
    await tauriInvoke('open_url', { url });
  };
}

/** Läuft die Oberfläche in der Anwendungshülle? */
export function inDesktopApp(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

export const transport: ApiTransport = inDesktopApp() ? new TauriTransport() : new HttpTransport();
