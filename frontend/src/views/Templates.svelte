<script lang="ts">
  // Ansicht „Templates“ (UI-010/AK6): oben, was ein Template ist und wo sie liegen; links die
  // eigenen Templates nach Modell und darunter die Standard-Templates (CMD-010/AK6), rechts der
  // Editor.
  import { displayName } from '../lib/folders';
  import { modelName } from '../lib/gateway';
  import { groupStandards } from '../lib/standards';
  import { store } from '../lib/store.svelte';
  import { transport } from '../lib/transport';
  import type { Folders, PresetGroup } from '../lib/types';
  import Editor from './Editor.svelte';
  import Lock from './Lock.svelte';
  import TemplateCompare from '../ui/TemplateCompare.svelte';

  let folders = $state<Folders | null>(null);
  let comparing = $state(false);
  void store.attempt(() => transport.invoke<Folders>('folders.get')).then((f) => (folders = f ?? null));

  const modelTitle = (g: PresetGroup) => (g.entry ? g.model : displayName(g.model));
  const modelRef = (g: PresetGroup) => g.presets[0]?.settings.model_ref ?? g.model;

  let collection = $derived(groupStandards(store.standards));
  let allTemplates = $derived([...store.allPresets(), ...store.standards.map((s) => s.preset)]);
  let compareLeft = $derived(allTemplates.find((p) => p.id === store.selectedPresetId) ?? allTemplates[0] ?? null);
  // Wenige Modelle sind aufgeklappt; bei vielen nur das mit dem gewählten Template.
  const FEW = 3;
  const engineName = (id: string) => store.engines.find((e) => e.id === id)?.name ?? '';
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
                  {#if p.default_for_model}<span class="standard" title="Startet, wenn für dieses Modell kein Template gewählt ist">bevorzugt</span>{/if}
                </span>
              </button>
            {/each}
          </div>
        {/each}
        {#each store.presetErrors as e}<p class="error-text small">{e}</p>{/each}
        <button class="new accent-text" onclick={() => (store.selectedPresetId = null)}>+ Neues Template</button>
        {#if allTemplates.length >= 2}
          <button onclick={() => (comparing = true)}>Templates vergleichen</button>
        {/if}
        {#if collection.length}
          <section class="collection" aria-label="Standard-Templates" data-testid="standards">
            <h2><Lock />Standard-Templates</h2>
            <p class="muted small">Fertige Einstellungen je Modell. Sie bleiben, wie sie sind; mit „Speichern unter …“ machst du daraus dein eigenes.</p>
            {#each collection as g (`${g.model} ${g.ref}`)}
              <details open={collection.length <= FEW || g.standards.some((s) => s.preset.id === store.selectedPresetId)}>
                <summary title={g.ref}><strong>{g.model}</strong> <span class="muted">{g.standards.length}</span></summary>
                {#each g.standards as s (s.preset.id)}
                  <button class="preset" aria-pressed={store.selectedPresetId === s.preset.id} onclick={() => (store.selectedPresetId = s.preset.id)}>
                    <span class="name">{s.preset.name}</span>
                    <span class="marks">
                      {#if modelName(s.preset)}<span class="mono">{modelName(s.preset)}</span>{/if}
                      {#if store.engines.length > 1}<span>{engineName(s.preset.engine_id)}</span>{/if}
                      {#if store.isActive(s.preset)}<span class="running"><span class="dot ok" aria-hidden="true"></span>läuft</span>{/if}
                    </span>
                  </button>
                {/each}
              </details>
            {/each}
          </section>
        {/if}
      </aside>
    {/if}
    <div class="detail"><Editor /></div>
  </div>
</div>

{#if comparing && compareLeft}
  <TemplateCompare initialLeft={compareLeft} onclose={() => (comparing = false)} />
{/if}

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
  .collection {
    display: flex;
    flex-direction: column;
    gap: 10px;
    margin-top: 8px;
    padding-top: 16px;
    border-top: 1px solid var(--line);
  }
  .collection h2 {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 0;
    font-size: 14px;
  }
  .collection p {
    margin: 0;
  }
  .collection summary {
    padding: 4px 0;
    font-size: 13px;
    cursor: pointer;
    overflow-wrap: anywhere;
  }
  .collection .preset {
    margin-top: 8px;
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
