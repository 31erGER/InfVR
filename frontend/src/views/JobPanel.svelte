<script lang="ts">
  // Laufender oder beendeter Bezug bzw. Aktualisierung (ENG-014/AK3, AK7, ENG-008/AK1):
  // Schritt, Ausgabe wie im Terminal, Abbruch.
  import { store } from '../lib/store.svelte';
  import { transport } from '../lib/transport';
  import Terminal from './Terminal.svelte';

  let job = $derived(store.job);

  function cancel() {
    void store.attempt(() => transport.invoke('jobs.cancel'));
  }

  function dismiss() {
    void store.attempt(() => transport.invoke('jobs.dismiss'));
  }
</script>

{#if job}
  <div class="card job" data-testid="job">
    <div class="row">
      <h2>{job.kind === 'install' ? 'Bezug' : 'Aktualisierung'}: {job.title}</h2>
      <span class="grow"></span>
      {#if job.state.state === 'running'}
        <span class="muted">Schritt {job.state.step} von {job.state.step_count}: {job.state.step_title}</span>
        <button class="danger" onclick={cancel}>Abbrechen</button>
      {:else}
        <button onclick={dismiss}>Schließen</button>
      {/if}
    </div>
    {#if job.state.state === 'succeeded'}
      <p class="ok-text">Abgeschlossen – die Installation ist geprüft und registriert.</p>
    {:else if job.state.state === 'failed'}
      <p class="error-text">Gescheitert: {job.state.message}</p>
      <p class="muted small">
        {job.kind === 'install'
          ? 'Es wurde nichts registriert. Eine selbst installierte Engine lässt sich weiterhin über ihren Pfad registrieren.'
          : 'Die bisherige Installation bleibt unverändert nutzbar.'}
      </p>
    {:else if job.state.state === 'cancelled'}
      <p class="changed">Abgebrochen – es bleibt keine halbe Installation zurück.</p>
    {/if}
    <div class="out">
      <Terminal model={store.jobTerminal} version={store.jobVersion} title="Ausgabe" plain />
    </div>
  </div>
{/if}

<style>
  .job {
    display: grid;
    gap: 10px;
  }
  .job .row {
    flex-wrap: wrap;
  }
  p {
    margin: 0;
  }
  .out {
    height: 300px;
    display: grid;
  }
  .small {
    font-size: 12px;
  }
</style>
