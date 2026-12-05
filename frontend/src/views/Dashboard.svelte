<script lang="ts">
  // Laufender Server (D1): Zustand, Adresse, Befehl, Steuerung, Terminal.
  import { isRunning, stateLabel, store } from '../lib/store.svelte';
  import { transport } from '../lib/transport';
  import Gpus from './Gpus.svelte';
  import Smoke from './Smoke.svelte';
  import Terminal from './Terminal.svelte';

  let s = $derived(store.state);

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

<section class="dashboard">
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
    {#each store.notices as n}
      <p class="changed">{n}</p>
    {/each}
  </div>
  <Gpus />
  <Smoke />
  <Terminal />
</section>

<style>
  .dashboard {
    display: grid;
    grid-template-rows: auto auto auto 1fr;
    gap: 12px;
    height: 100%;
    min-height: 0;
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
