<script lang="ts">
  // Schritt „Template“ (START-003/AK1, AK2): ein mitgeliefertes zum Modell, die Vorgaben der
  // Engine oder eines, das es schon gibt; dazu Name und Modellname.
  import { untrack } from 'svelte';
  import { modelName } from '../lib/gateway';
  import { suggestName, templatesFor } from '../lib/setup';
  import { store } from '../lib/store.svelte';
  import { transport } from '../lib/transport';
  import type { Recommendations, ServerPreset, TemplateInfo, TemplateList, TemplatePresetResult } from '../lib/types';

  /** Wahl „Vorgaben der Engine“ */
  const DEFAULTS = '';

  let shipped = $state<TemplateInfo[] | null>(null);
  let chosen = $state(DEFAULTS);
  let name = $state('');
  let alias = $state('');
  let busy = $state(false);

  let engine = $derived(store.engines.find((e) => e.id === store.setup.engine) ?? null);
  let model = $derived(store.setup.model);
  let item = $derived(store.catalog?.items.find((i) => i.entry.id === model?.entry) ?? null);
  let existing = $derived(
    store
      .allPresets()
      .filter((p) => p.engine_id === engine?.id && (p.settings.model_ref === model?.ref || (!!model?.entry && p.settings.model_entry === model.entry))),
  );

  async function load() {
    const [t, r] = await Promise.all([
      store.attempt(() => transport.invoke<TemplateList>('templates.list')),
      store.attempt(() => transport.invoke<Recommendations>('recommendations.list')),
    ]);
    const entries = (r?.entries ?? []).map((v) => v.entry);
    shipped = engine && model ? templatesFor(t?.templates ?? [], entries, engine.kind, model, item) : [];
    pick(shipped[0]?.template.id ?? DEFAULTS);
  }
  $effect(() => untrack(() => void load()));

  function pick(id: string) {
    chosen = id;
    const t = shipped?.find((s) => s.template.id === id)?.template;
    const taken = store.allPresets().flatMap((p) => p.aliases ?? []);
    name = t?.title ?? model?.name ?? '';
    alias = suggestName(t?.model_name ?? model?.ref ?? '', taken);
  }

  const use = (p: ServerPreset) => (store.setup = { ...store.setup, preset: p.id });

  async function save() {
    if (!engine || !model) return;
    busy = true;
    const made = chosen === DEFAULTS ? blank(engine.id, engine.detected_version) : await fromShipped(engine.id);
    if (made) {
      const own = alias.trim();
      const preset: ServerPreset = { ...made, name: name.trim() || made.name, aliases: own ? [own] : made.aliases };
      const saved = await store.attempt(() => transport.invoke('presets.save', { preset }));
      // Ein vergebener Modellname verwirft nichts: Ein Template aus einer Vorlage ist da schon
      // gespeichert, mit dem Namen, den der Dienst ihm gab.
      const error = store.error;
      await store.refreshPresets().catch(() => {});
      store.error = error;
      if (saved !== undefined) store.setup = { ...store.setup, preset: preset.id };
      else if (chosen !== DEFAULTS) {
        await transport.invoke('presets.delete', { id: preset.id }).catch(() => {});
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

{#if existing.length}
  <h3>Schon angelegt</h3>
  <ul class="lined list">
    {#each existing as p (p.id)}
      <li class="row">
        <span class="grow"><strong>{p.name}</strong> <span class="muted mono">{modelName(p)}</span></span>
        <button onclick={() => use(p)} aria-label="{p.name} verwenden">Verwenden</button>
      </li>
    {/each}
  </ul>
  <h3>Neu anlegen</h3>
{/if}

<p class="muted">Ein Template hält fest, mit welchen Einstellungen die Engine dieses Modell startet. Alles lässt sich später ändern.</p>
{#if shipped}
  <fieldset>
    <legend class="sr-only">Grundlage des Templates</legend>
    {#each shipped as t (t.template.id)}
      <label class="choice">
        <input type="radio" name="setup-template" value={t.template.id} checked={chosen === t.template.id} onchange={() => pick(t.template.id)} />
        <span>
          <strong>{t.template.title}</strong>
          <span class="muted small">mitgeliefert, für dieses Modell{t.template.checked ? '' : ' · ungeprüft'}</span>
        </span>
      </label>
    {/each}
    <label class="choice">
      <input type="radio" name="setup-template" value={DEFAULTS} checked={chosen === DEFAULTS} onchange={() => pick(DEFAULTS)} />
      <span>
        <strong>Vorgaben der Engine</strong>
        <span class="muted small">nur das Modell ist gesetzt</span>
      </span>
    </label>
  </fieldset>
  <div class="fields">
    <label for="setup-name">Name des Templates</label>
    <input id="setup-name" bind:value={name} />
    <label for="setup-alias">Modellname in Anfragen</label>
    <input id="setup-alias" class="mono" bind:value={alias} />
  </div>
  <p class="muted small">Unter dem Modellnamen fragt dein Client dieses Modell an.</p>
  {#if store.error}<p class="error-text" data-testid="setup-save-error">{store.error}</p>{/if}
  <div class="row"><button class="primary" onclick={save} disabled={busy || !name.trim()}>{busy ? 'speichert …' : 'Template speichern'}</button></div>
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
    grid-template-columns: auto minmax(0, 420px);
    gap: 8px 16px;
    align-items: center;
  }
  .small {
    font-size: 12px;
  }
  p {
    margin: 0;
  }
  @media (max-width: 639.98px) {
    .fields {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
