<script lang="ts">
  // Schritt „Engine“ (START-003/AK6, AK7): vorhandene wählen, die zum Rechner passende
  // installieren oder ein vorhandenes Programm angeben.
  import { isActive, jobOf } from '../lib/downloads';
  import { chooseEngine } from '../lib/setup';
  import { store } from '../lib/store.svelte';
  import { transport } from '../lib/transport';
  import type { DownloadJob, EngineOption, EngineOptions, JobView, RegisterResponse } from '../lib/types';
  import Checks from './Checks.svelte';
  import DownloadProgress from './DownloadProgress.svelte';
  import InstallDialog from './InstallDialog.svelte';
  import Terminal from './Terminal.svelte';

  let found = $state<EngineOptions | null>(null);
  let checking = $state(false);
  let details = $state<EngineOption | null>(null);
  /** gescheiterte oder abgebrochene Installation; ihre Ausgabe bleibt an der Variante stehen (AK7) */
  let failed = $state<{ key: string; text: string; job: string } | null>(null);
  let registering = $state(false);

  async function look() {
    checking = true;
    const r = await store.attempt(() => transport.invoke<EngineOptions>('setup.engines'));
    if (r) found = r;
    checking = false;
  }
  void look();

  let options = $derived(found?.options ?? []);
  let recommended = $derived(options.find((o) => o.recommended) ?? null);
  // AK6: zuerst die Empfehlung; ohne erkannte GPU oder ohne Empfehlung alles
  let showAll = $derived(store.setupDraft.allEngines || !recommended || !found?.gpus.length);
  let shown = $derived(showAll ? options : recommended ? [recommended] : []);

  const choose = (id: string) => (store.setup = chooseEngine(store.setup, id, store.catalog?.items ?? []));

  // --- Installation ---------------------------------------------------------------------
  let installing = $derived(store.setup.installing);
  const isThis = (o: EngineOption) => installing?.kind === o.kind && installing.variant === o.variant;
  const keyOf = (o: EngineOption) => `${o.kind}/${o.variant}`;
  let local = $derived(installing?.runtime === 'local');
  const hasOutput = (o: EngineOption) => (isThis(o) ? local : failed?.key === keyOf(o) && failed.job === store.job?.id);

  // AK7: Läuft schon eine Installation, etwa nach dem Neuladen der Seite, zeigt der Schritt sie.
  $effect(() => {
    if (installing || store.setup.engine) return;
    const before = store.engines.map((e) => e.id);
    const j = store.job;
    if (j?.kind === 'install' && j.state.state === 'running') {
      store.setup = { ...store.setup, installing: { kind: j.engine, variant: j.variant, runtime: 'local', job: j.id, before } };
      return;
    }
    const d = store.downloads.find((x) => isActive(x) && x.entry.startsWith('engine:'));
    const [kind, variant] = d?.entry.slice('engine:'.length).split('/') ?? [];
    if (d && kind && variant) store.setup = { ...store.setup, installing: { kind, variant, runtime: 'container', job: d.id, before } };
  });
  let localJob = $derived(installing?.runtime === 'local' && store.job?.id === installing.job ? store.job : null);
  let pull = $derived(installing?.runtime === 'container' ? jobOf(store.downloads, `engine:${installing.kind}/${installing.variant}`) : null);

  function started(o: EngineOption, job: JobView | DownloadJob) {
    failed = null;
    if (o.runtime === 'container') store.trackDownload(job as DownloadJob);
    store.setup = {
      ...store.setup,
      installing: { kind: o.kind, variant: o.variant, runtime: o.runtime, job: job.id, before: store.engines.map((e) => e.id) },
    };
  }
  async function install(o: EngineOption) {
    const job = await store.attempt(() => transport.invoke<JobView | DownloadJob>('engines.install', { kind: o.kind, variant: o.variant }));
    if (job) started(o, job);
  }

  // Fertig installiert: die neue Installation ist gewählt.
  $effect(() => {
    const i = installing;
    if (!i) return;
    const stop = (text: string) => {
      failed = { key: `${i.kind}/${i.variant}`, text, job: i.job };
      store.setup = { ...store.setup, installing: null };
    };
    if (localJob) {
      const s = localJob.state;
      if (s.state === 'succeeded') void store.refreshEngines().then(() => choose(s.installation_id));
      else if (s.state === 'failed') stop(`Installation gescheitert: ${s.message}`);
      else if (s.state === 'cancelled') stop('Installation abgebrochen; es bleibt nichts zurück.');
    } else if (pull && pull.id === i.job) {
      if (pull.state === 'done') {
        void store.refreshEngines().then(() => {
          const own = store.engines.filter((e) => e.kind === i.kind);
          const next = own.find((e) => !i.before.includes(e.id)) ?? own[own.length - 1];
          if (next) choose(next.id);
          else stop('Geladen, aber nicht als Engine erkannt.');
        });
      } else if (pull.state === 'failed') stop(`Laden gescheitert: ${pull.message}`);
      else if (pull.state === 'cancelled') stop('Laden abgebrochen.');
    }
  });

  async function register() {
    registering = true;
    const path = store.setupDraft.program.trim();
    const r = await store.attempt(() => transport.invoke<RegisterResponse>('engines.register', { program: path, name: path.split('/').pop() || path }));
    registering = false;
    if (!r) return;
    await store.refreshEngines();
    choose(r.installation.id);
  }
</script>

{#if store.engines.length}
  <h3>Schon eingerichtet</h3>
  <ul class="lined list">
    {#each store.engines as e (e.id)}
      <li class="row">
        <span class="grow"><strong>{e.name}</strong> <span class="muted">{e.detected_version}</span>{#if e.id === store.setup.engine}<span class="badge">gewählt</span>{/if}</span>
        <button onclick={() => choose(e.id)} disabled={!!installing} aria-label="{e.name} verwenden">Verwenden</button>
      </li>
    {/each}
  </ul>
  <h3>Neu installieren</h3>
{/if}

{#if found}
  <p class="muted" data-testid="setup-gpu">
    {found.gpus.length ? `Erkannt: ${found.gpus.join(', ')}.` : 'Keine GPU erkannt; deshalb stehen hier alle Möglichkeiten.'}
  </p>
{:else}
  <p class="muted">{checking ? 'Prüft, was zu diesem Rechner passt …' : 'Keine Auskunft über diesen Rechner.'}</p>
{/if}
{#snippet problem()}<p class="error-text" role="alert" data-testid="setup-failed">{failed?.text}</p>{/snippet}
{#if failed && !shown.some((o) => keyOf(o) === failed?.key)}{@render problem()}{/if}

{#each shown as o (keyOf(o))}
  <article class="option" class:recommended={o.recommended} data-testid="option-{o.kind}-{o.variant}">
    <div class="row head">
      <strong class="grow">{o.engine} – {o.title}{#if o.recommended}<span class="badge">empfohlen</span>{/if}</strong>
      {#if !isThis(o)}
        <button class="link" onclick={() => (details = o)}>Einzelheiten</button>
        <button class:primary={o.recommended} onclick={() => install(o)} disabled={o.blocked || !!installing}>Installieren</button>
      {/if}
    </div>
    <p>{o.description}</p>
    <p class="muted small">{o.reason}</p>
    <p class="muted small">Lädt aus dem Netz: {o.source}</p>
    {#if isThis(o)}
      {#if localJob?.state.state === 'running'}
        <div class="row" data-testid="setup-progress">
          <span class="grow">Schritt {localJob.state.step} von {localJob.state.step_count}: {localJob.state.step_title}</span>
          <button class="danger" onclick={() => store.attempt(() => transport.invoke('jobs.cancel'))}>Abbrechen</button>
        </div>
      {:else if isActive(pull)}
        <DownloadProgress job={pull} title={o.title} cancellable />
      {:else}
        <p class="muted">beginnt …</p>
      {/if}
    {:else if failed?.key === keyOf(o)}
      {@render problem()}
    {/if}
    {#if hasOutput(o)}
      <div class="out" data-testid="setup-output"><Terminal model={store.jobTerminal} version={store.jobVersion} title="Ausgabe" plain /></div>
    {/if}
    {#if !isThis(o) && o.needs.length}
      <Checks items={o.needs} recheck={look} />
      <div class="row"><button onclick={look} disabled={checking}>{checking ? 'prüft …' : 'Erneut prüfen'}</button></div>
    {/if}
  </article>
{/each}

{#if found && !showAll}
  <button class="link more" onclick={() => (store.setupDraft.allEngines = true)}>Weitere Möglichkeiten anzeigen</button>
{/if}
{#if found && showAll}
  <div class="own">
    <label for="setup-program">Eine Engine ist schon auf diesem Rechner installiert</label>
    <div class="row">
      <input id="setup-program" class="grow mono" placeholder="/pfad/zum/programm" bind:value={store.setupDraft.program} />
      <button onclick={register} disabled={registering || !store.setupDraft.program.trim() || !!installing}>{registering ? 'prüft …' : 'Eintragen'}</button>
    </div>
  </div>
{/if}

{#if details}
  {@const o = details}
  <InstallDialog kind={o.kind} variant={o.variant} onclose={() => (details = null)} onstarted={(job) => started(o, job)} />
{/if}

<style>
  .list {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .list li {
    padding: 8px 0;
  }
  .option {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 8px;
    padding: 14px 16px;
    border: 1px solid var(--line);
    border-radius: 16px;
  }
  .option.recommended {
    border-color: var(--selected-border);
    background: color-mix(in srgb, var(--blue) 6%, transparent);
  }
  .head {
    flex-wrap: wrap;
  }
  .badge {
    margin-left: 8px;
  }
  .more {
    justify-self: start;
  }
  .own {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 6px;
    padding-top: 12px;
    border-top: 1px solid var(--line);
  }
  .own .row {
    flex-wrap: wrap;
  }
  .own input {
    flex: 1 1 160px;
    min-width: 0;
  }
  .out {
    height: 260px;
    display: grid;
    margin-top: 8px;
  }
  p {
    margin: 0;
  }
  .small {
    font-size: 12px;
    overflow-wrap: anywhere;
  }
</style>
