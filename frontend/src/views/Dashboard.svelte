<script lang="ts">
  // Laufender Server (D1) als Kacheln im Raster (Spec v1.7 §6.2, Entwurf E1): Server,
  // GPU-Telemetrie, Terminal, Smoke-Test, aktive Parameter, Modell-Endpunkt. Eine Kachel
  // gibt es nur für eine vorhandene Funktion (UI-003/AK1). Ohne Engine führt die
  // Ersteinrichtung (START-003); ohne Server nennt die Ansicht den nächsten Schritt (START-004).
  import { setupSteps, setupView } from '../lib/setup';
  import { isRunning, stateLabel, store } from '../lib/store.svelte';
  import { transport } from '../lib/transport';
  import type { Throughput } from '../lib/types';
  import ControlEvents from './ControlEvents.svelte';
  import Gateway from './Gateway.svelte';
  import Gpus from './Gpus.svelte';
  import Setup from './Setup.svelte';
  import Smoke from './Smoke.svelte';
  import Terminal from './Terminal.svelte';

  let s = $derived(store.state);
  let setup = $derived(
    store.loaded ? setupView(store.setupGuide, setupSteps(store.engines, store.catalog, store.presets)) : 'none',
  );

  // START-004/AK1: ein Satz, was fehlt, und die Aktion, die es behebt
  let empty = $derived.by(() => {
    if (!store.loaded || store.run || s.state !== 'idle') return null;
    const first = store.allPresets()[0];
    if (!store.engines.length) {
      return { text: 'Es läuft kein Server, und noch ist keine Engine registriert.', action: 'Engine einrichten', go: () => (store.navigate = { tab: 'engines' }) };
    }
    if (!first) {
      return { text: 'Es läuft kein Server, und noch gibt es kein Preset.', action: 'Preset anlegen', go: () => openPreset(null) };
    }
    return { text: 'Es läuft kein Server.', action: 'Preset wählen und starten', go: () => openPreset(store.selectedPresetId ?? first.id) };
  });

  // ENG-020/AK2, AK3: Hinweis nur, wenn die Engine des laufenden Servers betroffen ist; kein Dialog
  let runningUpdate = $derived.by(() => {
    const id = store.runningEngine();
    return id ? (store.updates.find((u) => u.installation_id === id && u.update_available) ?? null) : null;
  });

  // UI-008/AK4: Durchsatz, solange der Server bereit ist und das Dashboard offen
  let throughput = $state<Throughput | null>(null);
  $effect(() => {
    if (s.state !== 'ready') {
      throughput = null;
      return;
    }
    const read = () =>
      transport
        .invoke<Throughput | null>('server.throughput')
        .then((t) => (throughput = t && typeof t === 'object' && 'available' in t ? t : null))
        .catch(() => (throughput = null));
    void read();
    const timer = setInterval(read, 2000);
    return () => clearInterval(timer);
  });
  let throughputText = $derived(
    !throughput || !throughput.available
      ? 'nicht verfügbar'
      : throughput.tokens_per_s == null
        ? 'wird gemessen …'
        : `${throughput.tokens_per_s.toFixed(1)} Token/s`,
  );

  function openPreset(id: string | null) {
    store.selectedPresetId = id;
    store.navigate = { tab: 'editor' };
  }

  function stop() {
    void store.attempt(() => transport.invoke('stop'));
  }

  function restart() {
    void store.attempt(() => transport.invoke('server.restart'));
  }

  function acknowledge() {
    void store.attempt(() => transport.invoke('acknowledge'));
  }

  function copy(text: string) {
    void navigator.clipboard.writeText(text);
  }

  // Zustand als Text in seiner Farbe; der Punkt daneben wiederholt ihn nur (UI-004/AK4)
  let tone = $derived(s.state === 'ready' ? 'ok' : s.state === 'crashed' ? 'error' : s.state === 'idle' ? 'idle' : 'warn');

  // Aktive Parameter: Flags des laufenden Servers mit ihrem Wert, aus der Einteilung des
  // Befehls, nach der auch die Vorschau färbt (FLAG-008/AK2)
  let active = $derived.by(() => {
    const out: Array<{ flag: string; value: string }> = [];
    for (const seg of store.run?.segments ?? []) {
      if (seg.kind === 'flag') out.push({ flag: seg.text, value: '' });
      else if (seg.kind === 'value' && out.length && !out[out.length - 1].value) out[out.length - 1].value = seg.text;
    }
    return out;
  });
</script>

{#if setup === 'guide'}
  <section class="guide">
    <Setup />
  </section>
{:else}
  <div class="scroller">
  <!-- Ersteinrichtung und leerer Zustand über die volle Breite an erster Stelle (Spec §6.2) -->
  {#if setup === 'list'}<div class="full"><Setup compact /></div>{/if}
  {#if empty}
    <div class="card full empty" data-testid="empty-dashboard">
      <p>{empty.text}</p>
      <button class="primary" onclick={empty.go}>{empty.action}</button>
    </div>
  {/if}
  <section class="bento" data-testid="bento">
    <section class="card server" aria-label="Server" data-testid="tile-server">
      <div class="row">
        <h2 class="caption upper">Server</h2>
        <span class="grow"></span>
        {#if s.state === 'crashed'}
          <button onclick={acknowledge}>Zur Kenntnis genommen</button>
        {/if}
      </div>
      <p class="run-label">{store.run?.label || 'Kein Server'}</p>
      <div class="state-line">
        <span class="state-dot {tone}" aria-hidden="true"></span>
        <p class="value-xl state {tone}">{stateLabel(s)}</p>
      </div>
      {#if s.state === 'ready' || s.state === 'crashed' || 'pid' in s}
        <dl class="values">
          {#if s.state === 'ready'}
            <div>
              <dt>Adresse</dt>
              <dd class="row">
                <span class="mono">{s.endpoint_url}</span>
                <button onclick={() => copy(s.state === 'ready' ? s.endpoint_url : '')}>Kopieren</button>
              </dd>
            </div>
          {/if}
          {#if s.state === 'ready'}
            <div>
              <dt>Durchsatz</dt>
              <dd data-testid="throughput" title={throughput?.note ?? throughput?.metric ?? ''}>
                {throughputText}{#if throughput?.note && !throughput.available}<span class="muted small"> · {throughput.note}</span>{/if}
              </dd>
            </div>
          {/if}
          {#if 'pid' in s}
            <div>
              <dt>Prozess</dt>
              <dd class="mono">PID {s.pid}{'started_at_ms' in s ? ` · gestartet ${new Date(s.started_at_ms).toLocaleTimeString()}` : ''}</dd>
            </div>
          {/if}
          {#if s.state === 'crashed'}
            <div class="wide">
              <dt>Ursache</dt>
              <dd class="error-text mono">
                {s.exit_code != null ? `Exit-Code ${s.exit_code}` : ''}{s.signal != null ? `Signal ${s.signal}` : ''} – {s.last_error}
              </dd>
            </div>
          {/if}
        </dl>
      {/if}
      {#if runningUpdate}
        <p class="row changed hint" data-testid="update-hint">
          <span>Für die Engine dieses Servers liegt Version {runningUpdate.available} vor (installiert {runningUpdate.installed}).</span>
          <button onclick={() => (store.navigate = { tab: 'engines' })}>Zu den Engines</button>
        </p>
      {/if}
      {#each store.notices as n}
        <p class="changed hint">{n}</p>
      {/each}
      <span class="grow"></span>
      <div class="row controls">
        <button onclick={restart} disabled={!store.run || s.state === 'stopping'}>Neu starten</button>
        <button class="danger" onclick={stop} disabled={!isRunning(s) || s.state === 'stopping'}>Stopp</button>
      </div>
    </section>
    <Gpus />
    <Terminal />
    <Smoke />
    {#if store.run}
      <section class="card params" aria-label="Aktive Parameter" data-testid="tile-params">
        <div class="row">
          <h2>Aktive Parameter</h2>
          <span class="grow"></span>
          {#if store.run.preset_id}
            <button class="accent-text" onclick={() => openPreset(store.run?.preset_id ?? null)}>Im Editor öffnen</button>
          {/if}
        </div>
        {#if active.length}
          <dl class="flags mono">
            {#each active as a}
              <dt>{a.flag}</dt>
              <dd>{a.value}</dd>
            {/each}
          </dl>
        {/if}
        <div>
          <span class="label">Befehl</span>
          <p class="output mono command">{store.run.command_line}</p>
        </div>
      </section>
    {/if}
    <Gateway />
    <!-- UI-008/AK2: Leitplanken und Wächter wirken am Modell-Endpunkt; ohne ihn keine Kachel -->
    {#if store.gateway || store.controlEvents.length}<ControlEvents />{/if}
  </section>
  </div>
{/if}

<style>
  /* Bildlauf außen: Ein Raster mit fester Höhe ließe seine Zeilen nicht mit dem Inhalt wachsen. */
  .scroller {
    height: 100%;
    overflow: auto;
  }
  /* Raster mit vier gleich breiten Spalten (Spec §6.2, UI-003/AK2) */
  .bento {
    --control-h: 44px;
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    grid-auto-rows: minmax(168px, auto);
    grid-auto-flow: row dense;
    align-content: start;
    gap: var(--gap);
  }
  .bento > :global(*) {
    min-width: 0;
  }
  .full {
    margin-bottom: var(--gap);
  }
  .server {
    grid-column: span 2;
    grid-row: span 2;
    display: flex;
    flex-direction: column;
    gap: 16px;
    padding: 24px 26px;
  }
  .bento > :global(.terminal) {
    grid-column: span 3;
    grid-row: span 2;
  }
  .bento > :global(.smoke) {
    grid-row: span 2;
  }
  .params,
  .bento > :global(.gateway),
  .bento > :global(.events) {
    grid-column: span 2;
  }
  .guide {
    height: 100%;
    overflow: auto;
  }
  .empty {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 12px 16px;
  }
  .empty p {
    flex: 1 1 240px;
    margin: 0;
  }
  .upper {
    text-transform: uppercase;
    letter-spacing: 0.6px;
  }
  .run-label {
    margin: 0;
    font-size: 16px;
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .state-line {
    display: flex;
    align-items: center;
    gap: 16px;
  }
  .state-dot {
    width: 14px;
    height: 14px;
    flex: 0 0 auto;
    border-radius: 50%;
    background: var(--muted);
  }
  .state-dot.ok {
    background: var(--green);
    outline: 6px solid var(--ok-halo);
  }
  .state-dot.warn {
    background: var(--amber);
  }
  .state-dot.error {
    background: var(--red);
  }
  .state {
    overflow-wrap: anywhere;
  }
  .state.ok {
    color: var(--green-text);
  }
  .state.warn {
    color: var(--amber-text);
  }
  .state.error {
    color: var(--red-text);
  }
  .state.idle {
    color: var(--muted);
  }
  .server dl {
    padding-top: 14px;
    border-top: 1px solid var(--line);
  }
  .wide {
    flex-basis: 100%;
  }
  .hint {
    flex-wrap: wrap;
    margin: 0;
  }
  .controls {
    flex-wrap: wrap;
    gap: 12px;
  }
  .params {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 22px 24px;
  }
  .flags {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    column-gap: 16px;
    margin: 0;
  }
  .flags dt,
  .flags dd {
    margin: 0;
    padding: 8px 0;
    border-top: 1px solid var(--line);
    overflow-wrap: anywhere;
  }
  .flags dt {
    color: var(--muted);
  }
  .flags dd {
    text-align: right;
  }
  .command {
    margin: 4px 0 0;
    overflow-wrap: anywhere;
  }
  /* Unter 1100 px zwei Spalten, das Terminal über beide; unter 640 px eine (Spec §6.2) */
  @media (max-width: 1099.98px) {
    .bento {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
    .bento > :global(.terminal) {
      grid-column: span 2;
    }
  }
  @media (max-width: 639.98px) {
    .bento {
      grid-template-columns: minmax(0, 1fr);
    }
    .server,
    .params,
    .bento > :global(*),
    .bento > :global(.terminal),
    .bento > :global(.smoke),
    .bento > :global(.gateway),
    .bento > :global(.events) {
      grid-column: auto;
      grid-row: auto;
    }
  }
  @media (max-width: 899.98px) {
    .scroller {
      height: auto;
      overflow: visible;
    }
  }
</style>
