<script lang="ts">
  // Parameter eines Templates (UI-012/AK8): Gliederung nach Gruppen mit der Zahl geänderter
  // Werte, Suche über alle, Filter „nur geänderte“. Ohne Suche steht eine Gruppe da, damit
  // über 200 Parameter überschaubar bleiben.
  import {
    differsFromDefault,
    filterGroups,
    filterInstanceBlocks,
    instanceBlocks,
    removeInstance,
    repeatableSections,
    sectionChangedCount,
    validInstanceId,
    type InstanceRef,
  } from '../lib/params';
  import ParamRow from '../views/ParamRow.svelte';
  import { editor } from './draft.svelte';

  const EXPERT_KEY = 'infvr.expert';
  let query = $state('');
  let changedOnly = $state(false);
  let expert = $state(read());
  let chosen = $state<string | null>(null);
  let added = $state<InstanceRef[]>([]);
  let newInstance = $state<Record<string, string>>({});

  function read(): boolean {
    try {
      return localStorage.getItem(EXPERT_KEY) === '1';
    } catch {
      return false;
    }
  }
  $effect(() => {
    try {
      localStorage.setItem(EXPERT_KEY, expert ? '1' : '0');
    } catch {
      /* Speicher nicht verfügbar: Stellung gilt nur für diese Sitzung */
    }
  });

  let schema = $derived(editor.schema);
  let values = $derived(editor.draft?.settings.values ?? {});
  let groups = $derived(schema ? filterGroups(schema.grouping, schema.schema, values, { query, changedOnly, expert }) : []);
  let repeated = $derived(schema ? repeatableSections(schema.schema) : []);
  let blocks = $derived(schema ? instanceBlocks(schema.schema, values, added) : []);
  let filteredBlocks = $derived(schema ? filterInstanceBlocks(schema.schema, schema.grouping, values, added, { query, changedOnly, expert }) : []);
  let activeRepeated = $derived(repeated.filter((s) => blocks.some((b) => b.section === s.key)));
  let idleRepeated = $derived(repeated.filter((s) => !blocks.some((b) => b.section === s.key)));
  let total = $derived(schema?.schema.sections.reduce((n, s) => n + s.params.length, 0) ?? 0);
  let wide = $derived(!!query.trim() || changedOnly);
  let defaultSection = $derived(
    activeRepeated[0] ? `section:${activeRepeated[0].key}` : (groups[0]?.id ?? (repeated[0] ? `section:${repeated[0].key}` : null)),
  );
  let current = $derived(
    chosen && (groups.some((g) => g.id === chosen) || repeated.some((s) => `section:${s.key}` === chosen)) ? chosen : defaultSection,
  );
  let shown = $derived(wide ? groups : groups.filter((g) => g.id === current));
  let shownSections = $derived(
    wide
      ? repeated.filter((s) => filteredBlocks.some((b) => b.section === s.key))
      : repeated.filter((s) => `section:${s.key}` === current),
  );
  let nav = $derived(groups.length + repeated.length > 1);

  const changes = (g: (typeof groups)[number]) => g.params.filter((p) => p.key in values && differsFromDefault(p.def, values[p.key])).length;
  const sectionChanges = (key: string) => (schema ? sectionChangedCount(key, schema.schema, values) : 0);

  function pick(id: string) {
    chosen = id;
    query = '';
    changedOnly = false;
  }
  function add(section: string) {
    const instance = (newInstance[section] ?? '').trim();
    if (!validInstanceId(instance)) return;
    added = [...added, { section, instance }];
    newInstance[section] = '';
  }
  function remove(section: string, instance: string) {
    if (!editor.draft) return;
    editor.draft.settings.values = removeInstance(editor.draft.settings.values, section, instance);
    added = added.filter((a) => !(a.section === section && a.instance === instance));
  }
</script>

{#if schema}
  <div class="filters">
    <input type="search" placeholder="{total} Parameter durchsuchen" aria-label="Parameter suchen" bind:value={query} />
    <label><input type="checkbox" bind:checked={changedOnly} /> nur geänderte</label>
    <label title="Auch Parameter zeigen, die selten gebraucht werden"><input type="checkbox" bind:checked={expert} /> alle</label>
  </div>
  <div class="params" class:nav>
    {#if nav}
      <nav aria-label="Gruppen">
        {#each activeRepeated as s (s.key)}
          {@const n = sectionChanges(s.key)}
          <button class="group" aria-current={!wide && `section:${s.key}` === current ? 'true' : undefined} onclick={() => pick(`section:${s.key}`)}>
            <span class="title">Abschnitt {s.key}</span>
            {#if n}<span class="chip warn" title="{n} geändert">{n}<span class="sr-only">{' '}geändert</span></span>{:else}<span class="muted count">{blocks.filter((b) => b.section === s.key).length}</span>{/if}
          </button>
        {/each}
        {#each groups as g (g.id)}
          {@const n = changes(g)}
          <button class="group" aria-current={!wide && g.id === current ? 'true' : undefined} onclick={() => pick(g.id)}>
            <span class="title">{g.title}</span>
            {#if n}<span class="chip warn" title="{n} geändert">{n}<span class="sr-only">{' '}geändert</span></span>{:else}<span class="muted count">{g.params.length}</span>{/if}
          </button>
        {/each}
        {#each idleRepeated as s (s.key)}
          <button class="group" aria-current={!wide && `section:${s.key}` === current ? 'true' : undefined} onclick={() => pick(`section:${s.key}`)}>
            <span class="title">Abschnitt {s.key}</span><span class="muted count">0</span>
          </button>
        {/each}
      </nav>
    {/if}
    <div class="rows">
      {#each shown as g (g.id)}
        <section aria-label={g.title}>
          <h3>{g.title}</h3>
          {#each g.params as p (p.key)}
            <ParamRow def={p.def} isNew={p.is_new} set={p.key in values} value={values[p.key]} onchange={(v) => editor.set(p.key, v)} onreset={() => editor.reset(p.key)} />
          {/each}
        </section>
      {/each}
      <!-- ENG-013: wiederholbare Abschnitte, je Exemplar ein eigener Block; Suche/Filter wirken mit -->
      {#each shownSections as s (s.key)}
        <section aria-label="Abschnitt {s.key}">
          <h3>Abschnitt {s.key}</h3>
          {#each filteredBlocks.filter((b) => b.section === s.key) as b (b.instance)}
            <div class="instance">
              <div class="row"><strong class="mono grow">{b.instance}</strong><button class="ghost" onclick={() => remove(b.section, b.instance)}>Entfernen</button></div>
              {#each b.params as p (p.key)}
                <ParamRow def={p.def} isNew={p.is_new} set={p.key in values} value={values[p.key]} onchange={(v) => editor.set(p.key, v)} onreset={() => editor.reset(p.key)} />
              {/each}
            </div>
          {/each}
          {#if !wide}
            <div class="row add">
              <input placeholder="Kennung, z. B. qwen" aria-label="Kennung für {s.key}" bind:value={newInstance[s.key]} />
              <button onclick={() => add(s.key)} disabled={!validInstanceId(newInstance[s.key] ?? '')}>Hinzufügen</button>
            </div>
          {/if}
        </section>
      {/each}
      {#if !shown.length && !shownSections.length}
        <div class="empty">
          <p class="muted">{query ? `Kein Parameter passt zu „${query}“.` : changedOnly ? 'Kein Wert weicht von der Vorgabe der Engine ab.' : 'Keine Parameter für diese Auswahl.'}</p>
          {#if query || changedOnly}<button onclick={() => ((query = ''), (changedOnly = false))}>Filter zurücksetzen</button>{:else if !expert}<button onclick={() => (expert = true)}>Alle zeigen</button>{/if}
        </div>
      {/if}
      <p class="muted foot">
        Parameter aus der installierten Engine, Version {schema.version}.
        <button class="link" disabled={editor.loadingSchema} onclick={() => editor.draft && editor.loadSchema(editor.draft.engine_id, true)}>{editor.loadingSchema ? 'wird ermittelt …' : 'Neu ermitteln'}</button>
      </p>
    </div>
  </div>
{:else if editor.loadingSchema}
  <p class="muted">Die Parameter werden aus der Engine ermittelt; bei vLLM kann das beim ersten Mal eine Minute dauern.</p>
{:else}
  <div class="empty">
    <p class="muted">Ohne Parameterliste lassen sich Werte nur als Freitext unter „Befehl“ angeben.</p>
    <button onclick={() => editor.draft && editor.loadSchema(editor.draft.engine_id, true)}>Erneut ermitteln</button>
  </div>
{/if}

<style>
  .filters {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px 22px;
    padding-bottom: 14px;
  }
  .filters input[type='search'] {
    flex: 1 1 240px;
  }
  .filters label {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 40px;
    font-weight: 600;
    cursor: pointer;
  }
  .params.nav {
    display: grid;
    grid-template-columns: 210px minmax(0, 1fr);
    align-items: start;
    gap: 24px;
  }
  nav {
    position: sticky;
    top: 0;
    display: grid;
    gap: 2px;
    max-height: calc(100vh - 340px);
    overflow: auto;
  }
  .group {
    justify-content: space-between;
    padding: 4px 12px 4px 14px;
    border-radius: 14px;
    background: none;
    font-weight: 600;
    text-align: left;
    white-space: normal;
  }
  .group[aria-current='true'] {
    background: var(--selected-bg);
    font-weight: 700;
  }
  .count {
    font-size: 12px;
  }
  section + section {
    margin-top: 28px;
  }
  h3 {
    font-size: 16px;
    padding-bottom: 6px;
  }
  /* Zeile: links Name und Hilfe, rechts das Bedienelement; so lässt sich die Liste abwärts lesen */
  .rows :global(.param) {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(220px, 300px);
    grid-template-rows: auto 1fr;
    align-items: start;
    column-gap: 28px;
    padding: 14px 0;
  }
  .rows :global(.param .head) {
    grid-column: 1;
    gap: 4px 10px;
  }
  .rows :global(.param .head .grow) {
    display: none;
  }
  .rows :global(.param .name) {
    font-size: 14px;
    font-weight: 700;
    color: var(--text);
  }
  .rows :global(.param .help) {
    grid-column: 1;
    margin: 4px 0 0;
    max-width: 68ch;
    font-size: 13px;
  }
  .rows :global(.param .control) {
    grid-column: 2;
    grid-row: 1 / span 2;
    justify-content: flex-end;
  }
  .rows :global(.param .control > input),
  .rows :global(.param .control > select),
  .rows :global(.param .control > textarea) {
    width: 100%;
  }
  .rows :global(.param .reset) {
    min-width: 32px;
    min-height: 32px;
    padding: 0;
    background: none;
  }
  .rows :global(.param .reset:disabled) {
    visibility: hidden;
  }
  .rows :global(.param .secret-btn) {
    min-height: 32px;
    padding: 0 12px;
    background: none;
    color: var(--muted);
  }
  .instance {
    padding: 10px 16px;
    margin-bottom: 12px;
    border-radius: var(--radius-inner);
    background: var(--surface-2);
  }
  .add {
    flex-wrap: wrap;
  }
  .foot {
    padding-top: 20px;
    font-size: 13px;
  }
  @media (max-width: 1239.98px) {
    .params.nav {
      grid-template-columns: minmax(0, 1fr);
      gap: 12px;
    }
    nav {
      position: static;
      display: flex;
      max-height: none;
      padding-bottom: 6px;
    }
    .group {
      flex: 0 0 auto;
      gap: 8px;
      white-space: nowrap;
    }
  }
  @media (max-width: 759.98px) {
    .rows :global(.param) {
      grid-template-columns: minmax(0, 1fr);
      row-gap: 8px;
    }
    .rows :global(.param .control) {
      grid-column: 1;
      grid-row: auto;
    }
  }
</style>
