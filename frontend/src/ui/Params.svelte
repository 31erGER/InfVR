<script lang="ts">
  // Parameter eines Templates (UI-012/AK8): einklappbare Gruppen nach dem Vorbild von LM Studio
  // mit Zahl geänderter Werte, Suche über alle und Filter „nur geänderte“. Auch Parameter
  // wiederholbarer Abschnitte (z. B. Radiance `models[...]`) werden nach Kategorien gegliedert.
  import {
    differsFromDefault,
    differingServerSettings,
    filterGroups,
    filterInstanceBlocks,
    groupInstanceBlock,
    instanceBlocks,
    removeInstance,
    repeatableSections,
    validInstanceId,
    type FilteredInstanceBlock,
    type FilteredInstanceGroup,
    type InstanceRef,
    type VisibleGroup,
  } from '../lib/params';
  import type { ParamDef } from '../lib/types';
  import { isRunning, store } from '../lib/store.svelte';
  import ParamRow from '../views/ParamRow.svelte';
  import { editor } from './draft.svelte';
  import Icon from './Icon.svelte';

  const EXPERT_KEY = 'infvr.expert';
  let query = $state('');
  let changedOnly = $state(false);
  let expert = $state(read());
  let added = $state<InstanceRef[]>([]);
  let newInstance = $state<Record<string, string>>({});
  let openState = $state<Record<string, boolean>>({});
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
      openState = {};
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
  let wide = $derived(!!query.trim() || changedOnly);

  let shownActiveRepeated = $derived(
    wide ? activeRepeated.filter((s) => filteredBlocks.some((b) => b.section === s.key)) : activeRepeated,
  );
  let shownIdleRepeated = $derived(wide ? [] : idleRepeated);

  const countChanges = (params: { key: string; def: ParamDef }[]) =>
    params.filter((p) => p.key in values && differsFromDefault(p.def, values[p.key])).length;

  const instanceGroups = (block: FilteredInstanceBlock): FilteredInstanceGroup[] =>
    schema ? groupInstanceBlock(block, schema.grouping) : [{ id: 'all', title: block.section, hint: '', params: block.params }];

  let anyFlatGroupChanged = $derived(groups.some((g) => countChanges(g.params) > 0));

  function defaultGroupOpen(g: VisibleGroup, idx: number): boolean {
    const changed = countChanges(g.params);
    if (changed > 0) return true;
    // Wenn kein Abschnitt geändert ist und keine aktiven Exemplare vorliegen, die erste Gruppe öffnen.
    if (!anyFlatGroupChanged && shownActiveRepeated.length === 0 && idx === 0) return true;
    return false;
  }

  function defaultSubGroupOpen(sub: FilteredInstanceGroup, idx: number, anySubChanged: boolean): boolean {
    if (countChanges(sub.params) > 0) return true;
    if (!anySubChanged && idx === 0) return true;
    return false;
  }

  function isGroupOpen(key: string, fallback: boolean): boolean {
    if (wide) return true;
    if (key in openState) return openState[key];
    return fallback;
  }

  function toggle(key: string, currentlyOpen: boolean) {
    openState[key] = !currentlyOpen;
  }

  // Alle derzeit sichtbaren einklappbaren Karten für „Alle aufklappen / zuklappen“.
  let allFoldables = $derived.by(() => {
    const entries: { key: string; open: boolean }[] = [];
    for (const s of shownActiveRepeated) {
      for (const b of filteredBlocks.filter((x) => x.section === s.key)) {
        const instKey = `instance:${b.section}:${b.instance}`;
        const instOpen = isGroupOpen(instKey, true);
        entries.push({ key: instKey, open: instOpen });
        const subs = instanceGroups(b);
        if (subs.length > 1) {
          const anySubChanged = subs.some((sg) => countChanges(sg.params) > 0);
          subs.forEach((sg, idx) => {
            const subKey = `${instKey}:${sg.id}`;
            entries.push({ key: subKey, open: isGroupOpen(subKey, defaultSubGroupOpen(sg, idx, anySubChanged)) });
          });
        }
      }
    }
    groups.forEach((g, idx) => {
      const key = `group:${g.id}`;
      entries.push({ key, open: isGroupOpen(key, defaultGroupOpen(g, idx)) });
    });
    return entries;
  });

  let allOpen = $derived(allFoldables.length > 0 && allFoldables.every((e) => e.open));
  let allClosed = $derived(allFoldables.length > 0 && allFoldables.every((e) => !e.open));

  function setAll(open: boolean) {
    const next: Record<string, boolean> = { ...openState };
    for (const e of allFoldables) next[e.key] = open;
    openState = next;
  }

  let visibleParamCount = $derived(
    groups.reduce((n, g) => n + g.params.length, 0) +
      filteredBlocks.reduce((n, b) => n + b.params.length, 0),
  );
  let visibleGroupCount = $derived(
    groups.length +
      filteredBlocks.reduce((n, b) => n + Math.max(1, instanceGroups(b).length), 0),
  );
  let totalChanged = $derived(
    groups.reduce((n, g) => n + countChanges(g.params), 0) +
      filteredBlocks.reduce((n, b) => n + countChanges(b.params), 0),
  );

  function add(section: string) {
    const instance = (newInstance[section] ?? '').trim();
    if (!validInstanceId(instance)) return;
    added = [...added, { section, instance }];
    openState[`instance:${section}:${instance}`] = true;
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
        <span class="muted">{visibleParamCount} Parameter in {visibleGroupCount} {visibleGroupCount === 1 ? 'Gruppe' : 'Gruppen'}</span>
        {#if totalChanged > 0}<span class="chip warn">{totalChanged} geändert</span>{/if}
      </div>
      {#if allFoldables.length > 0 && !wide}
        <div class="fold-actions">
          <button type="button" class="ghost fold-btn" onclick={() => setAll(true)} disabled={allOpen}>Alle aufklappen</button>
          <button type="button" class="ghost fold-btn" onclick={() => setAll(false)} disabled={allClosed}>Alle zuklappen</button>
        </div>
      {/if}
    </div>
  </div>

  {#if serverDiff.length}
    <p class="server-notice" role="status">
      Server-Einstellungen weichen vom laufenden Server ab: <span class="mono">{serverDiff.join(', ')}</span>.
      Der laufende Server behält seine Einstellungen, bis er neu gestartet wird; beim Start dieses Templates
      wird der alte Server beendet und die neuen Server-Einstellungen gelten.
    </p>
  {/if}

  <div class="rows" role="region" aria-label="Parametergruppen">
    <!-- ENG-013: wiederholbare Abschnitte, je Exemplar ein eigener Block mit einklappbaren Untergruppen -->
    {#each shownActiveRepeated as s (s.key)}
      <section class="repeated-section" aria-label="Abschnitt {s.key}">
        {#each filteredBlocks.filter((b) => b.section === s.key) as b (b.instance)}
          {@const instKey = `instance:${b.section}:${b.instance}`}
          {@const instOpen = isGroupOpen(instKey, true)}
          {@const instChanges = countChanges(b.params)}
          {@const subs = instanceGroups(b)}
          {@const anySubChanged = subs.some((sg) => countChanges(sg.params) > 0)}
          <div class="instance-card" class:open={instOpen}>
            <div class="instance-head">
              <button type="button" class="instance-toggle" aria-expanded={instOpen} onclick={() => toggle(instKey, instOpen)}>
                <span class="chev" aria-hidden="true"><Icon name="right" size={16} /></span>
                <span class="section-tag">{b.section}</span>
                <strong class="mono instance-name">{b.instance}</strong>
                <span class="grow"></span>
                {#if instChanges > 0}<span class="chip warn">{instChanges} geändert</span>{/if}
                <span class="count-pill">{b.params.length}</span>
              </button>
              <button type="button" class="ghost remove-btn" onclick={() => remove(b.section, b.instance)}>Entfernen</button>
            </div>
            {#if instOpen}
              <div class="instance-body">
                {#if subs.length > 1}
                  {#each subs as sg, idx (sg.id)}
                    {@const subKey = `${instKey}:${sg.id}`}
                    {@const subOpen = isGroupOpen(subKey, defaultSubGroupOpen(sg, idx, anySubChanged))}
                    {@const subChanges = countChanges(sg.params)}
                    <section class="param-group nested" class:open={subOpen} aria-label="{b.instance} · {sg.title}">
                      <button type="button" class="group-head" aria-expanded={subOpen} onclick={() => toggle(subKey, subOpen)}>
                        <span class="chev" aria-hidden="true"><Icon name="right" size={15} /></span>
                        <span class="group-title-wrap"><span class="group-title">{sg.title}</span>{#if sg.hint}<span class="group-hint">{sg.hint}</span>{/if}</span>
                        <span class="grow"></span>
                        {#if subChanges > 0}<span class="chip warn">{subChanges} geändert</span>{/if}
                        <span class="count-pill">{sg.params.length}</span>
                      </button>
                      {#if subOpen}
                        <div class="group-body">
                          {#each sg.params as p (p.key)}
                            <ParamRow def={p.def} isNew={p.is_new} set={p.key in values} value={values[p.key]} onchange={(v) => editor.set(p.key, v)} onreset={() => editor.reset(p.key)} />
                          {/each}
                        </div>
                      {/if}
                    </section>
                  {/each}
                {:else}
                  <div class="group-body single">
                    {#each b.params as p (p.key)}
                      <ParamRow def={p.def} isNew={p.is_new} set={p.key in values} value={values[p.key]} onchange={(v) => editor.set(p.key, v)} onreset={() => editor.reset(p.key)} />
                    {/each}
                  </div>
                {/if}
              </div>
            {/if}
          </div>
        {/each}
        {#if !wide}
          <div class="add-row">
            <span class="muted add-label">Weiteres Exemplar für <span class="mono">{s.key}</span>:</span>
            <input placeholder="Kennung, z. B. qwen" aria-label="Kennung für {s.key}" bind:value={newInstance[s.key]} />
            <button type="button" onclick={() => add(s.key)} disabled={!validInstanceId(newInstance[s.key] ?? '')}>Hinzufügen</button>
          </div>
        {/if}
      </section>
    {/each}

    <!-- Reguläre Parametergruppen als einklappbare Karten -->
    {#if groups.length}
      <div class="group-stack">
        {#each groups as g, idx (g.id)}
          {@const key = `group:${g.id}`}
          {@const open = isGroupOpen(key, defaultGroupOpen(g, idx))}
          {@const n = countChanges(g.params)}
          <section class="param-group" class:open aria-label={g.title}>
            <button type="button" class="group-head" aria-expanded={open} onclick={() => toggle(key, open)}>
              <span class="chev" aria-hidden="true"><Icon name="right" size={16} /></span>
              <span class="group-title-wrap"><span class="group-title">{g.title}</span>{#if g.hint}<span class="group-hint">{g.hint}</span>{/if}</span>
              <span class="grow"></span>
              {#if n > 0}<span class="chip warn">{n} geändert</span>{/if}
              <span class="count-pill">{g.params.length}</span>
            </button>
            {#if open}
              <div class="group-body">
                {#each g.params as p (p.key)}
                  <ParamRow def={p.def} isNew={p.is_new} set={p.key in values} value={values[p.key]} onchange={(v) => editor.set(p.key, v)} onreset={() => editor.reset(p.key)} />
                {/each}
              </div>
            {/if}
          </section>
        {/each}
      </div>
    {/if}

    <!-- Noch leere wiederholbare Abschnitte -->
    {#each shownIdleRepeated as s (s.key)}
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

    {#if !groups.length && !shownActiveRepeated.length && !shownIdleRepeated.length}
      <div class="empty">
        <p class="muted">{query ? `Kein Parameter passt zu „${query}“.` : changedOnly ? 'Kein Wert weicht von der Vorgabe der Engine ab.' : 'Keine Parameter für diese Auswahl.'}</p>
        {#if query || changedOnly}<button type="button" onclick={() => ((query = ''), (changedOnly = false))}>Filter zurücksetzen</button>{:else if !expert}<button type="button" onclick={() => (expert = true)}>Alle zeigen</button>{/if}
      </div>
    {/if}

    <p class="muted foot">
      Parameter aus der installierten Engine, Version {schema.version}.
      <button type="button" class="link" disabled={editor.loadingSchema} onclick={() => editor.draft && editor.loadSchema(editor.draft.engine_id, true)}>{editor.loadingSchema ? 'wird ermittelt …' : 'Neu ermitteln'}</button>
    </p>
  </div>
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
  .fold-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  .fold-btn {
    padding: 0 12px;
    font-size: 13px;
    color: var(--muted);
  }
  .fold-btn:hover:not(:disabled) {
    color: var(--text);
  }

  .rows {
    display: grid;
    gap: 14px;
  }
  .group-stack,
  .repeated-section {
    display: grid;
    gap: 12px;
  }

  /* Einklappbare Parametergruppe nach dem Vorbild von LM Studio */
  .param-group {
    border: 1px solid var(--line);
    border-radius: 16px;
    background: var(--surface-2);
    overflow: hidden;
  }
  .param-group.nested {
    border-radius: 14px;
  }
  .group-head {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    min-height: 48px;
    padding: 10px 16px;
    border-radius: 0;
    background: transparent;
    color: var(--text);
    text-align: left;
    white-space: normal;
  }
  .group-head:hover:not(:disabled) {
    background: var(--control-bg);
  }
  .param-group.nested .group-head {
    min-height: 44px;
    padding: 8px 14px;
  }
  .group-title {
    display: block;
    font-size: 14.5px;
    font-weight: 700;
    letter-spacing: -0.005em;
  }
  .group-title-wrap {
    display: block;
    min-width: 0;
  }
  .group-hint {
    display: block;
    font-size: 12.5px;
    font-weight: 400;
    color: var(--muted);
  }
  .param-group.nested .group-title {
    font-size: 13.5px;
  }
  .chev {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex: 0 0 auto;
    color: var(--muted);
    transition: transform var(--dur) ease, color var(--dur) ease;
  }
  .param-group.open > .group-head .chev,
  .instance-card.open > .instance-head .chev {
    transform: rotate(90deg);
    color: var(--text);
  }
  .count-pill {
    flex: 0 0 auto;
    min-width: 24px;
    padding: 2px 8px;
    border-radius: 999px;
    background: var(--surface);
    border: 1px solid var(--line);
    color: var(--muted);
    font-size: 12px;
    font-weight: 700;
    text-align: center;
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
  .group-body {
    border-top: 1px solid var(--line);
    background: var(--surface);
  }
  .group-body.single {
    border: 1px solid var(--line);
    border-radius: 14px;
    overflow: hidden;
  }

  /* Wiederholbare Abschnitte (z. B. Radiance models[...]) */
  .instance-card {
    border: 1px solid var(--line);
    border-radius: 18px;
    background: var(--surface-2);
    overflow: hidden;
  }
  .instance-head {
    display: flex;
    align-items: center;
    gap: 6px;
    padding-right: 8px;
  }
  .instance-toggle {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 50px;
    padding: 10px 12px 10px 16px;
    border-radius: 0;
    background: transparent;
    color: var(--text);
    text-align: left;
    white-space: normal;
  }
  .instance-toggle:hover:not(:disabled) {
    background: var(--control-bg);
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
  .instance-body {
    display: grid;
    gap: 10px;
    padding: 12px;
    border-top: 1px solid var(--line);
    background: var(--surface);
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

  /* Parameterzeilen innerhalb der einklappbaren Karten */
  .rows :global(.param) {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(220px, 300px);
    grid-template-rows: auto 1fr;
    align-items: start;
    column-gap: 24px;
    padding: 14px 18px;
    border-top: 1px solid var(--line);
    transition: background-color var(--dur) ease;
  }
  .rows :global(.group-body > .param:first-child) {
    border-top: 0;
  }
  .rows :global(.param:hover) {
    background: var(--surface-2);
  }
  .rows :global(.param.set) {
    border-left: 3px solid var(--amber);
    padding-left: 15px;
  }
  .rows :global(.param .head) {
    grid-column: 1;
    align-items: center;
    gap: 4px 8px;
  }
  .rows :global(.param .name) {
    font-size: 13.5px;
    font-weight: 700;
    color: var(--text);
  }
  .rows :global(.param.set .name) {
    color: var(--amber-text);
  }
  .rows :global(.param .default) {
    font-size: 12px;
    color: var(--muted);
  }
  .rows :global(.param .help) {
    grid-column: 1;
    margin: 5px 0 0;
    max-width: 66ch;
    font-size: 12.5px;
    line-height: 1.45;
  }
  .rows :global(.param .control) {
    grid-column: 2;
    grid-row: 1 / span 2;
    justify-content: flex-end;
    align-self: center;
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
    color: var(--muted);
  }
  .rows :global(.param .reset:hover:not(:disabled)) {
    background: var(--control-bg);
    color: var(--text);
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
  .foot {
    padding-top: 8px;
    font-size: 13px;
  }
  @media (max-width: 759.98px) {
    .rows :global(.param) {
      grid-template-columns: minmax(0, 1fr);
      row-gap: 10px;
      padding: 12px 14px;
    }
    .rows :global(.param.set) {
      padding-left: 11px;
    }
    .rows :global(.param .control) {
      grid-column: 1;
      grid-row: auto;
      align-self: stretch;
    }
  }
</style>
