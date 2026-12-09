<script lang="ts">
  // Engines (D3): beziehbare Engines mit Varianten und registrierte Installationen
  // (ENG-014/AK1), Bezug und Aktualisierung (ENG-014, ENG-008), Rezepte (ENG-017),
  // Registrieren über das Programm, Voraussetzungen mit Hinweisen (ENG-005, ENG-006, ENG-015).
  // Phase 6: Updates suchen und anzeigen (ENG-018 bis ENG-020), Vorversion (ENG-021),
  // bestimmte Version (ENG-022), Aktualisieren aus dem laufenden Betrieb (ENG-024).
  import { store } from '../lib/store.svelte';
  import { transport } from '../lib/transport';
  import type { EngineInstallation, PrereqResult, RecipeDoc, RegisterResponse, UpdateSource } from '../lib/types';
  import InstallDialog from './InstallDialog.svelte';
  import JobPanel from './JobPanel.svelte';
  import RecipeEditor from './RecipeEditor.svelte';
  import UpgradeResult from './UpgradeResult.svelte';

  let recipes = $state<RecipeDoc[]>([]);
  let installing = $state<{ kind: string; variant: string } | null>(null);
  let editing = $state<string | null>(null);
  const loadRecipes = () =>
    void transport.invoke<RecipeDoc[]>('recipes.list').then((r) => (recipes = r ?? []));
  loadRecipes();
  let jobRunning = $derived(store.job?.state.state === 'running');

  const managed = (e: EngineInstallation) => (e.origin.kind === 'managed' ? e.origin : null);
  const updateOf = (e: EngineInstallation) => store.updates.find((u) => u.installation_id === e.id) ?? null;

  // ENG-022: gewünschte Version je Installation; leer heißt die neueste
  let versions = $state<Record<string, string>>({});
  // ENG-024/AK1: Angebot, den laufenden Server zuerst zu beenden
  let stopOffer = $state<string | null>(null);

  async function upgrade(e: EngineInstallation, stopServer = false) {
    if (!stopServer && store.runningEngine() === e.id) {
      stopOffer = e.id;
      return;
    }
    stopOffer = null;
    const version = versions[e.id]?.trim();
    const params: Record<string, unknown> = { id: e.id };
    if (version) params.version = version;
    if (stopServer) params.stop_server = true;
    await store.attempt(() => transport.invoke('engines.upgrade', params));
  }

  async function rollback(e: EngineInstallation) {
    if ((await store.attempt(() => transport.invoke('engines.rollback', { id: e.id }))) !== undefined) {
      await store.refreshEngines();
      await store.refreshUpdates().catch(() => {});
      // ENG-021/AK3: der Abgleich des Schemas wie nach einer Aktualisierung
      store.lastUpgrade = e.id;
    }
  }

  async function removePrevious(e: EngineInstallation) {
    const prev = managed(e)?.previous;
    if (!prev || !confirm(`Vorversion ${prev.version} löschen? Das gibt ${size(prev.size_bytes)} frei; die aktuelle Version bleibt.`)) return;
    await store.attempt(() => transport.invoke('engines.previous.remove', { id: e.id }));
    await store.refreshEngines();
  }

  const size = (bytes: number) =>
    bytes >= 1e9
      ? `${(bytes / 1e9).toLocaleString('de-DE', { maximumFractionDigits: 1 })} GB`
      : `${Math.max(1, Math.round(bytes / 1e6)).toLocaleString('de-DE')} MB`;
  const when = (iso: string | null) => (iso ? new Date(iso).toLocaleString() : 'noch nie');

  // ENG-019/AK2: genau eine Frage, mit den Stellen, die abgefragt würden
  let sources = $state<UpdateSource[]>([]);
  let sourcesAsked = false; // einmal je Ansicht, auch wenn die Liste leer bleibt
  $effect(() => {
    if (store.updateSearch === 'unasked' && !sourcesAsked) {
      sourcesAsked = true;
      void transport
        .invoke<UpdateSource[]>('engines.updates.sources')
        .then((s) => (sources = s ?? []))
        .catch(() => {});
    }
  });
  let searching = $state(false);
  async function search() {
    searching = true;
    await store.checkUpdates();
    searching = false;
  }

  let program = $state('');
  let name = $state('');
  let busy = $state(false);
  let lastPrereqs = $state<PrereqResult[]>([]);
  let checks = $state<Record<string, PrereqResult[]>>({});
  // START-004: Der leere Zustand führt zu den beiden Wegen, eine Engine zu bekommen.
  let offers = $state<HTMLElement | null>(null);
  let programInput = $state<HTMLInputElement | null>(null);
  function toOffers() {
    offers?.scrollIntoView?.({ block: 'start' });
    offers?.querySelector<HTMLButtonElement>('.variant button:not(:disabled)')?.focus();
  }
  function toRegister() {
    programInput?.scrollIntoView?.({ block: 'center' });
    programInput?.focus();
  }

  async function register() {
    busy = true;
    const r = await store.attempt(() =>
      transport.invoke<RegisterResponse>('engines.register', {
        program: program.trim(),
        name: name.trim() || program.trim(),
      }),
    );
    busy = false;
    if (r) {
      lastPrereqs = r.prerequisites;
      program = '';
      name = '';
      await store.refreshEngines();
    }
  }

  async function rename(e: EngineInstallation, value: string) {
    await store.attempt(() => transport.invoke('engines.update', { installation: { ...$state.snapshot(e), name: value } }));
    await store.refreshEngines();
  }

  async function setEnv(e: EngineInstallation, text: string) {
    const env: Record<string, string> = {};
    for (const line of text.split('\n')) {
      const i = line.indexOf('=');
      if (i > 0) env[line.slice(0, i).trim()] = line.slice(i + 1);
    }
    await store.attempt(() => transport.invoke('engines.update', { installation: { ...$state.snapshot(e), default_env: env } }));
    await store.refreshEngines();
  }

  async function remove(e: EngineInstallation) {
    const text = managed(e)
      ? `„${e.name}" entfernen? Die über die App bezogene Installation wird vollständig gelöscht.`
      : `Registrierung „${e.name}" entfernen? Die Installation selbst bleibt unberührt.`;
    if (!confirm(text)) return;
    await store.attempt(() => transport.invoke('engines.remove', { id: e.id }));
    await store.refreshEngines();
  }

  async function check(kind: string) {
    const r = await store.attempt(() => transport.invoke<PrereqResult[]>('engines.prerequisites', { kind }));
    if (r) checks = { ...checks, [kind]: r };
  }

  const statusText: Record<PrereqResult['status'], string> = {
    present: 'vorhanden',
    missing: 'fehlt',
    outdated: 'veraltet',
    unverifiable: 'nicht prüfbar',
  };
</script>

{#snippet prereqs(list: PrereqResult[])}
  <table>
    <tbody>
      {#each list as p}
        <tr>
          <td>{p.title}</td>
          <td class="status {p.status}">{statusText[p.status]}</td>
          <td class="mono">{p.found ?? '–'}</td>
          <td class="mono muted">{p.required ?? ''}</td>
          <td>{#if p.hint}<code class="mono hint">{p.hint}</code> <button onclick={() => navigator.clipboard.writeText(p.hint ?? '')}>Kopieren</button>{/if}</td>
        </tr>
      {/each}
    </tbody>
  </table>
{/snippet}

<section class="engines">
  <JobPanel />

  {#if store.updateSearch === 'unasked'}
    <div class="card consent" data-testid="update-consent">
      <p>Darf InfVR beim Öffnen der Oberfläche selbsttätig nach Engine-Updates suchen? Höchstens einmal in 24 Stunden; installiert wird nie selbsttätig. Abgefragt würden:</p>
      <ul>
        {#each sources as src}<li>{src.source} <span class="muted small">({src.engine}, {src.variant}{src.installed ? ', installiert' : ''})</span></li>{/each}
      </ul>
      <div class="row">
        <span class="muted small grow">Ohne Antwort wird nicht gesucht. Die Entscheidung lässt sich in den Einstellungen ändern.</span>
        <button onclick={() => store.setUpdateSearch('denied')}>Nein</button>
        <button class="primary" onclick={() => store.setUpdateSearch('allowed')}>Ja, selbsttätig suchen</button>
      </div>
    </div>
  {/if}

  {#if store.lastUpgrade}
    {@const upgraded = store.engines.find((e) => e.id === store.lastUpgrade)}
    {#if upgraded}<UpgradeResult engine={upgraded} onclose={() => (store.lastUpgrade = null)} />{/if}
  {/if}

  {#if store.loaded && !store.engines.length}
    <div class="card empty" data-testid="empty-engines">
      <p>Noch keine Engine: Ohne Engine bleibt die App bedienbar, kann aber nichts starten.</p>
      <div class="row">
        <button class="primary" onclick={toOffers}>Engine beziehen</button>
        <button onclick={toRegister}>Vorhandene registrieren</button>
      </div>
    </div>
  {/if}

  <div class="card" bind:this={offers}>
    <h2>Engine beziehen</h2>
    <p class="muted">Installiert eine Engine in ein eigenes Verzeichnis der App, nach einem Rezept, das du hier einsehen und anpassen kannst. Systempakete und Treiber installiert die App nie.</p>
    {#each recipes as r (r.kind)}
      <div class="offer" data-testid="offer-{r.kind}">
        <div class="row">
          <strong>{r.title}</strong>
          {#if r.customized}<span class="badge custom">Rezept angepasst</span>{/if}
          <span class="grow"></span>
          <button onclick={() => (editing = editing === r.kind ? null : r.kind)}>{editing === r.kind ? 'Rezept schließen' : 'Rezept bearbeiten'}</button>
        </div>
        {#if r.error}<p class="error-text">Rezept ungültig: {r.error}</p>{/if}
        {#each r.recipe?.variants ?? [] as v (v.id)}
          <div class="row variant">
            <span class="grow"><span>{v.title}</span>{#if v.description}<br /><span class="muted small">{v.description}</span>{/if}</span>
            <button onclick={() => (installing = { kind: r.kind, variant: v.id })} disabled={jobRunning}>Beziehen …</button>
          </div>
        {:else}
          {#if !r.error}<p class="muted small">Das Rezept enthält keine beziehbare Variante.</p>{/if}
        {/each}
      </div>
    {:else}
      <p class="muted">Keine Rezepte vorhanden.</p>
    {/each}
    <!-- außerhalb der Liste: ein Neuladen der Liste baut den Editor nicht neu auf -->
    {#if editing}<RecipeEditor kind={editing} onchange={loadRecipes} />{/if}
  </div>
  {#if installing}
    <InstallDialog kind={installing.kind} variant={installing.variant} onclose={() => (installing = null)} />
  {/if}

  <div class="card">
    <h2>Installation registrieren</h2>
    <p class="muted">Pfad zum Programm der Engine, z. B. <span class="mono">~/venvs/vllm/bin/vllm</span>. Erkannt werden Typ, Version und Startbefehl.</p>
    <div class="row">
      <input class="grow mono" placeholder="/pfad/zum/programm" bind:value={program} bind:this={programInput} aria-label="Pfad zum Programm der Engine" />
      <input placeholder="Bezeichnung, z. B. vLLM (ROCm)" bind:value={name} />
      <button class="primary" onclick={register} disabled={busy || !program.trim()}>{busy ? 'prüft …' : 'Registrieren'}</button>
    </div>
    {#if lastPrereqs.length}{@render prereqs(lastPrereqs)}{/if}
  </div>

  {#if store.engines.length}
    <div class="row">
      <h2 class="grow">Installationen</h2>
      <button onclick={search} disabled={searching}>{searching ? 'sucht …' : 'Nach Updates suchen'}</button>
    </div>
  {/if}
  {#each store.engines as e (e.id)}
    {@const u = updateOf(e)}
    {@const m = managed(e)}
    <div class="card">
      <div class="row">
        <input class="title" value={e.name} onchange={(ev) => rename(e, (ev.currentTarget as HTMLInputElement).value)} />
        <span class="muted">{e.kind} {e.detected_version}</span>
        {#if managed(e)}<span class="badge">über die App bezogen</span>{/if}
        <span class="grow"></span>
        {#if m}
          {#if u?.version_selectable}
            <input class="version mono" aria-label="Version" placeholder="neueste" bind:value={versions[e.id]} />
          {/if}
          <button
            class:primary={u?.update_available}
            onclick={() => upgrade(e)}
            disabled={jobRunning}
            title="Version nach Rezept beziehen; scheitert es, bleibt die bisherige"
          >Aktualisieren</button>
        {/if}
        <button onclick={() => check(e.kind)}>Voraussetzungen prüfen</button>
        <button class="danger" onclick={() => remove(e)}>Entfernen</button>
      </div>
      <p class="mono muted">{e.program}</p>
      <p class="versions small" data-testid="version-info">
        <span>installiert <span class="mono">{e.detected_version || '–'}</span></span>
        {#if u && !u.searchable}
          <span class="muted">Das Rezept nennt keine Abfrage für diese Variante; es wird nicht nach Updates gesucht.</span>
        {:else if u}
          <span>· verfügbar <span class="mono">{u.available ?? '–'}</span>{#if u.update_available} <strong class="update">Update</strong>{/if}</span>
          <span class="muted">· gesucht {when(u.checked_at)} · Quelle: {u.source}</span>
          {#if u.changes}<span>· <a href={u.changes} target="_blank" rel="noreferrer">Änderungen</a></span>{/if}
          {#if u.error}<span class="error-text">· Letzte Suche gescheitert: {u.error}</span>{/if}
        {/if}
        {#if !m}
          <span class="muted">· Außerhalb von InfVR installiert: diese Installation aktualisierst du selbst, auf dem Weg, auf dem du sie installiert hast.</span>
        {/if}
      </p>
      {#if stopOffer === e.id}
        <div class="offer-stop row" data-testid="stop-offer">
          <span class="grow">Ein Server dieser Installation läuft. Er wird beendet (wie mit Stopp) und danach aktualisiert; neu gestartet wird er nicht von selbst.</span>
          <button onclick={() => (stopOffer = null)}>Abbrechen</button>
          <button class="primary" onclick={() => upgrade(e, true)}>Server beenden und aktualisieren</button>
        </div>
      {/if}
      {#if m?.previous}
        <div class="row previous small" data-testid="previous">
          <span class="grow">Vorversion <span class="mono">{m.previous.version}</span> vorgehalten · {size(m.previous.size_bytes)}</span>
          <button onclick={() => rollback(e)} disabled={jobRunning || store.runningEngine() === e.id}>Zurück zu Version {m.previous.version}</button>
          <button onclick={() => removePrevious(e)} disabled={jobRunning}>Vorversion entfernen</button>
        </div>
      {/if}
      <label class="env">Standard-Umgebungsvariablen dieser Installation
        <textarea class="mono" rows="2" value={Object.entries(e.default_env).map(([k, v]) => `${k}=${v}`).join('\n')} onchange={(ev) => setEnv(e, (ev.currentTarget as HTMLTextAreaElement).value)} placeholder="HIP_VISIBLE_DEVICES=0"></textarea>
      </label>
      {#if checks[e.kind]}{@render prereqs(checks[e.kind])}{/if}
    </div>
  {/each}

  <div class="card">
    <h2>Modelle</h2>
    <p class="muted">Modelle auf dem Datenträger und im Hugging-Face-Cache verwaltet der Reiter <button onclick={() => (store.navigate = { tab: 'models' })}>Modelle</button>.</p>
  </div>
</section>

<style>
  .engines {
    display: grid;
    gap: 12px;
    align-content: start;
    overflow: auto;
    height: 100%;
  }
  .card {
    display: grid;
    gap: 8px;
  }
  .empty p {
    margin: 0;
  }
  .title {
    font: 600 16px var(--font-head);
  }
  .env {
    display: grid;
    gap: 4px;
    color: var(--muted);
    font-size: 12px;
  }
  table {
    border-collapse: collapse;
  }
  td {
    padding: 4px 10px 4px 0;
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
  .hint {
    background: var(--bg);
    padding: 2px 6px;
    border-radius: 4px;
  }
  .offer {
    display: grid;
    gap: 6px;
    padding: 8px 0;
    border-top: 1px solid var(--line);
  }
  .variant {
    padding-left: 12px;
  }
  .badge {
    font-size: 12px;
    border: 1px solid var(--line);
    border-radius: 4px;
    padding: 1px 6px;
  }
  .badge.custom {
    border-color: var(--amber);
    color: var(--amber-text);
  }
  .small {
    font-size: 12px;
  }
  .versions {
    margin: 0;
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  .update {
    color: var(--amber-text);
  }
  .version {
    width: 90px;
  }
  .consent ul {
    margin: 0;
  }
  .offer-stop,
  .previous {
    border-top: 1px solid var(--line);
    padding-top: 6px;
  }
</style>
