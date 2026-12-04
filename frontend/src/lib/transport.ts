// Transportschnittstelle (DEV-002/AK1): Die Oberfläche spricht ausschließlich hierüber mit
// der Anwendungslogik. Je Modus genau eine Umsetzung: HTTP/WebSocket zum
// Entwicklungsserver (DEV-001); die Desktop-App erhält später eine eigene.
import type { ServerEvent } from './types';

export interface RemoteError {
  kind: string;
  message: string;
}

export class ApiError extends Error {
  constructor(public readonly remote: RemoteError) {
    super(remote.message);
  }
}

export interface ApiTransport {
  invoke<T = unknown>(method: string, params?: unknown): Promise<T>;
  /** Ereignisse des Dienstes; beim (Wieder-)Verbinden zuerst ein `resync`. */
  subscribe(handler: (event: ServerEvent) => void, onConnection?: (connected: boolean) => void): () => void;
}

export class HttpTransport implements ApiTransport {
  constructor(private readonly base = '') {}

  async invoke<T>(method: string, params: unknown = null): Promise<T> {
    const response = await fetch(`${this.base}/api/rpc`, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ method, params }),
    });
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
      socket.onopen = () => onConnection?.(true);
      socket.onmessage = (m) => handler(JSON.parse(m.data as string) as ServerEvent);
      socket.onclose = () => {
        onConnection?.(false);
        if (!closed) retry = setTimeout(connect, 1000);
      };
    };
    connect();
    return () => {
      closed = true;
      clearTimeout(retry);
      socket?.close();
    };
  }
}

export const transport: ApiTransport = new HttpTransport();
