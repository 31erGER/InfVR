<script lang="ts">
  // Templates (Spec v1.13 §4, CMD-010/AK6): links die Auswahl, rechts das geöffnete Template in
  // drei Reitern. Was sich ändert, merkt der Entwurf; gespeichert wird über die Leiste unten
  // (UI-012/AK7).
  import { tick } from 'svelte';
  import { displayName } from '../lib/folders';
  import { deleteWarning, modelName } from '../lib/gateway';
  import { groupStandards } from '../lib/standards';
  import { isRunning, stateLabel, store } from '../lib/store.svelte';
  import { transport } from '../lib/transport';
  import type { Folders, PresetGroup, ServerPreset } from '../lib/types';
  import Basics from './Basics.svelte';
  import Command from './Command.svelte';
  import Confirm from './Confirm.svelte';
  import { editor, type EditorPanel } from './draft.svelte';
  import { slotState } from './format';
  import Icon from './Icon.svelte';
  import Menu, { type MenuItem } from './Menu.svelte';
  import Params from './Params.svelte';
  import TemplateCompare from './TemplateCompare.svelte';
  import { starter } from './start.svelte';
  import { ui } from './state.svelte';

  const PANELS: Array<[EditorPanel, string]> = [
    ['basics', 'Grundlagen'],
    ['params', 'Parameter'],
    ['command', 'Befehl'],
  ];

  // Beim Öffnen ohne Auswahl das geladene, sonst das erste eigene, sonst das erste
  // Standard-Template; ein angefangenes bleibt.
  if (!store.selectedPresetId && !store.presetSeed && !(editor.draft && editor.isNew)) {
    const all = [...store.allPresets(), ...store.standards.map((s) => s.preset)];
    store.selectedPresetId = (all.find((p) => store.isActive(p)) ?? all[0])?.id ?? null;
  }
  $effect(() => editor.follow());
  $effect(() => {
    const engine = editor.draft?.engine_id;
    if (engine) void editor.loadSchema(engine, false);
  });
  $effect(() => editor.watch());

  let d = $derived(editor.draft);
  let query = $state('');
  let deleting = $state(false);
  let comparing = $state(false);
  let missing = $state(false);
  let startAfterSave = $state(false);
  let nameField: HTMLInputElement | undefined = $state();
  let folders = $state<Folders | null>(null);
  void store.attempt(() => transport.invoke<Folders>('folders.get')).then((f) => (folders = f ?? null));

  const fits = (p: ServerPreset, model: string) => {
    const q = query.trim().toLowerCase();
    return !q || `${p.name} ${modelName(p)} ${model}`.toLowerCase().includes(q);
  };
  const modelTitle = (g: PresetGroup) => (g.entry ? g.model : displayName(g.model));
  type ModelCard = { title: string; ref: string | null; presets: ServerPreset[] };
  // Gruppiert die gefilterten Modellkarten nach Engine; eine Karte mit Presets mehrerer
  // Engines wird je Engine aufgeteilt. Reihenfolge wie bei store.engines, Unbekannte zuletzt.
  const byEngine = (cards: ModelCard[]): Array<{ engine: string; cards: ModelCard[] }> =>
    [...store.engines.map((e) => e.id), ...cards.flatMap((c) => c.presets.map((p) => p.engine_id))]
      .filter((id, i, ids) => ids.indexOf(id) === i)
      .flatMap((engine) => {
        const cs = cards.flatMap((c) => {
          const presets = c.presets.filter((p) => p.engine_id === engine);
          return presets.length ? [{ title: c.title, ref: c.ref, presets }] : [];
        });
        return cs.length ? [{ engine, cards: cs }] : [];
      });
  let own = $derived(
    byEngine(
      store.presets
        .map((g) => ({ title: modelTitle(g), ref: g.presets[0]?.settings.model_ref ?? g.model, presets: g.presets.filter((p) => fits(p, modelTitle(g))) }))
        .filter((g) => g.presets.length),
    ),
  );
  let standards = $derived(
    byEngine(
      groupStandards(store.standards)
        .map((g) => ({ title: g.model, ref: g.ref, presets: g.standards.map((s) => s.preset).filter((p) => fits(p, g.model)) }))
        .filter((g) => g.presets.length),
    ),
  );
  const FEW = 3;
  const engineName = (id: string) => store.engines.find((e) => e.id === id)?.name ?? '';
  let ownTotal = $derived(own.reduce((n, g) => n + g.cards.reduce((m, c) => m + c.presets.length, 0), 0));
  let standardTotal = $derived(standards.reduce((n, g) => n + g.cards.reduce((m, c) => m + c.presets.length, 0), 0));
  let standardCards = $derived(standards.reduce((n, g) => n + g.cards.length, 0));
  let cardOpen = $state<Record<string, boolean>>({});
  let lastSelectedId = $state<string | null>(store.selectedPresetId);

  $effect(() => {
    const id = store.selectedPresetId;
    if (id === lastSelectedId) return;
    lastSelectedId = id;
    if (!id) return;
    for (const eg of own) for (const c of eg.cards) if (c.presets.some((p) => p.id === id)) cardOpen[`own:${eg.engine}:${c.ref}`] = true;
    for (const eg of standards) for (const c of eg.cards) if (c.presets.some((p) => p.id === id)) cardOpen[`std:${eg.engine}:${c.title}:${c.ref}`] = true;
  });

  function isOwnOpen(key: string): boolean {
    if (query.trim()) return true;
    if (key in cardOpen) return cardOpen[key];
    return true;
  }

  function isStandardOpen(key: string, presets: ServerPreset[]): boolean {
    if (query.trim()) return true;
    if (key in cardOpen) return cardOpen[key];
    return standardCards <= FEW || presets.some((p) => p.id === store.selectedPresetId);
  }

  function toggleCard(key: string, currentlyOpen: boolean) {
    cardOpen[key] = !currentlyOpen;
  }

  let changed = $derived(Object.keys(d?.settings.values ?? {}).length);
  let canCompare = $derived(store.allPresets().length + store.standards.length + (editor.dirty || editor.isNew ? 1 : 0) >= 2);
  let blocked = $derived(editor.deviations.length > 0 || store.state.state === 'stopping' || !d?.engine_id);
  let runMatches = $derived(!!d && store.run?.preset_id === d.id);
  let runSlot = $derived(runMatches ? slotState(store.state) : 'empty');

  async function start() {
    if (!d) return;
    if (editor.modelMissing && !missing) {
      missing = true;
      return;
    }
    missing = false;
    // Gespeicherte Templates starten mit dem, was zu sehen ist.
    if (editor.dirty && !editor.standard && !(await editor.save())) return;
    starter.start($state.snapshot(d) as ServerPreset);
  }
  async function restart() {
    if (!d || (editor.dirty && !editor.standard && !(await editor.save()))) return;
    await store.startPreset($state.snapshot(d) as ServerPreset);
  }
  function saveAs(andStart = false) {
    startAfterSave = andStart;
    editor.openSaveAs();
    void tick().then(() => nameField?.select());
  }
  async function submitSaveAs() {
    const saved = await editor.saveUnder();
    if (saved && startAfterSave) {
      startAfterSave = false;
      starter.start(saved);
    } else if (saved) {
      startAfterSave = false;
    }
  }

  let more = $derived.by((): MenuItem[] => [
    ...(editor.isNew ? [] : [{ label: 'Speichern unter …', icon: 'save' as const, hint: 'legt ein eigenes Template aus diesem Stand an', onselect: () => saveAs(false) }]),
    { label: 'Als Shell-Skript exportieren', icon: 'download', onselect: () => void editor.exportAs('shell_script') },
    { label: 'Als systemd-Dienst exportieren', icon: 'download', onselect: () => void editor.exportAs('systemd_unit') },
    { label: 'Als Konfigurationsdatei exportieren', icon: 'download', onselect: () => void editor.exportAs('engine_config') },
    ...(editor.isNew || editor.standard ? [] : [{ label: 'Löschen', icon: 'trash' as const, danger: true, onselect: () => (deleting = true) }]),
  ]);
</script>

{#snippet item(p: ServerPreset, lock: boolean)}
  <button type="button" class="item" aria-current={store.selectedPresetId === p.id ? 'true' : undefined} onclick={() => (store.selectedPresetId = p.id)}>
    <span class="item-top">
      <span class="title">{p.name}{#if lock}<Icon name="lock" size={13} />{/if}</span>
      {#if store.isActive(p)}<span class="chip ok">läuft</span>{/if}
    </span>
    <span class="sub">
      <span class="mono">{modelName(p) || 'ohne Modellnamen'}</span>
      {#if lock && store.engines.length > 1}<span class="dot-sep" aria-hidden="true">·</span><span>{engineName(p.engine_id)}</span>{/if}
      {#if p.default_for_model}<span class="chip" title="Startet, wenn für dieses Modell kein Template genannt ist">bevorzugt</span>{/if}
    </span>
  </button>
{/snippet}

{#snippet modelCard(key: string, title: string, ref: string | null, presets: ServerPreset[], lock: boolean, open: boolean)}
  {@const hasActive = presets.some((p) => store.isActive(p))}
  {@const hasSelected = presets.some((p) => p.id === store.selectedPresetId)}
  <div class="model-card" class:open class:has-selected={hasSelected}>
    <button type="button" class="model-head" title={ref ?? title} aria-expanded={open} onclick={() => toggleCard(key, open)}>
      <span class="chev" aria-hidden="true"><Icon name="right" size={15} /></span>
      <span class="model-title">{title}</span>
      {#if hasActive && !open}<span class="chip ok">läuft</span>{/if}
      <span class="count-pill">{presets.length}</span>
    </button>
    {#if open}
      <div class="model-items">
        {#each presets as p (p.id)}{@render item(p, lock)}{/each}
      </div>
    {/if}
  </div>
{/snippet}

{#if store.loaded && !store.engines.length}
  <!-- START-004: Ohne Engine gibt es keine Parameter; die Aktion führt zur Engine. -->
  <section class="card" data-testid="empty-editor">
    <div class="empty">
      <h2>Zuerst eine Engine</h2>
      <p class="muted">Ein Template besteht aus Engine, Modell und Einstellungen. Die Einstellungen liest InfVR aus der Engine.</p>
      <button class="primary" onclick={() => store.openSetup()}>Engine einrichten</button>
    </div>
  </section>
{:else}
  <div class="templates">
    <aside class="card list" aria-label="Templates">
      <div class="tools">
        <input type="search" placeholder="Templates suchen" aria-label="Templates suchen" bind:value={query} />
        <button class="icon" aria-label="Neues Template" title="Neues Template" onclick={() => (store.selectedPresetId = null)}><Icon name="plus" /></button>
      </div>
      <div class="scroll">
        {#if (d && editor.isNew) || own.length || store.presetErrors.length}
          <section class="tpl-section" aria-label="Eigene Templates" data-testid="own-templates">
            <div class="section-head">
              <span class="section-label">Eigene Templates</span>
              <span class="section-count">{ownTotal + (d && editor.isNew ? 1 : 0)}</span>
            </div>
            {#if d && editor.isNew}
              <div class="draft-card">
                <button type="button" class="item" aria-current="true">
                  <span class="item-top">
                    <span class="title">{d.name || 'Neues Template'}</span>
                    <span class="chip warn">Entwurf</span>
                  </span>
                  <span class="sub">noch nicht gespeichert</span>
                </button>
              </div>
            {/if}
            {#if own.length}
              <div class="card-stack">
                {#each own as eg (eg.engine)}
                  <div class="engine-group" data-testid="engine-group">
                    <div class="engine-head"><span class="engine-label">{engineName(eg.engine)}</span></div>
                    <div class="card-stack">
                      {#each eg.cards as c (c.ref)}
                        {@const key = `own:${eg.engine}:${c.ref}`}
                        {@render modelCard(key, c.title, c.ref, c.presets, false, isOwnOpen(key))}
                      {/each}
                    </div>
                  </div>
                {/each}
              </div>
            {/if}
            {#each store.presetErrors as e}<p class="error-text small">{e}</p>{/each}
          </section>
        {/if}
        {#if standards.length}
          <section class="tpl-section standards" aria-label="Standard-Templates" data-testid="standards">
            <div class="section-head">
              <span class="section-label">Standard-Templates</span>
              <span class="section-count">{standardTotal}</span>
            </div>
            <p class="muted section-hint">Fertige Einstellungen je Modell. „Speichern unter …“ macht daraus dein eigenes.</p>
            <div class="card-stack">
              {#each standards as eg (eg.engine)}
                <div class="engine-group" data-testid="engine-group">
                  <div class="engine-head"><span class="engine-label">{engineName(eg.engine)}</span></div>
                  <div class="card-stack">
                    {#each eg.cards as c (`${c.title} ${c.ref}`)}
                      {@const key = `std:${eg.engine}:${c.title}:${c.ref}`}
                      {@render modelCard(key, c.title, c.ref, c.presets, true, isStandardOpen(key, c.presets))}
                    {/each}
                  </div>
                </div>
              {/each}
            </div>
          </section>
        {/if}
        {#if query && !own.length && !standards.length}<p class="muted small none">Kein Template passt zu „{query}“.</p>{/if}
      </div>
      {#if folders}
        <p class="muted small where">Gespeichert in <span class="mono">{folders.templates}</span>. <button class="link" onclick={() => (store.navigate = { tab: 'settings' })}>Ordner ändern</button></p>
      {/if}
    </aside>

    {#if d}
      <section class="card detail" aria-label="Template {d.name}" data-testid="editor">
        <div class="head">
          {#if editor.standard}
            <h2 class="name">{d.name}</h2>
            <span class="chip" data-testid="standard-badge"><Icon name="lock" size={14} />Standard-Template</span>
          {:else}
            <input class="name" bind:value={d.name} aria-label="Name des Templates" />
          {/if}
          <span class="grow"></span>
          {#if canCompare}
            <button onclick={() => (comparing = true)} title="Mit einem anderen Template vergleichen"><Icon name="compare" size={18} />Vergleichen</button>
          {/if}
          {#if editor.running}
            <button onclick={() => store.stopServer()} disabled={store.state.state === 'stopping'}><Icon name="stop" size={18} />Stopp</button>
          {:else}
            <button class="primary" onclick={start} disabled={blocked}><Icon name="play" size={18} />Starten</button>
          {/if}
          <Menu label="Weitere Aktionen für das Template" items={more} />
        </div>

        {#if runSlot === 'loading' || runSlot === 'stopping'}
          {@const stage = store.state.state === 'starting' ? store.state.stage : stateLabel(store.state)}
          <div class="banner" role="status" data-testid="template-run-status">
            <p class="grow"><strong>{runSlot === 'loading' ? 'Modell wird geladen' : 'Modell wird beendet'}</strong> · {stage}</p>
            <button onclick={() => ui.go('server')}>Ausgabe ansehen</button>
          </div>
        {:else if runSlot === 'crashed' && store.state.state === 'crashed'}
          <div class="banner error" role="alert" data-testid="template-run-status">
            <p class="grow"><strong>{stateLabel(store.state)}:</strong> <span class="mono">{store.state.last_error}</span></p>
            <button onclick={() => ui.go('server')}>Ausgabe ansehen</button>
          </div>
        {/if}

        {#if editor.standard}
          {@const s = editor.standard}
          <div class="about" data-testid="standard-about">
            {#if s.purpose}<p>{s.purpose}</p>{/if}
            <p class="muted">
              {#if modelName(d)}Clients erreichen es als <span class="mono">{modelName(d)}</span>.
              {:else if s.taken_by}Nicht per Anfrage erreichbar: Den Modellnamen „{s.model_name}“ trägt schon „{s.taken_by}“.{/if}
              {#if !s.checked}Die Werte sind auf diesem Rechner noch nicht geprüft.{/if}
            </p>
            <details>
              <summary>Herkunft der Werte</summary>
              <p class="muted small">{s.source}</p>
              {#each s.notes as n}<p class="muted small">{n}</p>{/each}
            </details>
          </div>
        {/if}

        {#if editor.schemaError}<p class="banner error"><span>{editor.schemaError} Ein Start ist nur über Freitext-Argumente möglich.</span></p>{/if}
        {#if editor.schema?.schema.source === 'help_output_fallback'}
          <p class="banner warn"><span>Die Parameter stammen aus der Hilfeausgabe der Engine, weil das genaue Auslesen gescheitert ist. Typen und Vorgaben können fehlen.</span></p>
        {/if}
        {#if editor.schema?.changes}
          {@const c = editor.schema.changes}
          <div class="banner">
            <p><strong>Engine geändert: {c.old_version} auf {c.new_version}.</strong> {c.diff.added.length} Parameter neu, {c.diff.removed.length} entfallen, {c.diff.changed.length} geändert.
              {#if c.diff.added.length}<span class="mono">Neu: {c.diff.added.join(', ')}</span>{/if}</p>
          </div>
        {/if}
        {#if editor.deviations.length}
          <div class="banner warn deviations" data-testid="deviations">
            <p><strong>{editor.deviations.length === 1 ? 'Ein Wert passt' : `${editor.deviations.length} Werte passen`} nicht mehr zur Engine.</strong> Entscheide je Wert, dann lässt sich das Template starten.</p>
            {#each editor.deviations as v (v.path)}
              <div class="dev">
                <span class="mono">{v.path}</span>
                <span>{v.kind.kind === 'removed' ? 'entfallen' : v.kind.kind === 'renamed' ? `heißt jetzt ${v.kind.to}` : v.kind.reason}</span>
                <span class="grow"></span>
                {#if v.kind.kind === 'renamed'}
                  {@const to = v.kind.to}
                  <button onclick={() => editor.resolve(v.path, { action: 'rename', to })}>Übernehmen</button>
                {:else}
                  <button onclick={() => editor.resolve(v.path, { action: 'remove' })}>Entfernen</button>
                {/if}
                <Menu
                  label="Weitere Wege für {v.path}"
                  items={[
                    { label: 'Als Freitext-Argument behalten', onselect: () => void editor.resolve(v.path, { action: 'move_to_raw' }) },
                    ...(v.kind.kind === 'renamed' ? [{ label: 'Entfernen', danger: true, onselect: () => void editor.resolve(v.path, { action: 'remove' }) }] : []),
                  ]}
                />
              </div>
            {/each}
          </div>
        {/if}
        {#each editor.exportNotes as n}<p class="warn-text small">{n}</p>{/each}

        <div class="tabline" role="tablist" aria-label="Teile des Templates">
          {#each PANELS as [id, label]}
            <button role="tab" aria-selected={editor.panel === id} onclick={() => (editor.panel = id)}>{label}{#if id === 'params' && changed}<span class="muted">&nbsp;{changed}<span class="word">&nbsp;gesetzt</span></span>{/if}</button>
          {/each}
        </div>
        <div class="panel">
          {#if editor.panel === 'basics'}<Basics />
          {:else if editor.panel === 'params'}<Params />
          {:else}<Command />{/if}
        </div>

        {#if editor.dirty || editor.pendingRestart || editor.isNew}
          <div class="savebar" role="region" aria-label="Änderungen" data-testid="savebar">
            <span class="grow">
              {editor.standard && editor.dirty ? 'Geändert. Das Standard-Template selbst bleibt, wie es ist.' : editor.isNew ? 'Noch nicht gespeichert' : editor.dirty ? 'Ungespeicherte Änderungen' : 'Gespeicherte Änderungen gelten erst nach einem Neustart.'}
            </span>
            {#if editor.dirty || editor.isNew}<button class="veil" onclick={() => editor.discard()}>Verwerfen</button>{/if}
            {#if editor.running && editor.pendingRestart}<button class="veil" onclick={restart}>{editor.dirty && !editor.standard ? 'Speichern und neu starten' : 'Neu starten'}</button>{/if}
            {#if editor.standard && editor.dirty}
              <button class="veil" onclick={() => saveAs(false)}>Speichern unter …</button>
              <button class="solid" onclick={() => saveAs(true)} disabled={blocked}>Speichern &amp; starten</button>
            {:else if editor.dirty || editor.isNew}<button class="solid" onclick={() => editor.save()} disabled={editor.saving || !d.name.trim()}>Speichern</button>{/if}
          </div>
        {/if}
      </section>
    {/if}
  </div>
{/if}

{#if editor.saveAs}
  <div class="scrim">
    <div class="dialog float" role="dialog" aria-modal="true" aria-label="Speichern unter" data-testid="save-as">
    <form
      onsubmit={(e) => {
        e.preventDefault();
        void submitSaveAs();
      }}
    >
      <h2>{startAfterSave ? 'Als eigenes Template speichern und starten' : 'Als eigenes Template speichern'}</h2>
      <label class="field"><span>Name</span><input bind:this={nameField} bind:value={editor.saveAs.name} /></label>
      <label class="field"><span>Modellname in der Anfrage</span><input class="mono" bind:value={editor.saveAs.modelName} placeholder="wird beim Speichern vergeben" /></label>
      {#if editor.standard && editor.saveAs.modelName.trim() === editor.standard.model_name && !editor.standard.taken_by}
        <p class="muted small">Clients fragen „{editor.standard.model_name}“ weiter an und bekommen dann dein Template statt des Standard-Templates.</p>
      {/if}
      {#if editor.saveAsError}<p class="error-text" data-testid="save-as-error">{editor.saveAsError}</p>{/if}
      <div class="actions">
        <button type="button" class="ghost" onclick={() => ((editor.saveAs = null), (startAfterSave = false))}>Abbrechen</button>
        <button class="primary" disabled={!editor.saveAs.name.trim()}>{startAfterSave ? 'Speichern & starten' : 'Speichern'}</button>
      </div>
    </form>
    </div>
  </div>
{/if}
{#if editor.asking}
  <Confirm title="Änderungen verwerfen?" text="„{d?.name}“ hat ungespeicherte Änderungen." confirm="Verwerfen" danger onconfirm={() => editor.leave()} oncancel={() => editor.stay()} />
{/if}
{#if deleting && d}
  <Confirm
    title="Template löschen?"
    text={deleteWarning(d)}
    confirm="Löschen"
    danger
    onconfirm={() => {
      deleting = false;
      void editor.remove();
    }}
    oncancel={() => (deleting = false)}
  />
{/if}
{#if missing && editor.modelItem}
  <Confirm title="Trotzdem starten?" text="Das Modell „{editor.modelItem.name}“ wurde nicht gefunden. Die Engine meldet dann selbst, was fehlt." confirm="Starten" onconfirm={start} oncancel={() => (missing = false)} />
{/if}
{#if comparing && d}
  <TemplateCompare initialLeft={$state.snapshot(d) as ServerPreset} leftUnsaved={editor.dirty || editor.isNew} onclose={() => (comparing = false)} />
{/if}

<style>
  .templates {
    display: grid;
    grid-template-columns: 320px minmax(0, 1fr);
    gap: var(--gap);
    height: 100%;
    min-height: 480px;
  }
  .list {
    display: flex;
    flex-direction: column;
    gap: 0;
    min-height: 0;
    padding: 0;
    overflow: hidden;
  }
  .tools {
    display: flex;
    gap: 8px;
    padding: 16px 14px 12px;
    border-bottom: 1px solid var(--line);
  }
  .tools input {
    flex: 1;
    min-width: 0;
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow: auto;
    padding: 14px;
    display: flex;
    flex-direction: column;
    gap: 18px;
  }
  .tpl-section {
    display: grid;
    gap: 10px;
  }
  .tpl-section + .tpl-section {
    padding-top: 16px;
    border-top: 1px solid var(--line);
  }
  .section-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 0 2px;
  }
  .section-label {
    font-size: 11px;
    font-weight: 800;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--muted);
  }
  .section-count {
    font-size: 11px;
    font-weight: 700;
    color: var(--muted);
    padding: 1px 8px;
    border-radius: 999px;
    background: var(--surface-2);
  }
  .section-hint {
    padding: 0 2px;
    font-size: 12px;
    line-height: 1.4;
  }
  .card-stack {
    display: grid;
    gap: 10px;
  }
  .engine-group {
    display: grid;
    gap: 8px;
  }
  .engine-group + .engine-group {
    border-top: 1px solid var(--line);
    margin-top: 4px;
    padding-top: 12px;
  }
  .engine-head {
    padding: 0 2px;
  }
  .engine-label {
    font-size: 11px;
    font-weight: 800;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--muted);
  }
  .draft-card {
    border: 1px dashed var(--field-border);
    border-radius: 14px;
    overflow: hidden;
    background: var(--surface-2);
  }
  .model-card {
    border: 1px solid var(--line);
    border-radius: 14px;
    background: var(--surface-2);
    overflow: hidden;
    transition: border-color var(--dur) ease;
  }
  .model-card.has-selected {
    border-color: var(--field-border);
  }
  .model-head {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    min-height: 42px;
    padding: 8px 12px;
    border-radius: 0;
    background: transparent;
    color: var(--text);
    font-weight: 700;
    font-size: 13px;
    text-align: left;
    white-space: normal;
  }
  .model-head:hover:not(:disabled) {
    background: var(--control-bg);
  }
  .chev {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex: 0 0 auto;
    color: var(--muted);
    transition: transform var(--dur) ease, color var(--dur) ease;
  }
  .model-card.open .chev {
    transform: rotate(90deg);
    color: var(--text);
  }
  .model-title {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
    line-height: 1.3;
  }
  .count-pill {
    flex: 0 0 auto;
    min-width: 22px;
    padding: 1px 7px;
    border-radius: 999px;
    background: var(--surface);
    border: 1px solid var(--line);
    color: var(--muted);
    font-size: 11px;
    font-weight: 700;
    text-align: center;
  }
  .model-items {
    display: grid;
    border-top: 1px solid var(--line);
    background: var(--surface);
  }
  .item {
    position: relative;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 4px;
    width: 100%;
    min-height: 52px;
    padding: 9px 12px 9px 14px;
    border-radius: 0;
    background: transparent;
    color: var(--text);
    text-align: left;
    white-space: normal;
  }
  .model-items .item + .item {
    border-top: 1px solid var(--line);
  }
  .item:hover:not(:disabled) {
    background: var(--surface-2);
  }
  .item[aria-current='true'] {
    background: var(--selected-bg);
    color: var(--selected-text);
  }
  .item[aria-current='true']::before {
    content: '';
    position: absolute;
    left: 0;
    top: 6px;
    bottom: 6px;
    width: 3px;
    border-radius: 0 3px 3px 0;
    background: var(--focus);
  }
  .item-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    width: 100%;
  }
  .title {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 13.5px;
    font-weight: 700;
    overflow-wrap: anywhere;
    line-height: 1.3;
  }
  .sub {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 6px;
    font-size: 12px;
    font-weight: 500;
    color: var(--muted);
    line-height: 1.3;
  }
  .dot-sep {
    color: var(--muted);
  }
  .item[aria-current='true'] .sub {
    color: var(--selected-text);
  }
  .small {
    font-size: 13px;
  }
  .none {
    padding: 12px 4px;
  }
  .where {
    padding: 10px 14px 12px;
    border-top: 1px solid var(--line);
    font-size: 12px;
    overflow-wrap: anywhere;
  }
  .where .link {
    font-size: inherit;
  }

  .detail {
    display: flex;
    flex-direction: column;
    gap: 14px;
    min-height: 0;
    padding-bottom: 0;
    overflow: hidden;
  }
  .detail > :global(*) {
    flex: 0 0 auto;
  }
  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
  }
  .name {
    font-size: 21px;
    font-weight: 800;
    letter-spacing: -0.01em;
    overflow-wrap: anywhere;
  }
  .detail .head input.name {
    flex: 1 1 240px;
    min-width: 0;
    font-size: 21px;
    font-weight: 800;
    margin-left: -14px;
    border-color: transparent;
    background: none;
  }
  .templates .detail .head input.name:hover,
  .templates .detail .head input.name:focus {
    border-color: var(--field-border);
    background: var(--field-bg);
  }
  .about {
    display: grid;
    gap: 4px;
    max-width: 78ch;
  }
  .deviations {
    display: grid;
  }
  .dev {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 12px;
  }
  .detail .tabline {
    border-bottom: 1px solid var(--line);
  }
  .detail > .panel {
    flex: 1 1 0;
    min-height: 0;
    margin: 0 calc(var(--pad-tile) * -1);
    padding: 6px var(--pad-tile) var(--pad-tile);
    overflow: auto;
  }
  .savebar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    margin: 0 -12px 12px;
    padding: 8px 8px 8px 20px;
    border-radius: 24px;
    background: var(--rail-bg);
    color: var(--rail-on-text);
    font-weight: 600;
  }
  .savebar .veil {
    background: none;
    color: var(--rail-on-text);
  }
  .savebar .veil:hover {
    background: var(--rail-on);
  }
  .savebar .solid {
    background: var(--rail-on-text);
    color: var(--rail-bg);
  }
  .savebar .solid:disabled {
    opacity: 0.5;
  }
  .savebar :focus-visible {
    outline-color: var(--rail-on-text);
  }
  form {
    display: grid;
    gap: 14px;
  }
  .field {
    display: grid;
    gap: 6px;
    font-weight: 700;
  }
  .field input {
    width: 100%;
  }

  @media (max-width: 1023.98px) {
    .templates {
      grid-template-columns: minmax(0, 1fr);
      height: auto;
    }
    .scroll {
      max-height: 300px;
    }
    .detail {
      overflow: visible;
    }
    .detail > .panel {
      flex: 0 0 auto;
      overflow: visible;
    }
    .savebar {
      position: sticky;
      bottom: 12px;
    }
  }
  @media (max-width: 479.98px) {
    .word {
      display: none;
    }
    .savebar {
      justify-content: flex-end;
      padding: 12px;
    }
    .savebar .grow {
      flex: 1 1 100%;
      padding: 0 8px;
    }
    /* „Speichern und neu starten“ über den beiden kurzen */
    .savebar .veil + .veil {
      order: -1;
      flex: 1 1 100%;
    }
    .savebar .grow:has(~ .veil + .veil) {
      order: -2;
    }
    .detail .head input.name {
      font-size: 18px;
      text-overflow: ellipsis;
    }
  }
</style>
