<script lang="ts">
  // Rahmen der neuen Oberfläche (UI-012, Spec v1.13 §4): Leiste mit den Zielen und dem
  // Steckplatz, Kopfzeile mit Adresse, Suche und Meldungen, darunter die Ansicht.
  import { contextLengthOf, maxOutputTokensOf, modelName } from '../lib/gateway';
  import { fullVersion, shortVersion } from '../lib/version';
  import { assistantShown } from '../lib/setup';
  import { store } from '../lib/store.svelte';
  import ConnectClient from '../views/ConnectClient.svelte';
  import Address from './Address.svelte';
  import AnalyticsView from './AnalyticsView.svelte';
  import Confirm from './Confirm.svelte';
  import EnginesView from './EnginesView.svelte';
  import Icon from './Icon.svelte';
  import ModelsView from './ModelsView.svelte';
  import Notices from './Notices.svelte';
  import Search from './Search.svelte';
  import ServerView from './ServerView.svelte';
  import SettingsView from './SettingsView.svelte';
  import Slot from './Slot.svelte';
  import { runningName, starter } from './start.svelte';
  import StartView from './StartView.svelte';
  import { ui, VIEWS } from './state.svelte';
  import TemplatesView from './TemplatesView.svelte';

  // Wechsel, den eine Ansicht oder ein geteilter Baustein anfordert
  $effect(() => {
    const n = store.navigate;
    if (!n) return;
    store.navigate = null;
    if (n.tab === 'models') {
      ui.models = n.section ?? 'own';
      ui.entry = n.entry ?? null;
    }
    ui.go(n.tab);
  });

  // Hell und Dunkel mit einem Griff; „System“ steht in den Einstellungen.
  let dark = $derived(store.theme === 'dark');

  let setup = $derived(ui.view === 'start' && store.loaded && assistantShown(store.setupGuide, store.engines.length, store.setupOpen));
  let title = $derived(setup ? 'Modell einrichten' : (VIEWS.find((v) => v.id === ui.view)?.label ?? ''));
  let connectable = $derived(
    [...store.allPresets(), ...store.standards.map((s) => s.preset)]
      .filter((p) => modelName(p) && store.engines.some((e) => e.id === p.engine_id))
      .map((p) => ({ id: modelName(p), contextWindow: contextLengthOf(p, store.catalog?.items), maxTokens: maxOutputTokensOf(p, store.catalog?.items) })),
  );

  function onKey(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
      e.preventDefault();
      ui.search = !ui.search;
    } else if (e.key === 'Escape' && ui.connect) ui.connect = false;
  }
</script>

<svelte:window onkeydown={onKey} />

{#snippet goal(v: (typeof VIEWS)[number])}
  <button class="goal" aria-current={ui.view === v.id ? 'page' : undefined} onclick={() => ui.go(v.id)}>
    <span class="pill"><Icon name={v.icon} size={22} /></span>
    {v.label}{#if v.id === 'engines' && store.updateCount()}<span class="sr-only">, {store.updateCount()} Updates</span>{/if}
  </button>
{/snippet}

<div class="shell">
  <aside class="rail">
    <div class="brand">
      <img class="logo" src="/marke.png" alt="InfVR" width="40" height="40" />
      {#if shortVersion(store.info)}
        <button
          class="ver mono"
          data-testid="app-version-badge"
          title={fullVersion(store.info)}
          aria-label={fullVersion(store.info)}
          onclick={() => {
            ui.settings = 'look';
            ui.go('settings');
          }}
        >
          {shortVersion(store.info)}
        </button>
      {/if}
    </div>
    <nav class="goals" aria-label="Ansichten">
      {#each VIEWS.filter((v) => v.id !== 'settings') as v (v.id)}{@render goal(v)}{/each}
      <span class="space"></span>
      {@render goal(VIEWS[VIEWS.length - 1])}
    </nav>
    <div class="slot"><Slot /></div>
  </aside>

  <div class="page">
    <header>
      <h1>{title}</h1>
      {#if shortVersion(store.info)}
        <button
          class="head-ver mono"
          title={fullVersion(store.info)}
          aria-label={fullVersion(store.info)}
          onclick={() => {
            ui.settings = 'look';
            ui.go('settings');
          }}
        >
          {shortVersion(store.info)}
        </button>
      {/if}
      <Address />
      <span class="space"></span>
      <button class="find" aria-label="Suchen (Strg+K)" onclick={() => (ui.search = true)}>
        <Icon name="search" size={18} /><span class="words">Suchen</span><kbd>Strg K</kbd>
      </button>
      {#if !setup}<button class="primary tall" aria-label="Modell einrichten" onclick={() => store.openSetup()}><Icon name="plus" size={18} /><span class="words">Modell einrichten</span></button>{/if}
      <button class="icon round scheme" aria-label={dark ? 'Helles Farbschema' : 'Dunkles Farbschema'} title={dark ? 'Helles Farbschema' : 'Dunkles Farbschema'} onclick={() => store.setAppearance(dark ? 'light' : 'dark')}>
        <Icon name={dark ? 'sun' : 'moon'} />
      </button>
      <Notices />
    </header>

    {#if !store.connected}
      <p class="banner" class:error={store.connectionKnown} role="status">
        <span>{store.connectionKnown ? 'Keine Verbindung zum Dienst. Was du siehst, ist der letzte bekannte Stand.' : 'verbindet …'}</span>
      </p>
    {/if}

    <main>
      {#if ui.view === 'start'}<StartView />
      {:else if ui.view === 'server'}<ServerView />
      {:else if ui.view === 'templates'}<TemplatesView />
      {:else if ui.view === 'models'}<ModelsView />
      {:else if ui.view === 'engines'}<EnginesView />
      {:else if ui.view === 'analytics'}<AnalyticsView />
      {:else}<SettingsView />{/if}
    </main>
  </div>
</div>

<div class="toasts" aria-live="polite">
  {#if store.error}
    <div class="toast error" role="alert" data-testid="error">
      <Icon name="warning" />
      <span>{store.error}</span>
      <button class="icon ghost" aria-label="Meldung schließen" onclick={() => (store.error = null)}><Icon name="close" size={18} /></button>
    </div>
  {/if}
  {#if ui.toast}<div class="toast" data-testid="toast"><Icon name="check" /><span>{ui.toast}</span></div>{/if}
</div>

{#if ui.search}<Search />{/if}
{#if ui.connect && store.gateway?.address}
  <div class="scrim">
    <div class="dialog float wide" role="dialog" aria-modal="true" aria-label="Client verbinden">
      <h2>Client verbinden</h2>
      <p class="muted">Ein Client braucht nur die Adresse und einen Modellnamen. Der Name entscheidet, welches Template startet.</p>
      <ConnectClient address={store.gateway.address} models={connectable} />
      <div class="actions"><button class="primary" onclick={() => (ui.connect = false)}>Fertig</button></div>
    </div>
  </div>
{/if}
{#if starter.pending}
  {@const p = starter.pending}
  <Confirm
    title="Modell wechseln?"
    text="Für „{p.preset.name}“ wird „{runningName()}“ beendet. Laufende Anfragen brechen ab."
    confirm="Beenden und starten"
    other={p.target
      ? {
          label: 'Nur Ziel setzen',
          onselect: () => {
            starter.cancel();
            void store.setTarget(p.preset.id, false);
          },
        }
      : undefined}
    onconfirm={() => starter.confirm()}
    oncancel={() => starter.cancel()}
  />
{/if}

<style>
  .shell {
    /* ein Rand für Kopfzeile und jede Ansicht: Alle Kanten fluchten, auch auf breiten Bildschirmen */
    --side: max(28px, calc((100vw - var(--rail) - 1640px) / 2));
    display: grid;
    grid-template-columns: var(--rail) minmax(0, 1fr);
    height: 100%;
  }

  /* ---------- Leiste ---------- */
  .rail {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    padding: 20px 8px 12px;
    overflow: hidden auto;
    background: var(--rail-bg);
    color: var(--rail-text);
    scrollbar-width: none;
  }
  .brand {
    flex: 0 0 auto;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    margin-bottom: 10px;
  }
  .logo {
    display: block;
  }
  .ver {
    flex: 0 0 auto;
    min-height: 24px;
    padding: 2px 9px;
    border: 1px solid var(--rail-line);
    border-radius: 999px;
    background: var(--rail-on);
    color: var(--rail-on-text);
    font-size: 11px;
    font-weight: 700;
    line-height: 1.4;
  }
  .ver:hover:not(:disabled) {
    background: var(--rail-text);
    color: var(--rail-bg);
  }
  .head-ver {
    display: none;
    flex: 0 0 auto;
    min-height: 28px;
    padding: 2px 10px;
    border-radius: 999px;
    background: var(--surface);
    color: var(--muted);
    font-size: 11.5px;
    font-weight: 700;
  }
  .head-ver:hover:not(:disabled) {
    background: var(--control-hover);
    color: var(--text);
  }
  .goals {
    display: contents;
  }
  .space {
    flex: 1;
  }
  .goal {
    flex: 0 0 auto;
    flex-direction: column;
    gap: 4px;
    width: 100%;
    height: auto;
    padding: 6px 0;
    border: 0;
    border-radius: 16px;
    background: none;
    color: var(--rail-text);
    font-size: 12px;
    font-weight: 600;
  }
  .goal[aria-current='page'],
  .goal:hover:not(:disabled) {
    background: none;
    color: var(--rail-on-text);
  }
  .pill {
    position: relative;
    display: grid;
    place-items: center;
    width: 60px;
    height: 36px;
    border-radius: 999px;
    transition: background-color var(--dur) ease;
  }
  .goal:hover .pill,
  .goal[aria-current='page'] .pill {
    background: var(--rail-on);
  }
  .slot {
    width: 100%;
    margin-top: 8px;
    padding-top: 12px;
    border-top: 1px solid var(--rail-line);
  }
  .rail :global(:focus-visible) {
    outline-color: var(--rail-on-text);
    outline-offset: -2px;
  }

  /* ---------- Kopfzeile ---------- */
  .page {
    display: flex;
    flex-direction: column;
    gap: var(--gap);
    min-width: 0;
    min-height: 0;
    padding: 22px var(--side) 0;
  }
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 12px;
  }
  h1 {
    margin-right: 12px;
    font-size: 30px;
    letter-spacing: -0.02em;
  }
  .find {
    min-height: 44px;
    gap: 10px;
    padding: 0 10px 0 16px;
    background: var(--surface);
    color: var(--muted);
    font-weight: 600;
  }
  kbd {
    padding: 3px 9px;
    border-radius: 999px;
    background: var(--surface-2);
    font: 600 12px/1.5 var(--font-ui);
  }
  .tall {
    min-height: 44px;
  }
  .round {
    width: 44px;
    height: 44px;
    background: var(--surface);
  }
  main {
    /* hält verborgene Texte für Vorlesehilfen im Rahmen; sonst rollt die ganze Seite mit */
    position: relative;
    flex: 1;
    min-height: 0;
    overflow: auto;
    /* Platz für den Fokusrahmen am Rand und für den Abschluss */
    margin: 0 calc(var(--side) * -1);
    padding: 3px var(--side) 28px;
  }

  /* ---------- Einblendungen ---------- */
  .toasts {
    position: fixed;
    right: 24px;
    bottom: 24px;
    z-index: 60;
    display: grid;
    justify-items: end;
    gap: 10px;
  }
  .toast {
    display: flex;
    align-items: center;
    gap: 12px;
    max-width: min(520px, calc(100vw - 48px));
    padding: 12px 18px;
    border-radius: 20px;
    background: var(--primary-bg);
    color: var(--on-primary);
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .toast.error {
    padding: 8px 8px 8px 18px;
    background: var(--error-tint);
    color: var(--text);
  }
  .wide {
    width: min(720px, 100%);
  }

  @media (max-width: 1099.98px) {
    .find kbd,
    .words {
      display: none;
    }
    .find,
    .tall {
      width: 44px;
      padding: 0;
    }
  }

  /* schmal: Leiste unten, die Seite rollt als Ganzes (Spec v1.13 §4) */
  @media (max-width: 759.98px) {
    .shell {
      --side: 16px;
      grid-template-columns: minmax(0, 1fr);
      grid-template-rows: minmax(0, 1fr) auto;
    }
    .page {
      order: -1;
      gap: 16px;
      padding: 14px var(--side) 0;
    }
    main {
      padding-bottom: 20px;
    }
    .rail {
      flex-direction: row;
      gap: 0;
      padding: 6px 4px;
      overflow: hidden;
    }
    .brand,
    .space {
      display: none;
    }
    .head-ver {
      display: inline-flex;
      align-items: center;
    }
    header .space {
      display: block;
    }
    .goal {
      flex: 1 1 auto;
      width: auto;
      min-width: 0;
      padding: 2px 0;
      font-size: 10.5px;
      letter-spacing: -0.01em;
    }
    .pill {
      width: 44px;
      height: 30px;
    }
    .slot {
      width: auto;
      margin: 0;
      padding: 0 2px;
      border: 0;
    }
    header {
      gap: 8px;
    }
    h1 {
      font-size: 23px;
      margin-right: 0;
    }
    /* steht unter Einstellungen, Darstellung */
    .scheme {
      display: none;
    }
    header :global(.address) {
      order: 1;
      flex: 1 1 100%;
    }
    .toasts {
      right: 12px;
      bottom: 84px;
      left: 12px;
    }
  }
</style>
