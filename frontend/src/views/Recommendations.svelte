<script lang="ts">
  // Ansicht „Empfehlungen“ (UI-007, Spec v1.11 §3.2): die Empfehlungsliste als Karten je
  // Gruppe mit Zustand (AK1); Laden mit Rückfrage, Fortschritt und Abbruch (AK2); die Quelle
  // in einem neuen Tab ohne Bezug zur Seite (AK3); ungeprüfte Angaben erkennbar (AK4); nach
  // dem Laden ein Preset aus der Vorlage (AK5).
  import { formatBytes } from '../lib/format';
  import { store } from '../lib/store.svelte';
  import { transport } from '../lib/transport';
  import type {
    DownloadConfirm,
    DownloadJob,
    Entry,
    EntryView,
    Recommendations,
    TemplateInfo,
    TemplateList,
    TemplatePresetResult,
  } from '../lib/types';
  import TextFileEditor from './TextFileEditor.svelte';

  let list = $state<Recommendations | null>(null);
  let templates = $state<TemplateInfo[]>([]);
  let asking = $state<DownloadConfirm | null>(null);
  let created = $state<TemplatePresetResult | null>(null);
  let chosen = $state<Record<string, string>>({});
  // AK7: Hinweise nach dem Entfernen je Eintrag; Rückfrage vor dem Löschen
  let notices = $state<Record<string, string>>({});
  let deleting = $state<{ entry: Entry; path: string; size: string } | null>(null);
  // AK8: Text der Liste, solange der Editor offen ist
  let listText = $state<string | null>(null);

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
      const g = out.find((x) => x.name === v.entry.group);
      if (g) g.entries.push(v);
      else out.push({ name: v.entry.group, entries: [v] });
    }
    return out;
  });

  /** laufender oder wartender Auftrag eines Eintrags, sonst der zuletzt gemeldete */
  function jobOf(id: string): DownloadJob | null {
    const jobs = store.downloads.filter((j) => j.entry === id);
    return jobs.find((j) => j.state === 'running' || j.state === 'queued') ?? jobs[jobs.length - 1] ?? null;
  }
  function active(j: DownloadJob): boolean {
    return j.state === 'running' || j.state === 'queued';
  }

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

  // AK4: belegt ist, was `checked` nennt
  const unchecked = (e: Entry, field: string) => !e.checked.includes(field);

  // AK3: nur Adressen über HTTP(S); die Liste ist vom Benutzer bearbeitbar
  const safeUrl = (url: string) => /^https?:\/\//i.test(url);

  async function ask(e: Entry) {
    created = null;
    const r = await store.attempt(() => transport.invoke<{ confirm: DownloadConfirm }>('downloads.start', { entry: e.id }));
    if (r?.confirm) asking = r.confirm;
  }

  async function start() {
    if (!asking) return;
    const entry = asking.entry;
    asking = null;
    const job = await store.attempt(() => transport.invoke<DownloadJob>('downloads.start', { entry, confirm: true }));
    if (job && 'id' in job) {
      // Ereignisse sind maßgeblich: Kam der Fortschritt schon an, ist die Antwort älter.
      if (!store.downloads.some((j) => j.id === job.id)) store.downloads = [...store.downloads, job];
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

  function cancel(j: DownloadJob) {
    void store.attempt(() => transport.invoke('downloads.cancel', { id: j.id }));
  }

  function progress(j: DownloadJob): { value: number; max: number } | null {
    if (j.bytes_total) return { value: j.bytes_done ?? 0, max: j.bytes_total };
    if (j.layers_total) return { value: j.layers_done ?? 0, max: j.layers_total };
    return null;
  }

  function eta(s: number): string {
    if (s < 60) return `${Math.round(s)} s`;
    const m = Math.floor(s / 60);
    return m < 60 ? `${m} min ${Math.round(s % 60)} s` : `${Math.floor(m / 60)} h ${m % 60} min`;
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
    store.navigate = { tab: 'editor' };
  }
</script>

<section class="recommendations" data-testid="recommendations">
  <div class="row head">
    <h2>Empfehlungen</h2>
    <span class="grow"></span>
    {#if list}
      <span class="muted small">{list.origin === 'own' ? 'eigene Fassung' : 'mitgelieferte Liste'} · Stand {list.version}</span>
      <button onclick={toggleListEditor}>{listText === null ? 'Liste bearbeiten' : 'Bearbeiten schließen'}</button>
    {/if}
  </div>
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
  <p class="muted small">Geladen wird nur, was hier steht, und nur auf ausdrückliche Aktion. Angaben ohne Beleg an der Quelle sind als „ungeprüft“ markiert.</p>
  {#each list?.notes ?? [] as n}<p class="warn-text small">{n}</p>{/each}
  {#if created}
    <div class="card created" data-testid="template-result">
      <p>Preset „{created.preset.name}“ angelegt{created.decided_by ? ` (${created.decided_by})` : ''}.</p>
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
        {@const j = jobOf(e.id)}
        <article class="card entry" data-testid="entry-{e.id}" aria-label={e.title}>
          <div class="row title">
            <h4>{e.title}</h4>
            <span class="grow"></span>
            <span class="badge state" data-testid="entry-state">{j && active(j) ? (j.state === 'queued' ? 'wartet' : 'wird geladen') : stateText(v)}</span>
          </div>
          <dl class="facts small">
            <dt>Engine</dt>
            <dd>{e.engine}{#if unchecked(e, 'engine')} <span class="unchecked">ungeprüft</span>{/if}</dd>
            {#if e.tier}
              <dt>Einstufung</dt>
              <dd>{e.tier}{#if unchecked(e, 'tier')} <span class="unchecked">ungeprüft</span>{/if}</dd>
            {/if}
            <dt>GPU-Speicher</dt>
            <dd>{e.vram_mib != null ? `ca. ${formatBytes(e.vram_mib * 1024 ** 2)}` : '–'}{#if e.vram_mib != null && unchecked(e, 'vram_mib')} <span class="unchecked">ungeprüft</span>{/if}</dd>
            <dt>Größe</dt>
            <dd>{e.disk_bytes != null ? formatBytes(e.disk_bytes) : '–'}{#if e.disk_bytes != null && unchecked(e, 'disk_bytes')} <span class="unchecked">ungeprüft</span>{/if}</dd>
          </dl>
          <p class="why small">{e.why}{#if unchecked(e, 'why')} <span class="unchecked">ungeprüft</span>{/if}</p>
          {#if v.path}<p class="mono small muted path">{v.path}</p>{/if}
          {#if j && active(j)}
            {@const p = progress(j)}
            <div class="progress" data-testid="entry-progress">
              {#if p}<progress value={p.value} max={p.max} aria-label="Fortschritt {e.title}"></progress>{/if}
              <p class="small">
                {#if j.bytes_total}{formatBytes(j.bytes_done ?? 0)} von {formatBytes(j.bytes_total)}{:else if j.layers_total}{j.layers_done ?? 0} von {j.layers_total} Schichten{:else}{j.message || 'läuft'}{/if}
                {#if j.speed_bps != null} · {formatBytes(j.speed_bps)}/s{/if}
                {#if j.eta_s != null} · noch {eta(j.eta_s)}{/if}
              </p>
            </div>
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
            {#if j && active(j)}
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
                <span>Vorlage „{t.template.title}“</span>
                {#if installs.length > 1}
                  <select aria-label="Installation für {t.template.title}" onchange={(ev) => (chosen = { ...chosen, [t.template.id]: (ev.currentTarget as HTMLSelectElement).value })}>
                    {#each installs as i (i.id)}<option value={i.id}>{i.name}</option>{/each}
                  </select>
                {/if}
                {#if installs.length}
                  <button onclick={() => fromTemplate(t, e.id)}>Preset aus Vorlage anlegen</button>
                {:else}
                  <span class="muted">Keine Installation von {t.template.engine} registriert</span>
                {/if}
              </div>
            {/each}
          {/if}
        </article>
      {/each}
    </div>
  {:else}
    {#if list}<p class="muted">Die Empfehlungsliste ist leer.</p>{/if}
  {/each}
</section>

{#if asking}
  <div class="scrim">
    <div class="dialog float" role="dialog" aria-modal="true" aria-labelledby="dl-confirm-title" data-testid="download-confirm">
      <h2 id="dl-confirm-title">Laden: {asking.title}</h2>
      <dl class="facts">
        <dt>Quelle</dt><dd class="mono">{asking.source}</dd>
        <dt>Größe</dt><dd>{asking.size}</dd>
        <dt>Ziel</dt><dd class="mono">{asking.target}</dd>
        <dt>Freier Platz</dt><dd>{asking.free_bytes != null ? formatBytes(asking.free_bytes) : 'nicht ermittelbar'}</dd>
        <dt>Befehl</dt><dd class="mono output">{asking.command}</dd>
      </dl>
      <div class="row actions">
        <span class="grow"></span>
        <button onclick={() => (asking = null)}>Abbrechen</button>
        <button class="primary" onclick={start}>Laden</button>
      </div>
    </div>
  </div>
{/if}

{#if deleting}
  <div class="scrim">
    <div class="dialog float" role="dialog" aria-modal="true" aria-labelledby="dl-delete-title" data-testid="delete-confirm">
      <h2 id="dl-delete-title">Löschen: {deleting.entry.title}</h2>
      <dl class="facts">
        <dt>Pfad</dt><dd class="mono">{deleting.path}</dd>
        <dt>Größe</dt><dd>{deleting.size}</dd>
      </dl>
      <p class="small">Die Dateien werden von der Platte gelöscht und lassen sich nicht wiederherstellen; Presets, die das Modell nennen, bleiben bestehen.</p>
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
    margin-left: 6px;
    font-size: 11px;
    font-style: italic;
    color: var(--muted);
  }
  .progress progress {
    width: 100%;
  }
  .progress p {
    margin: 4px 0 0;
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
  .small {
    font-size: 12px;
  }
</style>
