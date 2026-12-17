<script lang="ts">
  // Suche und Sprung (UI-012/AK4, Strg+K): Ansichten, Templates, Modelle, Engines und
  // Abschnitte der Einstellungen. Pfeiltasten wählen, Eingabe öffnet, Umschalt+Eingabe startet
  // ein Template.
  import { locationText } from '../lib/catalog';
  import { modelName } from '../lib/gateway';
  import { store } from '../lib/store.svelte';
  import type { ServerPreset } from '../lib/types';
  import Icon, { type IconName } from './Icon.svelte';
  import { hits, type Hit } from './search';
  import { starter } from './start.svelte';
  import { SETTINGS, ui, VIEWS } from './state.svelte';

  interface Row extends Hit {
    icon: IconName;
    open: () => void;
    preset?: ServerPreset;
  }

  let query = $state('');
  let chosen = $state(0);
  let input: HTMLInputElement | undefined = $state();
  let list: HTMLDivElement | undefined = $state();
  $effect(() => input?.focus());

  let all = $derived.by((): Row[] => [
    ...[...store.allPresets(), ...store.standards.map((s) => s.preset)].map((p) => ({
      group: 'Templates',
      title: p.name,
      detail: modelName(p),
      words: p.settings.model_ref ?? '',
      icon: 'templates' as const,
      preset: p,
      open: () => store.openTemplate(p.id),
    })),
    ...(store.catalog?.items ?? []).map((i) => ({
      group: 'Modelle',
      title: i.name,
      detail: '',
      words: locationText(i.entry.location),
      icon: 'models' as const,
      open: () => (store.navigate = { tab: 'models', entry: i.entry.id }),
    })),
    ...store.engines.map((e) => ({ group: 'Engines', title: e.name, detail: e.detected_version ?? '', words: e.kind, icon: 'engines' as const, open: () => ui.go('engines') })),
    ...VIEWS.map((v) => ({ group: 'Ansichten', title: v.label, detail: '', words: '', icon: v.icon, open: () => ui.go(v.id) })),
    { group: 'Ansichten', title: 'Marketplace', detail: 'Modelle laden', words: 'download empfehlung', icon: 'download' as const, open: () => (store.navigate = { tab: 'models', section: 'load' }) },
    { group: 'Ansichten', title: 'Modell einrichten', detail: 'Assistent', words: 'neu anlegen', icon: 'plus' as const, open: () => store.openSetup() },
    ...SETTINGS.map((s) => ({
      group: 'Einstellungen',
      title: s.label,
      detail: '',
      words: s.words,
      icon: s.icon,
      open: () => {
        ui.settings = s.id;
        ui.go('settings');
      },
    })),
  ]);
  let found = $derived(hits(all, query));
  $effect(() => {
    void query;
    chosen = 0;
  });

  function open(row: Row | undefined, start = false) {
    if (!row) return;
    ui.search = false;
    if (start && row.preset) starter.start(row.preset);
    else row.open();
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === 'Escape') ui.search = false;
    else if (e.key === 'ArrowDown') chosen = Math.min(found.length - 1, chosen + 1);
    else if (e.key === 'ArrowUp') chosen = Math.max(0, chosen - 1);
    else if (e.key === 'Enter') open(found[chosen], e.shiftKey);
    else return;
    e.preventDefault();
    queueMicrotask(() => list?.querySelector('[aria-selected="true"]')?.scrollIntoView?.({ block: 'nearest' }));
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="scrim top" onclick={(e) => e.target === e.currentTarget && (ui.search = false)}>
  <div class="palette float menu" role="dialog" aria-modal="true" aria-label="Suchen">
    <div class="line">
      <Icon name="search" />
      <input
        type="text"
        bind:this={input}
        bind:value={query}
        onkeydown={onKey}
        placeholder="Template, Modell, Engine oder Einstellung"
        aria-label="Suchen"
        role="combobox"
        aria-expanded="true"
        aria-controls="search-list"
        aria-activedescendant={found[chosen] ? `search-${chosen}` : undefined}
      />
      <kbd>Esc</kbd>
    </div>
    <div class="list" id="search-list" role="listbox" aria-label="Treffer" bind:this={list}>
      {#each found as row, i}
        {#if i === 0 || found[i - 1].group !== row.group}<div class="group" role="presentation">{row.group}</div>{/if}
        <!-- svelte-ignore a11y_interactive_supports_focus -->
        <div class="hit" id="search-{i}" role="option" aria-selected={i === chosen} onclick={(e) => open(row, e.shiftKey)} onpointermove={() => (chosen = i)}>
          <Icon name={row.icon} size={18} />
          <span class="title">{row.title}</span>
          {#if row.detail}<span class="muted mono detail">{row.detail}</span>{/if}
        </div>
      {:else}
        <p class="muted none">Nichts gefunden. Gesucht wird in Namen, Modellnamen und Pfaden.</p>
      {/each}
    </div>
    {#if found[chosen]?.preset}<p class="foot muted"><kbd>Eingabe</kbd> öffnen <kbd>Umschalt + Eingabe</kbd> starten</p>{/if}
  </div>
</div>

<style>
  .top {
    place-items: start center;
    padding-top: min(14vh, 140px);
  }
  .palette {
    width: min(640px, 100%);
    max-height: min(560px, 72vh);
    display: grid;
    grid-template-rows: auto minmax(0, 1fr) auto;
    padding: 10px;
    border-radius: 26px;
  }
  .line {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 4px 12px;
  }
  .line input:not([type='checkbox']):not([type='radio']):not([type='range']) {
    flex: 1;
    min-height: 44px;
    padding: 0;
    border: 0;
    border-radius: 0;
    background: none;
    font-size: 16px;
    outline: none;
  }
  kbd {
    padding: 2px 8px;
    border-radius: 8px;
    background: var(--control-bg);
    color: var(--text);
    font: 600 12px/1.5 var(--font-ui);
  }
  .list {
    overflow: auto;
    padding: 4px;
  }
  .group {
    padding: 12px 12px 4px;
    font-size: 12px;
    font-weight: 700;
    color: var(--muted);
  }
  .hit {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 44px;
    padding: 4px 12px;
    border-radius: 14px;
    cursor: pointer;
  }
  .hit[aria-selected='true'] {
    background: var(--selected-bg);
  }
  .title {
    font-weight: 700;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .detail {
    margin-left: auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .none {
    padding: 16px 12px;
  }
  .foot {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 12px 4px;
    font-size: 12px;
  }
</style>
