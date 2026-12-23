// Messwerte für Start und Server (UI-013/AK4): GPU-Telemetrie und Durchsatz mit einem kurzen
// Verlauf. Gefragt wird nur, solange eine Ansicht sie braucht (RES-003/AK7) und das Fenster
// sichtbar ist; der Verlauf bleibt beim Wechsel der Ansicht erhalten und ist begrenzt.
import { untrack } from 'svelte';
import { store } from '../lib/store.svelte';
import { transport } from '../lib/transport';
import type { EffectiveContext, KvCache, Telemetry, Throughput } from '../lib/types';

/** Zahl der gemerkten Messungen: bei einer alle 2 s die letzten 2 Minuten */
export const HISTORY = 60;
const INTERVAL = 2000;

const runOf = (s: { pid: number; started_at_ms: number }) => `${s.pid}/${s.started_at_ms}`;

class Metrics {
  telemetry = $state<Telemetry | null>(null);
  error = $state<string | null>(null);
  /** Effektive Kontextlänge des laufenden Servers (UI-008/AK6) */
  context = $state<EffectiveContext | null>(null);
  /** Höchstbelegung des KV-Caches des laufenden Servers (UI-013/AK7) */
  kvCache = $state<KvCache | null>(null);
  /** Durchsatz und sein Verlauf gehören zu einem Lauf; der nächste beginnt leer. */
  private measured = $state<{ run: string; throughput: Throughput | null; rates: number[] }>({ run: '', throughput: null, rates: [] });
  /** Auslastung in Prozent je GPU-Nummer, älteste zuerst */
  utilization = $state<Record<number, number[]>>({});
  private users = 0;
  private timer: ReturnType<typeof setInterval> | undefined;
  private busy = false;

  private get current(): boolean {
    const s = store.state;
    return s.state === 'ready' && this.measured.run === runOf(s);
  }
  get throughput(): Throughput | null {
    return this.current ? this.measured.throughput : null;
  }
  set throughput(value: Throughput | null) {
    this.measured.throughput = value;
  }
  /** Token je Sekunde, älteste zuerst */
  get rates(): number[] {
    return this.current ? this.measured.rates : [];
  }
  set rates(value: number[]) {
    this.measured.rates = value;
  }

  /** In einem $effect rufen; endet mit der Ansicht. */
  use(): () => void {
    if (this.users++ === 0) {
      untrack(() => void this.read());
      this.timer = setInterval(() => void this.read(), INTERVAL);
    }
    return () => {
      if (--this.users === 0) clearInterval(this.timer);
    };
  }

  private async read() {
    if (this.busy || document.visibilityState === 'hidden') return;
    this.busy = true;
    await Promise.all([this.readGpus(), this.readThroughput(), this.readContext(), this.readKvCache()]);
    this.busy = false;
  }

  private async readGpus() {
    try {
      const t = await transport.invoke<Telemetry | null>('telemetry.read');
      this.error = null;
      if (!t?.gpus) return;
      this.telemetry = t;
      const next = { ...this.utilization };
      for (const g of t.gpus) if (g.utilization_pct !== null) next[g.index] = [...(next[g.index] ?? []), g.utilization_pct].slice(-HISTORY);
      this.utilization = next;
    } catch (e) {
      this.error = (e as Error).message;
    }
  }

  private async readContext() {
    const s = store.state;
    if (s.state !== 'ready') {
      this.context = null;
      return;
    }
    try {
      const c = await transport.invoke<EffectiveContext | null>('server.context');
      this.context = c && typeof c === 'object' && 'available' in c ? c : null;
    } catch {
      this.context = null;
    }
  }

  private async readKvCache() {
    const s = store.state;
    if (s.state !== 'ready') {
      this.kvCache = null;
      return;
    }
    try {
      const k = await transport.invoke<KvCache | null>('server.kv_cache');
      this.kvCache = k && typeof k === 'object' && 'available' in k ? k : null;
    } catch {
      this.kvCache = null;
    }
  }

  private async readThroughput() {
    const s = store.state;
    if (s.state !== 'ready') return;
    const run = runOf(s);
    if (run !== this.measured.run) this.measured = { run, throughput: null, rates: [] };
    try {
      const t = await transport.invoke<Throughput | null>('server.throughput');
      this.throughput = t && typeof t === 'object' && 'available' in t ? t : null;
      if (this.throughput?.tokens_per_s != null) this.rates = [...this.rates, this.throughput.tokens_per_s].slice(-HISTORY);
    } catch {
      this.throughput = null;
    }
  }
}

export const metrics = new Metrics();
