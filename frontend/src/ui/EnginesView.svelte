<script lang="ts">
  // Engines (Spec v1.13 §4): „Installiert“ zeigt je Installation Version, Update und die eine
  // Aktion, die ansteht (ENG-018 bis ENG-024); „Hinzufügen“ führt die beiden Wege zu einer
  // Engine (ENG-014, ENG-001).
  import { isActive, jobOf } from '../lib/downloads';
  import { store } from '../lib/store.svelte';
  import { transport } from '../lib/transport';
  import type { DownloadJob, EngineInstallation, PrereqResult, RecipeDoc, RegisterResponse, UpdateSource } from '../lib/types';
  import InstallDialog from '../views/InstallDialog.svelte';
  import JobPanel from '../views/JobPanel.svelte';
  import RecipeEditor from '../views/RecipeEditor.svelte';
  import UpgradeResult from '../views/UpgradeResult.svelte';
  import Confirm from './Confirm.svelte';
  import CopyButton from './CopyButton.svelte';
  import { slotState } from './format';
  import Icon from './Icon.svelte';
  import LiveMark from './LiveMark.svelte';
  import Menu, { type MenuItem } from './Menu.svelte';
  import { ui } from './state.svelte';

  let recipes = $state<RecipeDoc[]>([]);
  let installing = $state<{ kind: string; variant: string } | null>(null);
  let editing = $state<string | null>(null);
  const loadRecipes = () => void transport.invoke<RecipeDoc[]>('recipes.list').then((r) => (recipes = r ?? []));
  loadRecipes();
  let jobRunning = $derived(
    store.job?.state.state === 'running' ||
      store.downloads.some((d) => isActive(d) && d.entry.startsWith('engine:')),
  );
  // Ohne Installation gibt es unter „Installiert“ nichts zu tun.
  let tab = $derived(store.loaded && !store.engines.length ? 'add' : ui.engines);

  const managed = (e: EngineInstallation) => (e.origin.kind === 'managed' ? e.origin : null);
  const updateOf = (e: EngineInstallation) => store.updates.find((u) => u.installation_id === e.id) ?? null;
  const size = (bytes: number) =>
    bytes >= 1e9 ? `${(bytes / 1e9).toLocaleString('de-DE', { maximumFractionDigits: 1 })} GB` : `${Math.max(1, Math.round(bytes / 1e6)).toLocaleString('de-DE')} MB`;
  const when = (iso: string | null) => (iso ? new Date(iso).toLocaleString('de-DE', { dateStyle: 'medium', timeStyle: 'short' }) : 'noch nie');
  const statusText: Record<PrereqResult['status'], [string, string]> = {
    present: ['ok', 'vorhanden'],
    missing: ['error', 'fehlt'],
    outdated: ['warn', 'veraltet'],
    unverifiable: ['', 'nicht prüfbar'],
  };

  // --- Aktualisieren, Vorversion, Entfernen ---
  let stopFor = $state<EngineInstallation | null>(null);
  let versionFor = $state<EngineInstallation | null>(null);
  let version = $state('');
  let previousOf = $state<EngineInstallation | null>(null);
  let removing = $state<EngineInstallation | null>(null);
  let wanted = ''; // gewählte Version, während nach dem laufenden Server gefragt wird

  async function upgrade(e: EngineInstallation, to = '', stopServer = false) {
    versionFor = null;
    if (!stopServer && store.runningEngine() === e.id) {
      wanted = to;
      stopFor = e;
      return;
    }
    stopFor = null;
    const params: Record<string, unknown> = { id: e.id };
    if (to.trim()) params.version = to.trim();
    if (stopServer) params.stop_server = true;
    const r = await store.attempt(() => transport.invoke<DownloadJob | unknown>('engines.upgrade', params));
    if (r && typeof r === 'object' && 'entry' in r && typeof (r as DownloadJob).entry === 'string') {
      store.trackDownload(r as DownloadJob);
    }
  }
  async function rollback(e: EngineInstallation) {
    if ((await store.attempt(() => transport.invoke('engines.rollback', { id: e.id }))) === undefined) return;
    await store.refreshEngines();
    await store.refreshUpdates().catch(() => {});
    store.lastUpgrade = e.id; // ENG-021/AK3: Abgleich des Schemas wie nach einer Aktualisierung
  }
  async function removePrevious(e: EngineInstallation) {
    previousOf = null;
    await store.attempt(() => transport.invoke('engines.previous.remove', { id: e.id }));
    await store.refreshEngines();
  }
  async function remove(e: EngineInstallation) {
    removing = null;
    await store.attempt(() => transport.invoke('engines.remove', { id: e.id }));
    await store.refreshEngines();
  }

  // --- Einzelheiten je Installation ---
  let open = $state<string | null>(null);
  let checks = $state<Record<string, PrereqResult[]>>({});
  async function check(e: EngineInstallation) {
    open = e.id;
    const r = await store.attempt(() => transport.invoke<PrereqResult[]>('engines.prerequisites', { kind: e.kind }));
    if (r) checks = { ...checks, [e.kind]: r };
  }
  async function change(e: EngineInstallation, patch: Partial<EngineInstallation>) {
    await store.attempt(() => transport.invoke('engines.update', { installation: { ...$state.snapshot(e), ...patch } }));
    await store.refreshEngines();
    ui.say('Gespeichert');
  }
  function parseEnv(text: string): Record<string, string> {
    const env: Record<string, string> = {};
    for (const line of text.split('\n')) {
      const i = line.indexOf('=');
      if (i > 0) env[line.slice(0, i).trim()] = line.slice(i + 1);
    }
    return env;
  }

  function menu(e: EngineInstallation): MenuItem[] {
    const m = managed(e);
    const u = updateOf(e);
    return [
      ...(m && !u?.update_available ? [{ label: 'Aktualisieren', icon: 'download' as const, disabled: jobRunning, hint: 'holt die neueste Version', onselect: () => void upgrade(e) }] : []),
      ...(m && u?.version_selectable ? [{ label: 'Bestimmte Version installieren', icon: 'download' as const, disabled: jobRunning, onselect: () => ((version = ''), (versionFor = e)) }] : []),
      ...(m?.previous
        ? [
            { label: `Zurück zu ${m.previous.version}`, icon: 'restart' as const, disabled: jobRunning || store.runningEngine() === e.id, hint: store.runningEngine() === e.id ? 'erst den Server stoppen' : undefined, onselect: () => void rollback(e) },
            { label: 'Vorversion löschen', icon: 'trash' as const, disabled: jobRunning, hint: `gibt ${size(m.previous.size_bytes)} frei`, onselect: () => (previousOf = e) },
          ]
        : []),
      { label: 'Voraussetzungen prüfen', icon: 'check', onselect: () => void check(e) },
      { label: open === e.id ? 'Einzelheiten schließen' : 'Name und Umgebungsvariablen', icon: 'edit', onselect: () => (open = open === e.id ? null : e.id) },
      { label: 'Entfernen', icon: 'trash', danger: true, hint: m ? 'löscht die Installation' : 'die Installation selbst bleibt', onselect: () => (removing = e) },
    ];
  }

  // --- Updates suchen (ENG-019) ---
  let sources = $state<UpdateSource[]>([]);
  let asked = false;
  $effect(() => {
    if (store.updateSearch !== 'unasked' || asked) return;
    asked = true;
    void transport
      .invoke<UpdateSource[]>('engines.updates.sources')
      .then((s) => (sources = s ?? []))
      .catch(() => {});
  });
  let searching = $state(false);
  async function search() {
    searching = true;
    await store.checkUpdates();
    searching = false;
  }

  // --- Vorhandene eintragen (ENG-001) ---
  let program = $state('');
  let name = $state('');
  let busy = $state(false);
  let registered = $state<PrereqResult[]>([]);
  async function register() {
    busy = true;
    const r = await store.attempt(() => transport.invoke<RegisterResponse>('engines.register', { program: program.trim(), name: name.trim() || program.trim() }));
    busy = false;
    if (!r) return;
    registered = r.prerequisites.filter((p) => p.status !== 'present');
    program = '';
    name = '';
    await store.refreshEngines();
    ui.say(`„${r.installation.name}“ eingetragen`);
    if (!registered.length) ui.engines = 'installed';
  }
</script>

{#snippet prereqs(list: PrereqResult[])}
  <ul class="prereqs lined">
    {#each list as p}
      <li>
        <span class="chip {statusText[p.status][0]}">{statusText[p.status][1]}</span>
        <span class="grow"><strong>{p.title}</strong> {#if p.found}<span class="mono muted">{p.found}</span>{/if}{#if p.required}<span class="muted"> (gebraucht: {p.required})</span>{/if}</span>
        {#if p.hint}<span class="hint"><code class="output mono">{p.hint}</code><CopyButton text={p.hint} label="Befehl kopieren" /></span>{/if}
      </li>
    {/each}
  </ul>
{/snippet}

<div class="engines">
  <div class="bar">
    <div class="tabline" role="tablist" aria-label="Engines">
      <button role="tab" aria-selected={tab === 'installed'} disabled={store.loaded && !store.engines.length} onclick={() => (ui.engines = 'installed')}>Installiert<span class="muted">&nbsp;{store.engines.length}</span></button>
      <button role="tab" aria-selected={tab === 'add'} onclick={() => (ui.engines = 'add')}>Hinzufügen</button>
    </div>
    {#if tab === 'installed'}<button onclick={search} disabled={searching}><Icon name="restart" size={18} />{searching ? 'sucht …' : 'Nach Updates suchen'}</button>{/if}
  </div>

  <div class="embed"><JobPanel /></div>
  {#if store.lastUpgrade}
    {@const upgraded = store.engines.find((e) => e.id === store.lastUpgrade)}
    {#if upgraded}<UpgradeResult engine={upgraded} onclose={() => (store.lastUpgrade = null)} />{/if}
  {/if}

  {#if tab === 'installed'}
    {#if store.updateSearch === 'unasked'}
      <div class="card consent" data-testid="update-consent">
        <div>
          <h2>Selbst nach Updates suchen?</h2>
          <p class="muted">InfVR fragt dann beim Öffnen der Oberfläche nach neuen Engine-Versionen, höchstens einmal in 24 Stunden. Installiert wird nur, wenn du es sagst.</p>
          <details>
            <summary>Abgefragte Adressen</summary>
            <ul>{#each sources as s}<li>{s.source} <span class="muted">({s.engine}, {s.variant})</span></li>{/each}</ul>
          </details>
        </div>
        <div class="acts">
          <button class="ghost" onclick={() => store.setUpdateSearch('denied')}>Nein</button>
          <button class="primary" onclick={() => store.setUpdateSearch('allowed')}>Ja, suchen</button>
        </div>
      </div>
    {/if}

    {#each store.engines as e (e.id)}
      {@const u = updateOf(e)}
      {@const m = managed(e)}
      <section class="card engine" aria-label="Engine {e.name}" data-testid="engine-{e.id}">
        <div class="line">
          <LiveMark icon="engines" state={store.runningEngine() === e.id ? slotState(store.state) : 'empty'} />
          <div class="what">
            <h2>{e.name}</h2>
            <p class="muted" data-testid="version-info">
              {e.kind} {e.detected_version || 'Version unbekannt'}{#if m}, über InfVR installiert{#if m.previous}, Vorversion {m.previous.version} vorgehalten{/if}{:else}, außerhalb von InfVR installiert{/if}
            </p>
          </div>
          <div class="marks">
            {#if u?.update_available}<span class="chip warn">{u.available} verfügbar</span>{:else if u?.checked_at && !u.error && u.searchable}<span class="chip ok">aktuell</span>{/if}
          </div>
          <div class="acts">
            {#if m && u?.update_available}<button class="primary" onclick={() => upgrade(e)} disabled={jobRunning}>Aktualisieren</button>{/if}
            <Menu label="Weitere Aktionen für „{e.name}“" items={menu(e)} />
          </div>
        </div>
        {#if u?.error}<p class="error-text small">Die letzte Suche nach Updates ist gescheitert: {u.error}</p>{/if}
        {#if !m && u?.update_available}<p class="muted small">Diese Installation aktualisierst du auf dem Weg, auf dem du sie installiert hast.</p>{/if}
        {#if open === e.id}
          <div class="more">
            <label class="field">Name<input value={e.name} onchange={(ev) => change(e, { name: ev.currentTarget.value })} /></label>
            <label class="field">Umgebungsvariablen für jeden Start
              <textarea class="mono" rows="3" placeholder="HIP_VISIBLE_DEVICES=0" value={Object.entries(e.default_env).map(([k, v]) => `${k}=${v}`).join('\n')} onchange={(ev) => change(e, { default_env: parseEnv(ev.currentTarget.value) })}></textarea>
            </label>
            <dl>
              <dt>Programm</dt><dd><span class="mono">{e.program}</span><CopyButton text={e.program} label="Pfad des Programms kopieren" /></dd>
              {#if u}
                <dt>Updates</dt>
                <dd>{#if u.searchable}{u.source}, zuletzt gesucht: {when(u.checked_at)}{#if u.changes}&nbsp;<a href={u.changes} target="_blank" rel="noreferrer">Änderungen ansehen</a>{/if}{:else}Das Rezept nennt keine Abfrage für diese Variante.{/if}</dd>
              {/if}
            </dl>
            {#if checks[e.kind]}<h3>Voraussetzungen</h3>{@render prereqs(checks[e.kind])}{/if}
          </div>
        {/if}
      </section>
    {/each}
  {:else}
    {#if store.loaded && !store.engines.length}
      <div class="card" data-testid="empty-engines">
        <div class="empty">
          <h2>Noch keine Engine</h2>
          <p class="muted">Eine Engine führt die Modelle aus. Der Assistent sagt, was zu diesem Rechner passt.</p>
          <button class="primary" onclick={() => store.openSetup()}>Assistent öffnen</button>
        </div>
      </div>
    {/if}
    <section class="card">
      <h2>Installieren</h2>
      <p class="muted">Jede Engine liegt in einem eigenen Ordner oder Container. Systempakete und Treiber installiert InfVR nicht.</p>
      {#each recipes as r (r.kind)}
        <div class="offer" data-testid="offer-{r.kind}">
          <div class="line">
            <h3 class="what">{r.title}{#if r.customized}&nbsp;<span class="chip">Rezept angepasst</span>{/if}</h3>
            <Menu label="Weitere Aktionen für {r.title}" items={[{ label: editing === r.kind ? 'Rezept schließen' : 'Rezept bearbeiten', icon: 'edit', onselect: () => (editing = editing === r.kind ? null : r.kind) }]} />
          </div>
          {#if r.error}<p class="error-text">Das Rezept ist ungültig: {r.error}</p>{/if}
          <ul class="lined">
            {#each r.recipe?.variants ?? [] as v (v.id)}
              {@const pull = jobOf(store.downloads, `engine:${r.kind}/${v.id}`)}
              <li>
                <span class="what">
                  <strong>
                    {v.title}
                    {#if pull && isActive(pull)}&nbsp;<span class="chip warn">lädt …</span>
                    {:else if pull?.state === 'done'}&nbsp;<span class="chip ok">geladen</span>
                    {:else if pull?.state === 'failed'}&nbsp;<span class="chip error">Fehler</span>{/if}
                  </strong>
                  {#if v.description}<span class="muted small">{v.description}</span>{/if}
                </span>
                <button onclick={() => (installing = { kind: r.kind, variant: v.id })} disabled={jobRunning} aria-label="{r.title}, {v.title} installieren">
                  {pull && isActive(pull) ? 'Lädt …' : 'Installieren'}
                </button>
              </li>
            {:else}
              {#if !r.error}<li class="muted">Hier gibt es keine Installation; eine vorhandene lässt sich unten eintragen.</li>{/if}
            {/each}
          </ul>
        </div>
      {:else}<p class="muted">Keine Rezepte vorhanden.</p>{/each}
      {#if editing}<RecipeEditor kind={editing} onchange={loadRecipes} />{/if}
    </section>

    <section class="card">
      <h2>Vorhandene eintragen</h2>
      <p class="muted">Pfad zum Programm, etwa <span class="mono">~/venvs/vllm/bin/vllm</span>. Art, Version und Startbefehl erkennt InfVR.</p>
      <form
        onsubmit={(e) => {
          e.preventDefault();
          void register();
        }}
      >
        <label class="field">Programm<input class="mono" placeholder="/pfad/zum/programm" bind:value={program} aria-label="Pfad zum Programm der Engine" /></label>
        <label class="field">Name<input placeholder="z. B. vLLM (ROCm)" bind:value={name} /></label>
        <button class="primary" disabled={busy || !program.trim()}>{busy ? 'prüft …' : 'Eintragen'}</button>
      </form>
      {#if registered.length}<p class="warn-text">Eingetragen, aber es fehlt noch etwas:</p>{@render prereqs(registered)}{/if}
    </section>
  {/if}
</div>

{#if installing}<InstallDialog kind={installing.kind} variant={installing.variant} onclose={() => (installing = null)} />{/if}
{#if stopFor}
  {@const e = stopFor}
  <Confirm title="Server beenden und aktualisieren?" text="„{e.name}“ führt gerade ein Modell aus. Es wird beendet und nach der Aktualisierung nicht von selbst neu gestartet." confirm="Beenden und aktualisieren" onconfirm={() => upgrade(e, wanted, true)} oncancel={() => (stopFor = null)} />
{/if}
{#if previousOf}
  {@const e = previousOf}
  <Confirm title="Vorversion löschen?" text="Version {managed(e)?.previous?.version} wird gelöscht; ein Rückweg dorthin ist danach nicht mehr möglich. Die aktuelle Version bleibt." confirm="Löschen" danger onconfirm={() => removePrevious(e)} oncancel={() => (previousOf = null)} />
{/if}
{#if removing}
  {@const e = removing}
  <Confirm
    title="„{e.name}“ entfernen?"
    text={managed(e) ? 'Die über InfVR installierte Engine wird vollständig gelöscht. Templates bleiben, lassen sich aber nicht mehr starten.' : 'Die Engine verschwindet aus der Liste. Die Installation selbst bleibt unberührt.'}
    confirm="Entfernen"
    danger
    onconfirm={() => remove(e)}
    oncancel={() => (removing = null)}
  />
{/if}
{#if versionFor}
  {@const e = versionFor}
  <div class="scrim">
    <div class="dialog float" role="dialog" aria-modal="true" aria-label="Bestimmte Version installieren">
      <h2>Version von „{e.name}“</h2>
      <p class="muted">Installiert ist {e.detected_version}. Scheitert die Installation, bleibt sie erhalten.</p>
      <label class="field">Version<input class="mono" placeholder="neueste" bind:value={version} aria-label="Version" /></label>
      <div class="actions">
        <button class="ghost" onclick={() => (versionFor = null)}>Abbrechen</button>
        <button class="primary" onclick={() => upgrade(e, version)}>Installieren</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .engines {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--gap);
  }
  .embed {
    display: grid;
    gap: var(--gap);
  }
  .embed:not(:has(> :global(*))) {
    display: none;
  }
  .bar,
  .line,
  .acts {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
  }
  .bar {
    justify-content: space-between;
    min-height: var(--control-h);
  }
  .line {
    gap: 8px 16px;
  }
  .what {
    flex: 1 1 200px;
    display: grid;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  h3.what {
    display: block;
    font-size: 15px;
  }
  .engine {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 12px;
    padding-block: 18px;
  }
  .consent {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 14px 24px;
  }
  .consent > :first-child {
    flex: 1 1 380px;
    display: grid;
    gap: 4px;
  }
  .more {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 16px;
    padding-top: 16px;
    border-top: 1px solid var(--line);
  }
  .field {
    display: grid;
    gap: 6px;
    font-weight: 700;
  }
  .field input,
  .field textarea {
    width: 100%;
  }
  dl {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    align-items: center;
    gap: 4px 20px;
    margin: 0;
  }
  dt {
    color: var(--muted);
  }
  dd {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    margin: 0;
    overflow-wrap: anywhere;
  }
  .small {
    font-size: 13px;
    font-weight: 500;
  }
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .offer {
    padding-top: 18px;
  }
  .offer li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 16px;
    padding: 12px 0;
  }
  .prereqs li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 12px;
    padding: 10px 0;
  }
  .hint {
    flex: 1 1 100%;
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .hint code {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  form {
    display: grid;
    grid-template-columns: minmax(0, 1.6fr) minmax(0, 1fr) auto;
    align-items: end;
    gap: 12px;
    padding-top: 14px;
  }
  @media (max-width: 759.98px) {
    form {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
