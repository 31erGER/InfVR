<script lang="ts">
  // Umschalter für das Ziel des festen Modellnamens (UI-006, Spec v1.11 §3.1): im Rahmen,
  // von jeder Ansicht aus sichtbar. Fester Name, Ziel (Engine, Modell, Preset), Zustand des
  // Servers (AK1); eine Wahl setzt das Ziel und wechselt dorthin, mit Rückfrage, wenn dafür
  // ein laufender Server endet (AK2); läuft ein anderes Preset, das Angebot, es als Ziel zu
  // setzen (AK3); Adresse und fester Name zum Kopieren (AK4).
  import { isRunning, stateLabel, store } from '../lib/store.svelte';
  import type { ServerPreset } from '../lib/types';

  let t = $derived(store.target);
  let presets = $derived(store.allPresets());
  // startbar: die Installation der Engine ist registriert
  let startable = $derived(presets.filter((p) => store.engines.some((e) => e.id === p.engine_id)));
  let target = $derived(t?.target ? (presets.find((p) => p.id === t.target?.id) ?? null) : null);
  let runningOther = $derived(t?.running && t.running.id !== t.target?.id ? t.running : null);
  let address = $derived(store.gateway?.address ?? null);
  let pending = $state<ServerPreset | null>(null);
  let copied = $state<string | null>(null);
  let busy = $state(false);
  let picker: HTMLSelectElement | undefined = $state();

  function engineOf(p: ServerPreset): string {
    return store.engines.find((e) => e.id === p.engine_id)?.name ?? 'Engine nicht registriert';
  }
  function modelOf(p: ServerPreset): string {
    return store.presets.find((g) => g.presets.some((q) => q.id === p.id))?.model ?? p.settings.model_ref ?? '–';
  }

  // AK2: Endet für den Wechsel ein laufender Server, fragt die Oberfläche vorher.
  function choose(id: string) {
    if (picker) picker.value = '';
    const p = startable.find((q) => q.id === id);
    if (!p) return;
    const running = isRunning(store.state) && store.run?.preset_id && store.run.preset_id !== p.id;
    if (running) pending = p;
    else void switchTo(p);
  }

  async function switchTo(p: ServerPreset) {
    pending = null;
    busy = true;
    await store.setTarget(p.id, true);
    busy = false;
  }

  async function copy(text: string, what: string) {
    await navigator.clipboard.writeText(text);
    copied = what;
    setTimeout(() => (copied = null), 1500);
  }

  let runningName = $derived(presets.find((p) => p.id === store.run?.preset_id)?.name ?? store.run?.label ?? 'der laufende Server');
</script>

<section class="card target" aria-label="Ziel des festen Modellnamens" data-testid="target">
  <div class="row head">
    <h2>Ziel</h2>
    <span class="grow"></span>
    <span class="small state" data-testid="target-state">{busy ? 'wechselt …' : stateLabel(store.state)}</span>
  </div>
  {#if t?.fixed_name}
    <div class="row line">
      <span class="mono name" data-testid="fixed-name">{t.fixed_name}</span>
      <span class="grow"></span>
      <button class="small" aria-label="Name kopieren" onclick={() => copy(t?.fixed_name ?? '', 'name')}>{copied === 'name' ? 'Kopiert' : 'Kopieren'}</button>
    </div>
  {:else}
    <p class="muted small">Fester Modellname abgeschaltet</p>
  {/if}
  {#if target}
    <dl class="what small" data-testid="target-what">
      <dt>Engine</dt><dd>{engineOf(target)}</dd>
      <dt>Modell</dt><dd class="mono">{modelOf(target)}</dd>
      <dt>Preset</dt><dd>{target.name}</dd>
    </dl>
  {:else if t?.target_missing}
    <p class="warn-text small">Das gewählte Ziel gibt es nicht mehr.</p>
  {:else}
    <p class="muted small">Kein Ziel gewählt.</p>
  {/if}
  {#if runningOther}
    <div class="other small" data-testid="running-other">
      <span>Läuft: <strong>{runningOther.name}</strong> – nicht das Ziel</span>
      <button class="small" onclick={() => runningOther && store.setTarget(runningOther.id, false)}>Als Ziel setzen</button>
    </div>
  {/if}
  <label class="pick small">
    <span class="label">Ziel wechseln</span>
    <select bind:this={picker} disabled={busy || !startable.length} onchange={(e) => choose((e.currentTarget as HTMLSelectElement).value)}>
      <option value="">{startable.length ? 'Preset wählen …' : 'kein startbares Preset'}</option>
      {#each startable as p (p.id)}
        <option value={p.id} disabled={p.id === t?.target?.id}>{p.name} · {modelOf(p)}</option>
      {/each}
    </select>
  </label>
  {#if address}
    <div class="row line">
      <span class="mono address small" data-testid="target-address">{address}</span>
      <span class="grow"></span>
      <button class="small" aria-label="Adresse kopieren" onclick={() => copy(address ?? '', 'address')}>{copied === 'address' ? 'Kopiert' : 'Kopieren'}</button>
    </div>
  {:else}
    <p class="muted small">Modell-Endpunkt aus – einschalten unter Dashboard oder Einstellungen.</p>
  {/if}
</section>

{#if pending}
  <div class="scrim">
    <div class="dialog float" role="dialog" aria-modal="true" aria-labelledby="target-confirm-title">
      <h2 id="target-confirm-title">Ziel wechseln?</h2>
      <p>Für „{pending.name}“ wird {runningName} beendet.</p>
      <div class="row actions">
        <span class="grow"></span>
        <button onclick={() => (pending = null)}>Abbrechen</button>
        <button class="primary" onclick={() => pending && switchTo(pending)}>Beenden und wechseln</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .target {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 18px;
  }
  .head h2 {
    font-size: 16px;
  }
  .state {
    color: var(--muted);
  }
  .line {
    gap: 8px;
    min-width: 0;
  }
  .line button {
    flex: none;
    white-space: nowrap;
  }
  .name,
  .address {
    overflow-wrap: anywhere;
    min-width: 0;
  }
  .what {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    gap: 4px 12px;
    margin: 0;
  }
  .what dt {
    color: var(--muted);
  }
  .what dd {
    margin: 0;
    overflow-wrap: anywhere;
  }
  .other {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 6px;
  }
  .pick {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .pick select {
    width: 100%;
  }
  .small {
    font-size: 12px;
  }
</style>
