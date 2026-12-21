<script lang="ts">
  // Rahmen der bisherigen Oberfläche (UI-011; Spec v1.7 §6.1, v1.12 §5): Kopfzeile mit der schwebenden Leiste der Reiter und dem
  // laufenden Template, darunter die Ansicht.
  import { isRunning, stateLabel, store, type Tab } from '../lib/store.svelte';
  import { fullVersion, shortVersion } from '../lib/version';
  import AnalyticsView from '../ui/AnalyticsView.svelte';
  import Dashboard from './Dashboard.svelte';
  import Engines from './Engines.svelte';
  import Settings from './Settings.svelte';
  import Models from './Models.svelte';
  import Recommendations from './Recommendations.svelte';
  import Templates from './Templates.svelte';

  const TABS: Array<[Tab, string]> = [
    ['start', 'Start'],
    ['templates', 'Templates'],
    ['models', 'Modelle'],
    ['engines', 'Engines'],
    ['analytics', 'Statistik'],
    ['settings', 'Einstellungen'],
  ];
  let tab = $state<Tab>('start');
  /** Abschnitt der Ansicht „Modelle“: vorhandene oder die Empfehlungsliste (UI-010/AK3) */
  let section = $state<'own' | 'load'>('own');

  // Wechsel, den eine Ansicht anfordert (z. B. „Template anlegen“ im Katalog)
  let focusEntry = $state<string | null>(null);
  $effect(() => {
    const n = store.navigate;
    if (!n) return;
    tab = n.tab === 'server' ? 'start' : n.tab;
    focusEntry = n.entry ?? null;
    if (n.tab === 'models') section = n.section ?? 'own';
    store.navigate = null;
  });

  // Der Reiter „Templates“ zeigt ein vorhandenes: das gewählte, das laufende oder das erste.
  function open(id: Tab) {
    if (id === 'templates' && !store.selectedPresetId && !store.presetSeed) {
      const all = [...store.allPresets(), ...store.standards.map((s) => s.preset)];
      store.selectedPresetId = (all.find((p) => store.isActive(p)) ?? all[0])?.id ?? null;
    }
    tab = id;
  }

  // UI-006/AK1: Was läuft, steht in jeder Ansicht.
  let active = $derived(isRunning(store.state) ? (store.findPreset(store.run?.preset_id)?.name ?? store.run?.label ?? 'Server') : null);
</script>

<div class="frame">
  <header>
    <div class="brand">
      <img class="logo" src="/marke.png" alt="" width="40" height="40" />
      <h1>InfVR</h1>
      {#if shortVersion(store.info)}
        <span class="ver muted mono" data-testid="app-version-badge" title={fullVersion(store.info)}>{shortVersion(store.info)}</span>
      {/if}
    </div>
    <nav class="tabs float" aria-label="Ansichten">
      {#each TABS as [id, label]}
        <button class="tab" aria-current={tab === id ? 'page' : undefined} onclick={() => open(id)}>
          {label}{#if id === 'engines' && store.updateCount()}<span class="counter" title="Engine-Updates verfügbar">{store.updateCount()}</span>{/if}
        </button>
      {/each}
    </nav>
    <span class="grow"></span>
    {#if store.error}<span class="error-text">{store.error}</span>{/if}
    <span class="running" data-testid="running">
      {#if active}
        <span class="dot" class:ok={store.state.state === 'ready'} class:warn={store.state.state !== 'ready'} aria-hidden="true"></span>
        <strong>{active}</strong> <span class="muted">{stateLabel(store.state)}</span>
      {:else if store.state.state === 'crashed'}
        <span class="dot error" aria-hidden="true"></span><span class="error-text">{stateLabel(store.state)}</span>
      {:else}
        <span class="muted">kein Modell geladen</span>
      {/if}
    </span>
    <!-- UI-004/AK4: ohne Verbindung steht es als Text da, nicht nur als Farbe -->
    <span class="conn" role="status">
      {#if store.connected}
        <span class="sr-only">mit dem Dienst verbunden</span>
      {:else if store.connectionKnown}
        <span class="dot error" aria-hidden="true"></span><span class="error-text">keine Verbindung zum Dienst</span>
      {:else}
        <span class="muted">verbindet …</span>
      {/if}
    </span>
  </header>
  <main class="content">
    {#if tab === 'start'}<Dashboard />
    {:else if tab === 'templates'}<Templates />
    {:else if tab === 'models'}
      <div class="models">
        <div class="row sections" role="group" aria-label="Modelle">
          <button aria-pressed={section === 'own'} onclick={() => (section = 'own')}>Auf diesem Rechner</button>
          <button aria-pressed={section === 'load'} onclick={() => (section = 'load')}>Marketplace</button>
        </div>
        <div class="section">
          {#if section === 'own'}<Models focus={focusEntry} />{:else}<Recommendations />{/if}
        </div>
      </div>
    {:else if tab === 'engines'}<Engines />
    {:else if tab === 'analytics'}
      <div class="analytics-wrap"><AnalyticsView /></div>
    {:else}<Settings />{/if}
  </main>
</div>

<style>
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
  .ver {
    font-size: 12px;
  }
  /* Zeichen aus icon/ (tools/icon.sh) */
  .logo {
    display: block;
    width: 40px;
    height: 40px;
  }
  .brand h1 {
    font-size: 20px;
  }
  .running,
  .conn {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
    min-width: 0;
  }
  .running strong {
    overflow-wrap: anywhere;
  }
  .content {
    /* hält verborgene Texte für Vorlesehilfen im Rahmen; sonst rollt die ganze Seite mit */
    position: relative;
    min-width: 0;
    min-height: 0;
    overflow: hidden;
  }
  .models {
    display: grid;
    grid-template-rows: auto minmax(0, 1fr);
    gap: 16px;
    height: 100%;
    min-height: 0;
  }
  .sections {
    flex-wrap: wrap;
  }
  .section {
    min-width: 0;
    min-height: 0;
  }
  .analytics-wrap {
    height: 100%;
    overflow: auto;
  }
  @media (max-width: 899.98px) {
    .frame {
      height: auto;
      min-height: 100%;
      padding: 16px;
      gap: 16px;
    }
    .content {
      overflow: visible;
    }
    .models {
      height: auto;
    }
  }
</style>
