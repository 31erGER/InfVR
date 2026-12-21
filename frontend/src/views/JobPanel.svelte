<script lang="ts">
  // Laufender oder beendeter Bezug bzw. Aktualisierung (ENG-014/AK3, AK7, ENG-008/AK1, ENG-028/AK1):
  // Sowohl lokale Installationsaufträge (`store.job`) als auch Container-Image-Bezüge (`engine:*`
  // in `store.downloads`) mit Fortschrittsbalken, Status, Ausgabe und Abbruch.
  import { isActive } from '../lib/downloads';
  import { store } from '../lib/store.svelte';
  import { transport } from '../lib/transport';
  import type { DownloadJob } from '../lib/types';
  import DownloadProgress from './DownloadProgress.svelte';
  import Terminal from './Terminal.svelte';

  let job = $derived(store.job);
  let dismissed = $state<Record<string, boolean>>({});
  let expanded = $state<Record<string, boolean>>({});
  let logLines = $state<Record<string, string[]>>({});

  let engineDownloads = $derived(
    store.downloads.filter((d) => d.entry.startsWith('engine:') && !dismissed[d.id]).slice().reverse(),
  );

  // Wenn ein Container-Bezug scheitert oder ausgeklappt ist, aktuelle Ausgabezeilen laden.
  async function loadLines() {
    if (!store.connected) return;
    try {
      const list = await transport.invoke<DownloadJob[]>('downloads.list');
      if (!Array.isArray(list)) return;
      const next: Record<string, string[]> = { ...logLines };
      for (const item of list) {
        if (item.entry.startsWith('engine:') && item.lines?.length) {
          next[item.id] = item.lines;
        }
      }
      logLines = next;
    } catch {
      // ignorieren bei minimalen Test-Attrappen
    }
  }

  $effect(() => {
    const sig = engineDownloads.map((d) => `${d.id}:${d.state}:${d.message}`).join('|');
    const needLines = engineDownloads.some((d) => d.state === 'failed' || expanded[d.id]);
    if (sig && needLines && store.connected) void loadLines();
  });

  function cancel() {
    void store.attempt(() => transport.invoke('jobs.cancel'));
  }

  function dismiss() {
    void store.attempt(() => transport.invoke('jobs.dismiss'));
  }

  function cancelDownload(id: string) {
    void store.attempt(() => transport.invoke('downloads.cancel', { id }));
  }

  function dismissDownload(id: string) {
    dismissed = { ...dismissed, [id]: true };
  }

  function toggleLog(id: string, open: boolean) {
    expanded = { ...expanded, [id]: open };
    if (open) void loadLines();
  }

  function stateChip(state: DownloadJob['state']): [string, string] {
    switch (state) {
      case 'queued':
        return ['warn', 'wartet'];
      case 'running':
        return ['warn', 'lädt …'];
      case 'done':
        return ['ok', 'fertig'];
      case 'failed':
        return ['error', 'gescheitert'];
      case 'cancelled':
        return ['warn', 'abgebrochen'];
    }
  }
</script>

{#if job}
  <div class="card job" data-testid="job">
    <div class="row">
      <h2>{job.kind === 'install' ? 'Installation' : 'Aktualisierung'}: {job.title}</h2>
      <span class="grow"></span>
      {#if job.state.state === 'running'}
        <span class="muted">Schritt {job.state.step} von {job.state.step_count}: {job.state.step_title}</span>
        <button class="danger" onclick={cancel}>Abbrechen</button>
      {:else}
        <button onclick={dismiss}>Schließen</button>
      {/if}
    </div>
    {#if job.state.state === 'succeeded'}
      <p class="ok-text">Fertig – die Installation ist geprüft und eingetragen.</p>
    {:else if job.state.state === 'failed'}
      <p class="error-text">Gescheitert: {job.state.message}</p>
      <p class="muted small">
        {job.kind === 'install'
          ? 'Es wurde nichts eingetragen. Eine selbst installierte Engine lässt sich weiterhin über ihren Pfad eintragen.'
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

{#each engineDownloads as d (d.id)}
  {@const [chipCls, chipLabel] = stateChip(d.state)}
  {@const lines = logLines[d.id] ?? d.lines ?? []}
  <div class="card job" data-testid="engine-download-{d.id}">
    <div class="row">
      <h2>{d.title}</h2>
      <span class="chip {chipCls}">{chipLabel}</span>
      <span class="grow"></span>
      {#if isActive(d)}
        <button class="danger" onclick={() => cancelDownload(d.id)}>Abbrechen</button>
      {:else}
        <button onclick={() => dismissDownload(d.id)}>Schließen</button>
      {/if}
    </div>

    {#if isActive(d)}
      <DownloadProgress job={d} title={d.title} />
    {:else if d.state === 'done'}
      <p class="ok-text">Fertig – {d.message || 'Image geladen und als Engine eingetragen.'}</p>
    {:else if d.state === 'failed'}
      <p class="error-text">Gescheitert: {d.message || 'Das Image konnte nicht geladen werden.'}</p>
    {:else if d.state === 'cancelled'}
      <p class="changed">Abgebrochen – {d.message || 'Der Bezug wurde abgebrochen.'}</p>
    {/if}

    <details
      open={d.state === 'failed' || !!expanded[d.id]}
      ontoggle={(e) => toggleLog(d.id, (e.currentTarget as HTMLDetailsElement).open)}
    >
      <summary>Ausgabe anzeigen</summary>
      <pre class="output mono pull-log">{d.command ? `$ ${d.command}\n` : ''}{lines.length ? lines.join('\n') : d.message || 'wartet auf Ausgabe …'}</pre>
    </details>
  </div>
{/each}

<style>
  .job {
    display: grid;
    gap: 10px;
  }
  .job .row {
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 12px;
  }
  p {
    margin: 0;
  }
  .out {
    height: 300px;
    display: grid;
  }
  .pull-log {
    margin: 8px 0 0;
    max-height: 240px;
    overflow: auto;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    font-size: 12px;
  }
  .small {
    font-size: 12px;
  }
</style>
