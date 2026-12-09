<script lang="ts">
  // Modellauswahl des Parameter-Editors (MDL-011, MDL-008/AK2–AK4, FLAG-007): durchsuchbare
  // Auswahl aus dem Katalog, für die Engine verwendbare Einträge vorn, nicht verwendbare
  // gekennzeichnet und mit Warnung wählbar; freie Eingabe als letzte Zeile.
  import { untrack } from 'svelte';
  import { locationText, pickerOrder, usableFor } from '../lib/catalog';
  import { formatBytes } from '../lib/format';
  import { store } from '../lib/store.svelte';
  import type { CatalogItem } from '../lib/types';

  interface Props {
    engineId: string;
    modelRef: string | null;
    modelEntry: string | null | undefined;
    onchange: (modelRef: string | null, modelEntry: string | null) => void;
  }
  let { engineId, modelRef, modelEntry, onchange }: Props = $props();

  let open = $state(false);
  let query = $state('');

  $effect(() => {
    untrack(() => {
      if (!store.catalog) void store.attempt(() => store.refreshCatalog(false));
    });
  });

  let current = $derived(store.catalog?.items.find((i) => i.entry.id === modelEntry) ?? null);
  let shown = $derived(current ? current.name : (modelRef ?? ''));
  let options = $derived(pickerOrder(store.catalog?.items ?? [], engineId, query).slice(0, 200));

  function choose(item: CatalogItem) {
    // MDL-008/AK3, AK4: Warnung statt Sperre
    if (!usableFor(item, engineId) && !confirm(`„${item.name}“ ist für diese Engine als nicht verwendbar gekennzeichnet. Trotzdem wählen?`)) return;
    onchange(locationText(item.entry.location), item.entry.id);
    open = false;
    query = '';
  }

  function free() {
    const text = query.trim();
    onchange(text || null, null);
    open = false;
    query = '';
  }
</script>

<div class="picker">
  <button class="current mono" onclick={() => (open = !open)} aria-expanded={open} aria-label="Modell wählen">
    {shown || 'Modell wählen …'}
    {#if current && current.name !== modelRef}<span class="muted small">{modelRef}</span>{/if}
  </button>
  {#if open}
    <div class="menu float" role="listbox" aria-label="Modelle aus dem Katalog">
      <!-- svelte-ignore a11y_autofocus -->
      <input
        placeholder="Suchen oder Pfad bzw. Bezeichner eingeben"
        bind:value={query}
        autofocus
        onkeydown={(e) => e.key === 'Enter' && free()}
        aria-label="Modell suchen"
      />
      {#each options as i (i.entry.id)}
        {@const usable = usableFor(i, engineId)}
        <button class="option" class:unusable={!usable} role="option" aria-selected={i.entry.id === modelEntry} onclick={() => choose(i)}>
          <span class="name">{i.name}</span>
          <span class="mono small">{i.facts?.size_bytes != null ? formatBytes(i.facts.size_bytes) : ''}</span>
          <span class="mono small">{i.facts?.max_context != null ? `${i.facts.max_context.toLocaleString('de-DE')} Tok.` : ''}</span>
          {#if !usable}<span class="tag muted">nicht verwendbar</span>{/if}
          {#if i.state !== 'present'}<span class="tag error-text">nicht gefunden</span>{/if}
        </button>
      {/each}
      <button class="option free accent-text" role="option" aria-selected="false" onclick={free}>
        {query.trim() ? `Freie Eingabe übernehmen: ${query.trim()}` : 'Freie Eingabe: Pfad oder Bezeichner oben eintippen'}
      </button>
    </div>
  {/if}
</div>

<style>
  .picker {
    position: relative;
  }
  .current {
    width: 100%;
    justify-content: flex-start;
    align-items: baseline;
    padding-top: 9px;
    padding-bottom: 9px;
    text-align: left;
    font-weight: 500;
    overflow-wrap: anywhere;
  }
  .menu {
    position: absolute;
    z-index: 20;
    left: 0;
    right: 0;
    top: calc(100% + 6px);
    max-height: 380px;
    overflow: auto;
    display: grid;
    gap: 8px;
    padding: 10px;
    border-radius: 18px;
  }
  .option {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto auto auto;
    gap: 8px;
    text-align: left;
    font-weight: 500;
    padding-top: 6px;
    padding-bottom: 6px;
  }
  .option .name {
    overflow-wrap: anywhere;
  }
  .option.unusable .name {
    color: var(--muted);
  }
  .option.free {
    grid-template-columns: minmax(0, 1fr);
  }
  .tag {
    font-size: 12px;
    font-weight: 600;
  }
  .small {
    font-size: 12px;
  }
</style>
