<script lang="ts">
  // Fester Modellname (UI-006) als Kachel der Startseite: für Clients, die immer denselben
  // Namen verwenden. Name und Ziel (AK1); eine Wahl setzt das Ziel und wechselt dorthin, mit
  // Rückfrage, wenn dafür ein laufender Server endet (AK2); läuft ein anderes Template, das
  // Angebot, es als Ziel zu setzen (AK3); der Name zum Kopieren (AK4).
  import { isRunning, store } from '../lib/store.svelte';
  import type { ServerPreset } from '../lib/types';
  import Copy from './Copy.svelte';

  let t = $derived(store.target);
  let own = $derived(store.allPresets());
  // CMD-010/AK4: auch ein Standard-Template kann Ziel sein
  let presets = $derived([...own, ...store.standards.map((s) => s.preset)]);
  // startbar: die Installation der Engine ist registriert
  let startable = $derived(presets.filter((p) => store.engines.some((e) => e.id === p.engine_id)));
  let target = $derived(t?.target ? (presets.find((p) => p.id === t.target?.id) ?? null) : null);
  let runningOther = $derived(t?.running && t.running.id !== t.target?.id ? t.running : null);
  let pending = $state<ServerPreset | null>(null);
  let busy = $state(false);
  let picker: HTMLSelectElement | undefined = $state();

  function engineOf(p: ServerPreset): string {
    return store.engines.find((e) => e.id === p.engine_id)?.name ?? 'Engine nicht mehr vorhanden';
  }
  function modelOf(p: ServerPreset): string {
    const group = store.presets.find((g) => g.presets.some((q) => q.id === p.id))?.model;
    return group ?? store.standards.find((s) => s.preset.id === p.id)?.model ?? p.settings.model_ref ?? '–';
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

  let runningName = $derived(presets.find((p) => p.id === store.run?.preset_id)?.name ?? store.run?.label ?? 'der laufende Server');
</script>

<section class="card target" aria-label="Fester Modellname" data-testid="target">
  <div class="row head">
    <h2>Fester Modellname</h2>
    <span class="grow"></span>
    {#if t?.fixed_name}<Copy text={t.fixed_name} label="Festen Namen kopieren" />{/if}
  </div>
  {#if t?.fixed_name}
    <p class="muted small">
      Ein Client, der immer nach <span class="mono" data-testid="fixed-name">{t.fixed_name}</span> fragt, bekommt das hier gewählte Template.
    </p>
  {:else}
    <p class="muted small">Abgeschaltet (Einstellungen, Modell-Endpunkt).</p>
  {/if}
  {#if target}
    <p data-testid="target-what"><strong>{target.name}</strong> <span class="muted small">{engineOf(target)} · {modelOf(target)}</span></p>
  {:else if t?.target_missing}
    <p class="warn-text small">Das gewählte Template gibt es nicht mehr.</p>
  {:else}
    <p class="muted small">Noch kein Template gewählt.</p>
  {/if}
  {#if runningOther}
    <div class="other small" data-testid="running-other">
      <span>Läuft gerade: <strong>{runningOther.name}</strong></span>
      <button onclick={() => runningOther && store.setTarget(runningOther.id, false)}>Als Ziel setzen</button>
    </div>
  {/if}
  <label class="pick small">
    <span class="label">{busy ? 'wechselt …' : 'Ziel wählen und starten'}</span>
    <select bind:this={picker} disabled={busy || !startable.length} onchange={(e) => choose((e.currentTarget as HTMLSelectElement).value)}>
      <option value="">{startable.length ? 'Template wählen …' : 'kein startbares Template'}</option>
      {#each startable.filter((p) => own.includes(p)) as p (p.id)}
        <option value={p.id} disabled={p.id === t?.target?.id}>{p.name} · {modelOf(p)}</option>
      {/each}
      {#if startable.some((p) => !own.includes(p))}
        <optgroup label="Standard-Templates">
          {#each startable.filter((p) => !own.includes(p)) as p (p.id)}
            <option value={p.id} disabled={p.id === t?.target?.id}>{p.name} · {modelOf(p)}</option>
          {/each}
        </optgroup>
      {/if}
    </select>
  </label>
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
    padding: 22px 24px;
  }
  p {
    margin: 0;
    overflow-wrap: anywhere;
  }
  .other {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 12px;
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
