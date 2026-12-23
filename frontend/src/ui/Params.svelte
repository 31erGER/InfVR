<script lang="ts">
  // Parameter eines Templates (UI-012/AK8): einklappbare Gruppen nach dem Vorbild von LM Studio
  // mit Zahl geänderter Werte, Suche über alle und Filter „nur geänderte“. Auch Parameter
  // wiederholbarer Abschnitte (z. B. Radiance `models[...]`) werden nach Kategorien gegliedert.
  import {
    buildGroupNav,
    differingServerSettings,
    FAVORITES_GROUP_ID,
    favoriteKey,
    filterGroups,
    filterInstanceBlocks,
    groupInstanceBlock,
    instanceBlocks,
    parseFavorites,
    removeInstance,
    repeatableSections,
    toggleFavoriteKey,
    validInstanceId,
    type FilteredInstanceBlock,
    type InstanceRef,
  } from '../lib/params';
  import type { ParamDef } from '../lib/types';
  import { isRunning, store } from '../lib/store.svelte';
  import ParamRow from '../views/ParamRow.svelte';
  import { editor } from './draft.svelte';

  const EXPERT_KEY = 'infvr.expert';
  const FAVORITES_KEY = 'infvr.favorites';
  let query = $state('');
  let changedOnly = $state(false);
  let expert = $state(read());
  // E-051: Favoriten sind browserweit über alle Templates und Engines geteilt (localStorage),
  // gespeichert als `engineId::flagSchlüssel`; bewusst nicht beim Template-Wechsel zurückgesetzt.
  let favorites = $state<string[]>(readFavorites());

  function readFavorites(): string[] {
    try {
      return parseFavorites(localStorage.getItem(FAVORITES_KEY));
    } catch {
      return [];
    }
  }
  $effect(() => {
    try {
      localStorage.setItem(FAVORITES_KEY, JSON.stringify(favorites));
    } catch {
      /* Speicher nicht verfügbar: Markierungen gelten nur für diese Sitzung */
    }
  });
  function toggleFavorite(key: string) {
    const engineId = editor.draft?.engine_id;
    if (!engineId) return;
    favorites = toggleFavoriteKey(favorites, engineId, key);
  }
  let added = $state<InstanceRef[]>([]);
  let newInstance = $state<Record<string, string>>({});
  let selectedId = $state<string | null>(null);
  let lastDraftId = $state<string | null>(editor.draft?.id ?? null);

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
  $effect(() => {
    const id = editor.draft?.id ?? null;
    if (id !== lastDraftId) {
      lastDraftId = id;
      selectedId = null;
      added = [];
    }
  });

  let schema = $derived(editor.schema);
  let values = $derived(editor.draft?.settings.values ?? {});
  // E-049: Server-Einstellungen des Entwurfs, die vom laufenden Server abweichen.
  let serverDiff = $derived(
    schema && isRunning(store.state) && store.run?.settings
      ? differingServerSettings(schema.grouping, store.run.settings.values, values)
      : [],
  );
  let groups = $derived(schema ? filterGroups(schema.grouping, schema.schema, values, { query, changedOnly, expert }) : []);
  let repeated = $derived(schema ? repeatableSections(schema.schema) : []);
  let blocks = $derived(schema ? instanceBlocks(schema.schema, values, added) : []);
  let filteredBlocks = $derived(schema ? filterInstanceBlocks(schema.schema, schema.grouping, values, added, { query, changedOnly, expert }) : []);
  let activeRepeated = $derived(repeated.filter((s) => blocks.some((b) => b.section === s.key)));
  let idleRepeated = $derived(repeated.filter((s) => !blocks.some((b) => b.section === s.key)));
  let total = $derived(schema?.schema.sections.reduce((n, s) => n + s.params.length, 0) ?? 0);
  const instanceGroups = (block: FilteredInstanceBlock) =>
    schema ? groupInstanceBlock(block, schema.grouping) : [{ id: 'all', title: block.section, hint: '', params: block.params }];

  // E-051: Markierungen der aktuellen Engine als nackte Flag-Schlüssel.
  let currentFavorites = $derived(
    editor.draft?.engine_id
      ? new Set(
          favorites
            .filter((f) => f.startsWith(`${editor.draft!.engine_id}::`))
            .map((f) => f.slice(favoriteKey(editor.draft!.engine_id, '').length)),
        )
      : new Set<string>(),
  );
  // E-050: Gruppen-Navigation links, Flags der gewählten Gruppe rechts.
  let navSections = $derived(schema ? buildGroupNav(schema.grouping, groups, filteredBlocks, values, currentFavorites) : []);
  let selectedEntry = $derived(
    navSections
      .flatMap((s) => s.entries)
      .find((e) => e.id === selectedId) ??
      // Favoriten stehen oben, übernehmen aber beim Öffnen nicht die Auswahl.
      navSections.flatMap((s) => s.entries).find((e) => e.id !== FAVORITES_GROUP_ID) ??
      navSections.flatMap((s) => s.entries)[0] ??
      null,
  );
  let isFavorites = $derived(selectedEntry?.id === FAVORITES_GROUP_ID);
  let selectedFlat = $derived(selectedEntry ? groups.find((g) => g.id === selectedEntry.id) : undefined);
  let selectedInstances = $derived(
    selectedEntry
      ? filteredBlocks
          .map((b) => ({ block: b, sub: instanceGroups(b).find((sg) => sg.id === selectedEntry.id) }))
          .filter((x): x is { block: FilteredInstanceBlock; sub: NonNullable<typeof x.sub> } => !!x.sub)
      : [],
  );
  let detailFlat = $derived(
    isFavorites ? groups.flatMap((g) => g.params.filter((p) => currentFavorites.has(p.key))) : (selectedFlat?.params ?? []),
  );
  let detailInstances = $derived(
    isFavorites
      ? filteredBlocks
          .map((b) => ({
            block: b,
            params: instanceGroups(b).flatMap((sg) => sg.params.filter((p) => currentFavorites.has(p.key))),
            // E-053: Favoriten haben keinen echten Gebrauchsfall.
            contextTitle: '',
            contextHint: '',
          }))
          .filter((x) => x.params.length)
      : selectedInstances.map((x) => ({ block: x.block, params: x.sub.params, contextTitle: x.sub.title, contextHint: x.sub.hint })),
  );

  let visibleParamCount = $derived(
    groups.reduce((n, g) => n + g.params.length, 0) +
      filteredBlocks.reduce((n, b) => n + b.params.length, 0),
  );
  // E-051: Favoriten sind ein Duplikat; ihre Zähler würden sonst doppelt zählen.
  let totalChanged = $derived(
    navSections.filter((s) => s.id !== 'favorites').reduce((n, s) => n + s.entries.reduce((m, e) => m + e.changed, 0), 0),
  );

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
  <div class="toolbar">
    <div class="filters">
      <input type="search" placeholder="{total} Parameter durchsuchen" aria-label="Parameter suchen" bind:value={query} />
      <label class="toggle"><input type="checkbox" bind:checked={changedOnly} /> nur geänderte</label>
      <label class="toggle" title="Auch Parameter zeigen, die selten gebraucht werden"><input type="checkbox" bind:checked={expert} /> alle</label>
    </div>
    <div class="meta-bar">
      <div class="summary">
        <span class="muted">{visibleParamCount} Parameter</span>
        {#if totalChanged > 0}<span class="chip warn">{totalChanged} geändert</span>{/if}
      </div>
    </div>
  </div>

  {#if serverDiff.length}
    <p class="server-notice" role="status">
      Server-Einstellungen weichen vom laufenden Server ab: <span class="mono">{serverDiff.join(', ')}</span>.
      Der laufende Server behält seine Einstellungen, bis er neu gestartet wird; beim Start dieses Templates
      wird der alte Server beendet und die neuen Server-Einstellungen gelten.
    </p>
  {/if}

  {#if navSections.length}
    <div class="params-layout">
      <nav class="group-nav" aria-label="Parametergruppen">
        {#each navSections as section (section.id)}
          <div class="nav-section">
            <h3 class="nav-section-title">{section.title}</h3>
            {#each section.entries as entry (entry.id)}
              <button
                type="button"
                class="nav-entry"
                class:active={selectedEntry?.id === entry.id}
                aria-current={selectedEntry?.id === entry.id ? 'true' : undefined}
                onclick={() => (selectedId = entry.id)}
              >
                <span class="nav-entry-title">{entry.title}</span>
                <span class="grow"></span>
                {#if entry.changed > 0}<span class="chip warn">{entry.changed} geändert</span>{/if}
                <span class="count-pill">{entry.count}</span>
              </button>
            {/each}
          </div>
        {/each}
      </nav>

      <div class="group-detail">
        {#if selectedEntry}
          <header class="detail-head">
            <h2>{selectedEntry.title}</h2>
            {#if selectedEntry.hint}<p class="group-hint">{selectedEntry.hint}</p>{/if}
            <p class="muted">
              {selectedEntry.count} Parameter{#if selectedEntry.changed} · {selectedEntry.changed} geändert{/if}
            </p>
          </header>
          {#if detailFlat.length}
            <div class="rows-list">
              {#each detailFlat as p (p.key)}
                <ParamRow def={p.def} isNew={p.is_new} set={p.key in values} value={values[p.key]} favorite={currentFavorites.has(p.key)} onfavorite={() => toggleFavorite(p.key)} onchange={(v) => editor.set(p.key, v)} onreset={() => editor.reset(p.key)} contextTitle={selectedFlat?.title ?? ''} contextHint={selectedFlat?.hint ?? ''} />
              {/each}
            </div>
          {/if}
          {#each detailInstances as inst (inst.block.section + ':' + inst.block.instance)}
            <div class="instance-block">
              <div class="instance-head">
                <span class="section-tag">{inst.block.section}</span>
                <strong class="mono instance-name">{inst.block.instance}</strong>
                <span class="grow"></span>
                <span class="count-pill">{inst.params.length}</span>
                <button type="button" class="ghost remove-btn" onclick={() => remove(inst.block.section, inst.block.instance)}>Entfernen</button>
              </div>
              <div class="rows-list">
                {#each inst.params as p (p.key)}
                  <ParamRow def={p.def} isNew={p.is_new} set={p.key in values} value={values[p.key]} favorite={currentFavorites.has(p.key)} onfavorite={() => toggleFavorite(p.key)} onchange={(v) => editor.set(p.key, v)} onreset={() => editor.reset(p.key)} contextTitle={inst.contextTitle} contextHint={inst.contextHint} />
                {/each}
              </div>
            </div>
          {/each}
          {#if !detailFlat.length && !detailInstances.length}
            <p class="muted">Keine Parameter in dieser Gruppe für die aktuelle Suche.</p>
          {/if}
        {:else}
          <p class="muted">Keine Gruppen für diese Auswahl.</p>
        {/if}
      </div>
    </div>
  {:else}
    <div class="empty">
      <p class="muted">{query ? `Kein Parameter passt zu „${query}“.` : changedOnly ? 'Kein Wert weicht von der Vorgabe der Engine ab.' : 'Keine Parameter für diese Auswahl.'}</p>
      {#if query || changedOnly}<button type="button" onclick={() => ((query = ''), (changedOnly = false))}>Filter zurücksetzen</button>{:else if !expert}<button type="button" onclick={() => (expert = true)}>Alle zeigen</button>{/if}
    </div>
  {/if}

  {#each activeRepeated as s (s.key)}
    <div class="add-row">
      <span class="muted add-label">Weiteres Exemplar für <span class="mono">{s.key}</span>:</span>
      <input placeholder="Kennung, z. B. qwen" aria-label="Kennung für {s.key}" bind:value={newInstance[s.key]} />
      <button type="button" onclick={() => add(s.key)} disabled={!validInstanceId(newInstance[s.key] ?? '')}>Hinzufügen</button>
    </div>
  {/each}

  {#each idleRepeated as s (s.key)}
    <section class="param-group idle-section" aria-label="Abschnitt {s.key}">
      <div class="idle-head">
        <span class="section-tag">{s.key}</span>
        <span class="group-title">Abschnitt {s.key}</span>
        <span class="grow"></span>
        <span class="count-pill">0</span>
      </div>
      <div class="add-row inside">
        <input placeholder="Kennung, z. B. qwen" aria-label="Kennung für {s.key}" bind:value={newInstance[s.key]} />
        <button type="button" onclick={() => add(s.key)} disabled={!validInstanceId(newInstance[s.key] ?? '')}>Hinzufügen</button>
      </div>
    </section>
  {/each}

  <p class="muted foot">
    Parameter aus der installierten Engine, Version {schema.version}.
    <button type="button" class="link" disabled={editor.loadingSchema} onclick={() => editor.draft && editor.loadSchema(editor.draft.engine_id, true)}>{editor.loadingSchema ? 'wird ermittelt …' : 'Neu ermitteln'}</button>
  </p>

{:else if editor.loadingSchema}
  <p class="muted">Die Parameter werden aus der Engine ermittelt; bei vLLM kann das beim ersten Mal eine Minute dauern.</p>
{:else}
  <div class="empty">
    <p class="muted">Ohne Parameterliste lassen sich Werte nur als Freitext unter „Befehl“ angeben.</p>
    <button type="button" onclick={() => editor.draft && editor.loadSchema(editor.draft.engine_id, true)}>Erneut ermitteln</button>
  </div>
{/if}

<style>
  .toolbar {
    display: grid;
    gap: 10px;
    padding-bottom: 14px;
    margin-bottom: 14px;
    border-bottom: 1px solid var(--line);
  }
  .filters {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px 20px;
  }
  .filters input[type='search'] {
    flex: 1 1 240px;
  }
  .toggle {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 40px;
    font-weight: 600;
    cursor: pointer;
  }
  .meta-bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px 16px;
  }
  .summary {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 10px;
    font-size: 13px;
  }
  /* Gruppen-Navigation (E-050): links Abschnitte, rechts die gewählte Gruppe */
  .params-layout {
    display: grid;
    grid-template-columns: 240px minmax(0, 1fr);
    gap: 18px;
    align-items: start;
  }
  .group-nav {
    display: grid;
    gap: 18px;
    position: sticky;
    top: 12px;
  }
  .nav-section {
    display: grid;
    gap: 4px;
  }
  .nav-section-title {
    margin: 0 0 4px;
    padding: 0 10px;
    font-size: 11.5px;
    font-weight: 800;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--muted);
  }
  .nav-entry {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    padding: 8px 10px;
    border-radius: 10px;
    background: transparent;
    color: var(--text);
    text-align: left;
    white-space: normal;
    cursor: pointer;
  }
  .nav-entry:hover:not(:disabled) {
    background: var(--control-bg);
  }
  .nav-entry.active {
    background: var(--selected-bg);
    color: var(--selected-text);
  }
  .nav-entry-title {
    min-width: 0;
    font-size: 13.5px;
    font-weight: 600;
  }
  .group-detail {
    min-width: 0;
  }
  .detail-head {
    margin-bottom: 12px;
  }
  .detail-head h2 {
    margin: 0 0 4px;
    font-size: 18px;
  }
  .detail-head .group-hint {
    margin: 0 0 4px;
  }
  .detail-head .muted {
    margin: 0;
    font-size: 13px;
  }
  .rows-list {
    display: grid;
    gap: 2px;
    border: 1px solid var(--line);
    border-radius: 14px;
    background: var(--surface);
    overflow: hidden;
  }
  .instance-block {
    margin-top: 16px;
  }
  .instance-block .instance-head {
    min-height: 40px;
    padding: 6px 8px 6px 10px;
    border-bottom: 1px solid var(--line);
  }

  .server-notice {
    margin: 0 0 14px;
    padding: 10px 14px;
    border: 1px solid var(--line);
    border-left: 3px solid var(--amber);
    border-radius: 10px;
    background: var(--surface);
    color: var(--amber-text);
    font-size: 13.5px;
    line-height: 1.5;
  }
  /* Wiederholbare Abschnitte (z. B. Radiance models[...]) */
  .instance-head {
    display: flex;
    align-items: center;
    gap: 6px;
    padding-right: 8px;
  }
  .section-tag {
    padding: 2px 8px;
    border-radius: 999px;
    background: var(--surface);
    border: 1px solid var(--line);
    color: var(--muted);
    font-size: 11px;
    font-weight: 800;
    letter-spacing: 0.04em;
    text-transform: uppercase;
  }
  .instance-name {
    font-size: 14.5px;
    overflow-wrap: anywhere;
  }
  .remove-btn {
    flex: 0 0 auto;
    padding: 0 12px;
    font-size: 13px;
    color: var(--muted);
  }
  .remove-btn:hover:not(:disabled) {
    color: var(--red-text);
  }
  .idle-head {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 46px;
    padding: 8px 16px;
  }
  .add-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 10px;
    padding: 10px 14px;
    border: 1px dashed var(--line);
    border-radius: 14px;
    background: var(--surface-2);
  }
  .add-row.inside {
    border: 0;
    border-top: 1px solid var(--line);
    border-radius: 0;
    background: var(--surface);
    padding: 12px 16px;
  }
  .add-label {
    font-size: 13px;
  }
  .add-row input {
    flex: 1 1 200px;
    max-width: 280px;
  }

  /* Parameterzeilen innerhalb der Gruppenansicht */
  .rows-list :global(.param) {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(220px, 300px);
    grid-template-rows: auto 1fr;
    align-items: start;
    column-gap: 24px;
    padding: 14px 18px;
    border-top: 1px solid var(--line);
    transition: background-color var(--dur) ease;
  }
  .rows-list :global(.group-body > .param:first-child) {
    border-top: 0;
  }
  .rows-list :global(.param:hover) {
    background: var(--surface-2);
  }
  .rows-list :global(.param.set) {
    border-left: 3px solid var(--amber);
    padding-left: 15px;
  }
  .rows-list :global(.param .head) {
    grid-column: 1;
    align-items: center;
    gap: 4px 8px;
  }
  .rows-list :global(.param .name) {
    font-size: 13.5px;
    font-weight: 700;
    color: var(--text);
  }
  .rows-list :global(.param.set .name) {
    color: var(--amber-text);
  }
  .rows-list :global(.param .default) {
    font-size: 12px;
    color: var(--muted);
  }
  .rows-list :global(.param .help) {
    grid-column: 1;
    margin: 5px 0 0;
    max-width: 66ch;
    font-size: 12.5px;
    line-height: 1.45;
  }
  .rows-list :global(.param .control) {
    grid-column: 2;
    grid-row: 1 / span 2;
    justify-content: flex-end;
    align-self: center;
  }
  .rows-list :global(.param .control > input),
  .rows-list :global(.param .control > select),
  .rows-list :global(.param .control > textarea) {
    width: 100%;
  }
  .rows-list :global(.param .reset) {
    min-width: 32px;
    min-height: 32px;
    padding: 0;
    background: none;
    color: var(--muted);
  }
  .rows-list :global(.param .reset:hover:not(:disabled)) {
    background: var(--control-bg);
    color: var(--text);
  }
  .rows-list :global(.param .reset:disabled) {
    visibility: hidden;
  }
  .rows-list :global(.param .secret-btn) {
    min-height: 32px;
    padding: 0 12px;
    background: none;
    color: var(--muted);
  }
  .foot {
    padding-top: 8px;
    font-size: 13px;
  }
  @media (max-width: 900px) {
    .params-layout {
      grid-template-columns: 1fr;
    }
    .group-nav {
      position: static;
      display: flex;
      flex-wrap: wrap;
      gap: 12px;
    }
    .nav-section {
      display: flex;
      flex-wrap: wrap;
      align-items: center;
      gap: 4px;
    }
    .nav-section-title {
      width: 100%;
    }
  }
  @media (max-width: 759.98px) {
    .rows-list :global(.param) {
      grid-template-columns: minmax(0, 1fr);
      row-gap: 10px;
      padding: 12px 14px;
    }
    .rows-list :global(.param.set) {
      padding-left: 11px;
    }
    .rows-list :global(.param .control) {
      grid-column: 1;
      grid-row: auto;
      align-self: stretch;
    }
  }
</style>
