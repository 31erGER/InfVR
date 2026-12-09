<script lang="ts">
  // Rahmen (Reihe D): Preset-Leiste links, Reiter oben.
  import { isRunning, stateLabel, store } from './lib/store.svelte';
  import Dashboard from './views/Dashboard.svelte';
  import Editor from './views/Editor.svelte';
  import Engines from './views/Engines.svelte';
  import Settings from './views/Settings.svelte';
  import Models from './views/Models.svelte';
  import CloseDialog from './views/CloseDialog.svelte';
  import DaemonDialog from './views/DaemonDialog.svelte';

  type Tab = 'dashboard' | 'editor' | 'models' | 'engines' | 'settings';
  let tab = $state<Tab>('dashboard');

  store.start();

  // Wechsel, den eine Ansicht anfordert (z. B. „Preset anlegen“ im Katalog)
  let focusEntry = $state<string | null>(null);
  $effect(() => {
    const n = store.navigate;
    if (!n) return;
    tab = n.tab;
    focusEntry = n.entry ?? null;
    store.navigate = null;
  });

  function open(id: string | null) {
    store.selectedPresetId = id;
    tab = 'editor';
  }
</script>

<div class="frame">
  <aside class="presets">
    <div class="row brand">
      <h1>InfVR</h1>
      <span class="conn" class:on={store.connected} title={store.connected ? 'mit dem Dienst verbunden' : 'keine Verbindung zum Dienst'}></span>
    </div>
    <button class="new" onclick={() => open(null)}>+ Neues Preset</button>
    {#each store.presets as group (group.model)}
      <div class="group">
        <p class="model mono">{group.model}</p>
        {#each group.presets as p (p.id)}
          <button class="preset" class:active={store.selectedPresetId === p.id} onclick={() => open(p.id)}>
            {p.name}
            {#if p.default_for_model}<span class="standard" title="Standard-Preset des Modells (CMD-008)">Standard</span>{/if}
            {#if store.run?.preset_id === p.id && isRunning(store.state)}<span class="running">● {stateLabel(store.state)}</span>{/if}
          </button>
        {/each}
      </div>
    {/each}
    {#each store.presetErrors as e}<p class="error-text small">{e}</p>{/each}
  </aside>
  <main>
    <nav class="row">
      {#each [['dashboard', 'Dashboard'], ['editor', 'Parameter'], ['models', 'Modelle'], ['engines', 'Engines'], ['settings', 'Einstellungen']] as [id, label]}
        <button class="tab" class:active={tab === id} onclick={() => (tab = id as Tab)}>
          {label}{#if id === 'engines' && store.updateCount()}<span class="count" title="Engine-Updates verfügbar">{store.updateCount()}</span>{/if}
        </button>
      {/each}
      <span class="grow"></span>
      {#if store.error}<span class="error-text">{store.error}</span>{/if}
    </nav>
    <div class="content">
      {#if tab === 'dashboard'}<Dashboard />
      {:else if tab === 'editor'}<Editor />
      {:else if tab === 'models'}<Models focus={focusEntry} />
      {:else if tab === 'engines'}<Engines />
      {:else}<Settings />{/if}
    </div>
  </main>
</div>
<CloseDialog />
<DaemonDialog />

<style>
  .frame {
    display: grid;
    grid-template-columns: 250px 1fr;
    height: 100%;
  }
  .presets {
    background: var(--surface);
    border-right: 1px solid var(--line);
    padding: 14px;
    overflow: auto;
    display: grid;
    gap: 8px;
    align-content: start;
  }
  .brand h1 {
    font-size: 18px;
  }
  .conn {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--red);
  }
  .conn.on {
    background: var(--green);
  }
  .model {
    margin: 8px 0 4px;
    color: var(--muted);
    word-break: break-all;
  }
  .preset {
    display: grid;
    width: 100%;
    text-align: left;
    background: none;
    border-color: transparent;
  }
  .standard {
    margin-left: 6px;
    font-size: 11px;
    color: var(--muted);
    border: 1px solid var(--line);
    border-radius: 4px;
    padding: 0 4px;
  }
  .preset.active {
    border-color: var(--blue);
    background: var(--surface-2);
  }
  .running {
    font-size: 11px;
    color: var(--green);
  }
  .small {
    font-size: 12px;
  }
  main {
    display: grid;
    grid-template-rows: auto 1fr;
    min-width: 0;
    min-height: 0;
  }
  nav {
    padding: 10px 16px;
    border-bottom: 1px solid var(--line);
  }
  .tab {
    background: none;
    border-color: transparent;
  }
  .count {
    margin-left: 6px;
    padding: 0 6px;
    border-radius: 8px;
    font-size: 11px;
    background: var(--amber);
    color: var(--bg);
  }
  .tab.active {
    border-color: var(--blue);
    color: var(--blue);
  }
  .content {
    padding: 14px 16px;
    min-height: 0;
    overflow: hidden;
  }
</style>
