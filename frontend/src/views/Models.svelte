<script lang="ts">
  // Modellkatalog (MDL-003 bis MDL-017): Verweise auf Modelle, die schon auf dem Rechner
  // liegen. Liste mit Suche, Filtern und Sortierung (MDL-010), Einzelheiten mit Angaben,
  // eigenen Angaben, Presets und Speicherschätzung (MDL-007, MDL-009, MDL-017), Quellen
  // (MDL-004, MDL-005). Der Katalog verweist nur; Modelldateien bleiben unberührt.
  import { untrack } from 'svelte';
  import { emptyFilter, filterCatalog, formatsOf, formatTitle, locationText, usableFor, type CatalogFilter } from '../lib/catalog';
  import { formatBytes } from '../lib/format';
  import { catalogStart, type CatalogStart } from '../lib/gateway';
  import { mountHint } from '../lib/setup';
  import { isRunning, store } from '../lib/store.svelte';
  import { transport } from '../lib/transport';
  import type { CatalogItem, CatalogProbe, ReassignCheck, RemoveCheck, ServerPreset, StartResponse, VramResponse } from '../lib/types';
  import PathPicker from './PathPicker.svelte';

  interface Props {
    /** Eintrag, der beim Öffnen gewählt sein soll */
    focus?: string | null;
  }
  let { focus = null }: Props = $props();

  let filter = $state<CatalogFilter>({ ...emptyFilter });
  let selectedId = $state<string | null>(null);
  let picker = $state<null | 'add' | 'folder' | 'source' | 'reassign'>(null);
  let probe = $state<CatalogProbe | null>(null);
  let reassign = $state<ReassignCheck | null>(null);
  let reassignPath = $state('');
  let removal = $state<RemoveCheck | null>(null);
  let sourceDepth = $state(4);
  let busy = $state(false);

  // MDL-014/AK1: sofort der letzte Stand, Einlesen im Hintergrund
  $effect(() => {
    untrack(() => void store.attempt(() => store.refreshCatalog(false)));
  });
  $effect(() => {
    if (focus) untrack(() => (selectedId = focus));
  });

  let catalog = $derived(store.catalog);
  // START-003/AK5: im Container die eingehängten Ordner
  let mounts = $derived(mountHint(store.info));
  let items = $derived(catalog ? filterCatalog(catalog.items, filter) : []);
  let selected = $derived(catalog?.items.find((i) => i.entry.id === selectedId) ?? null);
  let formats = $derived([...new Set((catalog?.items ?? []).flatMap(formatsOf))].sort());
  let sources = $derived([...new Set((catalog?.items ?? []).map((i) => i.source))].sort());
  let presetsOf = $derived(
    selected ? (store.presets.find((g) => g.entry === selected!.entry.id)?.presets ?? []) : [],
  );
  // CMD-010: unveränderliche Templates dieses Modells
  let standardsOf = $derived(selected ? store.standards.map((s) => s.preset).filter((p) => p.settings.model_entry === selected!.entry.id) : []);

  const ft = (id: string) => formatTitle(id, store.catalog?.formats ?? []);
  const stateText = { present: 'vorhanden', missing: 'nicht gefunden', unreadable: 'nicht lesbar' } as const;
  const unknown = 'unbekannt';
  const show = (v: string | number | null | undefined) => (v === null || v === undefined || v === '' ? unknown : String(v));

  async function scan() {
    await store.attempt(() => store.refreshCatalog(true));
  }
  async function cancelScan() {
    await store.attempt(() => transport.invoke('catalog.scan.cancel'));
  }

  // --- Aufnehmen (MDL-003) ----------------------------------------------------------
  async function probePath(path: string) {
    picker = null;
    probe = (await store.attempt(() => transport.invoke<CatalogProbe>('catalog.probe', { path }))) ?? null;
  }
  async function add() {
    if (!probe) return;
    busy = true;
    const path = locationText(probe.location);
    const item = await store.attempt(() => transport.invoke<CatalogItem>('catalog.add', { path }));
    busy = false;
    probe = null;
    if (item) {
      await store.refreshCatalog(false);
      selectedId = item.entry.id;
    }
  }

  // MDL-018: Der erste Ordner ist der Modellordner für alle Engines.
  async function setModelFolder(path: string) {
    picker = null;
    if (await store.attempt(() => transport.invoke('settings.set', { key: 'download_dir', value: path }))) await store.refreshCatalog(true);
  }

  // --- Quellen (MDL-004, MDL-005) ----------------------------------------------------
  async function addSource(path: string) {
    picker = null;
    const r = await store.attempt(() => transport.invoke('catalog.sources.add', { path, max_depth: sourceDepth }));
    if (r) await store.refreshCatalog(false);
  }
  async function enableSource(id: string, enabled: boolean) {
    if (await store.attempt(() => transport.invoke('catalog.sources.enable', { id, enabled }))) await store.refreshCatalog(false);
  }
  async function removeSource(id: string, title: string) {
    if (!confirm(`Quelle „${title}“ entfernen? Ihre Einträge verschwinden aus dem Katalog; Einträge mit Templates bleiben als einzeln aufgenommene. Die Modelldateien bleiben unberührt.`)) return;
    if (await store.attempt(() => transport.invoke('catalog.sources.remove', { id }))) await store.refreshCatalog(false);
  }

  // --- Eigene Angaben (MDL-009) ------------------------------------------------------
  let ownName = $state('');
  let ownTags = $state('');
  let ownNote = $state('');
  $effect(() => {
    const s = selected;
    untrack(() => {
      ownName = s?.entry.display_name ?? '';
      ownTags = s?.entry.tags?.join(', ') ?? '';
      ownNote = s?.entry.note ?? '';
      estimate = null;
    });
  });
  async function saveOwn() {
    if (!selected) return;
    const r = await store.attempt(() =>
      transport.invoke('catalog.update', {
        id: selected!.entry.id,
        display_name: ownName,
        tags: ownTags.split(',').map((t) => t.trim()).filter(Boolean),
        note: ownNote,
      }),
    );
    if (r) {
      await store.refreshCatalog(false);
      await store.refreshPresets();
    }
  }

  // --- Neu zuweisen (MDL-013/AK3) ----------------------------------------------------
  async function checkReassign(path: string) {
    picker = null;
    reassignPath = path;
    reassign = (await store.attempt(() =>
      transport.invoke<ReassignCheck>('catalog.reassign', { id: selected!.entry.id, path }),
    )) ?? null;
  }
  async function applyReassign() {
    const r = await store.attempt(() =>
      transport.invoke<ReassignCheck>('catalog.reassign', { id: selected!.entry.id, path: reassignPath, confirm: true }),
    );
    reassign = null;
    if (r) await store.refreshCatalog(false);
  }

  // --- Entfernen und Ausblenden (MDL-012/AK5, MDL-015/AK2, MDL-004/AK4) --------------
  async function askRemove() {
    removal = (await store.attempt(() => transport.invoke<RemoveCheck>('catalog.remove', { id: selected!.entry.id }))) ?? null;
  }
  async function confirmRemove() {
    const r = await store.attempt(() => transport.invoke<RemoveCheck>('catalog.remove', { id: selected!.entry.id, confirm: true }));
    removal = null;
    if (r) {
      selectedId = null;
      await store.refreshCatalog(false);
      await store.refreshPresets();
    }
  }
  async function hide() {
    if (await store.attempt(() => transport.invoke('catalog.hide', { id: selected!.entry.id }))) {
      selectedId = null;
      await store.refreshCatalog(false);
    }
  }
  async function unhide(id: string) {
    // neu einlesen: Der Fund erscheint erst nach dem nächsten Einlesen wieder (MDL-004/AK4)
    if (await store.attempt(() => transport.invoke('catalog.unhide', { id }))) await store.attempt(() => store.refreshCatalog(true));
  }

  // --- Verwenden (MDL-011/AK2) und Speicherschätzung (MDL-017) -----------------------
  let engineForNew = $state('');
  $effect(() => {
    const s = selected;
    untrack(() => {
      const fit = s?.engines.find((e) => e.usable) ?? s?.engines[0];
      engineForNew = fit?.engine_id ?? store.engines[0]?.id ?? '';
    });
  });
  function newPreset() {
    if (!selected || !engineForNew) return;
    const usable = usableFor(selected, engineForNew);
    if (!usable && !confirm('Für diese Engine ist das Modell als nicht verwendbar gekennzeichnet. Trotzdem ein Template anlegen?')) return;
    store.newPresetFor(engineForNew, locationText(selected.entry.location), selected.entry.id);
  }
  function openPreset(id: string) {
    store.selectedPresetId = id;
    store.navigate = { tab: 'templates' };
  }
  // CMD-008/AK3: „Starten“ nimmt das bevorzugte Template; ohne eines wird eines verlangt.
  let startChoice = $state<CatalogStart | null>(null);
  $effect(() => {
    void selected;
    untrack(() => (startChoice = null));
  });
  async function startEntry() {
    const choice = catalogStart(presetsOf, standardsOf);
    if (choice.kind !== 'start') {
      startChoice = choice;
      return;
    }
    await startPreset(choice.preset);
  }
  async function startPreset(p: ServerPreset) {
    startChoice = null;
    if (await store.startPreset(p)) store.navigate = { tab: 'start' };
  }
  async function markAndStart(p: ServerPreset) {
    const marked = { ...$state.snapshot(p), default_for_model: true } as ServerPreset;
    if ((await store.attempt(() => transport.invoke('presets.save', { preset: marked }))) === undefined) return;
    await store.refreshPresets();
    await startPreset(marked);
  }
  let estimate = $state<VramResponse | null>(null);
  async function estimateFor() {
    if (!selected || !engineForNew) return;
    estimate = (await store.attempt(() =>
      transport.invoke<VramResponse>('catalog.estimate', { id: selected!.entry.id, engine_id: engineForNew }),
    )) ?? null;
  }

  function copy(text: string) {
    void navigator.clipboard.writeText(text);
  }
  async function showInFileManager(path: string) {
    await store.attempt(() => transport.showInFileManager!(path));
  }
  const ratingText = { uncritical: 'unkritisch', tight: 'knapp', too_large: 'voraussichtlich zu groß' } as const;
</script>

<section class="models">
  <div class="row head">
    <h2>Modelle</h2>
    {#if catalog}
      <span class="muted" data-testid="catalog-summary">{catalog.items.length} {catalog.items.length === 1 ? 'Eintrag' : 'Einträge'} · {formatBytes(catalog.total_bytes)}</span>
    {/if}
    <span class="grow"></span>
    {#if catalog?.scan.running}
      <span class="muted small" data-testid="scan-progress">liest ein … {catalog.scan.visited} Ordner, {catalog.scan.found} Modelle{catalog.scan.current ? ` · ${catalog.scan.current}` : ''}</span>
      <button onclick={cancelScan}>Abbrechen</button>
    {:else}
      <button onclick={scan}>Neu einlesen</button>
    {/if}
    <button onclick={() => (picker = 'source')}>Weiteren Ordner durchsuchen</button>
    <button class="primary" onclick={() => (picker = 'add')}>Modell hinzufügen</button>
  </div>
  {#if catalog?.file_error}
    <p class="error-text">Katalogdatei: {catalog.file_error}. Der Katalog läuft leer weiter; die Datei wird nicht überschrieben.</p>
  {/if}
  {#if catalog?.scan.skipped.length}
    <details class="skipped"><summary class="changed">{catalog.scan.skipped.length === 1 ? "1 Ort" : `${catalog.scan.skipped.length} Orte`} übersprungen</summary>
      <ul>{#each catalog.scan.skipped as s}<li class="mono small">{s}</li>{/each}</ul>
    </details>
  {/if}

  <div class="row filters">
    <input class="grow" placeholder="Suchen: Name, Pfad, Architektur, Schlagwort" bind:value={filter.query} aria-label="Katalog durchsuchen" />
    {#if store.engines.length}
      <label class="toggle" data-testid="filter-usable-only">
        <input type="checkbox" bind:checked={filter.usableOnly} />
        <span>nur mit installierter Engine</span>
      </label>
    {/if}
    <select bind:value={filter.format} aria-label="Format">
      <option value="">alle Formate</option>
      {#each formats as f}<option value={f}>{ft(f)}</option>{/each}
    </select>
    <select bind:value={filter.engine} aria-label="Engine">
      <option value="">alle Engines</option>
      {#each store.engines as e}<option value={e.id}>verwendbar mit {e.name}</option>{/each}
    </select>
    <select bind:value={filter.source} aria-label="Quelle">
      <option value="">alle Quellen</option>
      {#each sources as s}<option value={s}>{s}</option>{/each}
    </select>
    <select bind:value={filter.state} aria-label="Zustand">
      <option value="">jeder Zustand</option>
      <option value="present">vorhanden</option>
      <option value="missing">nicht gefunden</option>
      <option value="unreadable">nicht lesbar</option>
    </select>
    <select bind:value={filter.sort} aria-label="Sortierung">
      <option value="name">nach Name</option>
      <option value="size">nach Größe</option>
      <option value="modified">nach letzter Änderung</option>
      <option value="used">nach letzter Verwendung</option>
    </select>
  </div>

  <div class="split">
    <div class="list card">
      {#each items as i (i.entry.id)}
        <button class="item" aria-pressed={i.entry.id === selectedId} data-testid="entry-{i.name}" onclick={() => (selectedId = i.entry.id)}>
          <span class="name">{#if i.running}<span class="run" title="Modell des laufenden Servers">●</span> {/if}{i.name}</span>
          <span class="muted small">{formatsOf(i).map(ft).join(', ')}</span>
          <span class="mono small">{i.facts?.size_bytes != null ? formatBytes(i.facts.size_bytes) : '…'}</span>
          <span class="mono small">{i.facts?.max_context != null ? `${i.facts.max_context.toLocaleString('de-DE')} Tok.` : unknown}</span>
          <span class="small">{i.engines.filter((e) => e.usable).map((e) => e.name).join(', ') || '–'}</span>
          <span class="small">{i.preset_count} {i.preset_count === 1 ? 'Template' : 'Templates'}</span>
          <span class="state {i.state}">{stateText[i.state]}</span>
        </button>
      {:else}
        {#if !catalog}
          <p class="muted">lädt …</p>
        {:else if catalog.items.length}
          <!-- START-004: Der Filter passt auf nichts; die Aktion hebt ihn auf. -->
          <div class="empty" data-testid="empty-filter">
            <p>Kein Eintrag passt zu Suche und Filtern.</p>
            <div class="row"><button class="primary" onclick={() => (filter = { ...emptyFilter })}>Filter zurücksetzen</button></div>
          </div>
        {:else}
          <!-- START-004: Der Katalog ist leer; die Aktionen füllen ihn. -->
          <div class="empty" data-testid="empty-models">
            <p>Noch kein Modell im Katalog: Er verweist auf Modelle, die schon auf dem Rechner liegen.</p>
            {#if mounts}<p class="muted small">{mounts.mounts} {mounts.more}</p>{/if}
            <div class="row">
              <button class="primary" onclick={() => (picker = 'folder')}>Modellordner wählen</button>
              <button onclick={() => (picker = 'add')}>Einzelnes Modell hinzufügen</button>
            </div>
          </div>
        {/if}
      {/each}
    </div>

    <aside class="detail card">
      {#if selected}
        <h3>{selected.name}</h3>
        <p class="row path">
          <span class="mono grow">{locationText(selected.entry.location)}</span>
          <button onclick={() => copy(locationText(selected!.entry.location))}>Pfad kopieren</button>
          <button
            onclick={() => showInFileManager(locationText(selected!.entry.location))}
            disabled={!transport.showInFileManager || selected.entry.location.kind !== 'path'}
            title={transport.showInFileManager ? 'Ort im Dateimanager zeigen' : 'Nur in der Desktop-App; im Browser den Pfad kopieren'}
          >Im Dateimanager zeigen</button>
        </p>
        <p class="small">
          <span class="state {selected.state}">{stateText[selected.state]}</span> · Quelle: {selected.source}
        </p>
        {#if selected.state !== 'present'}
          <p class="changed">Das Modell ist an diesem Ort nicht erreichbar. Eintrag, eigene Angaben und Templates bleiben erhalten.</p>
        {/if}
        <button onclick={() => (picker = 'reassign')}>Pfad neu zuweisen</button>

        <h4>Angaben aus den Dateien</h4>
        <dl class="facts">
          <dt>Format</dt><dd>{formatsOf(selected).map(ft).join(', ')}</dd>
          <dt>Speicherplatz</dt><dd class="mono">{selected.facts?.size_bytes != null ? formatBytes(selected.facts.size_bytes) : selected.facts ? 'wird ermittelt …' : unknown}</dd>
          <dt>Architektur</dt><dd>{show(selected.facts?.architecture)}</dd>
          <dt>Kontextlänge</dt><dd class="mono">{selected.facts?.max_context != null ? selected.facts.max_context.toLocaleString('de-DE') : unknown}</dd>
          <dt>Datentyp</dt><dd>{show(selected.facts?.dtype)}</dd>
          <dt>Quantisierung</dt><dd>{show(selected.facts?.quantization)}</dd>
          <dt>Gewichtsdateien</dt><dd>{show(selected.facts?.weight_files)}</dd>
          <dt>Letzte Änderung</dt><dd class="mono">{selected.facts?.modified ? new Date(selected.facts.modified).toLocaleString('de-DE') : unknown}</dd>
        </dl>
        {#each selected.facts?.problems ?? [] as p}<p class="changed small">{p}</p>{/each}

        <h4>Eigene Angaben</h4>
        <label class="field">Anzeigename <input bind:value={ownName} placeholder={selected.entry.location.kind === 'path' ? 'aus dem Pfad' : 'Bezeichner'} /></label>
        <label class="field">Schlagworte <input bind:value={ownTags} placeholder="durch Komma getrennt" /></label>
        <label class="field">Notiz <textarea rows="2" bind:value={ownNote}></textarea></label>
        <button onclick={saveOwn}>Eigene Angaben speichern</button>

        <h4>Verwenden</h4>
        <div class="row">
          <select bind:value={engineForNew} aria-label="Engine für Template und Schätzung">
            {#each store.engines as e}
              <option value={e.id}>{e.name}{usableFor(selected, e.id) ? '' : ' (nicht verwendbar)'}</option>
            {/each}
          </select>
          <button class="primary" onclick={startEntry} disabled={store.state.state === 'stopping'}>Starten</button>
          <button onclick={newPreset} disabled={!engineForNew}>Template anlegen</button>
          <button onclick={estimateFor} disabled={!engineForNew}>Speicher schätzen</button>
        </div>
        {#if estimate}
          <div class="estimate" data-testid="catalog-estimate">
            {#if estimate.estimate}
              {@const e = estimate.estimate}
              <p class="small">Gewichte {formatBytes(e.weights_bytes)} · KV-Cache {formatBytes(e.kv_cache_bytes)}{e.max_model_len ? ` für ${e.max_model_len.toLocaleString('de-DE')} Tokens` : ''} · Grundbedarf {formatBytes(e.overhead_bytes)} (Annahme)</p>
              <p class="small"><strong>Zusammen {formatBytes(e.total_bytes)}</strong>{e.budget_bytes != null ? ` von ${formatBytes(e.budget_bytes)}` : ''}{e.rating ? ` – ${ratingText[e.rating]}` : ''}</p>
            {:else}
              <p class="muted small">Keine Schätzung möglich: {estimate.reason}</p>
            {/if}
          </div>
        {/if}
        {#if startChoice?.kind === 'choose'}
          <div class="changed" data-testid="choose-standard">
            {#if presetsOf.length}
              <p class="small">Für dieses Modell ist kein Template als bevorzugt markiert. Welches soll es sein?</p>
              {#each startChoice.presets as p (p.id)}
                <button onclick={() => markAndStart(p)}>„{p.name}“ als bevorzugt markieren und starten</button>
              {/each}
            {:else}
              <p class="small">Für dieses Modell gibt es mehrere Standard-Templates. Welches soll starten?</p>
              {#each startChoice.presets as p (p.id)}
                <button onclick={() => startPreset(p)}>„{p.name}“ starten</button>
              {/each}
            {/if}
          </div>
        {:else if startChoice?.kind === 'create'}
          <p class="changed small" data-testid="choose-standard">Für dieses Modell gibt es noch kein Template. Erst eines anlegen und starten.</p>
        {/if}
        <p class="small">Templates: {selected.preset_count}</p>
        <ul class="presets">
          {#each presetsOf as p (p.id)}<li><button onclick={() => openPreset(p.id)}>{p.name}</button>{#if p.default_for_model}<span class="muted small standard">bevorzugt</span>{/if}</li>{/each}
        </ul>
        {#if standardsOf.length}
          <p class="small">Standard-Templates: {standardsOf.length}</p>
          <ul class="presets" data-testid="standards-of-model">
            {#each standardsOf as p (p.id)}<li><button onclick={() => openPreset(p.id)}>{p.name}</button></li>{/each}
          </ul>
        {/if}

        <div class="row actions">
          {#if selected.entry.origin.kind === 'source'}<button onclick={hide}>Ausblenden</button>{/if}
          <span class="grow"></span>
          <button class="danger" onclick={askRemove}>Aus dem Katalog entfernen</button>
        </div>
      {:else}
        <p class="muted">Einen Eintrag wählen, um Einzelheiten zu sehen.</p>
      {/if}
    </aside>
  </div>

  <details class="card sources">
    <summary><strong>Durchsuchte Ordner</strong> <span class="muted">({catalog?.sources.length ?? 0})</span></summary>
    {#each catalog?.sources ?? [] as s (s.source.id)}
      <div class="row source">
        <label class="row"><input type="checkbox" checked={s.source.enabled} onchange={(e) => enableSource(s.source.id, (e.currentTarget as HTMLInputElement).checked)} /> {s.title}</label>
        <span class="muted small">
          {s.source.kind === 'folder' ? `Ordner, Suchtiefe ${s.source.max_depth ?? 4}` : s.source.kind === 'hf_cache' ? 'eingebaut' : s.source.engine === 'downloads' ? 'Modellordner, änderbar in den Einstellungen' : 'von einer Engine'} · {s.found} Modelle
        </span>
        <span class="grow"></span>
        {#if s.source.kind === 'folder'}<button onclick={() => removeSource(s.source.id, s.title)}>Entfernen</button>{/if}
      </div>
    {/each}
    <label class="row small">Suchtiefe für neue Ordner <input type="number" min="1" max="12" bind:value={sourceDepth} style="width: 60px" /></label>
    {#if catalog?.hidden.length}
      <div class="hidden-entries" data-testid="hidden-entries">
        <h3 class="small">Ausgeblendet ({catalog.hidden.length})</h3>
        {#each catalog.hidden as h (h.id)}
          <div class="row source">
            <span class="mono small">{h.location}</span>
            <span class="grow"></span>
            <button onclick={() => unhide(h.id)}>Einblenden</button>
          </div>
        {/each}
      </div>
    {/if}
  </details>
</section>

{#if picker === 'add'}
  <PathPicker title="Modell hinzufügen: Ordner oder Datei wählen" files onpick={probePath} onclose={() => (picker = null)} />
{:else if picker === 'source'}
  <PathPicker title="Ordner wählen, der zusätzlich durchsucht wird" onpick={addSource} onclose={() => (picker = null)} />
{:else if picker === 'folder'}
  <PathPicker title="Modellordner für alle Engines wählen" onpick={setModelFolder} onclose={() => (picker = null)} />
{:else if picker === 'reassign' && selected}
  <PathPicker title="Neuen Ort für „{selected.name}“ wählen" files onpick={checkReassign} onclose={() => (picker = null)} />
{/if}

{#if probe}
  <div class="scrim">
    <div class="dialog float" role="dialog" aria-modal="true" aria-label="Erkannt">
      <h2>Erkannt: {probe.name}</h2>
      <p class="mono small">{locationText(probe.location)}</p>
      {#if probe.state !== 'present'}
        <p class="error-text">{probe.state === 'missing' ? 'Der Pfad existiert nicht.' : 'Der Ort ist nicht lesbar.'} Es wird nichts aufgenommen.</p>
      {:else}
        <dl class="facts">
          <dt>Format</dt><dd>{probe.facts.formats.length ? probe.facts.formats.map(ft).join(', ') : 'unbekannt – lässt sich trotzdem aufnehmen'}</dd>
          <dt>Speicherplatz</dt><dd class="mono">{probe.facts.size_bytes != null ? formatBytes(probe.facts.size_bytes) : unknown}</dd>
          <dt>Kontextlänge</dt><dd class="mono">{probe.facts.max_context != null ? probe.facts.max_context.toLocaleString('de-DE') : unknown}</dd>
          <dt>Verwendbar mit</dt><dd>{probe.engines.filter((e) => e.usable).map((e) => e.name).join(', ') || 'keiner eingerichteten Engine'}</dd>
        </dl>
        {#if probe.existing}<p class="changed">Dieser Ort ist schon im Katalog; es entsteht kein zweiter Eintrag.</p>{/if}
        <p class="muted small">Aufgenommen wird nur ein Verweis; am Ort wird nichts angelegt oder verändert.</p>
      {/if}
      <div class="actions">
        <button onclick={() => (probe = null)}>Abbrechen</button>
        <button class="primary" onclick={add} disabled={busy || probe.state !== 'present'}>{probe.existing ? 'Vorhandenen zeigen' : 'Aufnehmen'}</button>
      </div>
    </div>
  </div>
{/if}

{#if reassign}
  <div class="scrim">
    <div class="dialog float" role="dialog" aria-modal="true" aria-label="Pfad neu zuweisen">
      <h2>Pfad neu zuweisen</h2>
      <p class="mono small">{reassignPath}</p>
      {#if reassign.differences.length}
        <p class="changed">Abweichungen zum bisherigen Eintrag:</p>
        <ul>{#each reassign.differences as d}<li>{d}</li>{/each}</ul>
      {:else}
        <p>Am neuen Ort liegt ein Modell im gleichen Format.</p>
      {/if}
      <p class="muted small">Name, eigene Angaben und alle zugeordneten Templates bleiben; sie starten danach mit dem neuen Pfad.</p>
      <div class="actions">
        <button onclick={() => (reassign = null)}>Abbrechen</button>
        <button class="primary" onclick={applyReassign}>Übernehmen</button>
      </div>
    </div>
  </div>
{/if}

{#if removal}
  <div class="scrim">
    <div class="dialog float" role="alertdialog" aria-modal="true" aria-label="Aus dem Katalog entfernen">
      <h2>Aus dem Katalog entfernen</h2>
      <p>Entfernt wird nur der Verweis im Katalog. <strong>Die Modelldateien bleiben unverändert auf dem Datenträger.</strong></p>
      {#if removal.presets.length}
        <p class="changed">Zugeordnete Templates bleiben mit ihrer Modellangabe erhalten: {removal.presets.join(', ')}</p>
      {/if}
      <div class="actions">
        <button onclick={() => (removal = null)}>Abbrechen</button>
        <button class="danger" onclick={confirmRemove}>Verweis entfernen</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .empty {
    display: grid;
    gap: 10px;
    padding: 8px 4px;
  }
  .empty p {
    margin: 0;
  }
  .models {
    display: grid;
    gap: 16px;
    grid-template-rows: auto auto auto minmax(0, 1fr) auto;
    height: 100%;
    min-height: 0;
  }
  .head,
  .filters {
    flex-wrap: wrap;
    gap: 10px;
  }
  /* Die allgemeine Regel für Eingabefelder (app.css, min-width: 0) wiegt schwerer als ein
     einfacher Selektor; die Grundbreite hält das Suchfeld trotzdem lesbar breit, und die
     Auswahllisten brechen in die nächste Zeile um. */
  .filters input.grow {
    flex: 1 1 240px;
    min-width: 200px;
  }
  .toggle {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
    white-space: nowrap;
    cursor: pointer;
    user-select: none;
  }
  .filters select {
    max-width: 220px;
  }
  .split {
    display: grid;
    grid-template-columns: minmax(0, 1.4fr) minmax(280px, 1fr);
    gap: var(--gap);
    min-height: 0;
  }
  /* schmales Fenster: Einzelheiten unter der Liste */
  @media (max-width: 1100px) {
    .models {
      grid-template-rows: auto auto auto auto auto;
      overflow: auto;
    }
    .split {
      grid-template-columns: minmax(0, 1fr);
    }
    .list {
      max-height: 45vh;
    }
    .item {
      grid-template-columns: minmax(100px, 2fr) 1fr 0.8fr 0.9fr 0.9fr;
    }
    .item > :nth-child(5),
    .item > :nth-child(6) {
      display: none;
    }
  }
  .list {
    overflow: auto;
    display: grid;
    gap: 8px;
    align-content: start;
  }
  /* wählbare Zeile: ein Bedienelement; die gewählte ist eingedrückt (Spec §2, §6.3) */
  .item {
    display: grid;
    grid-template-columns: minmax(120px, 2fr) 1.2fr 0.8fr 0.9fr 1.2fr 0.7fr 0.9fr;
    gap: 8px;
    align-items: center;
    text-align: left;
    font-weight: 400;
    padding: 8px 14px;
  }
  .name {
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .run {
    color: var(--green-text);
    margin-right: 6px;
  }
  .state {
    font-size: 12px;
    font-weight: 600;
  }
  .state.present {
    color: var(--green-text);
  }
  .state.missing,
  .state.unreadable {
    color: var(--red-text);
  }
  .detail {
    overflow: auto;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 8px;
    align-content: start;
  }
  .detail h3,
  .detail h4 {
    margin: 10px 0 2px;
  }
  .detail h3 {
    font: 800 17px var(--font-head);
    color: var(--text);
  }
  .detail h4 {
    font-size: 13px;
    color: var(--muted);
  }
  .path,
  .detail .row {
    flex-wrap: wrap;
  }
  .path span {
    flex: 1 1 200px;
    word-break: break-all;
  }
  .facts {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 0 12px;
    margin: 0;
  }
  .facts dt,
  .facts dd {
    margin: 0;
    padding: 6px 0;
    border-top: 1px solid var(--line);
  }
  .facts dt {
    color: var(--muted);
  }
  .field {
    display: grid;
    gap: 4px;
    font-size: 12px;
    color: var(--muted);
  }
  .standard {
    margin-left: 6px;
  }
  .presets {
    margin: 0;
    padding-left: 18px;
    display: grid;
    gap: 6px;
  }
  .small {
    font-size: 12px;
  }
  .sources summary {
    cursor: pointer;
  }
  .source {
    flex-wrap: wrap;
    padding: 8px 0;
    border-top: 1px solid var(--line);
  }
  .skipped ul {
    margin: 4px 0;
  }
  .hidden-entries h3 {
    margin: 12px 0 4px;
    font-weight: 600;
  }
  .scrim {
    z-index: 90;
  }
  .dialog {
    width: min(620px, 100%);
  }
  .dialog p,
  .dialog ul {
    margin: 0;
  }
</style>
