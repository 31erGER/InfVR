<script lang="ts">
  // Engines (D3): beziehbare Engines mit Varianten und registrierte Installationen
  // (ENG-014/AK1), Bezug und Aktualisierung (ENG-014, ENG-008), Rezepte (ENG-017),
  // Registrieren über das Programm, Voraussetzungen mit Hinweisen (ENG-005, ENG-006, ENG-015).
  import { isRunning, store } from '../lib/store.svelte';
  import { transport } from '../lib/transport';
  import type { EngineInstallation, PrereqResult, RecipeDoc, RegisterResponse } from '../lib/types';
  import InstallDialog from './InstallDialog.svelte';
  import JobPanel from './JobPanel.svelte';
  import RecipeEditor from './RecipeEditor.svelte';

  let recipes = $state<RecipeDoc[]>([]);
  let installing = $state<{ kind: string; variant: string } | null>(null);
  let editing = $state<string | null>(null);
  const loadRecipes = () =>
    void transport.invoke<RecipeDoc[]>('recipes.list').then((r) => (recipes = r ?? []));
  loadRecipes();
  let jobRunning = $derived(store.job?.state.state === 'running');

  async function upgrade(e: EngineInstallation) {
    await store.attempt(() => transport.invoke('engines.upgrade', { id: e.id }));
  }
  const managed = (e: EngineInstallation) => (e.origin.kind === 'managed' ? e.origin : null);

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

  {#each store.engines as e (e.id)}
    <div class="card">
      <div class="row">
        <input class="title" value={e.name} onchange={(ev) => rename(e, (ev.currentTarget as HTMLInputElement).value)} />
        <span class="muted">{e.kind} {e.detected_version}</span>
        {#if managed(e)}<span class="badge">über die App bezogen</span>{/if}
        <span class="grow"></span>
        {#if managed(e)}
          {@const running = isRunning(store.state) && store.allPresets().find((p) => p.id === store.run?.preset_id)?.engine_id === e.id}
          <button
            onclick={() => upgrade(e)}
            disabled={jobRunning || running}
            title={running ? 'Ein Server dieser Installation läuft; vor der Aktualisierung beenden' : 'Neueste Version nach Rezept beziehen; scheitert es, bleibt die bisherige'}
          >Aktualisieren</button>
        {/if}
        <button onclick={() => check(e.kind)}>Voraussetzungen prüfen</button>
        <button class="danger" onclick={() => remove(e)}>Entfernen</button>
      </div>
      <p class="mono muted">{e.program}</p>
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
</style>
