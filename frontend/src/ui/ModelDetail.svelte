<script lang="ts">
  // Ein Modell des Katalogs: womit es startet, was über es bekannt ist, eigene Angaben.
  // Hauptaktion ist Starten, solange es ein Template gibt, sonst Template anlegen.
  import { untrack } from 'svelte';
  import { formatsOf, formatTitle, locationText, usableFor } from '../lib/catalog';
  import { formatBytes } from '../lib/format';
  import { catalogStart, modelName } from '../lib/gateway';
  import { store } from '../lib/store.svelte';
  import { transport } from '../lib/transport';
  import type { CatalogItem, ReassignCheck, RemoveCheck, ServerPreset, VramResponse } from '../lib/types';
  import PathPicker from '../views/PathPicker.svelte';
  import Confirm from './Confirm.svelte';
  import CopyButton from './CopyButton.svelte';
  import Icon from './Icon.svelte';
  import Menu, { type MenuItem } from './Menu.svelte';
  import { starter } from './start.svelte';
  import { ui } from './state.svelte';

  // Die Ansicht baut dies je Eintrag neu auf ({#key}); die Anfangswerte gelten deshalb.
  let { item }: { item: CatalogItem } = $props();

  let path = $derived(locationText(item.entry.location));
  let own = $derived(store.presets.find((g) => g.entry === item.entry.id)?.presets ?? []);
  let standards = $derived(store.standards.map((s) => s.preset).filter((p) => p.settings.model_entry === item.entry.id));
  let engine = $state(untrack(() => (item.engines.find((e) => e.usable) ?? item.engines[0])?.engine_id ?? store.engines[0]?.id ?? ''));
  let estimate = $state<VramResponse | null>(null);
  let choosing = $state(false);
  let unusable = $state(false);
  let reassigning = $state(false);
  let reassign = $state<(ReassignCheck & { path: string }) | null>(null);
  let removal = $state<RemoveCheck | null>(null);

  let name = $state(untrack(() => item.entry.display_name ?? ''));
  let tags = $state(untrack(() => item.entry.tags?.join(', ') ?? ''));
  let note = $state(untrack(() => item.entry.note ?? ''));
  let touched = $derived(name !== (item.entry.display_name ?? '') || tags !== (item.entry.tags?.join(', ') ?? '') || note !== (item.entry.note ?? ''));

  const ft = (id: string) => formatTitle(id, store.catalog?.formats ?? []);
  const rating = { uncritical: ['ok', 'passt'], tight: ['warn', 'knapp'], too_large: ['error', 'voraussichtlich zu groß'] } as const;
  let facts = $derived.by(() => {
    const f = item.facts;
    return [
      ['Format', formatsOf(item).map(ft).join(', ')],
      ['Speicherplatz', f?.size_bytes != null ? formatBytes(f.size_bytes) : f ? 'wird ermittelt …' : null],
      ['Kontextlänge', f?.max_context != null ? `${f.max_context.toLocaleString('de-DE')} Token` : null],
      ['Architektur', f?.architecture],
      ['Datentyp', f?.dtype],
      ['Quantisierung', f?.quantization],
      ['Gewichtsdateien', f?.weight_files],
      ['Geändert', f?.modified ? new Date(f.modified).toLocaleString('de-DE', { dateStyle: 'medium', timeStyle: 'short' }) : null],
      ['Gefunden in', item.source],
    ] as Array<[string, string | number | null | undefined]>;
  });

  // Schätzung ohne Zutun, sobald die Engine feststeht (MDL-017)
  $effect(() => {
    const id = item.entry.id;
    const engine_id = engine;
    if (!engine_id || item.state !== 'present') return;
    let alive = true;
    void transport
      .invoke<VramResponse>('catalog.estimate', { id, engine_id })
      .then((r) => alive && (estimate = r))
      .catch(() => alive && (estimate = null));
    return () => (alive = false);
  });

  // CMD-008/AK3: „Starten“ nimmt das bevorzugte Template; ohne eines wird gefragt.
  function start() {
    const c = catalogStart(own, standards);
    if (c.kind === 'start') starter.start(c.preset);
    else choosing = true;
  }
  function choose(p: ServerPreset) {
    choosing = false;
    starter.start(p);
  }
  function create(force = false) {
    if (!force && !usableFor(item, engine)) {
      unusable = true;
      return;
    }
    unusable = false;
    store.newPresetFor(engine, path, item.entry.id);
  }

  async function save() {
    const r = await store.attempt(() =>
      transport.invoke('catalog.update', { id: item.entry.id, display_name: name, tags: tags.split(',').map((t) => t.trim()).filter(Boolean), note }),
    );
    if (!r) return;
    await store.refreshCatalog(false);
    await store.refreshPresets();
    ui.say('Angaben gespeichert');
  }
  async function check(to: string) {
    reassigning = false;
    const r = await store.attempt(() => transport.invoke<ReassignCheck>('catalog.reassign', { id: item.entry.id, path: to }));
    if (r) reassign = { ...r, path: to };
  }
  async function applyReassign() {
    const to = reassign!.path;
    reassign = null;
    if (await store.attempt(() => transport.invoke<ReassignCheck>('catalog.reassign', { id: item.entry.id, path: to, confirm: true }))) await store.refreshCatalog(false);
  }
  async function askRemove() {
    removal = (await store.attempt(() => transport.invoke<RemoveCheck>('catalog.remove', { id: item.entry.id }))) ?? null;
  }
  async function remove() {
    removal = null;
    if (!(await store.attempt(() => transport.invoke<RemoveCheck>('catalog.remove', { id: item.entry.id, confirm: true })))) return;
    ui.entry = null;
    await store.refreshCatalog(false);
    await store.refreshPresets();
  }
  async function hide() {
    if (!(await store.attempt(() => transport.invoke('catalog.hide', { id: item.entry.id })))) return;
    ui.entry = null;
    await store.refreshCatalog(false);
  }

  let more = $derived.by((): MenuItem[] => [
    ...(own.length + standards.length ? [{ label: 'Template anlegen', icon: 'plus' as const, disabled: !engine, onselect: () => create() }] : []),
    {
      label: 'Im Dateimanager zeigen',
      icon: 'folder',
      disabled: !transport.showInFileManager || item.entry.location.kind !== 'path',
      hint: transport.showInFileManager ? undefined : 'nur in der Desktop-App',
      onselect: () => void store.attempt(() => transport.showInFileManager!(path)),
    },
    { label: 'Pfad neu zuweisen', icon: 'edit', onselect: () => (reassigning = true) },
    ...(item.entry.origin.kind === 'source' ? [{ label: 'Ausblenden', icon: 'close' as const, onselect: () => void hide() }] : []),
    { label: 'Aus dem Katalog entfernen', icon: 'trash', danger: true, hint: 'die Dateien bleiben', onselect: () => void askRemove() },
  ]);
</script>

<section class="card detail" aria-label="Modell {item.name}" data-testid="model-detail">
  <div class="head">
    <h2>{item.name}</h2>
    <Menu label="Weitere Aktionen für das Modell" items={more} />
    <button class="icon ghost" aria-label="Einzelheiten schließen" title="Schließen" onclick={() => (ui.entry = null)}><Icon name="close" /></button>
  </div>
  <p class="path"><span class="mono">{path}</span><CopyButton text={path} label="Pfad kopieren" /></p>
  {#if item.state !== 'present'}
    <p class="banner warn"><span>{item.state === 'missing' ? 'An diesem Ort liegt das Modell nicht mehr.' : 'Dieser Ort ist nicht lesbar.'} Angaben und Templates bleiben erhalten.</span><button onclick={() => (reassigning = true)}>Pfad neu zuweisen</button></p>
  {/if}

  <div class="use">
    <select bind:value={engine} aria-label="Engine">
      {#each store.engines as e (e.id)}<option value={e.id}>{e.name}{usableFor(item, e.id) ? '' : ' (nicht verwendbar)'}</option>{:else}<option value="">keine Engine eingerichtet</option>{/each}
    </select>
    {#if own.length + standards.length}
      <button class="primary" onclick={start} disabled={store.state.state === 'stopping'}><Icon name="play" size={18} />Starten</button>
    {:else}
      <button class="primary" onclick={() => create()} disabled={!engine}>Template anlegen</button>
    {/if}
  </div>
  {#if estimate}
    <div data-testid="catalog-estimate">
      {#if estimate.estimate}
        {@const e = estimate.estimate}
        <p><strong>{formatBytes(e.total_bytes)}</strong>{e.budget_bytes != null ? ` von ${formatBytes(e.budget_bytes)}` : ''} GPU-Speicher, geschätzt {#if e.rating}<span class="chip {rating[e.rating][0]}">{rating[e.rating][1]}</span>{/if}</p>
        <p class="muted small">Gewichte {formatBytes(e.weights_bytes)}, KV-Cache {formatBytes(e.kv_cache_bytes)}{e.max_model_len ? ` für ${e.max_model_len.toLocaleString('de-DE')} Token` : ''}, Grundbedarf {formatBytes(e.overhead_bytes)} (Annahme)</p>
      {:else}<p class="muted small">GPU-Speicher nicht abschätzbar: {estimate.reason}</p>{/if}
    </div>
  {/if}

  {#if own.length + standards.length}
    <h3>Templates</h3>
    <ul class="lined" data-testid={standards.length ? 'standards-of-model' : undefined}>
      {#each [...own, ...standards] as p (p.id)}
        <li>
          <button class="open" onclick={() => store.openTemplate(p.id)}>
            <span class="name">{p.name}{#if standards.includes(p)}<Icon name="lock" size={14} />{/if}</span>
            <span class="muted mono small">{modelName(p) || 'ohne Modellnamen'}</span>
          </button>
          {#if store.isActive(p)}<span class="chip ok">läuft</span>{:else if p.default_for_model}<span class="chip">bevorzugt</span>{/if}
          <Icon name="right" size={18} />
        </li>
      {/each}
    </ul>
  {/if}

  <h3>Aus den Dateien</h3>
  <dl class="facts">
    {#each facts as [label, value]}<dt>{label}</dt><dd>{value ?? 'unbekannt'}</dd>{/each}
  </dl>
  {#each item.facts?.problems ?? [] as p}<p class="warn-text small">{p}</p>{/each}

  <details open={!!(item.entry.display_name || item.entry.tags?.length || item.entry.note)}>
    <summary>Eigene Angaben</summary>
    <div class="own">
      <label>Anzeigename<input bind:value={name} placeholder={item.name} /></label>
      <label>Schlagworte<input bind:value={tags} placeholder="durch Komma getrennt" /></label>
      <label>Notiz<textarea rows="2" bind:value={note}></textarea></label>
      <button onclick={save} disabled={!touched}>Speichern</button>
    </div>
  </details>
</section>

{#if reassigning}<PathPicker title="Neuen Ort für „{item.name}“ wählen" files onpick={check} onclose={() => (reassigning = false)} />{/if}
{#if reassign}
  <Confirm
    title="Pfad neu zuweisen?"
    text="{reassign.differences.length ? `Am neuen Ort ist anders: ${reassign.differences.join('; ')}.` : 'Am neuen Ort liegt ein Modell im gleichen Format.'} Angaben und Templates bleiben und starten danach mit dem neuen Pfad."
    confirm="Übernehmen"
    onconfirm={applyReassign}
    oncancel={() => (reassign = null)}
  />
{/if}
{#if removal}
  <Confirm
    title="Aus dem Katalog entfernen?"
    text="Entfernt wird nur der Verweis. Die Modelldateien bleiben auf dem Datenträger.{removal.presets.length ? ` Diese Templates bleiben mit ihrer Modellangabe erhalten: ${removal.presets.join(', ')}.` : ''}"
    confirm="Entfernen"
    danger
    onconfirm={remove}
    oncancel={() => (removal = null)}
  />
{/if}
{#if unusable}
  <Confirm title="Trotzdem anlegen?" text="Für diese Engine gilt das Modell als nicht verwendbar. Der Start scheitert wahrscheinlich." confirm="Template anlegen" onconfirm={() => create(true)} oncancel={() => (unusable = false)} />
{/if}
{#if choosing}
  <div class="scrim">
    <div class="dialog float" role="dialog" aria-modal="true" aria-label="Template wählen" data-testid="choose-standard">
      <h2>Welches Template starten?</h2>
      <p class="muted">Keines ist für dieses Modell bevorzugt. Das legst du im Template unter „Grundlagen“ fest.</p>
      {#each own.length ? own : standards as p (p.id)}
        <button class="choice" onclick={() => choose(p)}><span>{p.name}</span><span class="muted mono small">{modelName(p)}</span></button>
      {/each}
      <div class="actions"><button class="ghost" onclick={() => (choosing = false)}>Abbrechen</button></div>
    </div>
  </div>
{/if}

<style>
  .detail {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 14px;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 2px;
    margin-right: -8px;
  }
  .head h2 {
    flex: 1;
    min-width: 0;
    font-size: 21px;
    overflow-wrap: anywhere;
  }
  h3 {
    margin-top: 10px;
  }
  .path {
    display: flex;
    align-items: center;
    gap: 4px;
    margin-top: -10px;
    font-size: 13px;
    color: var(--muted);
    overflow-wrap: anywhere;
  }
  .use {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
  }
  .use select {
    flex: 1 1 180px;
    min-width: 0;
  }
  .small {
    font-size: 13px;
  }
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li {
    display: flex;
    align-items: center;
    gap: 10px;
    color: var(--muted);
  }
  .open {
    flex: 1;
    flex-direction: column;
    align-items: flex-start;
    gap: 0;
    height: auto;
    min-width: 0;
    padding: 10px 0;
    border-radius: 8px;
    background: none;
    text-align: left;
    white-space: normal;
  }
  .open:hover:not(:disabled) {
    background: none;
    text-decoration: underline;
  }
  .name {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .facts {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    gap: 8px 20px;
    margin: 0;
  }
  .facts dt {
    color: var(--muted);
  }
  .facts dd {
    margin: 0;
    font-weight: 700;
    overflow-wrap: anywhere;
  }
  .own {
    display: grid;
    justify-items: start;
    gap: 12px;
    padding-top: 8px;
  }
  .own label {
    display: grid;
    gap: 6px;
    width: 100%;
    font-weight: 700;
  }
  .own input,
  .own textarea {
    width: 100%;
  }
  .choice {
    justify-content: space-between;
    border-radius: var(--radius-inner);
    white-space: normal;
  }
</style>
