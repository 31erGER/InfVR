<script lang="ts">
  // Durchsuchte Ordner (MDL-004, MDL-005) und ausgeblendete Einträge (MDL-004/AK4).
  import { store } from '../lib/store.svelte';
  import { transport } from '../lib/transport';
  import PathPicker from '../views/PathPicker.svelte';
  import Confirm from './Confirm.svelte';
  import Icon from './Icon.svelte';

  let { onclose }: { onclose: () => void } = $props();
  let picking = $state(false);
  let depth = $state(4);
  let removing = $state<{ id: string; title: string } | null>(null);
  let catalog = $derived(store.catalog);

  async function change(method: string, params: Record<string, unknown>, scan = false) {
    if (await store.attempt(() => transport.invoke(method, params))) await store.attempt(() => store.refreshCatalog(scan));
  }
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && !picking && !removing && onclose()} />
<div class="scrim">
  <div class="dialog float" role="dialog" aria-modal="true" aria-label="Durchsuchte Ordner">
    <h2>Durchsuchte Ordner</h2>
    <ul class="lined">
      {#each catalog?.sources ?? [] as s (s.source.id)}
        <li>
          <label>
            <input type="checkbox" checked={s.source.enabled} onchange={(e) => change('catalog.sources.enable', { id: s.source.id, enabled: e.currentTarget.checked })} />
            <span class="what">{s.title}<span class="muted small">{s.found} Modelle{s.source.kind === 'folder' ? `, bis ${s.source.max_depth ?? 4} Ordner tief` : s.source.engine === 'downloads' ? ', Modellordner aus den Einstellungen' : ''}</span></span>
          </label>
          {#if s.source.kind === 'folder'}<button class="icon ghost" aria-label="„{s.title}“ nicht mehr durchsuchen" title="Nicht mehr durchsuchen" onclick={() => (removing = { id: s.source.id, title: s.title })}><Icon name="trash" size={18} /></button>{/if}
        </li>
      {/each}
    </ul>
    <div class="row">
      <button onclick={() => (picking = true)}><Icon name="plus" size={18} />Ordner hinzufügen</button>
      <label class="depth">bis <input type="number" min="1" max="12" bind:value={depth} aria-label="Suchtiefe" /> Ordner tief</label>
    </div>
    {#if catalog?.hidden.length}
      <h3>Ausgeblendet</h3>
      <ul class="lined" data-testid="hidden-entries">
        {#each catalog.hidden as h (h.id)}
          <li><span class="mono small what">{h.location}</span><button onclick={() => change('catalog.unhide', { id: h.id }, true)}>Einblenden</button></li>
        {/each}
      </ul>
    {/if}
    <div class="actions"><button class="primary" onclick={onclose}>Fertig</button></div>
  </div>
</div>
{#if picking}
  <PathPicker
    title="Ordner wählen, der zusätzlich durchsucht wird"
    onpick={(path) => {
      picking = false;
      void change('catalog.sources.add', { path, max_depth: depth });
    }}
    onclose={() => (picking = false)}
  />
{/if}
{#if removing}
  <Confirm
    title="Ordner nicht mehr durchsuchen?"
    text="Die Einträge aus „{removing.title}“ verschwinden aus dem Katalog, die mit Templates bleiben. Die Modelldateien bleiben unberührt."
    confirm="Nicht mehr durchsuchen"
    danger
    onconfirm={() => {
      const { id } = removing!;
      removing = null;
      void change('catalog.sources.remove', { id });
    }}
    oncancel={() => (removing = null)}
  />
{/if}

<style>
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 0;
  }
  li label {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 14px;
    min-width: 0;
    font-weight: 700;
    cursor: pointer;
  }
  .what {
    flex: 1;
    display: grid;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .small {
    font-size: 13px;
    font-weight: 500;
  }
  .depth {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .depth input {
    width: 72px;
  }
</style>
