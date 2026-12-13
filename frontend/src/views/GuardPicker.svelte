<script lang="ts">
  // Regelsatz der Leitplanken am Preset (UI-008/AK1, GW-018): wählen, anwenden oder
  // abschalten; die Regeln sind als Text lesbar. Gespeichert wird mit dem Preset.
  import { transport } from '../lib/transport';
  import type { GuardDoc, GuardInfo, GuardRef } from '../lib/types';

  let { guard, onchange }: { guard: GuardRef | undefined; onchange: (g: GuardRef | undefined) => void } = $props();

  let sets = $state<GuardInfo[]>([]);
  let text = $state<string | null>(null);
  let error = $state<string | null>(null);
  void transport
    .invoke<GuardInfo[] | null>('guards.list')
    .then((l) => (sets = Array.isArray(l) ? l : []))
    .catch((e) => (error = (e as Error).message));

  let current = $derived(guard ? (sets.find((s) => s.id === guard.id) ?? null) : null);

  function pick(id: string) {
    text = null;
    onchange(id ? { id, enabled: guard?.id === id ? guard.enabled : true } : undefined);
  }

  async function show() {
    if (text !== null) {
      text = null;
      return;
    }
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
