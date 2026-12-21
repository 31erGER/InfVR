<script lang="ts">
  // Fortschritt eines Download-Auftrags mit Abbruch (UI-007/AK2, START-003/AK7)
  import { progressOf, progressText } from '../lib/downloads';
  import { store } from '../lib/store.svelte';
  import { transport } from '../lib/transport';
  import type { DownloadJob } from '../lib/types';

  interface Props {
    job: DownloadJob;
    title: string;
    /** Schaltfläche „Abbrechen“ neben dem Balken */
    cancellable?: boolean;
  }
  let { job, title, cancellable = false }: Props = $props();
  let p = $derived(progressOf(job));
  let text = $derived(progressText(job));
</script>

<div class="progress" data-testid="entry-progress">
  {#if p}
    <progress value={p.value} max={p.max} aria-label="Fortschritt {title}"></progress>
  {:else if job.state === 'running' || job.state === 'queued'}
    <progress aria-label="Fortschritt {title}"></progress>
  {/if}
  <div class="row">
    <p class="small grow">{text}</p>
    {#if cancellable}
      <button class="danger" onclick={() => store.attempt(() => transport.invoke('downloads.cancel', { id: job.id }))}>Abbrechen</button>
    {/if}
  </div>
  <!-- letzte Zeile des Werkzeugs: zeigt auch dann Bewegung, wenn ein Image nur eine Schicht hat -->
  {#if job.message && !text.startsWith(job.message)}<p class="mono small last" data-testid="entry-output">{job.message}</p>{/if}
</div>

<style>
  progress {
    width: 100%;
  }
  p {
    margin: 4px 0 0;
  }
  .small {
    font-size: 12px;
  }
  .last {
    color: var(--muted);
    overflow-wrap: anywhere;
  }
</style>
