<script lang="ts">
  // Schritt „Modell“ (START-003/AK2, AK5, AK9): zuerst der Modellordner für alle Engines
  // (MDL-018), dann ein Modell daraus, ein einzelnes oder eines aus der Empfehlungsliste –
  // nur, was die gewählte Engine lesen kann.
  import { untrack } from 'svelte';
  import { locationText, usableFor } from '../lib/catalog';
  import { isActive, jobOf } from '../lib/downloads';
  import { displayName, folderProblem, isHubId } from '../lib/folders';
  import { formatBytes } from '../lib/format';
  import { chooseModel, loadableFor, modelsFor, mountHint } from '../lib/setup';
  import { store } from '../lib/store.svelte';
  import { transport } from '../lib/transport';
  import type { CatalogItem, CatalogProbe, DownloadConfirm as Ask, DownloadJob, FolderCheck, Folders, Recommendations } from '../lib/types';
  import DownloadConfirm from './DownloadConfirm.svelte';
  import DownloadProgress from './DownloadProgress.svelte';
  import FolderField from './FolderField.svelte';
  import PathPicker from './PathPicker.svelte';

  let list = $state<Recommendations | null>(null);
  let picking = $state(false);
  let asking = $state<Ask | null>(null);
  let note = $state<string | null>(null);
  /** angegebener Ordner, in dem kein einzelnes Modell liegt */
  let folderInstead = $state<string | null>(null);
  let folders = $state<Folders | null>(null);
  let field = $state<ReturnType<typeof FolderField> | null>(null);

  async function load() {
    const r = await store.attempt(() => transport.invoke<Recommendations>('recommendations.list'));
    if (r) list = r;
  }
  const loadFolders = async () => (folders = (await store.attempt(() => transport.invoke<Folders>('folders.get'))) ?? folders);
  void load();
  void loadFolders();
  void store.attempt(() => store.refreshCatalog(false));

  async function useFolder(path: string) {
    await transport.invoke('settings.set', { key: 'download_dir', value: path });
    await loadFolders();
    await store.refreshCatalog(true);
  }

  let kind = $derived(store.engines.find((e) => e.id === store.setup.engine)?.kind ?? '');
  let models = $derived(modelsFor(store.catalog?.items ?? [], store.setup.engine));
  let loadable = $derived(loadableFor(list?.entries ?? [], kind));
  let mounts = $derived(mountHint(store.info));

  function choose(i: CatalogItem) {
    store.setup = chooseModel(store.setup, { ref: locationText(i.entry.location), entry: i.entry.id, name: i.name });
  }
  // MDL-018/AK6: Ein Pfad gilt erst, wenn dort ein lesbares Modell liegt.
  function chooseFree() {
    const ref = store.setupDraft.single.trim();
    note = folderInstead = null;
    if (isHubId(ref)) store.setup = chooseModel(store.setup, { ref, entry: null, name: displayName(ref) });
    else if (/^[/~]/.test(ref)) void picked(ref);
    else if (ref) note = 'Das ist weder ein vollständiger Pfad noch eine Kennung der Form „Anbieter/Modell“.';
  }

  // Ein einzelnes Modell wird aufgenommen und gewählt.
  async function picked(input: string) {
    picking = false;
    note = folderInstead = null;
    const place = await store.attempt(() => transport.invoke<FolderCheck>('folders.check', { path: input }));
    if (!place) return;
    if (place.state !== 'model') {
      note = folderProblem(place) ?? `In ${place.path} liegt kein einzelnes Modell, sondern ein Ordner mit ${place.found === 1 ? 'einem Modell' : `${place.found} Modellen`}.`;
      if (place.state === 'ok') folderInstead = place.path;
      return;
    }
    const probe = await store.attempt(() => transport.invoke<CatalogProbe>('catalog.probe', { path: place.path }));
    if (!probe) return;
    const item = probe.existing ? null : await store.attempt(() => transport.invoke<CatalogItem>('catalog.add', { path: locationText(probe.location) }));
    await store.refreshCatalog(false);
    const id = item?.entry.id ?? probe.existing;
    const known = store.catalog?.items.find((i) => i.entry.id === id);
    if (known && usableFor(known, store.setup.engine)) choose(known);
    else note = `Diese Engine kann „${probe.name}“ nicht lesen.`;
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

{#if folders}
  <h3>Dein Modellordner</h3>
  <p class="muted small">Der Ordner, in dem deine Modelle liegen, auch in Unterordnern. Er gilt für alle Engines: InfVR sucht hier und legt Downloads hier ab. Vorhandene Dateien bleiben unverändert.{#if !folders.models_chosen}{' '}Ohne Angabe landen Downloads in <span class="mono">{folders.models}</span>.{/if}</p>
  <FolderField
    bind:this={field}
    id="models"
    label="Modellordner"
    hideLabel
    models
    value={folders.models_chosen ? folders.models : ''}
    placeholder="/pfad/zu/deinen/modellen"
    engineId={store.setup.engine}
    draft={store.setupDraft.folder}
    ondraft={(t) => (store.setupDraft.folder = t)}
    onuse={useFolder}
    onmodel={picked}
  />
{/if}

{#if models.usable.length}
  <h3>Modell wählen</h3>
  <ul class="lined list">
    {#each models.usable as i (i.entry.id)}
      <li class="row" data-testid="setup-model-{i.name}">
        <span class="grow">
          <strong>{i.name}{#if i.entry.id === store.setup.model?.entry}<span class="badge">gewählt</span>{/if}</strong>
          <span class="muted small">{i.facts?.size_bytes ? `${formatBytes(i.facts.size_bytes)} · ` : ''}{locationText(i.entry.location)}</span>
        </span>
        <button onclick={() => choose(i)} aria-label="{i.name} verwenden">Verwenden</button>
      </li>
    {/each}
  </ul>
{:else}
  <p class="muted">{store.catalog?.scan.running ? 'Sucht nach Modellen …' : 'Noch ist kein Modell bekannt, das diese Engine lesen kann. Gib oben deinen Modellordner an oder lade unten eines aus dem Netz.'}</p>
{/if}
{#if models.others}<p class="muted small">{models.others === 1 ? 'Ein weiteres Modell kann' : `${models.others} weitere Modelle kann`} diese Engine nicht lesen.</p>{/if}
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

<details open={!!untrack(() => store.setupDraft.single)}>
  <summary>Einzelnes Modell angeben</summary>
  <p class="muted small more">Für ein Modell außerhalb des Modellordners: seine Datei, sein Ordner oder eine Kennung von Hugging Face, unter der die Engine es findet.</p>
  <div class="row free">
    <input
      class="grow mono"
      aria-label="Pfad oder Kennung des Modells"
      placeholder="/pfad/zum/modell oder Anbieter/Modell"
      bind:value={store.setupDraft.single}
      onkeydown={(e) => e.key === 'Enter' && chooseFree()}
    />
    <button onclick={() => (picking = true)}>Datei oder Ordner wählen</button>
    <button onclick={chooseFree} disabled={!store.setupDraft.single.trim()}>Verwenden</button>
  </div>
</details>
{#if note}
  <p class="warn-text" role="status" data-testid="setup-note">{note}</p>
  {#if folderInstead}<div class="row"><button onclick={() => { const p = folderInstead; note = folderInstead = null; if (p) void field?.use(p); }}>Als Modellordner übernehmen</button></div>{/if}
{/if}

{#if picking}<PathPicker title="Modell oder Modellordner wählen" start={store.info?.model_root ?? null} files onpick={picked} onclose={() => (picking = false)} />{/if}
{#if asking}<DownloadConfirm ask={asking} onconfirm={start} onclose={() => (asking = null)} />{/if}

<style>
  .badge {
    margin-left: 8px;
  }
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
    flex-wrap: wrap;
  }
  .free input {
    flex: 1 1 260px;
    min-width: 0;
  }
  .more {
    margin-top: 8px;
  }
  p {
    margin: 0;
  }
</style>
