<script lang="ts">
  // Folgen einer Aktualisierung oder eines Zurückgehens (ENG-024/AK2, ENG-021/AK3):
  // Änderungen am Schema (ENG-007), betroffene Presets (FLAG-009) und das Angebot des
  // Smoke-Tests. Der Server wird nicht von selbst gestartet (ENG-024/AK3).
  import { store } from '../lib/store.svelte';
  import { transport } from '../lib/transport';
  import type { Deviation, EngineInstallation, SchemaResponse, ServerPreset } from '../lib/types';

  interface Props {
    engine: EngineInstallation;
    onclose: () => void;
  }
  let { engine, onclose }: Props = $props();

  let schema = $state<SchemaResponse | null>(null);
  let error = $state<string | null>(null);
  let affected = $state<Array<{ preset: ServerPreset; deviations: Deviation[] }>>([]);
  let presets = $derived(store.allPresets().filter((p) => p.engine_id === engine.id));
  let chosen = $state<string | null>(null);

  $effect(() => {
    const id = engine.id;
    void transport
      .invoke<SchemaResponse>('engines.schema', { id, refresh: false })
      .then((s) => (schema = s))
      .catch((e: Error) => (error = e.message));
  });

  $effect(() => {
    const list = presets;
    void Promise.all(
      list.map(async (preset) => ({
        preset,
        deviations: (await transport.invoke<Deviation[]>('presets.check', { preset: $state.snapshot(preset) })) ?? [],
      })),
    )
      .then((r) => (affected = r.filter((a) => a.deviations.length)))
      .catch(() => {});
  });

  async function startSmoke() {
    const preset = presets.find((p) => p.id === (chosen ?? presets[0]?.id));
    if (!preset) return;
    const r = await store.attempt(() => transport.invoke('server.start', { preset: $state.snapshot(preset) }));
    if (r !== undefined) {
      store.selectedPresetId = preset.id;
      store.navigate = { tab: 'dashboard' };
      onclose();
    }
  }
</script>

<div class="card result" data-testid="upgrade-result">
  <div class="row">
    <h2 class="grow">{engine.name}: umgestellt auf {engine.detected_version}</h2>
    <button onclick={onclose}>Schließen</button>
  </div>
  {#if error}<p class="error-text">Schema nicht ermittelt: {error}</p>{/if}
  {#if schema?.changes}
    <p>
      Schema: {schema.changes.old_version} → {schema.changes.new_version} – {schema.changes.diff.added.length} neu,
      {schema.changes.diff.removed.length} entfallen, {schema.changes.diff.changed.length} geändert.
    </p>
    {#if schema.changes.diff.added.length}<p class="small">Neu: <span class="mono">{schema.changes.diff.added.join(', ')}</span></p>{/if}
    {#if schema.changes.diff.removed.length}<p class="small">Entfallen: <span class="mono">{schema.changes.diff.removed.join(', ')}</span></p>{/if}
    {#if schema.changes.diff.changed.length}<p class="small">Geändert: <span class="mono">{schema.changes.diff.changed.map((c) => c.path).join(', ')}</span></p>{/if}
  {:else if schema}
    <p class="muted">Das Schema der Engine ist unverändert.</p>
  {/if}
  {#if affected.length}
    <p>Betroffene Presets – im Editor wird je Abweichung entschieden, nichts ändert sich von selbst:</p>
    <ul>
      {#each affected as a (a.preset.id)}
        <li>
          <button class="link" onclick={() => { store.selectedPresetId = a.preset.id; store.navigate = { tab: 'editor' }; }}>{a.preset.name}</button>
          <span class="muted small">{a.deviations.map((d) => d.path).join(', ')}</span>
        </li>
      {/each}
    </ul>
  {:else if presets.length}
    <p class="muted">Alle Presets dieser Installation passen zum Schema.</p>
  {/if}
  {#if presets.length}
    <div class="row">
      <span class="muted small grow">Der Server wird nicht von selbst gestartet. Zum Prüfen ein Preset starten und im Dashboard einen Prompt senden.</span>
      {#if presets.length > 1}
        <select aria-label="Preset für den Smoke-Test" bind:value={chosen}>
          {#each presets as p (p.id)}<option value={p.id}>{p.name}</option>{/each}
        </select>
      {/if}
      <button class="primary" onclick={startSmoke}>Preset starten und Smoke-Test</button>
    </div>
  {/if}
</div>

<style>
  .result {
    display: grid;
    gap: 6px;
    border-color: var(--amber);
  }
  h2 {
    font-size: 16px;
    margin: 0;
  }
  p,
  ul {
    margin: 0;
  }
  .small {
    font-size: 12px;
  }
  .link {
    background: none;
    border: none;
    padding: 0;
    color: var(--blue);
    text-decoration: underline;
  }
</style>
