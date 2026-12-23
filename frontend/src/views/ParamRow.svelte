<script lang="ts">
  // Ein Parameter als kompakte Flag-Karte (E-052): lesbarer Name, Original-Flag
  // (kopierbar), Ein-Satz-Zusammenfassung und typgerechtes Bedienelement mit
  // Prüfung und Zurücksetzen (FLAG-002, FLAG-004, FLAG-005, FLAG-012). Die volle
  // Erklärung der Engine steht im `?`-Popover, nicht mehr immer sichtbar.
  import { differsFromDefault, flagInfo, parseInput, widgetFor } from '../lib/params';
  import type { ParamDef } from '../lib/types';

  interface Props {
    def: ParamDef;
    isNew: boolean;
    set: boolean;
    value: unknown;
    onchange: (value: unknown) => void;
    onreset: () => void;
    /** E-051: nur in der neuen Oberfläche gesetzt; ohne onfavorite kein Stern. */
    favorite?: boolean;
    onfavorite?: () => void;
    /** E-053: Gebrauchsfall-Gruppe, in der das Flag steht; ohne Angabe entfällt der Abschnitt. */
    contextTitle?: string;
    contextHint?: string;
  }

  let { def, isNew, set, value, onchange, onreset, favorite = false, onfavorite, contextTitle = '', contextHint = '' }: Props = $props();
  let widget = $derived(widgetFor(def.value_type));
  let info = $derived(flagInfo(def, value));
  // E-052: Erklärung als aufklappbares Popover (Klick, nicht Hover) – tastatur- und
  // berührungstauglich, mit ×, Esc und Klick-von-außen zum Schließen.
  let open = $state(false);
  let helpBtn: HTMLButtonElement | undefined = $state();
  let popover: HTMLDivElement | undefined = $state();
  let popId = `flag-help-${Math.random().toString(36).slice(2, 8)}`;
  function close(returnFocus = false) {
    open = false;
    if (returnFocus) helpBtn?.focus();
  }
  function onWindowClick(e: MouseEvent) {
    if (open && !popover?.contains(e.target as Node) && !helpBtn?.contains(e.target as Node)) close();
  }
  function onWindowKey(e: KeyboardEvent) {
    if (open && e.key === 'Escape') close(true);
  }
  // FLAG-011: Verweis auf einen geheimen Wert statt Klartext
  let secretName = $derived(
    value && typeof value === 'object' && !Array.isArray(value) && '$secret' in value
      ? String((value as Record<string, unknown>)['$secret'])
      : null,
  );

  function makeSecret() {
    const name = prompt('Name des geheimen Werts im Schlüsselbund (z. B. api_key):')?.trim();
    if (name && /^[a-z0-9_-]+$/.test(name)) onchange({ $secret: name });
  }
  let error = $state<string | null>(null);
  let draft = $state('');

  $effect(() => {
    draft = text(value);
    error = null;
  });

  function text(v: unknown): string {
    if (v === undefined || v === null) return '';
    // Werte in mehreren Formen stehen einzeilig als JSON im Eingabefeld
    if (def.value_type.kind === 'any' && typeof v === 'object') return JSON.stringify(v);
    if (Array.isArray(v)) return v.join('\n');
    if (typeof v === 'object') return JSON.stringify(v, null, 2);
    return String(v);
  }

  function commit(input: string) {
    if (input.trim() === '' && widget !== 'list') {
      onreset();
      return;
    }
    const parsed = parseInput(def.value_type, input);
    if (parsed.ok) {
      error = null;
      onchange(parsed.value);
    } else {
      error = parsed.error;
    }
  }

  function copyName() {
    void navigator.clipboard.writeText(def.name);
  }
</script>

<div class="param" class:set>
  <div class="head row">
    <span class="human-name">{info.name}</span>
    <button class="name link mono" title="Namen kopieren" onclick={copyName}>{def.name}</button>
    {#each def.aliases as a}<span class="mono muted">{a}</span>{/each}
    {#if isNew}<span class="badge accent-text">NEU</span>{/if}
    {#if def.deprecated}<span class="badge error-text">veraltet</span>{/if}
    <!-- geänderter Wert: Marke in --amber und Text (Spec v1.7 §6.3, UI-004/AK4) -->
    {#if set && differsFromDefault(def, value)}<span class="badge changed">geändert</span>{/if}
    <span class="grow"></span>
    <span class="muted default">Standard: <span class="mono">{def.default === null || def.default === undefined ? '–' : text(def.default)}</span></span>
    <button
      type="button"
      class="help-btn"
      bind:this={helpBtn}
      aria-expanded={open}
      aria-controls={popId}
      aria-label="Erklärung zu {def.name}"
      title="Erklärung zu {def.name}"
      onclick={() => (open = !open)}>?</button>
    {#if onfavorite}
      <button
        class="fav"
        class:marked={favorite}
        aria-pressed={favorite}
        aria-label={favorite ? 'Favorit entfernen' : 'Als Favorit markieren'}
        title={favorite ? 'Favorit entfernen' : 'Als Favorit markieren'}
        onclick={onfavorite}>{favorite ? '★' : '☆'}</button>
    {/if}
    <button class="reset" disabled={!set} onclick={onreset} title="auf Standard zurücksetzen" aria-label="auf Standard zurücksetzen">↺</button>
  </div>
  <p class="summary">{info.summary}</p>
  {#if open}
    <div class="popover" role="dialog" aria-label="Erklärung zu {def.name}" id={popId} bind:this={popover}>
      <div class="pop-head">
        <h4 class="pop-title">{info.name}</h4>
        <button type="button" class="pop-close" aria-label="Erklärung schließen" onclick={() => close(true)}>×</button>
      </div>
      <h4>Auf einen Blick</h4>
      <dl class="facts">
        <dt>Flag</dt>
        <dd class="mono">{def.name}</dd>
        {#if info.aliases.length}<dt>Aliasse</dt><dd class="mono">{info.aliases.join(', ')}</dd>{/if}
        <dt>Typ</dt>
        <dd>{info.typeLabel}</dd>
        <dt>Standard</dt>
        <dd class="mono">{info.hasStandard ? text(info.standard) : 'kein Standard angegeben'}</dd>
        <dt>Aktuell</dt>
        <dd class="mono">{info.set ? text(info.current) : 'nicht gesetzt'}</dd>
        <dt>Status</dt>
        <dd>{[info.set ? (info.changed ? 'gesetzt, weicht vom Standard ab' : 'gesetzt') : 'nicht gesetzt – der Standard gilt', info.deprecated ? 'veraltet' : '', isNew ? 'neu' : ''].filter(Boolean).join(' · ')}</dd>
      </dl>
      {#if contextTitle || contextHint}
        <h4>Gebrauchsfall</h4>
        {#if contextTitle}<p><strong>{contextTitle}</strong></p>{/if}
        {#if contextHint}<p class="muted">{contextHint}</p>{/if}
      {/if}
      <h4>Was es bewirkt</h4>
      {#if info.helpParagraphs.length}
        {#each info.helpParagraphs as para}<p class="pop-help">{para}</p>{/each}
      {:else}
        <p>Die Engine beschreibt dieses Flag nicht.</p>
      {/if}
      <h4>So wird es verwendet</h4>
      <p>{info.inputHint}</p>
      <ul class="examples">
        {#each info.exampleNotes as ex}<li><span class="mono">{ex.value}</span> <span class="muted">– {ex.note}</span></li>{/each}
      </ul>
      <p class="muted">Beispiele sind keine Empfehlung: Sie zeigen nur, wie Werte aussehen.</p>
      <h4>Standard &amp; aktueller Wert</h4>
      <p>Standard: <span class="mono">{info.hasStandard ? text(info.standard) : 'kein Standard angegeben'}</span></p>
      <p>Aktuell: <span class="mono">{info.set ? text(info.current) : 'nicht gesetzt'}</span></p>
      {#if info.set && info.changed}<p>Der aktuelle Wert weicht vom Standard ab. Die Wirkung beschreibt der Hilftext oben; ob der andere Wert besser passt, sagt die Engine nicht.</p>
      {:else if info.set}<p>Der aktuelle Wert stimmt mit dem Standard überein.</p>
      {:else if info.hasStandard}<p>Es gilt der Standard der Engine, solange das Feld leer bleibt.</p>
      {:else}<p>Kein Standard angegeben: Ein leeres Feld setzt das Flag nicht.</p>{/if}
      {#if info.deprecated || isNew || secretName}
        <h4>Hinweise</h4>
        <ul class="examples">
          {#if info.deprecated}<li>Dieses Flag ist veraltet (Markierung der Engine).</li>{/if}
          {#if isNew}<li>Nicht in der Zuordnungsdatei genannt – als neu markiert.</li>{/if}
          {#if secretName}<li>Der Wert liegt als Verweis im Schlüsselbund: <span class="mono">‹geheim:{secretName}›</span></li>{/if}
        </ul>
      {/if}
      <h4>Empfehlung</h4>
      {#if info.recommendation}<p>{info.recommendation}</p>{:else}<p>Keine Empfehlung hinterlegt: InfVR gibt keine Werte vor, weil keine geprüfte Quelle vorliegt. Der Standard der Engine gilt, solange das Feld leer ist; die Beispiele oben zeigen nur mögliche Formen.</p>{/if}
    </div>
  {/if}
  <div class="control">
    {#if secretName}
      <span class="mono secret">‹geheim:{secretName}›</span>
    {:else if widget === 'switch'}
      <select
        value={set ? String(value) : ''}
        onchange={(e) => {
          const v = (e.currentTarget as HTMLSelectElement).value;
          if (v === '') onreset();
          else onchange(v === 'true');
        }}
      >
        <option value="">Standard der Engine</option>
        <option value="true">ein{def.value_type.kind === 'bool' ? ` (${def.name})` : ''}</option>
        {#if def.value_type.kind === 'bool' && def.value_type.negation}
          <option value="false">aus ({def.value_type.negation})</option>
        {/if}
      </select>
    {:else if widget === 'select' && def.value_type.kind === 'enum'}
      <select value={set ? String(value) : ''} onchange={(e) => commit((e.currentTarget as HTMLSelectElement).value)}>
        <option value="">Standard der Engine</option>
        {#each def.value_type.choices as c}<option value={c}>{c}</option>{/each}
      </select>
    {:else if widget === 'list' || widget === 'json'}
      <textarea
        class="mono"
        rows={widget === 'json' ? 4 : 3}
        placeholder={widget === 'list' ? 'ein Eintrag je Zeile' : '{"schlüssel": "wert"}'}
        bind:value={draft}
        onblur={() => (draft.trim() === '' ? onreset() : commit(draft))}
      ></textarea>
    {:else}
      <input
        class="mono"
        inputmode={widget === 'number' ? 'decimal' : 'text'}
        bind:value={draft}
        onchange={() => commit(draft)}
        placeholder="Standard der Engine"
      />
    {/if}
    {#if error}<span class="error-text">{error} – nicht übernommen</span>{/if}
    {#if !secretName && widget === 'text'}
      <button class="secret-btn" onclick={makeSecret} title="Wert aus dem Schlüsselbund verwenden">geheim</button>
    {/if}
  </div>
</div>

<svelte:window onclick={onWindowClick} onkeydown={onWindowKey} />

<style>
  /* Zeile flach; nur ihr Bedienelement hat Tiefe (Spec v1.7 §6.3) */
  .param {
    position: relative;
    padding: 12px var(--pad-tile);
    border-top: 1px solid var(--line);
  }
  .head {
    flex-wrap: wrap;
  }
  .human-name {
    font-weight: 700;
  }
  .name {
    font-weight: 600;
  }
  .set .name {
    color: var(--amber-text);
  }
  .summary {
    margin: 4px 0 8px;
    color: var(--muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .help-btn {
    min-width: 40px;
    padding: 0 10px;
    font-weight: 700;
  }
  /* Ausklappbares Panel statt schwebender Fläche: UI-002/AK3 verbietet Tiefe in Ansichten. */
  .popover {
    margin-bottom: 8px;
    padding: 12px var(--pad-tile);
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 12px;
  }
  .pop-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  .popover h4 {
    margin: 10px 0 4px;
  }
  .pop-help {
    white-space: pre-line;
  }
  .facts {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 4px 12px;
    margin: 0 0 4px;
  }
  .facts dt {
    color: var(--muted);
  }
  .facts dd {
    margin: 0;
    overflow-wrap: anywhere;
  }
  .examples {
    margin: 0 0 4px;
    padding-left: 18px;
  }
  .default {
    font-size: 12px;
  }
  .reset {
    min-width: 40px;
    padding: 0 10px;
  }
  .fav {
    min-width: 40px;
    padding: 0 10px;
  }
  .fav.marked {
    color: var(--amber-text);
  }
  .control {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: center;
  }
  .secret {
    color: var(--amber-text);
  }
  .secret-btn {
    font-size: 12px;
  }
  .control input,
  .control textarea {
    width: min(520px, 100%);
  }
</style>
