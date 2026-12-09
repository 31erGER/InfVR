<script lang="ts">
  // Laufender Server (D1): Zustand, Adresse, Befehl, Steuerung, Terminal.
  // Ohne Engine führt die Ersteinrichtung (START-003); ohne Server nennt die Ansicht den
  // nächsten Schritt (START-004).
  import { setupSteps, setupView } from '../lib/setup';
  import { isRunning, stateLabel, store } from '../lib/store.svelte';
  import { transport } from '../lib/transport';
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
</script>

{#if setup === 'guide'}
  <section class="guide">
    <Setup />
  </section>
{:else}
<section class="dashboard">
  {#if setup === 'list'}<Setup compact />{/if}
  <div class="card status">
    <div class="row">
      <span class="dot {s.state}"></span>
      <h2>{store.run?.label || 'Kein Server'}</h2>
      <span class="state">{stateLabel(s)}</span>
      <span class="grow"></span>
      {#if s.state === 'crashed'}
        <button onclick={acknowledge}>Zur Kenntnis genommen</button>
      {/if}
      <button onclick={restart} disabled={!store.run || s.state === 'stopping'}>Neu starten</button>
      <button class="danger" onclick={stop} disabled={!isRunning(s) || s.state === 'stopping'}>Stopp</button>
    </div>
    <dl>
      {#if s.state === 'ready'}
        <dt>Adresse</dt>
        <dd class="row">
          <span class="mono">{s.endpoint_url}</span>
          <button onclick={() => copy(s.state === 'ready' ? s.endpoint_url : '')}>Kopieren</button>
        </dd>
      {/if}
      {#if 'pid' in s}
        <dt>Prozess</dt>
        <dd class="mono">PID {s.pid}{'started_at_ms' in s ? ` · gestartet ${new Date(s.started_at_ms).toLocaleTimeString()}` : ''}</dd>
      {/if}
      {#if s.state === 'crashed'}
        <dt>Ursache</dt>
        <dd class="error-text mono">
          {s.exit_code != null ? `Exit-Code ${s.exit_code}` : ''}{s.signal != null ? `Signal ${s.signal}` : ''} – {s.last_error}
        </dd>
      {/if}
      {#if store.run}
        <dt>Befehl</dt>
        <dd class="mono command">{store.run.command_line}</dd>
      {/if}
    </dl>
    {#if empty}
      <p class="row empty" data-testid="empty-dashboard">
        <span>{empty.text}</span>
        <button class="primary" onclick={empty.go}>{empty.action}</button>
      </p>
    {/if}
    {#if runningUpdate}
      <p class="row changed" data-testid="update-hint">
        <span>Für die Engine dieses Servers liegt Version {runningUpdate.available} vor (installiert {runningUpdate.installed}).</span>
        <button onclick={() => (store.navigate = { tab: 'engines' })}>Zu den Engines</button>
      </p>
    {/if}
    {#each store.notices as n}
      <p class="changed">{n}</p>
    {/each}
  </div>
  <Gateway />
  <Gpus />
  <Smoke />
  <Terminal />
</section>
{/if}

<style>
  .dashboard {
    display: flex;
    flex-direction: column;
    gap: 12px;
    height: 100%;
    min-height: 0;
  }
  /* das Terminal, die letzte Karte, nimmt den Rest der Höhe */
  .dashboard > :global(:last-child) {
    flex: 1 1 0;
    min-height: 120px;
  }
  .guide {
    height: 100%;
    overflow: auto;
  }
  .empty {
    margin: 12px 0 0;
  }
  .status h2 {
    font-size: 18px;
  }
  .state {
    color: var(--muted);
  }
  dl {
    display: grid;
    grid-template-columns: 90px 1fr;
    gap: 6px 12px;
    margin: 12px 0 0;
  }
  dt {
    color: var(--muted);
  }
  dd {
    margin: 0;
  }
  .command {
    word-break: break-all;
  }
  .dot {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: var(--muted);
  }
  .dot.ready {
    background: var(--green);
  }
  .dot.crashed {
    background: var(--red);
  }
  .dot.starting,
  .dot.inspecting,
  .dot.downloading,
  .dot.stopping {
    background: var(--amber);
  }
</style>
