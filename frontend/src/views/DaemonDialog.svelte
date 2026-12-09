<script lang="ts">
  // Dienst einer anderen Version (DIST-017): Nach einer Aktualisierung läuft der alte
  // Hintergrunddienst weiter, solange er einen Server hält. Die Oberfläche bietet an, ihn
  // zu ersetzen (AK1); ein laufender Server endet dabei nur nach Bestätigung (AK2). Wer
  // ablehnt, behält den alten Dienst (AK3).
  import { store } from '../lib/store.svelte';
  import { transport } from '../lib/transport';

  let busy = $state(false);
  let error = $state<string | null>(null);
  let dismissed = $state<number | null>(null);
  let later = $state<HTMLButtonElement | null>(null);

  let daemon = $derived(store.foreignDaemon);
  let open = $derived(daemon !== null && dismissed !== daemon.daemon_pid);

  // Die Wahl ohne Folgen hat den Fokus.
  $effect(() => {
    if (open) later?.focus();
  });

  async function replace() {
    if (!daemon) return;
    busy = true;
    error = null;
    try {
      // AK2: Die Bestätigung gilt dem laufenden Server, den der Dialog nennt.
      await transport.invoke('daemon.replace', { stop_server: daemon.server_running });
      store.foreignDaemon = null;
      await store.reloadAll();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
    busy = false;
  }
</script>

{#if open && daemon}
  <div class="backdrop">
    <div class="dialog card" role="alertdialog" aria-modal="true" aria-labelledby="daemon-title" aria-describedby="daemon-text">
      <h2 id="daemon-title">Der Hintergrunddienst ist von einer anderen Version</h2>
      <p id="daemon-text">
        Es läuft noch der Dienst der Version <span class="mono">{daemon.version}</span>{store.info ? `, diese Oberfläche ist Version ${store.info.version}` : ''}.
        Solange er läuft, bleibt die Oberfläche ohne Verbindung. Presets, Katalog, Einstellungen und bezogene Engines
        bleiben beim Ersetzen erhalten.
      </p>
      {#if daemon.server_running}
        <p class="changed" data-testid="daemon-server">
          Der Server {daemon.server_label ? `„${daemon.server_label}“ ` : ''}läuft und wird dabei beendet.
        </p>
      {/if}
      {#if error}<p class="error-text">Ersetzen fehlgeschlagen: {error}</p>{/if}
      <div class="row actions">
        <button class={daemon.server_running ? 'danger' : 'primary'} disabled={busy} onclick={replace}>
          {busy ? 'ersetzt …' : daemon.server_running ? 'Server beenden und Dienst ersetzen' : 'Dienst ersetzen'}
        </button>
        <span class="grow"></span>
        <button bind:this={later} disabled={busy} onclick={() => (dismissed = daemon?.daemon_pid ?? null)}>Später</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.45);
    display: grid;
    place-items: center;
    z-index: 20;
  }
  .dialog {
    width: min(560px, calc(100vw - 32px));
    display: grid;
    gap: 10px;
  }
  p {
    margin: 0;
  }
  .actions {
    margin-top: 6px;
  }
</style>
