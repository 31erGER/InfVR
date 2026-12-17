<script lang="ts">
  // Grundlagen eines Templates: Engine, Modell, Modellname in der Anfrage, Leitplanken und die
  // Schätzung des GPU-Speichers. Das genügt für die meisten Templates; alles Weitere steht
  // unter „Parameter“ und „Befehl“.
  import { aliasesText, modelName } from '../lib/gateway';
  import { store } from '../lib/store.svelte';
  import GuardPicker from '../views/GuardPicker.svelte';
  import ModelPicker from '../views/ModelPicker.svelte';
  import VramPanel from '../views/VramPanel.svelte';
  import { editor } from './draft.svelte';

  let d = $derived(editor.draft!);
  let locked = $derived(editor.standard !== null);
</script>

<div class="basics">
  <div class="form">
    <label class="field">
      <span class="name">Engine</span>
      <select bind:value={d.engine_id} disabled={locked}>
        {#each store.engines as e (e.id)}<option value={e.id}>{e.name}, {e.kind} {e.detected_version}</option>{/each}
        {#if d.engine_id && !store.engines.some((e) => e.id === d.engine_id)}<option value={d.engine_id}>nicht mehr vorhanden</option>{/if}
      </select>
    </label>
    <div class="field">
      <span class="name">Modell</span>
      <ModelPicker engineId={d.engine_id} modelRef={d.settings.model_ref ?? null} modelEntry={d.settings.model_entry} onchange={(ref, entry) => editor.setModel(ref, entry)} />
    </div>
    {#if editor.modelMissing}
      <p class="banner warn" data-testid="model-missing">
        <span>„{editor.modelItem!.name}“ liegt nicht mehr unter <span class="mono">{d.settings.model_ref}</span>.</span>
        <button onclick={() => (store.navigate = { tab: 'models', entry: editor.modelItem!.entry.id })}>Pfad neu zuweisen</button>
      </p>
    {/if}

    {#if !locked}
      <div class="names" data-testid="endpoint-fields">
        <label class="field">
          <span class="name">Modellname in der Anfrage</span>
          <input class="mono" value={modelName(d)} placeholder="wird beim Speichern vergeben" onchange={(e) => editor.setFirstName(e.currentTarget.value)} />
          <span class="muted hint">Fragt ein Client diesen Namen an, startet dieses Template.</span>
        </label>
        <label class="field">
          <span class="name">Weitere Modellnamen</span>
          <input class="mono" value={aliasesText(d.aliases?.slice(1))} placeholder="z. B. coder, schnell" onchange={(e) => editor.setMoreNames(e.currentTarget.value)} />
        </label>
        <label class="switch">
          <input type="checkbox" checked={d.default_for_model ?? false} onchange={(e) => (d.default_for_model = e.currentTarget.checked)} />
          <span>Für dieses Modell bevorzugen<span class="muted hint">Startet, wenn für das Modell kein Template genannt ist.</span></span>
        </label>
        {#if editor.schema?.own_model_switching}
          <label class="switch">
            <input type="checkbox" checked={d.single_model ?? false} onchange={(e) => (d.single_model = e.currentTarget.checked)} />
            <span>Nur ein Modell gleichzeitig<span class="muted hint">Die Engine entlädt ein Modell, bevor sie das nächste dieses Templates lädt.</span></span>
          </label>
        {/if}
      </div>
    {/if}

    <div class="guards"><GuardPicker guard={d.guard} onchange={(g) => (d.guard = g)} /></div>
  </div>

  <aside><VramPanel preset={d} /></aside>
</div>

<style>
  .basics {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(240px, 320px);
    align-items: start;
    gap: 32px;
  }
  .form,
  .names {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 20px;
    max-width: 720px;
  }
  .field {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 6px;
  }
  .field :global(.picker button) {
    white-space: normal;
    overflow-wrap: anywhere;
  }
  .field select,
  .field input {
    width: 100%;
  }
  .name {
    font-weight: 700;
  }
  .hint {
    font-size: 13px;
    font-weight: 500;
  }
  .switch {
    display: flex;
    align-items: center;
    gap: 14px;
    min-height: 40px;
    font-weight: 700;
    cursor: pointer;
  }
  .switch > span {
    display: grid;
  }
  .guards :global(.fields > label.grow) {
    gap: 6px;
    font-size: 14px;
    font-weight: 700;
  }
  .guards :global(select) {
    width: 100%;
    min-width: 0;
  }
  .guards :global(.check) {
    min-height: 40px;
    font-weight: 600;
  }
  aside :global(.card) {
    padding: 20px;
    border-radius: var(--radius-inner);
    background: var(--surface-2);
  }
  @media (max-width: 1239.98px) {
    .basics {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
