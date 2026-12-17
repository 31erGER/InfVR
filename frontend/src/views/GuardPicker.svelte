<script lang="ts">
  // Regelsatz der Leitplanken am Preset (UI-008/AK1, GW-018): wählen, anwenden oder
  // abschalten; die Regeln sind als Text lesbar. Gespeichert wird mit dem Preset.
  // UI-008/AK5: der Regelsatz selbst lässt sich als Text bearbeiten (GW-018/AK2).
  import { transport } from '../lib/transport';
  import type { GuardDoc, GuardInfo, GuardRef } from '../lib/types';
  import TextFileEditor from './TextFileEditor.svelte';

  let { guard, onchange }: { guard: GuardRef | undefined; onchange: (g: GuardRef | undefined) => void } = $props();

  let sets = $state<GuardInfo[]>([]);
  let text = $state<string | null>(null);
  let editing = $state<string | null>(null);
  let error = $state<string | null>(null);
  function loadSets() {
    void transport
      .invoke<GuardInfo[] | null>('guards.list')
      .then((l) => (sets = Array.isArray(l) ? l : []))
      .catch((e) => (error = (e as Error).message));
  }
  loadSets();

  let current = $derived(guard ? (sets.find((s) => s.id === guard.id) ?? null) : null);

  function pick(id: string) {
    text = null;
    editing = null;
    onchange(id ? { id, enabled: guard?.id === id ? guard.enabled : true } : undefined);
  }

  async function edit() {
    if (editing !== null) {
      editing = null;
      return;
    }
    if (!guard) return;
    try {
      editing = (await transport.invoke<GuardDoc>('guards.get', { id: guard.id })).text;
      text = null;
    } catch (e) {
      error = (e as Error).message;
    }
  }
  function updated(d: GuardDoc | null) {
    sets = sets.map((s) => (d && s.id === d.info.id ? d.info : s));
    editing = d?.text ?? null;
    loadSets();
  }
  async function save(t: string) {
    updated(await transport.invoke<GuardDoc>('guards.save', { id: guard!.id, text: t }));
  }
  async function reset() {
    updated(await transport.invoke<GuardDoc | null>('guards.reset', { id: guard!.id }));
  }

  async function show() {
    if (text !== null) {
      text = null;
      return;
    }
    editing = null;
    if (!guard) return;
    try {
      const d = await transport.invoke<GuardDoc>('guards.get', { id: guard.id });
      text = d.text;
    } catch (e) {
      error = (e as Error).message;
    }
  }
</script>

<div class="guard" data-testid="guard-picker">
  <div class="row fields">
    <label class="grow">Leitplanken (Regelsatz)
      <select value={guard?.id ?? ''} onchange={(e) => pick((e.currentTarget as HTMLSelectElement).value)}>
        <option value="">keiner</option>
        {#each sets as s (s.id)}
          <option value={s.id}>{s.title} · {s.rules} Regeln{s.checked ? '' : ' · ungeprüft'}{s.error ? ' · fehlerhaft' : ''}</option>
        {/each}
        {#if guard && !current && sets.length}<option value={guard.id}>{guard.id} (nicht vorhanden)</option>{/if}
      </select>
    </label>
    <label class="row check">
      <input
        type="checkbox"
        checked={guard?.enabled ?? false}
        disabled={!guard}
        onchange={(e) => guard && onchange({ id: guard.id, enabled: (e.currentTarget as HTMLInputElement).checked })}
      />
      anwenden
    </label>
    <button onclick={show} disabled={!guard}>{text === null ? 'Regeln anzeigen' : 'Regeln ausblenden'}</button>
    <button onclick={edit} disabled={!guard}>{editing === null ? 'Bearbeiten' : 'Bearbeiten schließen'}</button>
  </div>
  {#if current}
    <p class="muted small">
      {current.origin === 'bundled' ? 'mitgeliefert' : current.origin === 'own_override' ? 'eigene Fassung statt der mitgelieferten' : 'eigene Fassung'} · Quelle: {current.source}{current.checked ? '' : ' · Angaben ungeprüft'}{current.stream
        ? ' · mit Schleifenwächter'
        : ''}{guard && !guard.enabled ? ' · abgeschaltet: Anfragen gehen unverändert durch' : ''}
    </p>
    {#if current.error}<p class="error-text small">{current.error}</p>{/if}
  {/if}
  {#if error}<p class="error-text small">{error}</p>{/if}
  {#if text !== null}<pre class="output mono rules" data-testid="guard-rules">{text}</pre>{/if}
  {#if editing !== null && guard}
    <p class="muted small">
      Gilt für jedes Template, das diesen Regelsatz nennt. Eine eigene Fassung eines mitgelieferten Regelsatzes geht ihm vor; gespeichert wird nur, was die Prüfung besteht.
    </p>
    <TextFileEditor
      label="Regelsatz {guard.id} (TOML)"
      text={editing}
      onsave={save}
      onreset={current?.origin === 'own_override' ? reset : undefined}
      onclose={() => (editing = null)}
    />
  {/if}
</div>

<style>
  .guard {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .fields {
    flex-wrap: wrap;
    align-items: flex-end;
  }
  .fields > * {
    min-width: 0;
    max-width: 100%;
  }
  .fields > label.grow {
    flex: 1 1 280px;
    display: grid;
    gap: 4px;
    font-size: 12px;
  }
  .fields select {
    max-width: 100%;
  }
  .rules {
    max-height: 280px;
    overflow: auto;
    margin: 0;
    white-space: pre-wrap;
  }
  .small {
    font-size: 12px;
  }
</style>
