<script lang="ts">
  // Schritt „Template“ (START-003/AK1, AK2, AK9): ein mitgeliefertes zum Modell, die Vorgaben
  // der Engine oder eines, das es schon gibt; dazu Name, Modellname und beim ersten Mal der
  // Ordner der Templates. Alles ist ausgefüllt, jedes Feld nennt seinen Zweck. Eingaben liegen
  // in store.setupDraft; ein eben gespeichertes Template wird geändert (AK10).
  import { untrack } from 'svelte';
  import { displayName } from '../lib/folders';
  import { modelName } from '../lib/gateway';
  import { suggestName, templatesFor } from '../lib/setup';
  import { store } from '../lib/store.svelte';
  import { transport } from '../lib/transport';
  import type { Folders, Recommendations, ServerPreset, TemplateInfo, TemplateList, TemplatePresetResult } from '../lib/types';
  import PathPicker from './PathPicker.svelte';

  /** Wahl „Vorgaben der Engine“ */
  const DEFAULTS = '';

  let shipped = $state<TemplateInfo[] | null>(null);
  let busy = $state(false);
  let folders = $state<Folders | null>(null);
  let picking = $state(false);

  let engine = $derived(store.engines.find((e) => e.id === store.setup.engine) ?? null);
  let model = $derived(store.setup.model);
  let item = $derived(store.catalog?.items.find((i) => i.entry.id === model?.entry) ?? null);
  let draft = $derived(store.setupDraft);
  /** in diesem Durchgang gespeichert */
  let mine = $derived(store.allPresets().find((p) => p.id === draft.made?.id) ?? null);
  let mineFits = $derived(!!mine && mine.engine_id === engine?.id && mine.settings.model_ref === model?.ref);

  /** gewählte Startwerte: Kennung einer Vorlage oder `DEFAULTS` */
  let chosen = $derived.by(() => {
    const there = (id: string | null | undefined) => id != null && (id === DEFAULTS || !!shipped?.some((s) => s.template.id === id));
    if (there(draft.base)) return draft.base!;
    if (mineFits && there(draft.made?.base)) return draft.made!.base;
    return shipped?.[0]?.template.id ?? DEFAULTS;
  });
  let template = $derived(shipped?.find((s) => s.template.id === chosen)?.template ?? null);
  /** Der Titel einer allgemeinen Vorlage nennt kein Modell und taugt nicht als Name. */
  let tunedTitle = $derived(template?.entry ? template.title : undefined);
  let unchanged = $derived(mineFits && draft.made?.base === chosen ? mine : null);
  let name = $derived(draft.name ?? unchanged?.name ?? draft.made?.name ?? tunedTitle ?? displayName(model?.name ?? ''));
  let alias = $derived.by(() => {
    const taken = store.allPresets().flatMap((p) => (p.id === mine?.id ? [] : (p.aliases ?? [])));
    return draft.alias ?? unchanged?.aliases?.[0] ?? draft.made?.alias ?? suggestName(template?.model_name ?? model?.ref ?? '', taken);
  });
  /** Ordner der Templates, solange noch keiner gewählt ist */
  let dir = $derived(draft.dir ?? folders?.templates_suggested ?? folders?.templates ?? '');

  let existing = $derived(
    store
      .allPresets()
      .filter((p) => p.id !== mine?.id && p.engine_id === engine?.id && (p.settings.model_ref === model?.ref || (!!model?.entry && p.settings.model_entry === model.entry))),
  );

  async function load() {
    const [t, r, f] = await Promise.all([
      store.attempt(() => transport.invoke<TemplateList>('templates.list')),
      store.attempt(() => transport.invoke<Recommendations>('recommendations.list')),
      store.attempt(() => transport.invoke<Folders>('folders.get')),
    ]);
    folders = f ?? null;
    const entries = (r?.entries ?? []).map((v) => v.entry);
    shipped = engine && model ? templatesFor(t?.templates ?? [], entries, engine.kind, model, item) : [];
  }
  $effect(() => untrack(() => void load()));

  const use = (p: ServerPreset) =>
    (store.setup = { ...store.setup, preset: p.id, open: null, answered: store.setup.answered && p.id === store.setup.preset });

  async function save() {
    if (!engine || !model) return;
    busy = true;
    // CMD-005/AK5: Vorhandene Templates ziehen mit um; scheitert es, wird nichts gespeichert.
    const target = dir.trim();
    if (folders && !folders.templates_chosen && target && target !== folders.templates) {
      const set = await store.attempt(() => transport.invoke('settings.set', { key: 'template_dir', value: target }));
      if (set === undefined) {
        busy = false;
        return;
      }
      folders = { ...folders, templates: target, templates_chosen: true };
    }
    const own = alias.trim();
    const text = name.trim();
    const base = chosen;
    const old = mine;
    let preset: ServerPreset | null;
    let fresh: string | null = null;
    if (old && old.engine_id === engine.id && draft.made?.base === base && (base === DEFAULTS || mineFits)) {
      // Startwerte wie bisher: Was der Benutzer am Template geändert hat, bleibt.
      preset = { ...old, settings: { ...old.settings, model_ref: model.ref, model_entry: model.entry ?? undefined } };
    } else {
      preset = base === DEFAULTS ? blank(engine.id, engine.detected_version) : await fromShipped(engine.id);
      if (preset && base !== DEFAULTS) fresh = preset.id;
      if (preset && old) {
        // Ein Template aus einer Vorlage ist da schon gespeichert; seine Werte gehen ins bisherige.
        if (fresh) await transport.invoke('presets.delete', { id: fresh }).catch(() => {});
        fresh = null;
        preset = { ...preset, id: old.id, aliases: old.aliases };
      }
    }
    if (preset) {
      const { id } = preset;
      preset = { ...preset, name: text || preset.name, aliases: own ? [own] : preset.aliases };
      const saved = await store.attempt(() => transport.invoke('presets.save', { preset }));
      const error = store.error;
      await store.refreshPresets().catch(() => {});
      store.error = error;
      if (saved !== undefined) {
        store.setupDraft = { ...draft, base: null, name: null, alias: null, dir: null, made: { id, base, name: draft.name ?? draft.made?.name ?? null, alias: draft.alias ?? draft.made?.alias ?? null } };
        store.setup = { ...store.setup, preset: id, open: null, answered: false };
      } else if (fresh) {
        // Ein vergebener Modellname verwirft nichts: Das Template trägt den Namen, den der
        // Dienst ihm gab, und wäre ein zweites.
        await transport.invoke('presets.delete', { id: fresh }).catch(() => {});
        await store.refreshPresets().catch(() => {});
      }
    }
    busy = false;
  }

  function blank(engineId: string, version: string): ServerPreset {
    return {
      id: crypto.randomUUID(),
      name,
      engine_id: engineId,
      settings: { model_ref: model?.ref ?? null, model_entry: model?.entry ?? undefined, values: {}, env: {}, raw_extra: [], secret_env: {} },
      schema_version_snapshot: version,
      updated_at: '',
    };
  }

  async function fromShipped(installation: string): Promise<ServerPreset | null> {
    const r = await store.attempt(() =>
      transport.invoke<TemplatePresetResult>('templates.preset', { template: chosen, installation, model_path: model?.ref, name: name.trim() || undefined }),
    );
    return r?.preset ?? null;
  }
</script>

<p>
  Ein Template ist eine gespeicherte Startkonfiguration: Engine, Modell und Einstellungen. Fragt ein Client den Modellnamen an, startet InfVR dieses Template.
</p>

{#if existing.length}
  <h3>Schon angelegt</h3>
  <ul class="lined list">
    {#each existing as p (p.id)}
      <li class="row">
        <span class="grow"><strong>{p.name}</strong> <span class="muted mono">{modelName(p)}</span>{#if p.id === store.setup.preset}<span class="badge">gewählt</span>{/if}</span>
        <button onclick={() => use(p)} aria-label="{p.name} verwenden">Verwenden</button>
      </li>
    {/each}
  </ul>
  <h3>{mine ? 'Eben angelegt' : 'Neu anlegen'}</h3>
{/if}

{#if shipped}
  <p class="muted" data-testid="setup-template-todo">
    {#if mine}Speichern ändert das eben angelegte Template „{mine.name}“.{:else}Alles ist ausgefüllt. Prüfe die Angaben und speichere; ändern lässt sich später alles im Reiter „Templates“.{/if}
  </p>
  <div class="fields">
    <span class="label">Modell</span>
    <div>
      <strong>{model?.name}</strong>
      {#if model && model.ref !== model.name}<span class="muted small mono">{model.ref}</span>{/if}
    </div>

    <span class="label" id="setup-base">Startwerte</span>
    <fieldset aria-labelledby="setup-base">
      {#each shipped as t (t.template.id)}
        <label class="choice">
          <input type="radio" name="setup-template" value={t.template.id} checked={chosen === t.template.id} onchange={() => (draft.base = t.template.id)} />
          <span>
            <strong>{t.template.title}</strong>
            {#if t.template.purpose}<span class="small">{t.template.purpose}</span>{/if}
            <span class="muted small">mitgeliefert, {t.template.entry ? 'auf dieses Modell abgestimmt' : 'für jedes Modell dieser Engine'}{t.template.checked ? '' : ' · ungeprüft'}</span>
          </span>
        </label>
      {/each}
      <label class="choice">
        <input type="radio" name="setup-template" value={DEFAULTS} checked={chosen === DEFAULTS} onchange={() => (draft.base = DEFAULTS)} />
        <span>
          <strong>Vorgaben der Engine</strong>
          <span class="muted small">Die Engine startet mit ihren eigenen Standardwerten.</span>
        </span>
      </label>
    </fieldset>

    <label for="setup-name">Name des Templates</label>
    <div>
      <input id="setup-name" bind:value={() => name, (v) => (draft.name = v)} aria-describedby="setup-name-hint" />
      <span class="muted small" id="setup-name-hint">Frei wählbar; so heißt es in InfVR.</span>
    </div>

    <label for="setup-alias">Modellname in Anfragen</label>
    <div>
      <input id="setup-alias" class="mono" bind:value={() => alias, (v) => (draft.alias = v)} aria-describedby="setup-alias-hint" />
      <span class="muted small" id="setup-alias-hint">Diesen Namen trägst du im Client als Modell ein, etwa in Paperclip.</span>
    </div>

    {#if folders && !folders.templates_chosen}
      <label for="setup-dir">Ordner für Templates</label>
      <div>
        <div class="row dir">
          <input id="setup-dir" class="mono grow" bind:value={() => dir, (v) => (draft.dir = v)} aria-describedby="setup-dir-hint" spellcheck="false" />
          <button onclick={() => (picking = true)}>Durchsuchen</button>
        </div>
        <span class="muted small" id="setup-dir-hint">
          Hier legt InfVR deine Templates ab, je eines als kleine Textdatei. Modelle kommen hier nicht hinein. Gilt für alle Templates{folders.template_count ? '; vorhandene ziehen mit um' : ''}.
        </span>
      </div>
    {/if}
  </div>
  {#if folders?.templates_chosen}<p class="muted small" data-testid="setup-template-dir">Wird gespeichert in <span class="mono">{folders.templates}</span>.</p>{/if}
  {#if store.error}<p class="error-text" data-testid="setup-save-error">{store.error}</p>{/if}
  <div class="row"><button class="primary" onclick={save} disabled={busy || !name.trim()}>{busy ? 'speichert …' : mine ? 'Änderungen speichern' : 'Template speichern'}</button></div>
{/if}

{#if picking}
  <PathPicker
    title="Ordner für Templates wählen"
    start={folders?.templates_suggested?.replace(/\/[^/]+$/, '') ?? folders?.templates ?? null}
    onpick={(p) => {
      picking = false;
      draft.dir = p;
    }}
    onclose={() => (picking = false)}
  />
{/if}

<style>
  .badge {
    margin-left: 8px;
  }
  .list {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .list li {
    padding: 8px 0;
  }
  fieldset {
    display: grid;
    gap: 8px;
    margin: 0;
    padding: 0;
    border: 0;
    min-width: 0;
  }
  .choice {
    display: flex;
    align-items: baseline;
    gap: 10px;
    cursor: pointer;
  }
  .choice strong,
  .choice .small {
    display: block;
  }
  .fields {
    display: grid;
    grid-template-columns: auto minmax(0, 520px);
    gap: 16px 20px;
    align-items: start;
  }
  .fields > label,
  .fields > .label {
    padding-top: 2px;
    font-size: inherit;
    font-weight: 500;
    color: var(--text);
  }
  .fields input:not([type='radio']) {
    width: 100%;
  }
  .fields .dir input {
    width: auto;
    min-width: 0;
  }
  .small {
    display: block;
    margin-top: 4px;
    font-size: 12px;
    overflow-wrap: anywhere;
  }
  p {
    margin: 0;
  }
  @media (max-width: 639.98px) {
    .fields {
      grid-template-columns: minmax(0, 1fr);
      gap: 6px;
    }
    .fields > :nth-child(even) {
      margin-bottom: 10px;
    }
  }
</style>
