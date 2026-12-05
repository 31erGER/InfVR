<script lang="ts">
  // GPU-Telemetrie (RES-003): je GPU Speicher, Auslastung, Temperatur, Leistung. Gefragt
  // wird nur, solange diese Ansicht sichtbar ist (AK7); der Dienst drosselt zusätzlich auf
  // höchstens eine Abfrage je Sekunde (AK3).
  import { formatBytes, measured } from '../lib/format';
  import { transport } from '../lib/transport';
  import type { Telemetry } from '../lib/types';

  let telemetry = $state<Telemetry | null>(null);
  let error = $state<string | null>(null);

  $effect(() => {
    let busy = false;
    const poll = async () => {
      if (busy) return;
      busy = true;
      try {
        telemetry = await transport.invoke<Telemetry>('telemetry.read');
        error = null;
      } catch (e) {
        error = (e as Error).message;
      } finally {
        busy = false;
      }
    };
    void poll();
    const timer = setInterval(() => void poll(), 1000);
    return () => clearInterval(timer);
  });

  const share = (used: number | null, total: number | null) =>
    used !== null && total !== null && total > 0 ? Math.min(100, (used / total) * 100) : null;
</script>

<div class="card gpus">
  <h3>GPU</h3>
  {#if error}<p class="error-text">{error}</p>{/if}
  {#if telemetry && telemetry.gpus.length === 0}
    <p class="muted">Keine GPU erkannt.{#each telemetry.notes as n}{' '}{n}{/each}</p>
  {/if}
  {#each telemetry?.gpus ?? [] as g (g.index)}
    {@const pct = share(g.vram_used_bytes, g.vram_total_bytes)}
    <div class="gpu" data-testid="gpu-{g.index}">
      <div class="row head">
        <strong>{g.name}</strong>
        <span class="muted mono">#{g.index}</span>
      </div>
      <div class="row">
        <span class="label">Speicher</span>
        <div class="bar" title={pct === null ? 'nicht verfügbar' : `${pct.toFixed(0)} %`}>
          <div class="fill" class:high={pct !== null && pct > 90} style="width: {pct ?? 0}%"></div>
        </div>
        <span class="mono value">
          {g.vram_used_bytes !== null ? formatBytes(g.vram_used_bytes) : 'nicht verfügbar'} /
          {g.vram_total_bytes !== null ? formatBytes(g.vram_total_bytes) : 'nicht verfügbar'}
        </span>
      </div>
      <dl class="row values">
        <dt>Auslastung</dt><dd class="mono">{measured(g.utilization_pct, '%')}</dd>
        <dt>Temperatur</dt><dd class="mono">{measured(g.temperature_c, '°C')}</dd>
        <dt>Leistung</dt><dd class="mono">{measured(g.power_w, 'W')}</dd>
      </dl>
    </div>
  {/each}
</div>

<style>
  .gpus h3 {
    margin: 0 0 6px;
  }
  .gpu + .gpu {
    border-top: 1px solid var(--line);
    margin-top: 8px;
    padding-top: 8px;
  }
  .label {
    width: 72px;
    color: var(--muted);
  }
  .bar {
    flex: 1;
    height: 8px;
    border-radius: 4px;
    background: var(--surface-2);
    overflow: hidden;
  }
  .fill {
    height: 100%;
    background: var(--blue);
  }
  .fill.high {
    background: var(--amber);
  }
  .value {
    min-width: 170px;
    text-align: right;
  }
  .values {
    margin: 4px 0 0;
    gap: 6px 14px;
    flex-wrap: wrap;
  }
  .values dt {
    color: var(--muted);
  }
  .values dd {
    margin: 0;
  }
</style>
