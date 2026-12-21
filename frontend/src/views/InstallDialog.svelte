<script lang="ts">
  // Vor dem Bezug: Voraussetzungen und die Schritte, wie sie ausgeführt werden
  // (ENG-014/AK2, ENG-017/AK5). Gestartet wird erst auf ausdrückliche Bestätigung.
  // Wo das Rezept es vorsieht: bestimmte Version (ENG-022) und Eingaben mit dem auf diesem
  // Rechner Erkannten als Vorschlag (ENG-016/AK1).
  import { store } from '../lib/store.svelte';
  import { transport } from '../lib/transport';
  import type { DownloadJob, InstallPreview, JobView, PrereqResult } from '../lib/types';
  import Checks from './Checks.svelte';

  interface Props {
    kind: string;
    variant: string;
    onclose: () => void;
    /** der Auftrag, sobald er läuft */
    onstarted?: (job: JobView | DownloadJob) => void;
  }
  let { kind, variant, onclose, onstarted }: Props = $props();

  let preview = $state<InstallPreview | null>(null);
  let error = $state<string | null>(null);
  let starting = $state(false);
  let version = $state('');
  let inputs = $state<Record<string, string>>({});
  let checkSeq = $state(0);

  function reload() {
    checkSeq += 1;
  }

  /** Parameter von Vorschau und Bezug: nur, was angegeben ist */
  function request() {
    const r: Record<string, unknown> = { kind, variant };
    if (version.trim()) r.version = version.trim();
    const given = Object.fromEntries(Object.entries(inputs).filter(([, v]) => v.trim() !== ''));
    if (Object.keys(given).length) r.inputs = given;
    return r;
  }

  $effect(() => {
    void checkSeq;
    const params = request();
    void transport
      .invoke<InstallPreview>('engines.install.preview', params)
      .then((p) => {
        preview = p;
        error = null;
      })
      .catch((e: Error) => (error = e.message));
  });

  const blocks = (p: PrereqResult) => p.blocking !== false && (p.status === 'missing' || p.status === 'outdated');
  let checkItems = $derived(preview?.checks ?? []);
  let checkTitles = $derived(new Set(checkItems.map((c) => c.title)));
  let remainingPrereqs = $derived((preview?.prerequisites ?? []).filter((p) => !checkTitles.has(p.title)));
  let blocked = $derived((preview?.prerequisites.some(blocks) ?? true) || checkItems.some((c) => c.status === 'error'));
  const statusText: Record<PrereqResult['status'], string> = {
    present: 'vorhanden',
    missing: 'fehlt',
    outdated: 'veraltet',
    unverifiable: 'nicht prüfbar',
  };

  async function start() {
    starting = true;
    error = null;
    try {
      const r = await store.attempt(() => transport.invoke<JobView | DownloadJob>('engines.install', request()));
      if (!r) {
        if (store.error) error = store.error;
        return;
      }
      if ('entry' in r && typeof r.entry === 'string') {
        store.trackDownload(r);
      }
      onstarted?.(r);
      onclose();
    } finally {
      starting = false;
    }
  }
</script>

<div class="scrim">
  <div class="dialog float" role="dialog" aria-modal="true" aria-labelledby="install-title">
    <div class="row">
      <h2 id="install-title">Installieren: {preview?.plan.variant_title ?? variant}</h2>
      {#if preview?.customized}<span class="badge changed">vom Benutzer angepasst</span>{/if}
    </div>
    {#if error}<p class="error-text">{error}</p>{/if}
    {#if preview}
      {#if preview.version_selectable || preview.inputs?.length}
        <h3>Angaben</h3>
        {#if preview.version_selectable}
          <div class="field">
            <label for="install-version">Version</label>
            <input id="install-version" class="mono" value={version} oninput={(e) => (version = (e.currentTarget as HTMLInputElement).value)} placeholder="neueste" />
            <span class="muted small">leer: die neueste, die das Rezept ermittelt</span>
          </div>
        {/if}
        {#each preview.inputs ?? [] as i (i.id)}
          <div class="field">
            <label for="install-input-{i.id}">{i.title}</label>
            <!-- ohne eigene Angabe gilt, was der Dienst vorschlägt (Erkanntes, sonst die Vorgabe) -->
            <input
              id="install-input-{i.id}"
              class="mono"
              value={inputs[i.id] ?? i.value}
              oninput={(e) => (inputs = { ...inputs, [i.id]: (e.currentTarget as HTMLInputElement).value })}
            />
            <span class="muted small">{i.help}{i.detected ? ` · erkannt: ${i.detected}` : ' · nichts erkannt'}</span>
          </div>
        {/each}
      {/if}
      <h3>Voraussetzungen</h3>
      {#if checkItems.length}
        <Checks items={checkItems} recheck={reload} />
        <div class="row"><button onclick={reload}>Erneut prüfen</button></div>
      {/if}
      {#each remainingPrereqs as p}
        <div class="row prereq">
          <span>{p.title}</span>
          <span class="status {p.status}">{statusText[p.status]}</span>
          {#if p.found}<span class="mono muted">{p.found}</span>{/if}
          {#if p.hint && blocks(p)}<code class="mono hint output">{p.hint}</code>{/if}
        </div>
      {:else}
        {#if !checkItems.length}<p class="muted">keine</p>{/if}
      {/each}
      <h3>Quelle</h3>
      <p class="source" data-testid="install-source">{preview.plan.source}</p>
      <p class="muted small">Die Installation lädt aus dem Netz.{#if preview.plan.dir} Ziel: <span class="mono">{preview.plan.dir}</span> – lässt sich später vollständig entfernen.{/if}</p>
      <!-- UI-010/AK4: was ausgeführt wird, ist einsehbar, steht aber nicht vor der Aktion -->
      <details>
        <summary>{preview.plan.steps.length} {preview.plan.steps.length === 1 ? 'Befehl' : 'Befehle'} anzeigen</summary>
        <ol class="steps">
          {#each preview.plan.steps as s}
            <li><span>{s.title}</span><code class="mono output">{s.line}</code></li>
          {/each}
        </ol>
      </details>
    {/if}
    <div class="actions">
      <button onclick={onclose} disabled={starting}>Abbrechen</button>
      <button class="primary" disabled={!preview || blocked || starting} onclick={start}>{starting ? 'startet …' : 'Installieren'}</button>
    </div>
    {#if preview && blocked}<p class="error-text small">Erst die fehlenden Voraussetzungen bzw. die Container-Laufzeit beheben.</p>{/if}
  </div>
</div>

<style>
  .scrim {
    z-index: 90;
  }
  .dialog {
    width: min(760px, 100%);
    gap: 8px;
  }
  h3 {
    margin: 10px 0 2px;
  }
  .steps {
    margin: 0;
    padding-left: 20px;
    display: grid;
    gap: 8px;
  }
  .steps li {
    display: grid;
    gap: 4px;
  }
  .steps code,
  .hint {
    padding: 6px 10px;
    word-break: break-all;
  }
  .prereq {
    flex-wrap: wrap;
  }
  .status.present {
    color: var(--green-text);
  }
  .status.missing,
  .status.outdated {
    color: var(--red-text);
  }
  .status.unverifiable {
    color: var(--muted);
  }
  .small {
    font-size: 12px;
    margin: 0;
  }
  .source {
    margin: 0;
    overflow-wrap: anywhere;
  }
  .field {
    display: grid;
    grid-template-columns: 140px 220px 1fr;
    gap: 8px;
    align-items: center;
  }
  @media (max-width: 639.98px) {
    .field {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
