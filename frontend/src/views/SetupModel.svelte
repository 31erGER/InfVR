<script lang="ts">
  // Schritt „Modell“ (START-003/AK2, AK5): aus dem Katalog, von einem Ort auf dem Rechner oder
  // aus der Empfehlungsliste – nur, was die gewählte Engine lesen kann.
  import { locationText, usableFor } from '../lib/catalog';
  import { isActive, jobOf } from '../lib/downloads';
  import { formatBytes } from '../lib/format';
  import { loadableFor, modelsFor, mountHint } from '../lib/setup';
  import { store } from '../lib/store.svelte';
  import { transport } from '../lib/transport';
  import type { CatalogItem, CatalogProbe, DownloadConfirm as Ask, DownloadJob, Recommendations } from '../lib/types';
  import DownloadConfirm from './DownloadConfirm.svelte';
  import DownloadProgress from './DownloadProgress.svelte';
  import PathPicker from './PathPicker.svelte';

  /** Tiefe, in der ein hinzugefügter Ordner durchsucht wird */
  const DEPTH = 4;

  let list = $state<Recommendations | null>(null);
  let picking = $state(false);
  let asking = $state<Ask | null>(null);
  let note = $state<string | null>(null);
  /** Ordner, der gerade durchsucht wird */
  let searching = $state<string | null>(null);
  let free = $state('');

  async function load() {
    const r = await store.attempt(() => transport.invoke<Recommendations>('recommendations.list'));
    if (r) list = r;
  }
  void load();
  void store.attempt(() => store.refreshCatalog(false));

  let kind = $derived(store.engines.find((e) => e.id === store.setup.engine)?.kind ?? '');
  let models = $derived(modelsFor(store.catalog?.items ?? [], store.setup.engine));
  let loadable = $derived(loadableFor(list?.entries ?? [], kind));
  let mounts = $derived(mountHint(store.info));

  function choose(i: CatalogItem) {
    store.setup = { ...store.setup, model: { ref: locationText(i.entry.location), entry: i.entry.id, name: i.name }, loading: null };
  }
  function chooseFree() {
    const ref = free.trim();
    if (ref) store.setup = { ...store.setup, model: { ref, entry: null, name: ref }, loading: null };
  }

  // Ein Modell wird aufgenommen und gewählt, ein anderer Ordner als Quelle durchsucht.
  async function picked(path: string) {
    picking = false;
    note = null;
    const probe = await store.attempt(() => transport.invoke<CatalogProbe>('catalog.probe', { path }));
    if (!probe) return;
    if (probe.facts.formats.length) {
      const item = probe.existing ? null : await store.attempt(() => transport.invoke<CatalogItem>('catalog.add', { path: locationText(probe.location) }));
      await store.refreshCatalog(false);
      const id = item?.entry.id ?? probe.existing;
      const known = store.catalog?.items.find((i) => i.entry.id === id);
      if (known && usableFor(known, store.setup.engine)) choose(known);
      else note = `Diese Engine kann „${probe.name}“ nicht lesen.`;
      return;
    }
    if (!(await store.attempt(() => transport.invoke('catalog.sources.add', { path, max_depth: DEPTH })))) return;
    searching = path;
    await store.attempt(() => store.refreshCatalog(false));
  }

  // --- Laden aus der Empfehlungsliste -------------------------------------------------------
  async function ask(entry: string) {
    const r = await store.attempt(() => transport.invoke<{ confirm: Ask }>('downloads.start', { entry }));
    if (r?.confirm) asking = r.confirm;
  }
  async function start() {
    const entry = asking?.entry;
    asking = null;
    if (!entry) return;
    const job = await store.attempt(() => transport.invoke<DownloadJob>('downloads.start', { entry, confirm: true }));
    if (!job || !('id' in job)) return;
    store.trackDownload(job);
    store.setup = { ...store.setup, loading: entry };
  }
  // Ist das geladene Modell im Katalog, ist es gewählt.
  $effect(() => {
    const entry = store.setup.loading;
    if (!entry) return;
    const item = models.usable.find((i) => i.recommendation === entry);
    if (item) choose(item);
  });
</script>

{#if mounts}<p class="muted small" data-testid="setup-mounts">{mounts.mounts} {mounts.more}</p>{/if}

{#if models.usable.length}
  <h3>Auf diesem Rechner</h3>
  <ul class="lined list">
    {#each models.usable as i (i.entry.id)}
      <li class="row" data-testid="setup-model-{i.name}">
        <span class="grow">
          <strong>{i.name}</strong>
          <span class="muted small">{i.facts?.size_bytes ? `${formatBytes(i.facts.size_bytes)} · ` : ''}{locationText(i.entry.location)}</span>
        </span>
        <button onclick={() => choose(i)} aria-label="{i.name} verwenden">Verwenden</button>
      </li>
    {/each}
  </ul>
{:else}
  <p class="muted">{store.catalog?.scan.running ? 'Sucht nach Modellen …' : 'Noch ist auf diesem Rechner kein Modell bekannt, das diese Engine lesen kann.'}</p>
{/if}
{#if models.others}<p class="muted small">{models.others === 1 ? 'Ein weiteres Modell kann' : `${models.others} weitere Modelle kann`} diese Engine nicht lesen.</p>{/if}
{#if note}<p class="warn-text" data-testid="setup-note">{note}</p>{/if}
{#if searching && store.catalog?.scan.running}<p class="muted" data-testid="setup-searching">{searching} wird durchsucht; gefundene Modelle erscheinen hier.</p>{/if}
<div class="row"><button onclick={() => (picking = true)}>Datei oder Ordner wählen</button></div>

{#if loadable.length}
  <h3>Aus dem Netz laden</h3>
  <ul class="lined list">
    {#each loadable as v (v.entry.id)}
      {@const j = jobOf(store.downloads, v.entry.id)}
      <li data-testid="setup-load-{v.entry.id}">
        <div class="row">
          <span class="grow">
            <strong>{v.entry.title}</strong>
            <span class="muted small">
              {v.entry.disk_bytes != null ? `${formatBytes(v.entry.disk_bytes)} groß` : ''}{v.entry.vram_mib != null ? ` · braucht etwa ${formatBytes(v.entry.vram_mib * 1024 ** 2)} GPU-Speicher` : ''}
            </span>
          </span>
          {#if !isActive(j)}<button onclick={() => ask(v.entry.id)}>{v.state.kind === 'partial' ? 'Fortsetzen' : 'Laden'}</button>{/if}
        </div>
        {#if isActive(j)}<DownloadProgress job={j} title={v.entry.title} cancellable />
        {:else if j && j.state === 'failed'}<p class="error-text small">{j.message}</p>{/if}
      </li>
    {/each}
  </ul>
{/if}

<details>
  <summary>Pfad oder Kennung eingeben</summary>
  <div class="row free">
    <input
      class="grow mono"
      aria-label="Pfad oder Kennung des Modells"
      placeholder="/pfad/zum/modell oder Anbieter/Modell"
      bind:value={free}
      onkeydown={(e) => e.key === 'Enter' && chooseFree()}
    />
    <button onclick={chooseFree} disabled={!free.trim()}>Übernehmen</button>
  </div>
</details>

{#if picking}<PathPicker title="Modell oder Modellordner wählen" start={store.info?.model_root ?? null} files onpick={picked} onclose={() => (picking = false)} />{/if}
{#if asking}<DownloadConfirm ask={asking} onconfirm={start} onclose={() => (asking = null)} />{/if}

<style>
  .list {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .list li {
    padding: 8px 0;
  }
  .list strong {
    display: block;
    overflow-wrap: anywhere;
  }
  .small {
    font-size: 12px;
    overflow-wrap: anywhere;
  }
  .free {
    margin-top: 8px;
  }
  p {
    margin: 0;
  }
</style>
