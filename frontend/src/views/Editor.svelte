<script lang="ts">
  // Parameter-Editor (D2): alle Flags der Engine gruppiert, durchsuchbar, typgerecht
  // einstellbar; Live-Vorschau des Befehls und Bearbeitung in beide Richtungen.
  import { tick, untrack } from 'svelte';
  import {
    differingServerSettings,
    filterGroups,
    instanceBlocks,
    removeInstance,
    repeatableSections,
    validInstanceId,
    type InstanceRef,
  } from '../lib/params';
  import { aliasesFromText, aliasesText, deleteWarning, modelName } from '../lib/gateway';
  import { savedAs, suggestSaveAs, type SaveAs } from '../lib/standards';
  import { isRunning, store } from '../lib/store.svelte';
  import { transport } from '../lib/transport';
  import type {
    Deviation,
    Export,
    ExportKind,
    Preview,
    SchemaResponse,
    ServerPreset,
  } from '../lib/types';
  import Lock from './Lock.svelte';
  import ParamRow from './ParamRow.svelte';
  import VramPanel from './VramPanel.svelte';
  import ModelPicker from './ModelPicker.svelte';
  import GuardPicker from './GuardPicker.svelte';

  const EXPERT_KEY = 'infvr.expert';

  let draft = $state<ServerPreset | null>(null);
  let saved = $state<string>('');
  let schema = $state<SchemaResponse | null>(null);
  let schemaError = $state<string | null>(null);
  let loadingSchema = $state(false);
  let query = $state('');
  let changedOnly = $state(false);
  let expert = $state(readExpert());
  let preview = $state<Preview | null>(null);
  let previewError = $state<string | null>(null);
  let deviations = $state<Deviation[]>([]);
  let commandText = $state('');
  let commandError = $state<string | null>(null);
  let editingCommand = $state(false);
  // FLAG-010/AK5: bei Engines mit Konfigurationsdatei wird deren Text bearbeitet
  let configText = $state('');
  let configError = $state<string | null>(null);
  let editingConfig = $state(false);

  function readExpert(): boolean {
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

  // Gewähltes Preset laden bzw. neues anlegen. Hängt nur von der Auswahl und der
  // Presetliste ab, nicht vom Entwurf selbst.
  $effect(() => {
    const id = store.selectedPresetId;
    const found = store.findPreset(id);
    const copy = found ? (structuredClone($state.snapshot(found)) as ServerPreset) : null;
    untrack(() => {
      draft = copy ?? blank();
      saved = copy ? JSON.stringify(copy) : '';
      if (saveAs && saveAsFor !== draft.id) saveAs = null;
    });
  });

  /** gewähltes Standard-Template: unveränderlich, nur über „Speichern unter …“ abzuwandeln (CMD-010/AK3) */
  let standard = $derived(store.standards.find((s) => s.preset.id === draft?.id) ?? null);
  /** offene Eingabe zu „Speichern unter …“ */
  let saveAs = $state<SaveAs | null>(null);
  let saveAsName: HTMLInputElement | undefined = $state();
  let saveAsError = $state<string | null>(null);

  function blank(): ServerPreset {
    // MDL-011/AK2: „Preset anlegen“ im Katalog belegt Modell und Engine vor.
    const seed = store.presetSeed;
    store.presetSeed = null;
    return {
      id: crypto.randomUUID(),
      name: 'Neues Template',
      engine_id: seed?.engine_id ?? store.engines[0]?.id ?? '',
      settings: {
        model_ref: seed?.model_ref ?? null,
        model_entry: seed?.model_entry,
        values: {},
        env: {},
        raw_extra: [],
        secret_env: {},
      },
      schema_version_snapshot: '',
      updated_at: '',
    };
  }

  // Schema der gewählten Engine (aus dem Zwischenspeicher oder neu ermittelt).
  $effect(() => {
    const engine = draft?.engine_id;
    if (engine) void loadSchema(engine, false);
  });

  async function loadSchema(id: string, refresh: boolean) {
    loadingSchema = true;
    schemaError = null;
    try {
      schema = await transport.invoke<SchemaResponse>('engines.schema', { id, refresh });
      if (draft) draft.schema_version_snapshot = schema.version;
    } catch (e) {
      schemaError = (e as Error).message;
      schema = null;
    } finally {
      loadingSchema = false;
    }
  }

  // Vorschau und Prüfung bei jeder Änderung (FLAG-006/AK1, FLAG-009).
  $effect(() => {
    if (!draft || !schema) return;
    const snapshot = $state.snapshot(draft);
    const timer = setTimeout(async () => {
      try {
        preview = await transport.invoke<Preview>('command.preview', { preset: snapshot });
        previewError = null;
        if (!editingCommand) commandText = preview.line;
        if (!editingConfig) configText = preview.config_file ?? '';
      } catch (e) {
        previewError = (e as Error).message;
      }
      deviations = await transport.invoke<Deviation[]>('presets.check', { preset: snapshot }).catch(() => []);
    }, 120);
    return () => clearTimeout(timer);
  });

  let values = $derived(draft?.settings.values ?? {});
  let groups = $derived(schema ? filterGroups(schema.grouping, schema.schema, values, { query, changedOnly, expert }) : []);
  let added = $state<InstanceRef[]>([]);
  let newInstance = $state<Record<string, string>>({});
  let blocks = $derived(schema ? instanceBlocks(schema.schema, values, added) : []);
  let unsaved = $derived(draft ? JSON.stringify(draft) !== saved : false);
  let runningThis = $derived(isRunning(store.state) && store.run?.preset_id === draft?.id);
  let pendingRestart = $derived(
    runningThis && draft !== null && JSON.stringify(draft.settings) !== JSON.stringify(store.run?.settings),
  );
  let duplicates = $derived.by(() => {
    if (!draft) return [];
    const set = new Set(Object.keys(draft.settings.values));
    return draft.settings.raw_extra.filter((t) => t.startsWith('-') && set.has(t.split('=')[0]));
  });

  function setValue(key: string, value: unknown) {
    if (draft) draft.settings.values[key] = value;
  }

  function addInst(section: string) {
    const instance = (newInstance[section] ?? '').trim();
    if (!validInstanceId(instance)) return;
    added = [...added, { section, instance }];
    newInstance[section] = '';
  }

  function removeInst(section: string, instance: string) {
    if (!draft) return;
    draft.settings.values = removeInstance(draft.settings.values, section, instance);
    added = added.filter((a) => !(a.section === section && a.instance === instance));
  }

  function reset(key: string) {
    if (draft) delete draft.settings.values[key];
  }

  async function resolve(path: string, resolution: unknown) {
    if (!draft) return;
    const updated = await store.attempt(() =>
      transport.invoke<ServerPreset>('presets.resolve', { preset: $state.snapshot(draft), path, resolution }),
    );
    if (updated) draft = updated;
  }

  async function applyCommand() {
    if (!draft) return;
    try {
      const settings = await transport.invoke<ServerPreset['settings']>('command.parse', {
        engine_id: draft.engine_id,
        line: commandText,
      });
      draft.settings = settings;
      commandError = null;
      editingCommand = false;
    } catch (e) {
      // FLAG-010/AK3: bisherige Werte bleiben, die Meldung nennt die Position.
      commandError = (e as Error).message;
    }
  }

  async function applyConfig() {
    if (!draft) return;
    try {
      // Der Dienst behält alles außer den Werten und lässt geheime Verweise Verweise.
      const settings = await transport.invoke<ServerPreset['settings']>('config.parse', {
        engine_id: draft.engine_id,
        text: configText,
        settings: $state.snapshot(draft.settings),
      });
      draft.settings = settings;
      configError = null;
      editingConfig = false;
    } catch (e) {
      // FLAG-010/AK3, AK5: bisherige Werte bleiben, die Meldung nennt die Zeile.
      configError = (e as Error).message;
    }
  }

  function discardConfig() {
    editingConfig = false;
    configText = preview?.config_file ?? '';
    configError = null;
  }

  async function save() {
    if (!draft) return;
    const r = await store.attempt(() => transport.invoke('presets.save', { preset: $state.snapshot(draft) }));
    // abgelehnt, etwa wegen eines vergebenen Modellnamens: Die Eingaben bleiben stehen.
    if (r === undefined) return;
    saved = JSON.stringify(draft);
    store.selectedPresetId = draft.id;
    await store.refreshPresets();
  }

  // CMD-004/AK2: ein neues Template aus dem angezeigten Stand, mit Name und Modellnamen.
  let saveAsFor = '';
  function openSaveAs() {
    if (!draft) return;
    saveAsFor = draft.id;
    saveAsError = null;
    saveAs = suggestSaveAs(draft, standard, store.allPresets());
    void tick().then(() => saveAsName?.select());
  }

  async function saveUnder(e: SubmitEvent) {
    e.preventDefault();
    if (!draft || !saveAs?.name.trim()) return;
    const preset = savedAs($state.snapshot(draft) as ServerPreset, saveAs, crypto.randomUUID());
    const r = await store.attempt(() => transport.invoke('presets.save', { preset }));
    if (r === undefined) {
      // etwa ein vergebener Modellname: Die Eingaben bleiben stehen.
      saveAsError = store.error;
      return;
    }
    saveAs = null;
    await store.refreshPresets();
    store.selectedPresetId = preset.id;
  }

  async function remove() {
    // CMD-008/AK4: beim bevorzugten Template mit Hinweis auf die Folgen
    if (!draft || !confirm(deleteWarning(draft))) return;
    await store.attempt(() => transport.invoke('presets.delete', { id: draft!.id }));
    store.selectedPresetId = null;
    await store.refreshPresets();
  }

  async function start() {
    if (!draft) return;
    if (modelMissing && !confirm(`Das Modell „${modelItem!.name}“ wurde nicht gefunden. Trotzdem starten?`)) return;
    await store.startPreset(draft);
  }

  // Geheime Umgebungsvariablen schreiben sich `NAME=@geheim:name` (FLAG-011).
  const SECRET_PREFIX = '@geheim:';

  function envText(): string {
    const plain = Object.entries(draft?.settings.env ?? {}).map(([k, v]) => `${k}=${v}`);
    const secret = Object.entries(draft?.settings.secret_env ?? {}).map(([k, n]) => `${k}=${SECRET_PREFIX}${n}`);
    return [...plain, ...secret].join('\n');
  }

  // MDL-013/AK4: Ist das Modell des zugeordneten Eintrags nicht auffindbar, wird vor dem
  // Start gewarnt und das Neuzuweisen angeboten.
  let modelItem = $derived(
    draft?.settings.model_entry ? (store.catalog?.items.find((i) => i.entry.id === draft!.settings.model_entry) ?? null) : null,
  );
  let modelMissing = $derived(modelItem !== null && modelItem.state !== 'present');

  function setModel(modelRef: string | null, modelEntry: string | null) {
    if (!draft) return;
    draft.settings.model_ref = modelRef;
    if (modelEntry) draft.settings.model_entry = modelEntry;
    else delete draft.settings.model_entry;
  }

  // GW-003/AK1: Der erste Name ist der Modellname, die übrigen gelten zusätzlich.
  function setNames(first: string, more: string) {
    if (draft) draft.aliases = aliasesFromText(`${first} ${more}`);
  }

  // FLAG-011/AK2: Kopieren mit geheimen Werten nur nach ausdrücklicher Bestätigung.
  async function copyWithSecrets() {
    if (!draft || !confirm('Befehl mit geheimen Werten im Klartext in die Zwischenablage kopieren?')) return;
    const revealed = await store.attempt(() =>
      transport.invoke<Preview>('command.preview', { preset: $state.snapshot(draft), reveal: true }),
    );
    if (revealed) await navigator.clipboard.writeText(revealed.line);
  }

  // CMD-006, CMD-007: Export als Dateien zum Herunterladen.
  let exportNotes = $state<string[]>([]);
  async function exportAs(kind: ExportKind) {
    if (!draft) return;
    const result = await store.attempt(() =>
      transport.invoke<Export>('presets.export', { preset: $state.snapshot(draft), kind }),
    );
    if (!result) return;
    exportNotes = result.notes;
    for (const file of result.files) {
      const url = URL.createObjectURL(new Blob([file.content], { type: 'text/plain' }));
      const a = document.createElement('a');
      a.href = url;
      a.download = file.name;
      a.click();
      URL.revokeObjectURL(url);
    }
  }

  function setEnv(text: string) {
    if (!draft) return;
    const env: Record<string, string> = {};
    const secret: Record<string, string> = {};
    for (const line of text.split('\n')) {
      const i = line.indexOf('=');
      if (i <= 0) continue;
      const name = line.slice(0, i).trim();
      const value = line.slice(i + 1);
      if (value.startsWith(SECRET_PREFIX)) secret[name] = value.slice(SECRET_PREFIX.length).trim();
      else env[name] = value;
    }
    draft.settings.env = env;
    draft.settings.secret_env = secret;
  }
</script>

{#if store.loaded && !store.engines.length}
  <!-- START-004: Ohne Engine gibt es keine Parameter; die Aktion führt zur Engine. -->
  <section class="card empty" data-testid="empty-editor">
    <p>Noch ist keine Engine eingerichtet; ihre Einstellungen füllen dieses Template.</p>
    <div class="row">
      <button class="primary" onclick={() => store.openSetup()}>Engine einrichten</button>
    </div>
  </section>
{:else if draft}
  <section class="editor">
    <div class="card top">
      <div class="row">
        {#if standard}
          <h2 class="title fixed">{draft.name}</h2>
          <span class="badge" data-testid="standard-badge"><Lock /> Standard-Template</span>
          {#if unsaved}<span class="changed">geändert</span>{/if}
          <span class="grow"></span>
        {:else}
          <input class="title" bind:value={draft.name} aria-label="Name des Templates" />
          {#if unsaved}<span class="changed">ungespeichert</span>{/if}
          <span class="grow"></span>
          <button onclick={save} disabled={!unsaved}>Speichern</button>
        {/if}
        {#if store.selectedPresetId === draft.id}
          <button onclick={openSaveAs} aria-expanded={saveAs !== null}>Speichern unter …</button>
        {/if}
        <button onclick={() => (store.selectedPresetId === draft?.id ? (draft = JSON.parse(saved)) : null)} disabled={!unsaved}>Verwerfen</button>
        {#if store.selectedPresetId === draft.id && !standard}
          <button class="danger" onclick={remove}>Löschen</button>
        {/if}
        <select
          class="export"
          aria-label="Exportieren"
          onchange={(e) => {
            const el = e.currentTarget as HTMLSelectElement;
            if (el.value) void exportAs(el.value as ExportKind);
            el.value = '';
          }}
        >
          <option value="">Exportieren …</option>
          <option value="shell_script">als Shell-Skript</option>
          <option value="systemd_unit">als systemd-Dienst</option>
          <option value="engine_config">als Konfigurationsdatei der Engine</option>
        </select>
        <button class="primary" onclick={start} disabled={deviations.length > 0 || !schema || store.state.state === 'stopping'}>
          {isRunning(store.state) ? 'Neu starten' : 'Starten'}
        </button>
      </div>
      {#if saveAs}
        <form class="save-as" onsubmit={saveUnder} aria-label="Speichern unter" data-testid="save-as">
          <label>Name des neuen Templates
            <input bind:this={saveAsName} bind:value={saveAs.name} />
          </label>
          <label>Modellname in der Anfrage
            <input class="mono" bind:value={saveAs.modelName} placeholder="wird beim Speichern vergeben" />
          </label>
          <div class="row">
            <button type="submit" class="primary" disabled={!saveAs.name.trim()}>Als eigenes Template speichern</button>
            <button type="button" onclick={() => (saveAs = null)}>Abbrechen</button>
          </div>
          {#if standard && saveAs.modelName.trim() === standard.model_name && !standard.taken_by}
            <p class="muted small">Clients fragen „{standard.model_name}“ weiter an und bekommen dann dein Template statt des Standard-Templates.</p>
          {/if}
          {#if saveAsError}<p class="error-text small" data-testid="save-as-error">{saveAsError}</p>{/if}
        </form>
      {/if}
      {#if standard}
        <!-- CMD-010/AK6: Zweck und Prüfstand sichtbar, die Herkunft eingeklappt -->
        <div class="about" data-testid="standard-about">
          {#if standard.purpose}<p>{standard.purpose}</p>{/if}
          <p class="muted small">
            Dieses Template bleibt unverändert. Du kannst Werte ändern und damit starten; behalten kannst du sie mit „Speichern unter …“.
            {#if !standard.checked}Die Werte sind auf diesem Rechner noch nicht geprüft.{/if}
          </p>
          <p class="small">
            {#if modelName(draft)}Modellname in der Anfrage: <span class="mono">{modelName(draft)}</span>
            {:else if standard.taken_by}Nicht per Anfrage erreichbar: Den Modellnamen „{standard.model_name}“ trägt schon „{standard.taken_by}“.{/if}
          </p>
          <details>
            <summary class="small">Herkunft der Werte</summary>
            <p class="muted small">{standard.source}</p>
            {#each standard.notes as n}<p class="muted small">{n}</p>{/each}
          </details>
        </div>
      {/if}
      <div class="row fields">
        <label>Engine
          <select bind:value={draft.engine_id} disabled={standard !== null}>
            {#each store.engines as e}<option value={e.id}>{e.name} · {e.kind} {e.detected_version}</option>{/each}
          </select>
        </label>
        <div class="grow model-field">
          <span>Modell, das geladen wird</span>
          <ModelPicker engineId={draft.engine_id} modelRef={draft.settings.model_ref ?? null} modelEntry={draft.settings.model_entry} onchange={setModel} />
        </div>
        <button onclick={() => draft && loadSchema(draft.engine_id, true)} disabled={loadingSchema}>
          {loadingSchema ? 'ermittelt …' : 'Nach neuen Parametern suchen'}
        </button>
      </div>
      <!-- CMD-008, GW-003, GW-013/AK2: Erreichbarkeit über den Modell-Endpunkt -->
      {#if !standard}
      <div class="row fields" data-testid="endpoint-fields">
        <label class="grow">Modellname in der Anfrage
          <input
            class="mono"
            value={modelName(draft)}
            placeholder="wird beim Speichern vergeben"
            onchange={(e) => setNames((e.currentTarget as HTMLInputElement).value, aliasesText(draft?.aliases?.slice(1)))}
          />
        </label>
        <label class="grow">Weitere Modellnamen
          <input
            class="mono"
            value={aliasesText(draft.aliases?.slice(1))}
            placeholder="z. B. coder, schnell"
            onchange={(e) => draft && setNames(modelName(draft), (e.currentTarget as HTMLInputElement).value)}
          />
        </label>
        <label class="row check" title="Startet, wenn für dieses Modell kein Template gewählt ist">
          <input type="checkbox" checked={draft.default_for_model ?? false} onchange={(e) => draft && (draft.default_for_model = (e.currentTarget as HTMLInputElement).checked)} />
          Bevorzugt für dieses Modell
        </label>
        {#if schema?.own_model_switching}
          <label class="row check" title="Die Engine hält nie zwei Modelle dieses Templates gleichzeitig und entlädt verdrängte Modelle">
            <input type="checkbox" checked={draft.single_model ?? false} onchange={(e) => draft && (draft.single_model = (e.currentTarget as HTMLInputElement).checked)} />
            Nur ein Modell gleichzeitig
          </label>
        {/if}
      </div>
      {/if}
      <!-- UI-008/AK1: Regelsatz der Leitplanken am Preset -->
      <GuardPicker guard={draft.guard} onchange={(g) => draft && (draft.guard = g)} />
      {#if modelMissing}
        <p class="changed" data-testid="model-missing">
          Das Modell „{modelItem!.name}“ wurde nicht gefunden ({draft.settings.model_ref}).
          <button onclick={() => (store.navigate = { tab: 'models', entry: modelItem!.entry.id })}>Pfad neu zuweisen</button>
        </p>
      {/if}
      {#each exportNotes as n}<p class="changed">{n}</p>{/each}
      {#if pendingRestart}
        <p class="changed">Geänderte Parameter gelten erst nach einem Neustart.</p>
      {/if}
      {#if schema && isRunning(store.state) && store.run?.settings && differingServerSettings(schema.grouping, store.run.settings.values, values).length}
        <p class="changed">
          Server-Einstellungen weichen vom laufenden Server ab: <span class="mono">{differingServerSettings(schema.grouping, store.run.settings.values, values).join(', ')}</span>.
          Der laufende Server behält seine Einstellungen, bis er neu gestartet wird; beim Start dieses Templates
          wird der alte Server beendet und die neuen Server-Einstellungen gelten.
        </p>
      {/if}
      {#if schemaError}<p class="error-text">{schemaError} – Start nur über Freitext-Argumente möglich.</p>{/if}
      {#if schema?.schema.source === 'help_output_fallback'}
        <p class="changed">Fallback-Parser aktiv: Das strukturierte Auslesen ist gescheitert, das Schema stammt aus der Hilfeausgabe.</p>
      {/if}
      {#if schema?.changes}
        <div class="banner">
          Engine geändert: {schema.changes.old_version} → {schema.changes.new_version}.
          {schema.changes.diff.added.length} neu, {schema.changes.diff.removed.length} entfallen,
          {schema.changes.diff.changed.length} geändert.
          {#if schema.changes.diff.added.length}<span class="mono">Neu: {schema.changes.diff.added.join(', ')}</span>{/if}
        </div>
      {/if}
      {#if deviations.length}
        <div class="banner">
          <strong>Das Template passt nicht mehr zum Schema der Engine.</strong> Nichts wird ohne Entscheidung geändert.
          {#each deviations as d}
            <div class="row dev">
              <span class="mono">{d.path}</span>
              <span class="muted">
                {d.kind.kind === 'removed' ? 'entfernt' : d.kind.kind === 'renamed' ? `umbenannt in ${d.kind.to}` : d.kind.reason}
              </span>
              <span class="grow"></span>
              {#if d.kind.kind === 'renamed'}
                <button onclick={() => resolve(d.path, { action: 'rename', to: d.kind.kind === 'renamed' ? d.kind.to : '' })}>Übernehmen</button>
              {/if}
              <button onclick={() => resolve(d.path, { action: 'move_to_raw' })}>In Freitext-Argumente verschieben</button>
              <button onclick={() => resolve(d.path, { action: 'remove' })}>Entfernen</button>
            </div>
          {/each}
        </div>
      {/if}
    </div>

    <div class="body">
      <div class="params card">
        <div class="row filters">
          <input class="grow" placeholder="Flags suchen (Name, Kurzform, Beschreibung)" bind:value={query} />
          <label class="row"><input type="checkbox" bind:checked={changedOnly} /> nur geänderte</label>
          <label class="row"><input type="checkbox" bind:checked={expert} /> alle Flags</label>
        </div>
        {#if schema}
          <p class="muted count">
            {schema.schema.sections.reduce((n, s) => n + s.params.length, 0)} Flags · {schema.version}
            {schema.from_cache ? '· aus dem Zwischenspeicher' : ''}
          </p>
          {#each groups as g (g.id)}
            <details open>
              <summary><h3>{g.title}</h3> {#if g.hint}<span class="muted">{g.hint}</span>{/if} <span class="muted">{g.params.length}</span></summary>
              {#each g.params as p (p.key)}
                <ParamRow
                  def={p.def}
                  isNew={p.is_new}
                  set={p.key in values}
                  value={values[p.key]}
                  onchange={(v) => setValue(p.key, v)}
                  onreset={() => reset(p.key)}
                  contextTitle={g.title}
                  contextHint={g.hint}
                />
              {/each}
            </details>
          {:else}
            <p class="muted">Keine Flags für diese Auswahl.{!expert && !query ? ' Mit „alle Flags" werden auch Experten-Flags gezeigt.' : ''}</p>
          {/each}
          <!-- ENG-013: wiederholbare Abschnitte, je Exemplar ein eigener Block -->
          {#each repeatableSections(schema.schema) as section (section.key)}
            <details open>
              <summary><h3>Abschnitt {section.key}</h3> <span class="muted">wiederholbar</span></summary>
              {#each blocks.filter((b) => b.section === section.key) as block (block.instance)}
                <div class="instance">
                  <div class="row instance-head">
                    <strong class="mono">{section.key} · {block.instance}</strong>
                    <span class="grow"></span>
                    <button onclick={() => removeInst(block.section, block.instance)}>Exemplar entfernen</button>
                  </div>
                  {#each block.params as p (p.key)}
                    <ParamRow
                      def={p.def}
                      isNew={false}
                      set={p.key in values}
                      value={values[p.key]}
                      onchange={(v) => setValue(p.key, v)}
                      onreset={() => reset(p.key)}
                      contextTitle={section.key}
                    />
                  {/each}
                </div>
              {/each}
              <div class="row add">
                <input placeholder="Kennung, z. B. qwen" bind:value={newInstance[section.key]} />
                <button onclick={() => addInst(section.key)} disabled={!validInstanceId(newInstance[section.key] ?? '')}>Exemplar hinzufügen</button>
              </div>
            </details>
          {/each}
        {:else if loadingSchema}
          <p class="muted">Schema wird ermittelt; bei vLLM kann das beim ersten Mal eine Minute dauern.</p>
        {/if}
      </div>

      <aside class="side">
        <div class="card">
          <h3>Befehl</h3>
          {#if preview && !editingCommand}
            <p class="mono preview output" data-testid="command-preview">
              {#each preview.segments as seg}<span class="seg {seg.kind}">{seg.text}</span>{' '}{/each}
            </p>
          {/if}
          {#if previewError}<p class="error-text">{previewError}</p>{/if}
          {#if preview?.config_file == null}
            <textarea class="mono cmd" rows="5" bind:value={commandText} onfocus={() => (editingCommand = true)}></textarea>
          {/if}
          <div class="row">
            {#if preview?.config_file == null}
              <button onclick={applyCommand} disabled={!editingCommand}>In Bedienelemente übernehmen</button>
              <button onclick={() => { editingCommand = false; commandText = preview?.line ?? ''; commandError = null; }} disabled={!editingCommand}>Verwerfen</button>
            {/if}
            <button onclick={() => navigator.clipboard.writeText(preview?.line ?? '')}>Kopieren</button>
            <button onclick={copyWithSecrets}>Mit geheimen Werten kopieren</button>
          </div>
          {#if commandError}<p class="error-text">{commandError}</p>{/if}
          {#if preview?.config_file != null}
            <h3><label for="config-text">Konfigurationsdatei</label></h3>
            <textarea id="config-text" class="mono cmd" rows="12" bind:value={configText} onfocus={() => (editingConfig = true)}></textarea>
            <div class="row">
              <button onclick={applyConfig} disabled={!editingConfig}>Datei in Bedienelemente übernehmen</button>
              <button onclick={discardConfig} disabled={!editingConfig}>Verwerfen</button>
            </div>
            {#if configError}<p class="error-text" data-testid="config-error">{configError}</p>{/if}
          {/if}
        </div>
        <VramPanel preset={draft} />
        <div class="card">
          <h3>Freitext-Argumente</h3>
          <textarea
            class="mono raw"
            rows="3"
            value={draft.settings.raw_extra.join('\n')}
            onchange={(e) => draft && (draft.settings.raw_extra = (e.currentTarget as HTMLTextAreaElement).value.split('\n').filter((x) => x.trim()))}
            placeholder="ein Argument je Zeile"
          ></textarea>
          {#each duplicates as d}<p class="changed">{d} wiederholt ein gesetztes Flag.</p>{/each}
        </div>
        <div class="card">
          <h3>Umgebungsvariablen</h3>
          <textarea class="mono" rows="3" value={envText()} onchange={(e) => setEnv((e.currentTarget as HTMLTextAreaElement).value)} placeholder="HIP_VISIBLE_DEVICES=0"></textarea>
        </div>
      </aside>
    </div>
  </section>
{/if}

<style>
  .empty {
    display: grid;
    gap: 8px;
    max-width: 760px;
  }
  .empty p {
    margin: 0;
  }
  .editor {
    display: grid;
    grid-template-rows: auto 1fr;
    gap: var(--gap);
    height: 100%;
    min-height: 0;
  }
  .top {
    display: grid;
    gap: 10px;
  }
  /* Die Kopfzeilen brechen um, statt über den Rand zu ragen (Bedienelemente nach Spec §3.6) */
  .top > .row,
  .filters,
  .side .row {
    flex-wrap: wrap;
  }
  .title {
    font: 600 17px var(--font-head);
    flex: 0 1 280px;
    min-width: 0;
  }
  .fixed {
    flex: 0 1 auto;
    margin: 0;
    overflow-wrap: anywhere;
  }
  .about,
  .save-as {
    display: grid;
    gap: 8px;
    padding: 14px 16px;
    border: 1px solid var(--line);
    border-radius: 12px;
  }
  .about p,
  .save-as p {
    margin: 0;
    overflow-wrap: anywhere;
  }
  .about details,
  .about summary {
    padding: 0;
    margin: 0;
    border: 0;
  }
  .about summary {
    display: list-item;
    cursor: pointer;
  }
  .about details[open] summary {
    margin-bottom: 6px;
  }
  .save-as {
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 240px), 1fr));
    align-items: end;
  }
  .save-as label {
    display: grid;
    gap: 4px;
    min-width: 0;
  }
  .save-as .row {
    flex-wrap: wrap;
  }
  .save-as > p {
    grid-column: 1 / -1;
  }
  .small {
    font-size: 12px;
  }
  .export {
    width: 172px;
  }
  .fields > * {
    min-width: 0;
    max-width: 100%;
  }
  /* bricht vor dem Zusammendrücken in eine eigene Zeile um */
  .fields > .model-field,
  .fields > label.grow {
    flex: 1 1 280px;
  }
  .filters > input.grow {
    flex: 1 1 220px;
  }
  .fields select {
    max-width: 100%;
  }
  .model-field {
    display: grid;
    gap: 4px;
    font-size: 12px;
    color: var(--muted);
  }
  .fields label {
    display: grid;
    gap: 4px;
    color: var(--muted);
    font-size: 12px;
  }
  .fields label.check {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .banner {
    border: 1px solid var(--amber);
    border-radius: var(--radius-field);
    padding: 8px 12px;
    color: var(--amber-text);
    display: grid;
    gap: 6px;
  }
  .dev {
    color: var(--text);
  }
  .body {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 380px;
    gap: var(--gap);
    min-height: 0;
  }
  .params {
    overflow: auto;
    padding: 0 0 8px;
  }
  .filters {
    position: sticky;
    top: 0;
    background: var(--surface);
    padding: 14px var(--pad-tile);
    border-bottom: 1px solid var(--line);
    z-index: 1;
  }
  .count {
    padding: 0 var(--pad-tile);
  }
  summary {
    display: flex;
    gap: 8px;
    align-items: baseline;
    padding: 12px var(--pad-tile);
    cursor: pointer;
  }
  summary h3 {
    font-size: 15px;
  }
  .side {
    display: grid;
    gap: var(--gap);
    align-content: start;
    overflow: auto;
  }
  .side .card {
    display: grid;
    gap: 8px;
  }
  .preview {
    margin: 0;
    word-break: break-all;
  }
  .seg.env {
    color: var(--text);
    font-style: italic;
  }
  .seg.program {
    color: var(--muted);
  }
  .seg.model {
    color: var(--green-text);
  }
  .seg.flag {
    color: var(--blue-text);
  }
  .seg.raw {
    color: var(--amber-text);
    text-decoration: underline dotted;
  }
  .cmd,
  .raw {
    width: 100%;
  }
  .instance {
    border-top: 1px solid var(--line);
    margin: 0 0 8px;
  }
  .instance-head {
    padding: 8px var(--pad-tile);
  }
  .add {
    padding: 8px var(--pad-tile) 12px;
  }
  @media (max-width: 1099.98px) {
    .editor {
      height: auto;
    }
    .body {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
