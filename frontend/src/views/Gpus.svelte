<script lang="ts">
  // GPU-Telemetrie (RES-003): je GPU die Kacheln Speicher, Auslastung sowie Temperatur und
  // Leistung im Raster des Dashboards (Spec v1.7 §6.2). Gefragt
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

  // Ring: Umfang bei Radius 62
  const RING = 2 * Math.PI * 62;
</script>

{#if error || (telemetry && telemetry.gpus.length === 0)}
  <section class="card gpu-none" aria-label="GPU">
    <h2 class="caption">GPU</h2>
    {#if error}<p class="error-text">{error}</p>{/if}
    {#if telemetry && telemetry.gpus.length === 0}
      <p class="muted">Keine GPU erkannt.{#each telemetry.notes as n}{' '}{n}{/each}</p>
    {/if}
  </section>
{/if}
{#each telemetry?.gpus ?? [] as g (g.index)}
  {@const pct = share(g.vram_used_bytes, g.vram_total_bytes)}
  {@const util = g.utilization_pct}
  <div class="gpu" data-testid="gpu-{g.index}">
    <section class="card mem" aria-label="GPU-Speicher {g.name}">
      <h2 class="caption">GPU-Speicher</h2>
      <div class="ring" role="img" aria-label={pct === null ? 'Anteil nicht verfügbar' : `${pct.toFixed(0)} Prozent belegt`}>
        <svg aria-hidden="true" width="148" height="148" viewBox="0 0 148 148">
          <circle class="track" cx="74" cy="74" r="62" />
          {#if pct !== null}
            <circle class="fill" class:high={pct > 90} cx="74" cy="74" r="62" stroke-dasharray="{(RING * pct) / 100} {RING}" transform="rotate(-90 74 74)" />
          {/if}
        </svg>
        <div class="ring-text">
          <span class="value-m" class:na={g.vram_used_bytes === null}>{g.vram_used_bytes !== null ? formatBytes(g.vram_used_bytes) : 'nicht verfügbar'}</span>
          <span class="label">/ {g.vram_total_bytes !== null ? formatBytes(g.vram_total_bytes) : 'nicht verfügbar'}</span>
        </div>
      </div>
      {#if pct !== null}<p class="share" class:warn-text={pct > 90}>{pct.toFixed(0)} %</p>{/if}
      <span class="grow"></span>
      <p class="name"><strong>{g.name}</strong> <span class="muted mono">#{g.index}</span></p>
    </section>
    <section class="card small-tile" aria-label="Auslastung {g.name}">
      <h2 class="caption">Auslastung</h2>
      <p class="value-l" class:na={util === null}>{measured(util, '%')}</p>
      <span class="grow"></span>
      {#if util !== null}
        <div class="meter" role="img" aria-label="{util.toFixed(0)} Prozent ausgelastet"><span style="width: {Math.min(100, util)}%"></span></div>
      {/if}
      <span class="label">{g.name} #{g.index}</span>
    </section>
    <section class="card small-tile" aria-label="Temperatur und Leistung {g.name}">
      <dl class="pair">
        <div>
          <dt class="caption">Temperatur</dt>
          <dd class="value-m" class:na={g.temperature_c === null}>{measured(g.temperature_c, '°C')}</dd>
        </div>
        <div>
          <dt class="caption">Leistung</dt>
          <dd class="value-m" class:na={g.power_w === null}>{measured(g.power_w, 'W')}</dd>
        </div>
      </dl>
      <span class="grow"></span>
      <span class="label">{g.name} #{g.index}</span>
    </section>
  </div>
{/each}

<style>
  /* Die Kacheln einer GPU liegen unmittelbar im Raster des Dashboards. */
  .gpu {
    display: contents;
  }
  .card {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .mem {
    grid-row: span 2;
    gap: 14px;
  }
  .ring {
    position: relative;
    align-self: center;
    display: grid;
    place-items: center;
    width: 148px;
    height: 148px;
    flex: 0 0 auto;
  }
  .ring svg {
    position: absolute;
    inset: 0;
  }
  .ring circle {
    fill: none;
    stroke-width: 10;
  }
  .track {
    stroke: var(--meter-track);
  }
  .fill {
    stroke: var(--blue);
    stroke-linecap: round;
  }
  .fill.high {
    stroke: var(--amber);
  }
  .ring-text {
    position: relative;
    display: flex;
    flex-direction: column;
    align-items: center;
    max-width: 120px;
    text-align: center;
  }
  .ring-text .value-m {
    font-size: 22px;
  }
  .share {
    margin: 0;
    text-align: center;
    font-size: 13px;
    font-weight: 600;
  }
  .name {
    margin: 0;
    padding-top: 12px;
    border-top: 1px solid var(--line);
    font-size: 13px;
    overflow-wrap: anywhere;
  }
  .value-l,
  .value-m {
    overflow-wrap: anywhere;
  }
  .pair {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
    margin: 0;
  }
  .pair div {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
  }
  .pair dd {
    margin: 0;
  }
  .caption {
    font-size: 13px;
    font-weight: 600;
    color: var(--muted);
  }
  /* fehlender Messwert: Satz statt großer Zahl (RES-003/AK5) */
  .na,
  .ring-text .na {
    font-family: var(--font-ui);
    font-size: 15px;
    font-weight: 600;
    color: var(--muted);
  }
  @media (max-width: 639.98px) {
    .mem {
      grid-row: auto;
    }
  }
</style>
