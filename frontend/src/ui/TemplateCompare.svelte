<script lang="ts">
  // Nebeneinander-Vergleich zweier Templates (CMD-011): zeigt Grundlagen, Parameter,
  // Umgebungsvariablen und Freitext-Argumente mit Filter auf Unterschiede und Suchfeld.
  import { untrack } from 'svelte';
  import { comparePresets, filterCompare, pickComparePartner, type DiffKind } from '../lib/compare';
  import { displayName } from '../lib/folders';
  import { modelName } from '../lib/gateway';
  import { store } from '../lib/store.svelte';
  import type { ServerPreset } from '../lib/types';
  import Icon from './Icon.svelte';

  interface Props {
    /** aktuell geöffnetes Template (einschließlich ungespeicherter Änderungen) */
    initialLeft: ServerPreset;
    /** true, wenn `initialLeft` ungespeicherte Änderungen trägt oder noch neu ist */
    leftUnsaved?: boolean;
    onclose: () => void;
  }

  let { initialLeft, leftUnsaved = false, onclose }: Props = $props();
  const titleId = $props.id();
  const DRAFT_KEY = '__draft__';

  interface Choice {
    key: string;
    label: string;
    preset: ServerPreset;
  }

  let ownChoices = $derived<Choice[]>(
    store.allPresets().map((p) => ({
      key: p.id,
      label: `${p.name}${modelName(p) ? ` (${modelName(p)})` : ''}`,
      preset: p,
    })),
  );
  let standardChoices = $derived<Choice[]>(
    store.standards.map((s) => ({
      key: s.preset.id,
      label: `${s.preset.name}${modelName(s.preset) ? ` (${modelName(s.preset)})` : ''}`,
      preset: s.preset,
    })),
  );
  let draftChoice = $derived<Choice | null>(
    leftUnsaved
      ? {
          key: DRAFT_KEY,
          label: `${initialLeft.name || 'Neues Template'} (ungespeichert)`,
          preset: initialLeft,
        }
      : null,
  );
  let allChoices = $derived<Choice[]>([...(draftChoice ? [draftChoice] : []), ...ownChoices, ...standardChoices]);

  const initialPartner = (): string => {
    const savedList = [...store.allPresets(), ...store.standards.map((s) => s.preset)];
    // Bei einem geänderten Template darf direkt mit der gespeicherten Fassung oder einem
    // anderen Template desselben Modells verglichen werden.
    if (leftUnsaved) {
      const sameSaved = savedList.find((p) => p.id === initialLeft.id);
      if (sameSaved) return sameSaved.id;
    }
    const partner = pickComparePartner(initialLeft, savedList);
    return partner?.id ?? savedList[0]?.id ?? '';
  };

  let leftKey = $state(untrack(() => (leftUnsaved ? DRAFT_KEY : initialLeft.id)));
  let rightKey = $state(untrack(() => initialPartner()));
  let onlyDiffs = $state(true);
  let query = $state('');

  let leftChoice = $derived(allChoices.find((c) => c.key === leftKey) ?? allChoices[0] ?? null);
  let rightChoice = $derived(allChoices.find((c) => c.key === rightKey) ?? allChoices.find((c) => c.key !== leftChoice?.key) ?? null);
  let sameSelection = $derived(!!leftChoice && !!rightChoice && leftChoice.key === rightChoice.key);

  const engineName = (id: string) => store.engines.find((e) => e.id === id)?.name ?? id;
  const modelLabel = (p: ServerPreset) => {
    if (p.settings.model_entry) {
      const item = store.catalog?.items.find((i) => i.entry.id === p.settings.model_entry);
      if (item) return item.name;
    }
    return p.settings.model_ref ? displayName(p.settings.model_ref) : '';
  };

  let compared = $derived(
    leftChoice && rightChoice && !sameSelection
      ? comparePresets(leftChoice.preset, rightChoice.preset, { engineName, modelLabel })
      : null,
  );
  let visible = $derived(compared ? filterCompare(compared, { onlyDiffs, query }) : []);

  function swap() {
    const prev = leftKey;
    leftKey = rightKey;
    rightKey = prev;
  }

  function badgeText(kind: DiffKind): string {
    if (kind === 'changed') return 'geändert';
    if (kind === 'only-left') return 'nur links';
    if (kind === 'only-right') return 'nur rechts';
    return 'gleich';
  }
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && onclose()} />
<div class="scrim" role="presentation" onclick={(e) => e.target === e.currentTarget && onclose()}>
  <div class="dialog float compare-dialog" role="dialog" aria-modal="true" aria-labelledby={titleId} data-testid="template-compare">
    <header class="top">
      <div class="title-wrap">
        <h2 id={titleId}>Templates vergleichen</h2>
        {#if compared}
          <span class="chip" class:ok={compared.diffCount === 0} class:warn={compared.diffCount > 0} data-testid="compare-summary">
            {#if compared.diffCount === 0}
              Keine Unterschiede ({compared.sameCount} gleich)
            {:else}
              {compared.diffCount} {compared.diffCount === 1 ? 'Unterschied' : 'Unterschiede'} · {compared.sameCount} gleich
            {/if}
          </span>
        {/if}
      </div>
      <button class="icon ghost" aria-label="Vergleich schließen" title="Schließen" onclick={onclose}><Icon name="close" /></button>
    </header>

    <div class="pickers">
      <label class="pick">
        <span class="pick-label">Links</span>
        <select aria-label="Linkes Template" bind:value={leftKey}>
          {#if draftChoice}
            <optgroup label="Aktueller Entwurf">
              <option value={draftChoice.key}>{draftChoice.label}</option>
            </optgroup>
          {/if}
          {#if ownChoices.length}
            <optgroup label="Eigene Templates">
              {#each ownChoices as c (c.key)}<option value={c.key}>{c.label}</option>{/each}
            </optgroup>
          {/if}
          {#if standardChoices.length}
            <optgroup label="Standard-Templates">
              {#each standardChoices as c (c.key)}<option value={c.key}>{c.label}</option>{/each}
            </optgroup>
          {/if}
        </select>
      </label>

      <button class="icon swap-btn" aria-label="Links und rechts tauschen" title="Links und rechts tauschen" onclick={swap}>
        <Icon name="swap" size={18} />
      </button>

      <label class="pick">
        <span class="pick-label">Rechts</span>
        <select aria-label="Rechtes Template" bind:value={rightKey}>
          {#if draftChoice}
            <optgroup label="Aktueller Entwurf">
              <option value={draftChoice.key}>{draftChoice.label}</option>
            </optgroup>
          {/if}
          {#if ownChoices.length}
            <optgroup label="Eigene Templates">
              {#each ownChoices as c (c.key)}<option value={c.key}>{c.label}</option>{/each}
            </optgroup>
          {/if}
          {#if standardChoices.length}
            <optgroup label="Standard-Templates">
              {#each standardChoices as c (c.key)}<option value={c.key}>{c.label}</option>{/each}
            </optgroup>
          {/if}
        </select>
      </label>
    </div>

    <div class="controls">
      <input type="search" placeholder="Parameter oder Feld filtern" aria-label="Parameter filtern" bind:value={query} />
      <label class="toggle">
        <input type="checkbox" bind:checked={onlyDiffs} />
        <span>nur Unterschiede</span>
      </label>
    </div>

    <div class="body">
      {#if sameSelection}
        <p class="muted state-note">Wähle links und rechts zwei verschiedene Templates zum Vergleichen.</p>
      {:else if !compared}
        <p class="muted state-note">Es sind mindestens zwei Templates nötig.</p>
      {:else if !visible.length}
        <div class="state-note">
          {#if query.trim()}
            <p class="muted">Kein Eintrag passt zu „{query.trim()}“.</p>
          {:else if onlyDiffs && compared.diffCount === 0}
            <p class="muted">Beide Templates haben dieselben Einstellungen.</p>
            <button onclick={() => (onlyDiffs = false)}>Alle Werte anzeigen</button>
          {:else}
            <p class="muted">Keine Einträge vorhanden.</p>
          {/if}
        </div>
      {:else}
        <div class="col-heads" aria-hidden="true">
          <span>Einstellung</span>
          <span class="col-name">{leftChoice?.preset.name}</span>
          <span class="col-name">{rightChoice?.preset.name}</span>
        </div>

        {#each visible as section (section.id)}
          <section class="group" aria-label={section.title} data-testid="compare-section-{section.id}">
            <div class="group-head">
              <h3>{section.title}</h3>
              {#if section.diffCount > 0}
                <span class="muted small">{section.diffCount} {section.diffCount === 1 ? 'Unterschied' : 'Unterschiede'}</span>
              {/if}
            </div>
            <div class="rows">
              {#each section.rows as row (row.key)}
                <div class="row kind-{row.kind}" data-testid="compare-row-{row.key}" data-diff={row.kind}>
                  <div class="cell field">
                    <div class="field-top">
                      {#if row.groupTag}<span class="tag mono">{row.groupTag}</span>{/if}
                      <span class="fname" class:mono={row.mono}>{row.label}</span>
                    </div>
                    {#if row.kind !== 'same'}
                      <span class="status kind-chip-{row.kind}">{badgeText(row.kind)}</span>
                    {/if}
                  </div>
                  <div class="cell val val-left" class:unset={row.left === null}>
                    <span class="side-label">{leftChoice?.preset.name}</span>
                    <span class:mono={row.mono}>{row.left ?? '—'}</span>
                  </div>
                  <div class="cell val val-right" class:unset={row.right === null}>
                    <span class="side-label">{rightChoice?.preset.name}</span>
                    <span class:mono={row.mono}>{row.right ?? '—'}</span>
                  </div>
                </div>
              {/each}
            </div>
          </section>
        {/each}
      {/if}
    </div>

    <footer class="foot">
      <span class="muted small">Unterschiedliche Modell-Abschnittsnamen (z. B. <span class="mono">models[…]</span>) werden bei Ein-Modell-Templates direkt abgeglichen.</span>
      <button class="primary" onclick={onclose}>Schließen</button>
    </footer>
  </div>
</div>

<style>
  .compare-dialog {
    width: min(980px, calc(100vw - 32px));
    max-height: min(86vh, 840px);
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 22px 24px;
  }
  .top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }
  .title-wrap {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }
  .title-wrap h2 {
    margin: 0;
  }
  .pickers {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr);
    align-items: end;
    gap: 10px;
  }
  .pick {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
  }
  .pick-label {
    font-size: 12px;
    font-weight: 700;
    color: var(--muted);
  }
  .pick select {
    width: 100%;
    min-width: 0;
  }
  .swap-btn {
    align-self: end;
  }
  .controls {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px 18px;
  }
  .controls input[type='search'] {
    flex: 1 1 220px;
    min-width: 0;
  }
  .toggle {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
    font-weight: 600;
    cursor: pointer;
    user-select: none;
  }
  .body {
    flex: 1;
    min-height: 180px;
    overflow: auto;
    display: flex;
    flex-direction: column;
    gap: 16px;
    padding-right: 4px;
  }
  .state-note {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 10px;
    padding: 18px 4px;
  }
  .col-heads {
    display: grid;
    grid-template-columns: minmax(190px, 1.15fr) minmax(0, 1fr) minmax(0, 1fr);
    gap: 12px;
    padding: 0 12px;
    font-size: 12px;
    font-weight: 700;
    color: var(--muted);
  }
  .col-name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .group {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .group-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 10px;
    padding: 0 4px;
  }
  .group-head h3 {
    margin: 0;
  }
  .rows {
    display: flex;
    flex-direction: column;
    border: 1px solid var(--line);
    border-radius: var(--radius-field);
    overflow: hidden;
  }
  .row {
    display: grid;
    grid-template-columns: minmax(190px, 1.15fr) minmax(0, 1fr) minmax(0, 1fr);
    gap: 12px;
    padding: 10px 12px;
    border-top: 1px solid var(--line);
    background: var(--surface);
    align-items: start;
  }
  .row:first-child {
    border-top: 0;
  }
  .row.kind-changed {
    background: var(--warn-tint, var(--blue-tint));
  }
  .row.kind-only-left .val-left,
  .row.kind-only-right .val-right {
    font-weight: 700;
  }
  .row.kind-only-left {
    background: var(--ok-tint, var(--surface-2));
  }
  .row.kind-only-right {
    background: var(--blue-tint);
  }
  .cell {
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .field-top {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 4px 6px;
  }
  .tag {
    font-size: 11px;
    color: var(--muted);
  }
  .fname {
    font-weight: 700;
    font-size: 13px;
  }
  .status {
    align-self: flex-start;
    font-size: 11px;
    font-weight: 700;
    padding: 1px 7px;
    border-radius: 999px;
    background: var(--surface);
    color: var(--muted);
  }
  .kind-chip-changed {
    color: var(--amber-text);
  }
  .kind-chip-only-left {
    color: var(--green-text);
  }
  .kind-chip-only-right {
    color: var(--blue-text);
  }
  .val {
    font-size: 13px;
    line-height: 1.45;
  }
  .val.unset {
    color: var(--muted);
  }
  .side-label {
    display: none;
    font-size: 11px;
    font-weight: 700;
    color: var(--muted);
    margin-bottom: 2px;
  }
  .foot {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 10px 16px;
    padding-top: 6px;
    border-top: 1px solid var(--line);
  }
  @media (max-width: 720px) {
    .compare-dialog {
      padding: 16px;
    }
    .pickers {
      grid-template-columns: minmax(0, 1fr);
    }
    .swap-btn {
      justify-self: start;
    }
    .col-heads {
      display: none;
    }
    .row {
      grid-template-columns: minmax(0, 1fr);
      gap: 8px;
    }
    .side-label {
      display: block;
    }
  }
</style>
