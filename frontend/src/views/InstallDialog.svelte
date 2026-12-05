<script lang="ts">
  // Vor dem Bezug: Voraussetzungen und die Schritte, wie sie ausgeführt werden
  // (ENG-014/AK2, ENG-017/AK5). Gestartet wird erst auf ausdrückliche Bestätigung.
  import { store } from '../lib/store.svelte';
  import { transport } from '../lib/transport';
  import type { InstallPreview, PrereqResult } from '../lib/types';

  interface Props {
    kind: string;
    variant: string;
    onclose: () => void;
  }
  let { kind, variant, onclose }: Props = $props();

  let preview = $state<InstallPreview | null>(null);
  let error = $state<string | null>(null);

  $effect(() => {
    void transport
      .invoke<InstallPreview>('engines.install.preview', { kind, variant })
      .then((p) => (preview = p))
      .catch((e: Error) => (error = e.message));
  });

  const blocks = (p: PrereqResult) => p.status === 'missing' || p.status === 'outdated';
  let blocked = $derived(preview?.prerequisites.some(blocks) ?? true);
  const statusText: Record<PrereqResult['status'], string> = {
    present: 'vorhanden',
    missing: 'fehlt',
    outdated: 'veraltet',
    unverifiable: 'nicht prüfbar',
  };

  async function start() {
    const r = await store.attempt(() => transport.invoke('engines.install', { kind, variant }));
    if (r) onclose();
  }
</script>

<div class="backdrop">
  <div class="dialog card" role="dialog" aria-modal="true" aria-labelledby="install-title">
    <div class="row">
      <h2 id="install-title">Beziehen: {preview?.plan.variant_title ?? variant}</h2>
      {#if preview?.customized}<span class="badge custom">vom Benutzer angepasst</span>{/if}
    </div>
    {#if error}<p class="error-text">{error}</p>{/if}
    {#if preview}
      <h3>Voraussetzungen</h3>
      {#each preview.prerequisites as p}
        <div class="row prereq">
          <span>{p.title}</span>
          <span class="status {p.status}">{statusText[p.status]}</span>
          {#if p.found}<span class="mono muted">{p.found}</span>{/if}
          {#if p.hint && blocks(p)}<code class="mono hint">{p.hint}</code>{/if}
        </div>
      {:else}
        <p class="muted">keine</p>
      {/each}
      <h3>Schritte, wie sie ausgeführt werden</h3>
      <ol class="steps">
        {#each preview.plan.steps as s}
          <li><span>{s.title}</span><code class="mono">{s.line}</code></li>
        {/each}
      </ol>
      <h3>Quelle</h3>
      <p class="source" data-testid="install-source">{preview.plan.source}</p>
      <p class="muted small">Der Bezug lädt aus dem Netz; das ist neben der Aktualisierung die einzige Funktion mit Netzzugriff.</p>
      <p class="muted small">Ziel: <span class="mono">{preview.plan.dir}</span> – lässt sich später vollständig entfernen.</p>
    {/if}
    <div class="row">
      <span class="grow"></span>
      <button onclick={onclose}>Abbrechen</button>
      <button class="primary" disabled={!preview || blocked} onclick={start}>Bezug starten</button>
    </div>
    {#if preview && blocked}<p class="error-text small">Erst die fehlenden Voraussetzungen installieren.</p>{/if}
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    background: rgba(5, 8, 11, 0.6);
    display: grid;
    place-items: center;
    z-index: 90;
  }
  .dialog {
    width: min(760px, calc(100vw - 32px));
    max-height: calc(100vh - 48px);
    overflow: auto;
    display: grid;
    gap: 6px;
  }
  h2 {
    margin: 0;
    font-size: 17px;
  }
  h3 {
    margin: 8px 0 2px;
    font-size: 13px;
    color: var(--muted);
  }
  .steps {
    margin: 0;
    padding-left: 20px;
    display: grid;
    gap: 6px;
  }
  .steps li {
    display: grid;
    gap: 2px;
  }
  .steps code,
  .hint {
    background: var(--bg);
    padding: 3px 6px;
    border-radius: 4px;
    word-break: break-all;
  }
  .status.present {
    color: var(--green);
  }
  .status.missing,
  .status.outdated {
    color: var(--red);
  }
  .status.unverifiable {
    color: var(--muted);
  }
  .badge.custom {
    font-size: 12px;
    border: 1px solid var(--amber);
    color: var(--amber-text);
    border-radius: 4px;
    padding: 1px 6px;
  }
  .small {
    font-size: 12px;
    margin: 0;
  }
  .source {
    margin: 0;
  }
</style>
