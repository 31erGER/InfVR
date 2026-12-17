<script lang="ts">
  // Ansicht „Templates“ (UI-010/AK6): oben, was ein Template ist und wo sie liegen; links die
  // Templates nach Modell, rechts der Editor.
  import { displayName } from '../lib/folders';
  import { modelName } from '../lib/gateway';
  import { store } from '../lib/store.svelte';
  import { transport } from '../lib/transport';
  import type { Folders, PresetGroup } from '../lib/types';
  import Editor from './Editor.svelte';

  let folders = $state<Folders | null>(null);
  void store.attempt(() => transport.invoke<Folders>('folders.get')).then((f) => (folders = f ?? null));

  const modelTitle = (g: PresetGroup) => (g.entry ? g.model : displayName(g.model));
  const modelRef = (g: PresetGroup) => g.presets[0]?.settings.model_ref ?? g.model;
</script>

<div class="page" class:alone={!store.engines.length}>
  {#if store.engines.length}
    <p class="intro muted" data-testid="templates-intro">
      Ein Template ist eine Startkonfiguration aus Engine, Modell und Einstellungen; es startet, wenn ein Client seinen Modellnamen anfragt oder du es hier startest.
      {#if folders}<span class="where">Gespeichert in <span class="mono">{folders.templates}</span> · <button class="link" onclick={() => (store.navigate = { tab: 'settings' })}>Ordner ändern</button></span>{/if}
    </p>
  {/if}
  <div class="templates" class:alone={!store.engines.length}>
    {#if store.engines.length}
      <aside class="list card" aria-label="Templates">
        {#each store.presets as group (group.model)}
          <div class="group">
            <p class="model">
              <strong>{modelTitle(group)}</strong>
              {#if modelRef(group) !== modelTitle(group)}<span class="path mono">{modelRef(group)}</span>{/if}
            </p>
            {#each group.presets as p (p.id)}
              <button class="preset" aria-pressed={store.selectedPresetId === p.id} onclick={() => (store.selectedPresetId = p.id)}>
                <span class="name">{p.name}</span>
                <span class="marks">
                  <span class="mono">{modelName(p)}</span>
                  {#if store.isActive(p)}<span class="running"><span class="dot ok" aria-hidden="true"></span>läuft</span>{/if}
                  {#if p.default_for_model}<span class="standard" title="Startet, wenn für dieses Modell kein Template gewählt ist">Standard</span>{/if}
                </span>
              </button>
            {/each}
          </div>
        {/each}
        {#each store.presetErrors as e}<p class="error-text small">{e}</p>{/each}
        <span class="grow"></span>
        <button class="new accent-text" onclick={() => (store.selectedPresetId = null)}>+ Neues Template</button>
      </aside>
    {/if}
    <div class="detail"><Editor /></div>
  </div>
</div>

<style>
  .page {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: auto minmax(0, 1fr);
    gap: 12px;
    height: 100%;
    min-height: 0;
  }
  .page.alone {
    grid-template-rows: minmax(0, 1fr);
  }
  .intro {
    margin: 0;
    font-size: 13px;
    overflow-wrap: anywhere;
  }
  .where {
    display: block;
    margin-top: 2px;
  }
  .path {
    display: block;
    font-size: 11px;
  }
  .templates {
    display: grid;
    grid-template-columns: clamp(240px, 22vw, 300px) minmax(0, 1fr);
    gap: var(--gap);
    height: 100%;
    min-height: 0;
  }
  .templates.alone {
    grid-template-columns: minmax(0, 1fr);
  }
  .list {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 18px;
    overflow: auto;
    min-height: 160px;
  }
  .detail {
    min-width: 0;
    min-height: 0;
  }
  .group {
    display: flex;
    flex-direction: column;
    gap: 10px;
    margin-bottom: 8px;
  }
  .model {
    margin: 0;
    font-size: 13px;
    color: var(--muted);
    overflow-wrap: anywhere;
  }
  .model strong {
    color: var(--text);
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
  .name {
    overflow-wrap: anywhere;
  }
  .marks {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 10px;
    font-size: 12px;
    font-weight: 500;
    color: var(--muted);
  }
  .marks .mono {
    font-size: 12px;
    overflow-wrap: anywhere;
  }
  .running {
    display: flex;
    align-items: center;
    gap: 5px;
    color: var(--green-text);
  }
  .new {
    min-height: 46px;
    flex: 0 0 auto;
  }
  .small {
    font-size: 12px;
  }
  @media (max-width: 899.98px) {
    .page {
      height: auto;
    }
    .templates {
      grid-template-columns: minmax(0, 1fr);
      height: auto;
    }
    .list {
      max-height: 40vh;
    }
  }
</style>
