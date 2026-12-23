<script lang="ts">
  // GPU-Speicher als Ring (RES-003, UI-013/AK4). Bei mehreren GPUs ist die mit dem größten
  // Speicher vorgewählt; die übrigen stehen als Zeilen darunter und lassen sich wählen.
  // Läuft ein Server, zerlegt der Ring das Belegte in Modell, Drafter, Vision und
  // Kontext-Anteil (UI-013/AK7, `memory.ts`); sonst bleibt es bei Belegt/Frei.
  import { formatBytes } from '../lib/format';
  import { store } from '../lib/store.svelte';
  import { transport } from '../lib/transport';
  import type { GpuSample, ServerInspection } from '../lib/types';
  import { contextText, number } from './format';
  import { metrics } from './metrics.svelte';
  import { chosenGpu, gpuChoice } from './gpu.svelte';
  import { configuredContextBound, memoryBreakdown } from './memory';

  const R = 70;
  const LEN = 2 * Math.PI * R;
  const GAP = 2;
  let gpus = $derived(metrics.telemetry?.gpus ?? []);
  let gpu = $derived(chosenGpu(gpus));
  const share = (g: GpuSample) =>
    g.vram_used_bytes !== null && g.vram_total_bytes ? Math.min(1, g.vram_used_bytes / g.vram_total_bytes) : null;
  let pct = $derived(gpu ? share(gpu) : null);
  let loaded = $derived(store.state.state === 'ready');

  // Dateigrößen der geladenen Dateien für die Aufteilung, wie in der Server-Ansicht
  let inspection = $state<ServerInspection | null>(null);
  $effect(() => {
    void store.state.state;
    if (!store.connected || !loaded) {
      inspection = null;
      return;
    }
    let alive = true;
    const refresh = () =>
      transport
        .invoke<ServerInspection>('server.inspect')
        .then((res) => {
          if (alive && res) inspection = res;
        })
        .catch(() => {});
    refresh();
    const timer = setInterval(refresh, 5_000);
    return () => {
      alive = false;
      clearInterval(timer);
    };
  });

  let parts = $derived(
    gpu
      ? memoryBreakdown({
          usedBytes: gpu.vram_used_bytes,
          totalBytes: gpu.vram_total_bytes,
          ready: loaded,
          contextAvailable: metrics.context?.available ?? false,
          contextBoundTokens: configuredContextBound(store.run?.settings ?? null, inspection?.files ?? []),
          files: inspection?.files ?? [],
          settings: store.run?.settings ?? null,
        })
      : null,
  );
  /** Kontext-Anteil, dessen Benennung nur aus der Preset-Grenze kommt (Radiance) */
  let boundPart = $derived(parts?.find((p) => p.kind === 'context' && p.boundTokens) ?? null);
  // Segmente ohne „Frei“: die Spur zeigt den freien Rest bereits.
  let segments = $derived.by(() => {
    const total = gpu?.vram_total_bytes;
    if (!parts || !total) return [];
    let offset = 0;
    return parts
      .filter((p) => p.kind !== 'free')
      .map((p) => {
        const len = (LEN * p.bytes) / total;
        const seg = { ...p, offset, dash: len > GAP * 2 ? len - GAP : len };
        offset += len;
        return seg;
      });
  });
</script>

<section class="card memory" aria-label="GPU-Speicher" data-testid="gpu-memory">
  <h2>GPU-Speicher</h2>
  {#if gpu}
    <div class="body">
      <div
        class="ring"
        role="img"
        aria-label={pct === null
          ? `${gpu.name}: Belegung nicht verfügbar`
          : parts
            ? `${gpu.name}: ${parts.map((p) => `${p.label} ${formatBytes(p.bytes)}`).join(', ')}`
            : `${gpu.name}: ${Math.round(pct * 100)} Prozent belegt`}
      >
        <svg viewBox="0 0 168 168" aria-hidden="true">
          <defs>
            <linearGradient id="ring-live" x1="0" y1="0" x2="1" y2="1">
              <stop offset="0" class="from" />
              <stop offset="1" class="to" />
            </linearGradient>
          </defs>
          <circle class="track" cx="84" cy="84" r={R} />
          {#if segments.length}
            {#each segments as seg (seg.kind)}
              <circle class="seg seg-{seg.kind}" cx="84" cy="84" r={R} stroke-dasharray="{seg.dash} {LEN - seg.dash}" stroke-dashoffset={-seg.offset} transform="rotate(-90 84 84)" />
            {/each}
          {:else if pct}
            <circle class="fill" class:live={loaded} cx="84" cy="84" r={R} stroke-dasharray="{LEN * pct} {LEN}" transform="rotate(-90 84 84)" />
          {/if}
        </svg>
        <div class="middle">
          {#if gpu.vram_used_bytes === null}<span class="muted">nicht verfügbar</span>
          {:else}<strong>{formatBytes(gpu.vram_used_bytes)}</strong><span class="muted">{pct === null ? 'belegt' : `${Math.round(pct * 100)} % belegt`}</span>{/if}
        </div>
      </div>
      {#if parts && gpu.vram_total_bytes}
        <dl data-testid="gpu-breakdown">
          {#each parts as part (part.kind)}
            <div>
              <dt><i class="key seg-{part.kind}"></i>{part.label}</dt>
              <dd>{formatBytes(part.bytes)} <span class="muted">({Math.round((part.bytes / gpu.vram_total_bytes) * 100)} %)</span></dd>
            </div>
          {/each}
        </dl>
        {#if metrics.context?.available}<p class="muted note">Kontext gemessen: {contextText(metrics.context)}</p>
        {:else if boundPart}<p class="muted note">Kontext aus Preset: bis zu {number(boundPart.boundTokens as number)} Token (nicht gemessen)</p>{/if}
        <p class="muted note">Anteile aus Dateigrößen und gemessenem Belegtem; der Kontext-Anteil ist der Rest (KV-Cache, Puffer, Treiber).</p>
      {:else}
        <dl>
          <div><dt><i class="key" class:live={loaded}></i>Belegt</dt><dd>{gpu.vram_used_bytes === null ? 'nicht verfügbar' : formatBytes(gpu.vram_used_bytes)}</dd></div>
          <div>
            <dt><i class="key free"></i>Frei</dt>
            <dd>{gpu.vram_used_bytes === null || gpu.vram_total_bytes === null ? 'nicht verfügbar' : formatBytes(gpu.vram_total_bytes - gpu.vram_used_bytes)}</dd>
          </div>
        </dl>
      {/if}
    </div>
    {#if gpus.length > 1}
      <div class="gpus" role="group" aria-label="GPU wählen">
        {#each gpus as g (g.index)}
          {@const s = share(g)}
          <button class="gpu" aria-pressed={g.index === gpu.index} onclick={() => (gpuChoice.index = g.index)}>
            <span class="name">{g.name} <span class="muted">#{g.index}</span></span>
            <span class="muted">{s === null ? '–' : `${Math.round(s * 100)} %`}</span>
          </button>
        {/each}
      </div>
    {:else}
      <p class="muted only">{gpu.name}</p>
    {/if}
  {:else if metrics.error}
    <p class="error-text">{metrics.error}</p>
  {:else if metrics.telemetry}
    <p class="muted">Keine GPU erkannt.{#each metrics.telemetry.notes as n}{' '}{n}{/each}</p>
  {:else}
    <p class="muted">wird gelesen …</p>
  {/if}
</section>

<style>
  .memory {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .body {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: center;
    gap: 16px 28px;
    flex: 1;
  }
  .ring {
    position: relative;
    flex: 0 1 168px;
    width: 168px;
    aspect-ratio: 1;
  }
  svg {
    display: block;
    width: 100%;
    height: 100%;
  }
  circle {
    fill: none;
    stroke-width: 16;
  }
  .track {
    stroke: var(--meter-track);
  }
  .fill {
    stroke: var(--bar);
    stroke-linecap: round;
    transition: stroke-dasharray var(--dur) ease;
  }
  .fill.live {
    stroke: url(#ring-live);
  }
  .seg {
    transition: stroke-dasharray var(--dur) ease, stroke-dashoffset var(--dur) ease;
  }
  .seg-model {
    stroke: var(--seg-model);
  }
  .seg-draft {
    stroke: var(--seg-draft);
  }
  .seg-vision {
    stroke: var(--seg-vision);
  }
  .seg-context {
    stroke: var(--seg-context);
  }
  .seg-other {
    stroke: var(--seg-other);
  }
  .seg-free {
    stroke: var(--meter-track);
  }
  .note {
    flex-basis: 100%;
    margin: 0;
    font-size: 12.5px;
    line-height: 1.45;
  }
  .from {
    stop-color: var(--live-from);
  }
  .to {
    stop-color: var(--live-to);
  }
  .middle {
    position: absolute;
    inset: 0;
    display: grid;
    place-content: center;
    justify-items: center;
    line-height: 1.25;
  }
  .middle strong {
    font-size: 26px;
    font-weight: 800;
    letter-spacing: -0.02em;
  }
  dl {
    display: grid;
    gap: 14px;
    margin: 0;
  }
  dt {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--muted);
    font-size: 13px;
  }
  dd {
    margin: 0 0 0 18px;
    font-size: 17px;
    font-weight: 800;
  }
  .key {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: var(--bar);
  }
  .key.live {
    background: var(--live-to);
  }
  .key.free {
    background: var(--meter-track);
    box-shadow: inset 0 0 0 1.5px var(--bar);
  }
  .key.seg-model {
    background: var(--seg-model);
  }
  .key.seg-draft {
    background: var(--seg-draft);
  }
  .key.seg-vision {
    background: var(--seg-vision);
  }
  .key.seg-context {
    background: var(--seg-context);
  }
  .key.seg-other {
    background: var(--seg-other);
  }
  .key.seg-free {
    background: var(--meter-track);
    box-shadow: inset 0 0 0 1.5px var(--bar);
  }
  .gpus {
    display: grid;
    gap: 4px;
  }
  .gpu {
    justify-content: space-between;
    min-height: 40px;
    padding: 4px 14px;
    border-radius: 14px;
    background: none;
    font-weight: 600;
    white-space: normal;
    text-align: left;
  }
  .gpu[aria-pressed='true'] {
    background: var(--surface-2);
  }
  .only {
    text-align: center;
  }
</style>
