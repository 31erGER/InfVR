<script lang="ts">
  // Ansicht „Empfehlungen“ (UI-007, Spec v1.11 §3.2): die Empfehlungsliste als Karten je
  // Gruppe mit Zustand (AK1); Laden mit Rückfrage, Fortschritt und Abbruch (AK2); die Quelle
  // in einem neuen Tab ohne Bezug zur Seite (AK3); ungeprüfte Angaben erkennbar (AK4); nach
  // dem Laden ein Preset aus der Vorlage (AK5).
  import { isActive, jobOf } from '../lib/downloads';
  import { formatBytes } from '../lib/format';
  import { store } from '../lib/store.svelte';
  import { transport } from '../lib/transport';
  import type {
    DiscoveredModel,
    DiscoverResult,
    DownloadConfirm as Ask,
    DownloadJob,
    Entry,
    EntryView,
    Recommendations,
    TemplateInfo,
    TemplateList,
    TemplatePresetResult,
  } from '../lib/types';
  import DownloadConfirm from './DownloadConfirm.svelte';
  import DownloadProgress from './DownloadProgress.svelte';
  import TextFileEditor from './TextFileEditor.svelte';

  let list = $state<Recommendations | null>(null);
  let templates = $state<TemplateInfo[]>([]);
  let asking = $state<Ask | null>(null);
  let created = $state<TemplatePresetResult | null>(null);
  let chosen = $state<Record<string, string>>({});
  // AK7: Hinweise nach dem Entfernen je Eintrag; Rückfrage vor dem Löschen
  let notices = $state<Record<string, string>>({});
  let deleting = $state<{ entry: Entry; path: string; size: string } | null>(null);
  // AK8: Text der Liste, solange der Editor offen ist
  let listText = $state<string | null>(null);
  let installedOnly = $state(false);
  let installedKinds = $derived(new Set(store.engines.map((e) => e.kind)));
  // DL-011: Fern-Aktualisierung und Zusammenführen
  let syncing = $state(false);
  let merging = $state(false);
  let syncNotice = $state<string | null>(null);
  // DL-012: Live-Entdeckung von Radiance-Modellen auf Hugging Face
  let discoverOpen = $state(false);
  let discoverQuery = $state('');
  let discoverSort = $state<'lastModified' | 'likes' | 'downloads'>('lastModified');
  let discovering = $state(false);
  let discovered = $state<DiscoverResult | null>(null);
  let importing = $state<string | null>(null);

  async function load() {
    const [r, t] = await Promise.all([
      store.attempt(() => transport.invoke<Recommendations>('recommendations.list')),
      store.attempt(() => transport.invoke<TemplateList>('templates.list')),
    ]);
    if (r) list = r;
    if (t) templates = t.templates;
  }
  void load();

  // Nach dem Ende eines Auftrags gilt ein neuer Zustand der Einträge.
  let finished = $derived(
    store.downloads
      .filter((j) => j.state === 'done' || j.state === 'failed' || j.state === 'cancelled')
      .map((j) => `${j.id}:${j.state}`)
      .join(','),
  );
  let lastFinished: string | null = null;
  $effect(() => {
    const now = finished;
    if (lastFinished !== null && now !== lastFinished) void load();
    lastFinished = now;
  });

  // Gruppen in der Reihenfolge der Liste
  let groups = $derived.by(() => {
    const out: Array<{ name: string; entries: EntryView[] }> = [];
    for (const v of list?.entries ?? []) {
      if (installedOnly && !installedKinds.has(v.entry.engine)) continue;
      const g = out.find((x) => x.name === v.entry.group);
      if (g) g.entries.push(v);
      else out.push({ name: v.entry.group, entries: [v] });
    }
    return out;
  });

  function stateText(v: EntryView): string {
    switch (v.state.kind) {
      case 'not_installed':
        return 'nicht geladen';
      case 'downloading':
        return 'wird geladen';
      case 'partial':
        return 'teilweise geladen, fortsetzbar';
      case 'installed':
        return 'geladen';
      case 'error':
        return `Fehler: ${v.state.reason}`;
      case 'manual':
        return 'nur über die Quelle';
    }
  }

  // AK4: belegt ist, was `checked` nennt; die Karte zählt den Rest einmal auf. Die Einstufung
  // ist eine Empfehlung und keine Angabe der Quelle.
  function unchecked(e: Entry): string[] {
    const shown: Array<[string, string, boolean]> = [
      ['engine', 'Engine', true],
      ['vram_mib', 'GPU-Speicher', e.vram_mib != null],
      ['disk_bytes', 'Größe', e.disk_bytes != null],
      ['why', 'Beschreibung', !!e.why],
    ];
    return shown.filter(([field, , there]) => there && !e.checked.includes(field)).map(([, label]) => label);
  }

  // AK3: nur Adressen über HTTP(S); die Liste ist vom Benutzer bearbeitbar
  const safeUrl = (url: string) => /^https?:\/\//i.test(url);

  async function ask(e: Entry) {
    created = null;
    const r = await store.attempt(() => transport.invoke<{ confirm: Ask }>('downloads.start', { entry: e.id }));
    if (r?.confirm) asking = r.confirm;
  }

  async function start() {
    if (!asking) return;
    const entry = asking.entry;
    asking = null;
    const job = await store.attempt(() => transport.invoke<DownloadJob>('downloads.start', { entry, confirm: true }));
    if (job && 'id' in job) {
      store.trackDownload(job);
      void load();
    }
  }

  // --- Entfernen und Löschen (AK7, DL-006/AK3, DL-007/AK4) ----------------------------
  type Freed = { freed: string; message?: string };
  async function removePartial(e: Entry) {
    const r = await store.attempt(() => transport.invoke<Freed>('downloads.remove_partial', { entry: e.id }));
    if (r) {
      notices = { ...notices, [e.id]: `${r.message ? `${r.message}; ` : ''}${r.freed} frei geworden` };
      await load();
    }
  }
  async function askDelete(e: Entry) {
    const r = await store.attempt(() => transport.invoke<{ confirm: { path: string; size: string } }>('downloads.delete', { entry: e.id }));
    if (r?.confirm) deleting = { entry: e, ...r.confirm };
  }
  async function confirmDelete() {
    if (!deleting) return;
    const e = deleting.entry;
    deleting = null;
    const r = await store.attempt(() => transport.invoke<Freed>('downloads.delete', { entry: e.id, confirm: true }));
    if (r) {
      notices = { ...notices, [e.id]: `Gelöscht; ${r.freed} frei geworden` };
      await load();
    }
  }
  const deletable = (v: EntryView) =>
    v.owned === true && v.state.kind === 'installed' && (v.entry.action === 'hf_download' || v.entry.action === 'git_clone');

  // --- Liste bearbeiten (AK8, DL-009) ---------------------------------------------------
  async function toggleListEditor() {
    if (listText !== null) {
      listText = null;
      return;
    }
    const r = await store.attempt(() => transport.invoke<{ text: string }>('recommendations.get'));
    if (r) listText = r.text;
  }
  async function saveList(text: string) {
    list = await transport.invoke<Recommendations>('recommendations.save', { text });
    listText = text;
  }
  async function resetList() {
    list = await transport.invoke<Recommendations>('recommendations.reset');
    const r = await transport.invoke<{ text: string }>('recommendations.get');
    listText = r.text;
  }

  // --- Fern-Aktualisierung und Hugging-Face-Entdeckung (DL-011, DL-012) -----------------
  function originLabel(origin: string): string {
    if (origin === 'own') return 'eigene Fassung';
    if (origin === 'remote') return 'aktualisiert';
    return 'mitgelieferte Liste';
  }
  function formatDate(isoOrSecs: string | number | null | undefined): string {
    if (isoOrSecs == null) return '';
    const d = typeof isoOrSecs === 'number' ? new Date(isoOrSecs * 1000) : new Date(isoOrSecs);
    return Number.isNaN(d.getTime()) ? '' : d.toLocaleDateString('de-DE');
  }
  async function syncList() {
    syncing = true;
    syncNotice = null;
    const r = await store.attempt(() => transport.invoke<Recommendations>('recommendations.sync'));
    syncing = false;
    if (r) {
      list = r;
      syncNotice = r.curated_updates
        ? `Stand ${r.remote_version ?? r.version} geladen – ${r.curated_updates} neue kuratierte Einträge können übernommen werden.`
        : `Marketplace aktualisiert (Stand ${r.version}).`;
    }
  }
  async function mergeCurated() {
    merging = true;
    syncNotice = null;
    const r = await store.attempt(() => transport.invoke<{ added: number; recommendations: Recommendations }>('recommendations.merge_curated'));
    merging = false;
    if (r) {
      list = r.recommendations;
      syncNotice = r.added === 1 ? '1 neuer kuratierter Eintrag übernommen.' : `${r.added} neue kuratierte Einträge übernommen.`;
      if (listText !== null) {
        const g = await store.attempt(() => transport.invoke<{ text: string }>('recommendations.get'));
        if (g) listText = g.text;
      }
    }
  }
  async function runDiscover(e?: Event) {
    e?.preventDefault();
    discovering = true;
    const r = await store.attempt(() =>
      transport.invoke<DiscoverResult>('recommendations.discover', {
        query: discoverQuery.trim(),
        sort: discoverSort,
        limit: 24,
      }),
    );
    discovering = false;
    if (r) discovered = r;
  }
  async function importFromHf(m: DiscoveredModel) {
    const key = `${m.repo}/${m.file}`;
    importing = key;
    syncNotice = null;
    const r = await store.attempt(() =>
      transport.invoke<{ entry: Entry; recommendations: Recommendations }>('recommendations.import_hf', {
        repo: m.repo,
        file: m.file,
        extra_files: m.extra_files ?? [],
      }),
    );
    importing = null;
    if (r) {
      list = r.recommendations;
      if (discovered) {
        discovered = {
          ...discovered,
          items: discovered.items.map((x) => (x.repo === m.repo && x.file === m.file ? { ...x, in_marketplace: true } : x)),
        };
      }
      syncNotice = `„${r.entry.title}“ in den Marketplace übernommen.`;
    }
  }

  function cancel(j: DownloadJob) {
    void store.attempt(() => transport.invoke('downloads.cancel', { id: j.id }));
  }

  // AK5: Vorlagen zum Eintrag und passende Installationen
  const templatesOf = (id: string) => templates.filter((t) => t.template.entry === id);
  const installsOf = (t: TemplateInfo) => store.engines.filter((i) => i.kind === t.template.engine);

  async function fromTemplate(t: TemplateInfo, entry: string) {
    const installs = installsOf(t);
    const installation = chosen[t.template.id] ?? installs[0]?.id;
    if (!installation) return;
    const r = await store.attempt(() =>
      transport.invoke<TemplatePresetResult>('templates.preset', { template: t.template.id, installation, entry }),
    );
    if (r) {
      created = r;
      await store.attempt(() => store.refreshPresets());
    }
  }

  function openCreated() {
    if (!created) return;
    store.selectedPresetId = created.preset.id;
    store.navigate = { tab: 'templates' };
  }
</script>

<section class="recommendations" data-testid="recommendations">
  <div class="row head">
    <h2>Marketplace</h2>
    {#if store.engines.length}
      <label class="toggle" data-testid="market-installed-only">
        <input type="checkbox" bind:checked={installedOnly} />
        <span>nur mit installierter Engine</span>
      </label>
    {/if}
    <span class="grow"></span>
    {#if list}
      <span class="muted small">
        {originLabel(list.origin)} · Stand {list.version}{#if list.synced_at} · geprüft {formatDate(list.synced_at)}{/if}
      </span>
      <button data-testid="market-sync" onclick={syncList} disabled={syncing}>{syncing ? 'aktualisiert …' : 'Liste aktualisieren'}</button>
      <button data-testid="market-discover-toggle" aria-expanded={discoverOpen} onclick={() => (discoverOpen = !discoverOpen)}>
        {discoverOpen ? 'Entdecken schließen' : 'Auf Hugging Face entdecken'}
      </button>
      <button onclick={toggleListEditor}>{listText === null ? 'Liste bearbeiten' : 'Bearbeiten schließen'}</button>
    {/if}
  </div>
  {#if syncNotice}<p class="small ok-text" role="status" data-testid="market-sync-notice">{syncNotice}</p>{/if}
  {#if list?.curated_updates}
    <div class="card merge-bar" data-testid="market-merge">
      <p class="small">
        {list.curated_updates === 1 ? '1 neuer kuratierter Eintrag ist verfügbar.' : `${list.curated_updates} neue kuratierte Einträge sind verfügbar.`}
        Eigene Einträge bleiben unverändert erhalten.
      </p>
      <button class="primary" onclick={mergeCurated} disabled={merging}>{merging ? 'übernimmt …' : 'In eigene Liste übernehmen'}</button>
    </div>
  {/if}
  {#if discoverOpen}
    <section class="card discover" aria-label="Radiance-Modelle auf Hugging Face entdecken" data-testid="hf-discover">
      <div class="row">
        <h3>Radiance-Modelle auf Hugging Face entdecken</h3>
        <span class="grow"></span>
        <span class="muted small">Fragt erst auf Klick ab</span>
      </div>
      <p class="muted small">Zeigt Community-Repositories mit <span class="mono">.rad</span>-Dateien (inkl. erkannter <span class="mono">.jinja</span>-Chat-Templates). Übernommene Einträge landen geprüft in deiner Liste.</p>
      <form class="row discover-form" onsubmit={runDiscover}>
        <input type="search" bind:value={discoverQuery} placeholder="Modell oder Herausgeber, z. B. muse, qwen, deepseek" aria-label="Hugging Face durchsuchen" />
        <select bind:value={discoverSort} aria-label="Sortierung">
          <option value="lastModified">Neueste zuerst</option>
          <option value="likes">Beliebteste</option>
          <option value="downloads">Meiste Downloads</option>
        </select>
        <button type="submit" class="primary" disabled={discovering}>{discovering ? 'ruft ab …' : 'Abrufen'}</button>
      </form>
      {#if discovered}
        {#if discovered.items.length}
          <div class="discover-list">
            {#each discovered.items as m (`${m.repo}/${m.file}`)}
              {@const key = `${m.repo}/${m.file}`}
              <div class="discover-item" data-testid="hf-item-{m.file}">
                <div class="discover-meta">
                  <div class="row">
                    <strong>{m.title}</strong>
                    {#if m.extra_files?.length}<span class="badge mono">+{m.extra_files.join(', ')}</span>{/if}
                    {#if m.gated}<span class="badge changed">Zugangstoken nötig</span>{/if}
                  </div>
                  <p class="mono small muted">{m.repo} · {m.file}</p>
                  <p class="small muted">
                    {m.likes} Likes{#if m.downloads} · {m.downloads.toLocaleString('de-DE')} Downloads{/if}{#if m.last_modified} · {formatDate(m.last_modified)}{/if}
                  </p>
                </div>
                <div class="row actions">
                  {#if safeUrl(m.source_url)}
                    <a class="button" href={m.source_url} target="_blank" rel="noopener noreferrer">Quelle öffnen</a>
                  {/if}
                  {#if m.in_marketplace}
                    <span class="badge">Im Marketplace</span>
                  {:else}
                    <button class="primary" onclick={() => importFromHf(m)} disabled={importing === key}>
                      {importing === key ? 'übernimmt …' : 'In Marketplace übernehmen'}
                    </button>
                  {/if}
                </div>
              </div>
            {/each}
          </div>
        {:else}
          <p class="muted small">Keine Radiance-Repositories mit .rad-Dateien für diese Suche gefunden.</p>
        {/if}
      {/if}
    </section>
  {/if}
  {#if listText !== null && list}
    <div class="card list-editor" data-testid="list-editor">
      <p class="muted small">
        Eine eigene Fassung geht der mitgelieferten vor; gespeichert wird nur, was die Prüfung besteht. Form der Datei: mitgelieferte Liste als Beispiel.
      </p>
      <TextFileEditor
        label="Empfehlungsliste (TOML)"
        text={listText}
        onsave={saveList}
        onreset={list.origin === 'own' ? resetList : undefined}
        onclose={() => (listText = null)}
      />
    </div>
  {/if}
  <p class="muted small">Geladen wird nur auf Klick. Was „ungeprüft“ ist, steht so nicht beim Herausgeber des Modells.</p>
  {#each list?.notes ?? [] as n}<p class="warn-text small">{n}</p>{/each}
  {#if created}
    <div class="card created" data-testid="template-result">
      <p>Template „{created.preset.name}“ angelegt{created.decided_by ? ` (${created.decided_by})` : ''}.</p>
      {#if created.unset.length}<p class="small warn-text">Ohne Wert, bitte im Editor setzen: <span class="mono">{created.unset.join(', ')}</span></p>{/if}
      {#each created.notes as n}<p class="small muted">{n}</p>{/each}
      <div class="row"><button class="primary" onclick={openCreated}>Im Editor öffnen</button></div>
    </div>
  {/if}
  {#each groups as g (g.name)}
    <h3 class="group">{g.name}</h3>
    <div class="cards">
      {#each g.entries as v (v.entry.id)}
        {@const e = v.entry}
        {@const j = jobOf(store.downloads, e.id)}
        <article class="card entry" data-testid="entry-{e.id}" aria-label={e.title}>
          <div class="row title">
            <h4>{e.title}</h4>
            <span class="grow"></span>
            <span class="badge state" data-testid="entry-state">{j && isActive(j) ? (j.state === 'queued' ? 'wartet' : 'wird geladen') : stateText(v)}</span>
          </div>
          <dl class="facts small">
            <dt>Engine</dt>
            <dd>{e.engine}</dd>
            {#if e.tier}
              <dt>Einstufung</dt>
              <dd>{e.tier}</dd>
            {/if}
            <dt>GPU-Speicher</dt>
            <dd>{e.vram_mib != null ? `ca. ${formatBytes(e.vram_mib * 1024 ** 2)}` : '–'}</dd>
            <dt>Größe</dt>
            <dd>{e.disk_bytes != null ? formatBytes(e.disk_bytes) : '–'}</dd>
            {#if e.extra_files?.length}
              <dt>Begleitdateien</dt>
              <dd class="mono">{e.extra_files.join(', ')}</dd>
            {/if}
          </dl>
          <p class="why small">{e.why}</p>
          {#if unchecked(e).length}<p class="unchecked" data-testid="entry-unchecked">ungeprüft: {unchecked(e).join(', ')}</p>{/if}
          {#if v.path}<p class="mono small muted path">{v.path}</p>{/if}
          {#if j && isActive(j)}
            <DownloadProgress job={j} title={e.title} />
          {:else if j && (j.state === 'failed' || j.state === 'cancelled') && j.message}
            <p class="small {j.state === 'failed' ? 'error-text' : 'muted'}">{j.message}</p>
          {/if}
          {#if notices[e.id]}<p class="small muted" data-testid="entry-notice">{notices[e.id]}</p>{/if}
          <span class="grow"></span>
          <div class="row actions">
            {#if safeUrl(e.source_url)}
              <a class="button" href={e.source_url} target="_blank" rel="noopener noreferrer">Quelle öffnen</a>
            {/if}
            <span class="grow"></span>
            {#if j && isActive(j)}
              <button class="danger" onclick={() => cancel(j)}>Abbrechen</button>
            {:else}
              {#if v.state.kind === 'partial' || v.state.kind === 'error'}
                <button onclick={() => removePartial(e)}>Teile entfernen</button>
              {/if}
              {#if deletable(v)}<button class="danger" onclick={() => askDelete(e)}>Löschen</button>{/if}
              {#if e.action !== 'manual_only' && v.state.kind !== 'installed'}
                <button class="primary" onclick={() => ask(e)}>{v.state.kind === 'partial' ? 'Fortsetzen' : 'Laden'}</button>
              {/if}
            {/if}
          </div>
          {#if v.state.kind === 'installed'}
            {#each templatesOf(e.id) as t (t.template.id)}
              {@const installs = installsOf(t)}
              <div class="template small" data-testid="entry-template">
                <span>Template „{t.template.title}“</span>
                {#if installs.length > 1}
                  <select aria-label="Installation für {t.template.title}" onchange={(ev) => (chosen = { ...chosen, [t.template.id]: (ev.currentTarget as HTMLSelectElement).value })}>
                    {#each installs as i (i.id)}<option value={i.id}>{i.name}</option>{/each}
                  </select>
                {/if}
                {#if installs.length}
                  <button onclick={() => fromTemplate(t, e.id)}>Template übernehmen</button>
                {:else}
                  <span class="muted">{t.template.engine} ist noch nicht eingerichtet</span>
                {/if}
              </div>
            {/each}
          {/if}
        </article>
      {/each}
    </div>
  {:else}
    {#if list && installedOnly && list.entries.length}
      <div class="empty" data-testid="market-empty-filter">
        <p class="muted">Kein Eintrag passt zu den eingerichteten Engines.</p>
        <button onclick={() => (installedOnly = false)}>Alle anzeigen</button>
      </div>
    {:else if list}<p class="muted">Die Empfehlungsliste ist leer.</p>{/if}
  {/each}
</section>

{#if asking}<DownloadConfirm ask={asking} onconfirm={start} onclose={() => (asking = null)} />{/if}

{#if deleting}
  <div class="scrim">
    <div class="dialog float" role="dialog" aria-modal="true" aria-labelledby="dl-delete-title" data-testid="delete-confirm">
      <h2 id="dl-delete-title">Löschen: {deleting.entry.title}</h2>
      <dl class="facts">
        <dt>Pfad</dt><dd class="mono">{deleting.path}</dd>
        <dt>Größe</dt><dd>{deleting.size}</dd>
      </dl>
      <p class="small">Die Dateien werden von der Platte gelöscht und lassen sich nicht wiederherstellen; Templates, die das Modell nennen, bleiben bestehen.</p>
      <div class="row actions">
        <span class="grow"></span>
        <button onclick={() => (deleting = null)}>Abbrechen</button>
        <button class="danger" onclick={confirmDelete}>Endgültig löschen</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .recommendations {
    display: flex;
    flex-direction: column;
    gap: 12px;
    height: 100%;
    overflow: auto;
    padding-bottom: var(--gap);
  }
  .group {
    margin: 12px 0 0;
  }
  .toggle {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
    font-weight: 600;
    white-space: nowrap;
    cursor: pointer;
    user-select: none;
  }
  .empty {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 10px;
  }
  .cards {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 320px), 1fr));
    gap: var(--gap);
  }
  .entry {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 18px;
    min-width: 0;
  }
  .title h4 {
    margin: 0;
    font-size: 15px;
    overflow-wrap: anywhere;
  }
  .facts {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    gap: 4px 12px;
    margin: 0;
  }
  .facts dt {
    color: var(--muted);
  }
  .facts dd {
    margin: 0;
    overflow-wrap: anywhere;
  }
  .why {
    margin: 0;
  }
  .path {
    margin: 0;
    overflow-wrap: anywhere;
  }
  .unchecked {
    margin: 0;
    font-size: 12px;
    color: var(--muted);
  }
  .actions {
    gap: 8px;
  }
  .template {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  .created {
    padding: 16px 18px;
  }
  .merge-bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 10px 16px;
    padding: 14px 18px;
  }
  .discover {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 18px;
  }
  .discover h3 {
    margin: 0;
  }
  .discover-form {
    flex-wrap: wrap;
    gap: 8px;
  }
  .discover-form input[type='search'] {
    flex: 1 1 240px;
    min-width: 0;
  }
  .discover-list {
    display: grid;
    gap: 8px;
  }
  .discover-item {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px 16px;
    padding: 12px 14px;
    border-radius: var(--radius-field);
    background: var(--surface-2);
  }
  .discover-meta {
    display: grid;
    gap: 2px;
    min-width: 0;
  }
  .discover-meta p {
    margin: 0;
    overflow-wrap: anywhere;
  }
  .small {
    font-size: 12px;
  }
</style>
