<script lang="ts">
  // Schließen der Desktop-App bei laufendem Server (PROC-013, Entwurf D7). Die Hülle fragt
  // nur, wenn ein Server läuft (AK4); sonst schließt sie ohne diesen Dialog.
  import { store } from '../lib/store.svelte';
  import { transport } from '../lib/transport';

  let label = $state<string | null>(null);
  let busy = $state(false);
  let error = $state<string | null>(null);
  let keepButton = $state<HTMLButtonElement | null>(null);

  $effect(() =>
    transport.onCloseRequested((l) => {
      label = l;
      busy = false;
      error = null;
    }),
  );

  // Die sichere Wahl hat den Fokus: Eingabetaste lässt den Server weiterlaufen.
  $effect(() => {
    if (label !== null) keepButton?.focus();
  });

  let model = $derived(store.run?.settings?.model_ref ?? null);
  let endpoint = $derived(store.run?.endpoint_url ?? '');
  let since = $derived.by(() => {
    const s = store.state;
    if (!('started_at_ms' in s) || !s.started_at_ms) return null;
    const minutes = Math.max(0, Math.floor((Date.now() - s.started_at_ms) / 60000));
    return minutes >= 60 ? `seit ${Math.floor(minutes / 60)} h ${minutes % 60} min` : `seit ${minutes} min`;
  });

  // AK2: Die Oberfläche endet vollständig; der Server läuft unverändert weiter.
  async function keepRunning() {
    busy = true;
    await transport.exitApp();
  }

  // AK3: erst ordnungsgemäß beenden (PROC-002), dann die Oberfläche schließen.
  async function stopAndExit() {
    busy = true;
    error = null;
    try {
      await transport.invoke('stop');
      await transport.exitApp();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
      busy = false;
    }
  }

  function cancel() {
    label = null;
  }
</script>

{#if label !== null}
  <div class="backdrop">
    <div class="dialog card" role="alertdialog" aria-modal="true" aria-labelledby="close-title" aria-describedby="close-text">
      <h2 id="close-title">Der Server läuft noch</h2>
      <p class="mono server">{[model, label].filter(Boolean).join(' · ')}</p>
      {#if endpoint || since}
        <p class="mono muted small">{[endpoint, since].filter(Boolean).join(' · ')}</p>
      {/if}
      <p id="close-text">
        Du kannst nur die Oberfläche schließen. Der Server läuft dann weiter, die Oberfläche gibt ihren Speicher frei, und
        beim nächsten Öffnen siehst du denselben Server mit seiner Ausgabe.
      </p>
      {#if error}<p class="error-text">Beenden fehlgeschlagen: {error}</p>{/if}
      <div class="row actions">
        <button class="primary" bind:this={keepButton} disabled={busy} onclick={keepRunning}>Server weiterlaufen lassen</button>
        <button class="danger" disabled={busy} onclick={stopAndExit}>Server beenden</button>
        <span class="grow"></span>
        <button disabled={busy} onclick={cancel}>Abbrechen</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    background: rgba(5, 8, 11, 0.6);
    display: grid;
    place-items: center;
    z-index: 100;
  }
  .dialog {
    width: min(520px, calc(100vw - 32px));
    padding: 20px 22px;
    border-color: var(--amber);
  }
  h2 {
    margin: 0 0 8px;
    color: var(--amber-text);
  }
  .server {
    margin: 0;
  }
  .small {
    margin: 2px 0 0;
    font-size: 12px;
  }
  .actions {
    margin-top: 16px;
  }
</style>
