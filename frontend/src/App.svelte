<script lang="ts">
  // Rahmen (Spec v1.7 §6.1, Entwurf E1): Kopfzeile mit schwebender Leiste der Reiter,
  // Preset-Leiste als Kachel links.
  import { isRunning, stateLabel, store } from './lib/store.svelte';
  import { externalLinks } from './lib/links';
  import { transport } from './lib/transport';
  import Dashboard from './views/Dashboard.svelte';
  import Editor from './views/Editor.svelte';
  import Engines from './views/Engines.svelte';
  import Settings from './views/Settings.svelte';
  import Models from './views/Models.svelte';
  import Recommendations from './views/Recommendations.svelte';
  import TargetSwitch from './views/TargetSwitch.svelte';
  import CloseDialog from './views/CloseDialog.svelte';
  import DaemonDialog from './views/DaemonDialog.svelte';

  type Tab = 'dashboard' | 'editor' | 'models' | 'recommendations' | 'engines' | 'settings';
  let tab = $state<Tab>('dashboard');

  store.start();

  // DIST-020/AK4: In der Desktop-App öffnen Links in einen neuen Tab im Browser des Systems.
  $effect(() => externalLinks(document, transport.openExternal && ((url: string) => store.attempt(() => transport.openExternal!(url)))));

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
  <header>
    <div class="brand">
      <span class="logo" aria-hidden="true">
        <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="3" width="8" height="10" rx="2.5"></rect><rect x="14" y="3" width="7" height="6" rx="2.5"></rect><rect x="14" y="12" width="7" height="9" rx="2.5"></rect><rect x="3" y="16" width="8" height="5" rx="2.5"></rect></svg>
      </span>
      <h1>InfVR</h1>
    </div>
    <nav class="tabs float" aria-label="Ansichten">
      {#each [['dashboard', 'Dashboard'], ['editor', 'Parameter'], ['models', 'Modelle'], ['recommendations', 'Empfehlungen'], ['engines', 'Engines'], ['settings', 'Einstellungen']] as [id, label]}
        <button class="tab" aria-current={tab === id ? 'page' : undefined} onclick={() => (tab = id as Tab)}>
          {label}{#if id === 'engines' && store.updateCount()}<span class="counter" title="Engine-Updates verfügbar">{store.updateCount()}</span>{/if}
        </button>
      {/each}
    </nav>
    <span class="grow"></span>
    {#if store.error}<span class="error-text">{store.error}</span>{/if}
    <!-- UI-004/AK4: ohne Verbindung steht es als Text da, nicht nur als Farbe -->
    <span class="conn" role="status" title={store.connected ? 'mit dem Dienst verbunden' : 'keine Verbindung zum Dienst'}>
      <span class="dot" class:ok={store.connected} class:error={!store.connected} aria-hidden="true"></span>
      {#if store.connected}<span class="sr-only">mit dem Dienst verbunden</span>{:else}<span class="error-text">keine Verbindung zum Dienst</span>{/if}
    </span>
  </header>
  <div class="body">
    <div class="side">
    <!-- UI-006: Ziel des festen Modellnamens, von jeder Ansicht aus -->
    <TargetSwitch />
    <aside class="presets card">
      <h2>Presets</h2>
      {#each store.presets as group (group.model)}
        <div class="group">
          <p class="model mono">{group.model}</p>
          {#each group.presets as p (p.id)}
            <button class="preset" aria-pressed={store.selectedPresetId === p.id} onclick={() => open(p.id)}>
              <span class="name">{p.name}</span>
              {#if p.default_for_model || (store.run?.preset_id === p.id && isRunning(store.state))}
                <span class="marks">
                  {#if store.run?.preset_id === p.id && isRunning(store.state)}<span class="running"><span class="dot ok" aria-hidden="true"></span>{stateLabel(store.state)}</span>{/if}
                  {#if p.default_for_model}<span class="standard" title="Standard-Preset des Modells (CMD-008)"><svg aria-hidden="true" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linejoin="round"><path d="M12 3l2.7 5.6 6.1.9-4.4 4.3 1 6.1L12 17l-5.4 2.9 1-6.1-4.4-4.3 6.1-.9z"></path></svg>Standard</span>{/if}
                </span>
              {/if}
            </button>
          {/each}
        </div>
      {/each}
      {#each store.presetErrors as e}<p class="error-text small">{e}</p>{/each}
      <span class="grow"></span>
      <button class="new accent-text" onclick={() => open(null)}>+ Neues Preset</button>
    </aside>
    </div>
    <main class="content">
      {#if tab === 'dashboard'}<Dashboard />
      {:else if tab === 'editor'}<Editor />
      {:else if tab === 'models'}<Models focus={focusEntry} />
      {:else if tab === 'recommendations'}<Recommendations />
      {:else if tab === 'engines'}<Engines />
      {:else}<Settings />{/if}
    </main>
  </div>
</div>
<CloseDialog />
<DaemonDialog />

<style>
  /* Rahmen (Spec §6.1): Kopfzeile auf dem Grund, Preset-Leiste als Kachel, Inhalt */
  .frame {
    display: grid;
    grid-template-rows: auto minmax(0, 1fr);
    gap: var(--gap);
    height: 100%;
    padding: var(--gap);
  }
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 16px 20px;
    min-width: 0;
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .logo {
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    border-radius: 12px;
    background: var(--blue-tint);
    color: var(--blue-text);
  }
  .brand h1 {
    font-size: 20px;
  }
  .conn {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
  }
  .body {
    display: grid;
    grid-template-columns: clamp(240px, 20vw, 270px) minmax(0, 1fr);
    gap: var(--gap);
    min-height: 0;
  }
  .side {
    display: flex;
    flex-direction: column;
    gap: var(--gap);
    min-height: 0;
    min-width: 0;
    overflow: auto;
  }
  /* Die Preset-Leiste läuft in sich; das Ziel darüber bleibt stehen. */
  .presets {
    flex: 1 1 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 22px 18px;
    overflow: auto;
    min-height: 160px;
  }
  .group {
    display: flex;
    flex-direction: column;
    gap: 10px;
    margin-top: 10px;
  }
  .model {
    margin: 0;
    font-size: 12px;
    color: var(--muted);
    overflow-wrap: anywhere;
  }
  .preset {
    flex-direction: column;
    align-items: flex-start;
    gap: 3px;
    width: 100%;
    min-height: 58px;
    padding: 9px 14px;
    text-align: left;
  }
  .preset .name {
    overflow-wrap: anywhere;
  }
  .marks {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
    font-size: 12px;
    font-weight: 500;
    color: var(--muted);
  }
  .running {
    display: flex;
    align-items: center;
    gap: 5px;
    color: var(--green-text);
  }
  .standard {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .new {
    min-height: 46px;
    flex: 0 0 auto;
  }
  .small {
    font-size: 12px;
  }
  .content {
    min-width: 0;
    min-height: 0;
    overflow: hidden;
  }
  /* Unter 900 px rückt die Preset-Leiste über den Inhalt (Spec §6.1). */
  @media (max-width: 899.98px) {
    .frame {
      height: auto;
      min-height: 100%;
      padding: 16px;
      gap: 16px;
    }
    .body {
      grid-template-columns: minmax(0, 1fr);
      gap: 16px;
    }
    .presets {
      flex: 0 0 auto;
      max-height: 40vh;
    }
    .content {
      overflow: visible;
    }
  }
</style>
