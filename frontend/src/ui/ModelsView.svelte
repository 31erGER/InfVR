<script lang="ts">
  // Modelle (Spec v1.13 §4): „Auf diesem Rechner“ ist der Katalog (MDL-003 bis MDL-017), daneben
  // die Empfehlungsliste zum Laden (UI-007). Der Katalog verweist nur; Modelldateien bleiben
  // unberührt.
  import { untrack } from 'svelte';
  import { emptyFilter, filterCatalog, formatsOf, formatTitle, locationText, type CatalogFilter } from '../lib/catalog';
  import { formatBytes } from '../lib/format';
  import { mountHint } from '../lib/setup';
  import { store } from '../lib/store.svelte';
  import { transport } from '../lib/transport';
  import type { CatalogItem, CatalogProbe } from '../lib/types';
  import PathPicker from '../views/PathPicker.svelte';
  import Recommendations from '../views/Recommendations.svelte';
  import { slotState } from './format';
  import Icon from './Icon.svelte';
  import LiveMark from './LiveMark.svelte';
  import Menu from './Menu.svelte';
  import ModelDetail from './ModelDetail.svelte';
  import Sources from './Sources.svelte';
  import { ui } from './state.svelte';

  let filter = $state<CatalogFilter>({ ...emptyFilter });
  let filtering = $state(false);
  let picker = $state<null | 'add' | 'folder'>(null);
  let sources = $state(false);
  let probe = $state<CatalogProbe | null>(null);
  let busy = $state(false);

  // MDL-014/AK1: sofort der letzte Stand, Einlesen im Hintergrund
  $effect(() => untrack(() => void store.attempt(() => store.refreshCatalog(false))));

  let catalog = $derived(store.catalog);
  let mounts = $derived(mountHint(store.info));
  let items = $derived(catalog ? filterCatalog(catalog.items, filter) : []);
  let selected = $derived(catalog?.items.find((i) => i.entry.id === ui.entry) ?? null);
  let formats = $derived([...new Set((catalog?.items ?? []).flatMap(formatsOf))].sort());
  let origins = $derived([...new Set((catalog?.items ?? []).map((i) => i.source))].sort());
  let active = $derived([filter.format, filter.engine, filter.source, filter.state].filter(Boolean).length);
  const ft = (id: string) => formatTitle(id, store.catalog?.formats ?? []);

  function line(i: CatalogItem): string {
    const parts = [formatsOf(i).map(ft).join(', ')];
    if (i.facts?.size_bytes != null) parts.push(formatBytes(i.facts.size_bytes));
    if (i.facts?.max_context != null) parts.push(`${i.facts.max_context.toLocaleString('de-DE')} Token Kontext`);
    return parts.filter(Boolean).join(', ');
  }

  // --- Aufnehmen (MDL-003) und Modellordner (MDL-018) ---
  async function probePath(path: string) {
    picker = null;
    probe = (await store.attempt(() => transport.invoke<CatalogProbe>('catalog.probe', { path }))) ?? null;
  }
  async function add() {
    if (!probe) return;
    busy = true;
    const path = locationText(probe.location);
    const item = await store.attempt(() => transport.invoke<CatalogItem>('catalog.add', { path }));
    busy = false;
    probe = null;
    if (item) {
      await store.refreshCatalog(false);
      ui.entry = item.entry.id;
    }
  }
  async function setModelFolder(path: string) {
    picker = null;
    if (await store.attempt(() => transport.invoke('settings.set', { key: 'download_dir', value: path }))) await store.refreshCatalog(true);
  }
</script>

<div class="models">
  <div class="bar">
    <div class="tabline" role="tablist" aria-label="Modelle">
      <button role="tab" aria-selected={ui.models === 'own'} onclick={() => (ui.models = 'own')}>Auf diesem Rechner{#if catalog}<span class="muted">&nbsp;{catalog.items.length}</span>{/if}</button>
      <button role="tab" aria-selected={ui.models === 'load'} onclick={() => (ui.models = 'load')}>Marketplace</button>
    </div>
    {#if ui.models === 'own'}
      <div class="acts">
        {#if catalog?.scan.running}
          <span class="muted" role="status" data-testid="scan-progress">liest ein: {catalog.scan.visited} Ordner, {catalog.scan.found} Modelle</span>
          <button class="ghost" onclick={() => store.attempt(() => transport.invoke('catalog.scan.cancel'))}>Abbrechen</button>
        {/if}
        <button onclick={() => (picker = 'add')}><Icon name="plus" size={18} />Modell hinzufügen</button>
        <Menu
          label="Weitere Aktionen für den Katalog"
          items={[
            { label: 'Neu einlesen', icon: 'restart', disabled: catalog?.scan.running, onselect: () => void store.attempt(() => store.refreshCatalog(true)) },
            { label: 'Durchsuchte Ordner', icon: 'folder', hint: `${catalog?.sources.length ?? 0} Ordner${catalog?.hidden.length ? `, ${catalog.hidden.length} ausgeblendete Einträge` : ''}`, onselect: () => (sources = true) },
          ]}
        />
      </div>
    {/if}
  </div>

  {#if ui.models === 'load'}
    <div class="market"><Recommendations /></div>
  {:else}
    {#if catalog?.file_error}<p class="banner error"><span>Die Katalogdatei ist nicht lesbar: {catalog.file_error}. Der Katalog läuft leer weiter; die Datei bleibt unverändert.</span></p>{/if}
    {#if catalog?.scan.skipped.length}
      <details>
        <summary>{catalog.scan.skipped.length === 1 ? '1 Ort' : `${catalog.scan.skipped.length} Orte`} übersprungen</summary>
        <ul>{#each catalog.scan.skipped as s}<li class="mono">{s}</li>{/each}</ul>
      </details>
    {/if}
    <div class="split" class:open={selected}>
      <section class="card list" aria-label="Modelle auf diesem Rechner">
        {#if catalog?.items.length}
          <div class="tools">
            <input type="search" placeholder="Name, Pfad, Architektur oder Schlagwort" bind:value={filter.query} aria-label="Katalog durchsuchen" />
            {#if store.engines.length}
              <label class="toggle" data-testid="filter-usable-only">
                <input type="checkbox" bind:checked={filter.usableOnly} />
                <span>nur mit installierter Engine</span>
              </label>
            {/if}
            <button aria-expanded={filtering} onclick={() => (filtering = !filtering)}><Icon name="filter" size={18} />Filter{active ? ` (${active})` : ''}</button>
            <select bind:value={filter.sort} aria-label="Sortierung">
              <option value="name">nach Name</option>
              <option value="size">nach Größe</option>
              <option value="modified">nach letzter Änderung</option>
              <option value="used">nach letzter Verwendung</option>
            </select>
          </div>
          {#if filtering}
            <div class="filters">
              <select bind:value={filter.format} aria-label="Format"><option value="">alle Formate</option>{#each formats as f}<option value={f}>{ft(f)}</option>{/each}</select>
              <select bind:value={filter.engine} aria-label="Engine"><option value="">alle Engines</option>{#each store.engines as e}<option value={e.id}>verwendbar mit {e.name}</option>{/each}</select>
              <select bind:value={filter.source} aria-label="Herkunft"><option value="">alle Ordner</option>{#each origins as s}<option value={s}>{s}</option>{/each}</select>
              <select bind:value={filter.state} aria-label="Zustand">
                <option value="">jeder Zustand</option>
                <option value="present">vorhanden</option>
                <option value="missing">nicht gefunden</option>
                <option value="unreadable">nicht lesbar</option>
              </select>
            </div>
          {/if}
        {/if}
        <div class="rows">
          {#each items as i (i.entry.id)}
            <button class="item" aria-current={i.entry.id === ui.entry ? 'true' : undefined} data-testid="entry-{i.name}" onclick={() => (ui.entry = i.entry.id)}>
              <LiveMark state={i.running ? slotState(store.state) : 'empty'} />
              <span class="what">
                <span class="name">{i.name}</span>
                <span class="sub">{line(i)}</span>
              </span>
              <span class="marks">
                {#if i.state !== 'present'}<span class="chip error">{i.state === 'missing' ? 'nicht gefunden' : 'nicht lesbar'}</span>
                {:else if store.engines.length && !i.engines.some((e) => e.usable)}<span class="chip warn">keine passende Engine</span>{/if}
                {#if i.preset_count}<span class="chip">{i.preset_count} {i.preset_count === 1 ? 'Template' : 'Templates'}</span>{/if}
              </span>
            </button>
          {:else}
            {#if !catalog}<p class="muted">lädt …</p>
            {:else if catalog.items.length}
              <!-- START-004: Der Filter passt auf nichts; die Aktion hebt ihn auf. -->
              <div class="empty" data-testid="empty-filter">
                <p>Kein Modell passt zu Suche und Filtern.</p>
                <button onclick={() => (filter = { ...emptyFilter, sort: filter.sort })}>Filter zurücksetzen</button>
              </div>
            {:else}
              <!-- START-004: Der Katalog ist leer; die Aktionen füllen ihn. -->
              <div class="empty" data-testid="empty-models">
                <h2>Noch kein Modell gefunden</h2>
                <p class="muted">InfVR zeigt Modelle, die schon auf dem Rechner liegen. Nenne den Ordner, in dem sie liegen, oder lade eines aus dem Marketplace.</p>
                {#if mounts}<p class="muted">{mounts.mounts} {mounts.more}</p>{/if}
                <div class="acts">
                  <button class="primary" onclick={() => (picker = 'folder')}>Modellordner wählen</button>
                  <button onclick={() => (ui.models = 'load')}>Marketplace öffnen</button>
                </div>
              </div>
            {/if}
          {/each}
        </div>
      </section>

      {#if selected}{#key selected.entry.id}<ModelDetail item={selected} />{/key}{/if}
    </div>
  {/if}
</div>

{#if picker === 'add'}
  <PathPicker title="Modell hinzufügen: Ordner oder Datei wählen" files onpick={probePath} onclose={() => (picker = null)} />
{:else if picker === 'folder'}
  <PathPicker title="Modellordner für alle Engines wählen" onpick={setModelFolder} onclose={() => (picker = null)} />
{/if}
{#if sources}<Sources onclose={() => (sources = false)} />{/if}

{#if probe}
  <div class="scrim">
    <div class="dialog float" role="dialog" aria-modal="true" aria-label="Modell aufnehmen">
      <h2>{probe.name} aufnehmen?</h2>
      <p class="mono path">{locationText(probe.location)}</p>
      {#if probe.state !== 'present'}
        <p class="error-text">{probe.state === 'missing' ? 'Der Pfad existiert nicht.' : 'Der Ort ist nicht lesbar.'}</p>
      {:else}
        <dl class="facts">
          <dt>Format</dt><dd>{probe.facts.formats.length ? probe.facts.formats.map(ft).join(', ') : 'unbekannt, lässt sich trotzdem aufnehmen'}</dd>
          <dt>Speicherplatz</dt><dd>{probe.facts.size_bytes != null ? formatBytes(probe.facts.size_bytes) : 'unbekannt'}</dd>
          <dt>Kontextlänge</dt><dd>{probe.facts.max_context != null ? probe.facts.max_context.toLocaleString('de-DE') : 'unbekannt'}</dd>
          <dt>Verwendbar mit</dt><dd>{probe.engines.filter((e) => e.usable).map((e) => e.name).join(', ') || 'keiner eingerichteten Engine'}</dd>
        </dl>
        {#if probe.existing}<p class="warn-text">Dieses Modell steht schon im Katalog.</p>{/if}
        <p class="muted">Aufgenommen wird nur ein Verweis. Am Ort des Modells ändert sich nichts.</p>
      {/if}
      <div class="actions">
        <button class="ghost" onclick={() => (probe = null)}>Abbrechen</button>
        <button class="primary" onclick={add} disabled={busy || probe.state !== 'present'}>{probe.existing ? 'Vorhandenes zeigen' : 'Aufnehmen'}</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .models {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--gap);
  }
  /* der Reiter trägt die Überschrift schon */
  .market :global(.head h2) {
    display: none;
  }
  .bar,
  .acts,
  .tools,
  .filters {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
  }
  .bar {
    justify-content: space-between;
  }
  .split {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    align-items: start;
    gap: var(--gap);
  }
  .split.open {
    grid-template-columns: minmax(0, 1.25fr) minmax(340px, 1fr);
  }
  .list {
    padding-inline: 12px;
  }
  .tools,
  .filters {
    padding: 0 12px 12px;
  }
  .tools input[type='search'] {
    flex: 1 1 220px;
    min-width: 0;
  }
  .toggle {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
    font-weight: 600;
    white-space: nowrap;
    cursor: pointer;
    user-select: none;
  }
  .item {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    gap: 16px;
    width: 100%;
    height: auto;
    padding: 12px;
    border-radius: 20px;
    background: none;
    text-align: left;
    white-space: normal;
  }
  .item:hover:not(:disabled) {
    background: var(--surface-2);
  }
  .item[aria-current='true'] {
    background: var(--selected-bg);
  }
  .what {
    display: grid;
  }
  .name {
    font-size: 15px;
    overflow-wrap: anywhere;
  }
  .sub {
    font-size: 13px;
    font-weight: 500;
    color: var(--muted);
  }
  .item[aria-current='true'] .sub {
    color: var(--text);
  }
  .marks {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 6px;
  }
  .empty,
  .rows > p {
    margin: 0 12px;
  }
  .path {
    overflow-wrap: anywhere;
  }
  .facts {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    gap: 8px 20px;
    margin: 0;
  }
  .facts dt {
    color: var(--muted);
  }
  .facts dd {
    margin: 0;
    font-weight: 700;
  }
  @media (max-width: 1099.98px) {
    .split.open {
      grid-template-columns: minmax(0, 1fr);
    }
    /* das gewählte Modell steht vor der Liste, sonst läge es unter dem Rand */
    .split.open > :global(.detail) {
      order: -1;
    }
  }
  @media (max-width: 639.98px) {
    .item {
      grid-template-columns: auto minmax(0, 1fr);
    }
    .marks {
      grid-column: 2;
      justify-content: flex-start;
    }
  }
</style>
