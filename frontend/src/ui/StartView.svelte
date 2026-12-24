<script lang="ts">
  // Start (UI-009, Spec v1.13 §4): oben der Steckplatz mit GPU-Speicher, darunter die
  // Modellnamen; rechts Anfragen und Auslastung. Ohne Engine führt der Assistent (START-003).
  import { formatCompact, formatEnergy, formatTps } from '../lib/analytics';
  import { assistantShown } from '../lib/setup';
  import { store } from '../lib/store.svelte';
  import { transport } from '../lib/transport';
  import type { AnalyticsSummary } from '../lib/types';
  import AnalyticsView from './AnalyticsView.svelte';
  import Bars from './Bars.svelte';
  import History from './History.svelte';
  import Icon from './Icon.svelte';
  import Loaded from './Loaded.svelte';
  import { metrics } from './metrics.svelte';
  import Names from './Names.svelte';
  import Ring from './Ring.svelte';
  import SetupView from './SetupView.svelte';
  import { ui } from './state.svelte';

  let assistant = $derived(store.loaded && assistantShown(store.setupGuide, store.engines.length, store.setupOpen));
  let g = $derived(store.gateway);
  let tab = $state<'names' | 'history'>('names');
  let today = $state<AnalyticsSummary | null>(null);
  $effect(() => (assistant ? undefined : metrics.use()));
  $effect(() => {
    if (assistant || !store.connected) return;
    let active = true;
    const load = () => {
      void transport
        .invoke<AnalyticsSummary>('analytics.summary', { range: '24h', model: null })
        .then((s) => {
          if (active && s) today = s;
        })
        .catch(() => {});
    };
    load();
    const timer = setInterval(load, 15_000);
    return () => {
      active = false;
      clearInterval(timer);
    };
  });
</script>

{#if assistant}
  <SetupView />
{:else}
  <div class="startpage">
  <div class="start" data-testid="start">
    <div class="main">
      <div class="top">
        <Loaded />
        <Ring />
      </div>

      {#if g && !g.address}
        <!-- UI-009/AK3: aus heißt, dass niemand durchkommt; das steht über den Modellnamen -->
        <div class="banner" class:error={g.error} data-testid="gateway-off">
          <p>
            {#if g.error}<strong>Die Adresse ist nicht verfügbar.</strong> {g.error}
            {:else}<strong>Die Adresse ist aus.</strong> Anfragen von Clients erreichen kein Modell. Eingeschaltet ist sie nur an diesem Rechner erreichbar.{/if}
          </p>
          {#if !g.error}<button class="primary" onclick={() => store.setGatewayEnabled(true)}>Einschalten</button>{/if}
        </div>
      {/if}

      <section class="card names" aria-label="Modellnamen und Wechsel" data-testid="gateway">
        <div class="head">
          <div class="tabline" role="tablist" aria-label="Modelle am Endpunkt">
            <button role="tab" aria-selected={tab === 'names'} onclick={() => (tab = 'names')}>Modellnamen</button>
            <button role="tab" aria-selected={tab === 'history'} onclick={() => (tab = 'history')}>Letzte Wechsel</button>
          </div>
          {#if g?.address}
            <label class="hold" title="Solange gehalten, lädt keine Anfrage ein anderes Modell">
              <input type="checkbox" checked={g.locked} onchange={(e) => store.setGatewayLock(e.currentTarget.checked)} />
              Modell halten
            </label>
          {/if}
        </div>
        {#if g?.locked}<p class="warn-text"><Icon name="lock" size={16} /> Gehalten: Anfragen nach anderen Modellen werden abgelehnt.</p>{/if}
        {#if tab === 'names'}<Names />{:else}<History />{/if}
      </section>
    </div>

    <aside class="side">
      <section class="card requests" aria-label="Anfragen" data-testid="requests">
        <h2>Anfragen</h2>
        <dl>
          <div><dt>laufend</dt><dd>{g?.address ? g.running : '–'}</dd></div>
          <div><dt>wartend</dt><dd>{g?.address ? g.waiting : '–'}</dd></div>
        </dl>
        <button onclick={() => (ui.connect = true)} disabled={!g?.address} title={g?.address ? undefined : 'Erst die Adresse einschalten'}><Icon name="plug" size={18} />Client verbinden</button>
      </section>
      <section class="card today" aria-label="Heute" data-testid="today-stats">
        <div class="today-head">
          <h2>Heute</h2>
          <button class="ghost link" onclick={() => document.getElementById('statistik')?.scrollIntoView?.({ behavior: 'smooth', block: 'start' })}>Alle Statistiken</button>
        </div>
        <dl class="lined">
          <div><dt>Anfragen (24 h)</dt><dd>{today ? formatCompact(today.overview.requests) : '–'}</dd></div>
          <div><dt>Tokens</dt><dd>{today ? formatCompact(today.overview.prompt_tokens + today.overview.completion_tokens) : '–'}</dd></div>
          <div><dt>Tempo (Median)</dt><dd>{today ? formatTps(today.overview.tps_p50 ?? today.overview.tps_avg) : '–'}</dd></div>
          <div><dt>Energie</dt><dd>{today ? formatEnergy(today.overview.energy_wh) : '–'}</dd></div>
        </dl>
      </section>
      <Bars />
    </aside>
  </div>

  <section id="statistik" data-testid="statistics-section">
    <h2>Statistik</h2>
    <AnalyticsView />
  </section>
  </div>
{/if}

<style>
  .startpage {
    display: grid;
    gap: var(--gap);
    align-content: start;
  }
  .start {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 300px;
    align-items: start;
    gap: var(--gap);
  }
  .main,
  .side {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--gap);
  }
  .top {
    display: grid;
    grid-template-columns: minmax(0, 1.55fr) minmax(0, 1fr);
    gap: var(--gap);
  }
  .names {
    padding-top: 16px;
  }
  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px 24px;
    padding-bottom: 8px;
  }
  .hold {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 40px;
    font-weight: 600;
    cursor: pointer;
  }
  .warn-text {
    display: flex;
    align-items: center;
    gap: 6px;
    font-weight: 600;
  }
  .requests {
    display: grid;
    gap: 14px;
  }
  .requests dl {
    display: grid;
    grid-template-columns: 1fr 1fr;
    margin: 0;
  }
  .requests dl > div {
    display: flex;
    flex-direction: column-reverse;
  }
  .requests dl > div + div {
    padding-left: 18px;
    border-left: 2px dotted var(--meter-track);
  }
  .requests dt {
    color: var(--muted);
  }
  .requests dd {
    margin: 0;
    font-size: 34px;
    font-weight: 800;
    line-height: 1.15;
    letter-spacing: -0.02em;
  }
  .today {
    display: grid;
    gap: 10px;
  }
  .today-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  .today-head .link {
    min-height: 32px;
    padding: 4px 10px;
    color: var(--blue-text);
    font-size: 13px;
    font-weight: 700;
  }
  .today dl {
    margin: 0;
  }
  .today dl > div {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    padding: 8px 0;
  }
  .today dl > div:last-child {
    padding-bottom: 0;
  }
  .today dt {
    color: var(--muted);
  }
  .today dd {
    margin: 0;
    font-weight: 800;
    font-variant-numeric: tabular-nums;
  }
  @media (max-width: 1239.98px) {
    .start {
      grid-template-columns: minmax(0, 1fr);
    }
    .side {
      grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
      align-items: start;
    }
  }
  @media (max-width: 899.98px) {
    .top,
    .side {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
