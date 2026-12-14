<script lang="ts">
  // Textdatei des Benutzers bearbeiten (UI-007/AK8, UI-008/AK5): Der Dienst prüft beim
  // Speichern und übernimmt nur eine gültige Fassung; sein Grund erscheint am Editor.
  import { untrack } from 'svelte';

  interface Props {
    label: string;
    text: string;
    onsave: (text: string) => Promise<unknown>;
    /** wiederherstellen; fehlt, wenn es nichts wiederherzustellen gibt */
    onreset?: () => Promise<unknown>;
    onclose?: () => void;
  }
  let { label, text: initial, onsave, onreset, onclose }: Props = $props();

  let text = $state(untrack(() => initial));
  let error = $state<string | null>(null);
  let busy = $state(false);
  let dirty = $derived(text !== initial);

  // neuer Stand von außen (nach Speichern oder Wiederherstellen)
  $effect(() => {
    const t = initial;
    untrack(() => (text = t));
  });

  async function run(action: () => Promise<unknown>) {
    busy = true;
    try {
      await action();
      error = null;
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }

  function reset() {
    if (!onreset || !confirm('Mitgelieferte Fassung wiederherstellen? Eigene Änderungen gehen verloren.')) return;
    void run(onreset);
  }
</script>

<div class="text-editor">
  <textarea aria-label={label} class="mono" spellcheck="false" rows="18" bind:value={text}></textarea>
  {#if error}<p class="error-text small" role="alert">Nicht gespeichert: {error}</p>{/if}
  <div class="row actions">
    {#if onreset}<button onclick={reset} disabled={busy}>Mitgelieferte Fassung wiederherstellen</button>{/if}
    <span class="grow"></span>
    {#if onclose}<button onclick={onclose}>Schließen</button>{/if}
    <button class="primary" disabled={!dirty || busy} onclick={() => run(() => onsave(text))}>Speichern</button>
  </div>
</div>

<style>
  .text-editor {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  textarea {
    width: 100%;
    min-height: 240px;
    resize: vertical;
    font-size: 12px;
    line-height: 1.5;
  }
  .actions {
    flex-wrap: wrap;
  }
  .small {
    font-size: 12px;
  }
</style>
