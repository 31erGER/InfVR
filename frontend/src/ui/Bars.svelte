<script lang="ts">
  // Auslastung der GPU als Balken der letzten Messungen; der jüngste trägt den Verlauf,
  // solange ein Modell geladen ist (UI-013/AK2, AK4). Der Wert unter dem Zeiger steht oben.
  import { measured } from '../lib/format';
  import { store } from '../lib/store.svelte';
  import { chosenGpu } from './gpu.svelte';
  import { metrics } from './metrics.svelte';

  const BARS = 14;
  let gpu = $derived(chosenGpu(metrics.telemetry?.gpus ?? []));
  let values = $derived(gpu ? (metrics.utilization[gpu.index] ?? []).slice(-BARS) : []);
  let padded = $derived([...Array(Math.max(0, BARS - values.length)).fill(null), ...values] as Array<number | null>);
  let hover = $state<number | null>(null);
  let shown = $derived(hover !== null && padded[hover] != null ? padded[hover] : (gpu?.utilization_pct ?? null));
  let when = $derived(hover !== null && padded[hover] != null && hover < BARS - 1 ? `vor ${(BARS - 1 - hover) * 2} s` : 'jetzt');
  let loaded = $derived(store.state.state === 'ready');
</script>

<section class="card load" aria-label="Auslastung" data-testid="gpu-load">
  <div class="row">
    <h2 class="grow">Auslastung</h2>
    <p><strong>{measured(shown, '%')}</strong> {#if shown !== null}<span class="muted">{when}</span>{/if}</p>
  </div>
  {#if values.length}
    <div class="bars" role="img" aria-label="Auslastung der letzten {values.length * 2} Sekunden, zuletzt {measured(gpu?.utilization_pct, '%')}" onpointerleave={() => (hover = null)}>
      {#each padded as v, i}
        <!-- Zielfläche in voller Höhe, damit auch kleine Werte zu treffen sind -->
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <span class="hit" onpointerenter={() => (hover = i)}>
          {#if v !== null}<i class:live={loaded && i === BARS - 1} class:dim={hover !== null && hover !== i} style="height:{Math.max(3, v)}%"></i>{:else}<i class="none"></i>{/if}
        </span>
      {/each}
    </div>
  {/if}
  <dl class="lined">
    <div><dt>Temperatur</dt><dd>{measured(gpu?.temperature_c, '°C')}</dd></div>
    <div><dt>Leistung</dt><dd>{measured(gpu?.power_w, 'W')}</dd></div>
  </dl>
</section>

<style>
  .load {
    display: grid;
    gap: 14px;
  }
  strong {
    font-weight: 800;
  }
  .bars {
    display: flex;
    align-items: stretch;
    height: 120px;
  }
  .hit {
    flex: 1;
    display: flex;
    align-items: flex-end;
    justify-content: center;
  }
  i {
    display: block;
    width: 10px;
    border-radius: 5px;
    background: var(--bar);
    transition: height var(--dur) ease;
  }
  i.live {
    background: linear-gradient(180deg, var(--live-from), var(--live-to));
  }
  i.dim {
    opacity: 0.45;
  }
  i.none {
    height: 3px;
    background: var(--meter-track);
  }
  dl {
    margin: 0;
  }
  dl > div {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    padding: 10px 0;
  }
  dl > div:last-child {
    padding-bottom: 0;
  }
  dt {
    color: var(--muted);
  }
  dd {
    margin: 0;
    font-weight: 800;
  }
</style>
