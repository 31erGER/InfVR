<script lang="ts">
  // Ein Parameter: exakter Name (kopierbar), Hilfetext der Engine, Standard, typgerechtes
  // Bedienelement mit Prüfung und Zurücksetzen (FLAG-002, FLAG-004, FLAG-005, FLAG-012).
  import { differsFromDefault, parseInput, widgetFor } from '../lib/params';
  import type { ParamDef } from '../lib/types';

  interface Props {
    def: ParamDef;
    isNew: boolean;
    set: boolean;
    value: unknown;
    onchange: (value: unknown) => void;
    onreset: () => void;
  }

  let { def, isNew, set, value, onchange, onreset }: Props = $props();
  let widget = $derived(widgetFor(def.value_type));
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
    <button class="name mono" title="Namen kopieren" onclick={copyName}>{def.name}</button>
    {#each def.aliases as a}<span class="mono muted">{a}</span>{/each}
    {#if isNew}<span class="badge new">NEU</span>{/if}
    {#if def.deprecated}<span class="badge old">veraltet</span>{/if}
    {#if set && differsFromDefault(def, value)}<span class="badge changed-badge">geändert</span>{/if}
    <span class="grow"></span>
    <span class="muted default">Standard: <span class="mono">{def.default === null || def.default === undefined ? '–' : text(def.default)}</span></span>
    <button class="reset" disabled={!set} onclick={onreset} title="auf Standard zurücksetzen">↺</button>
  </div>
  {#if def.help}<p class="help">{def.help}</p>{/if}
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

<style>
  .param {
    padding: 10px 12px;
    border-top: 1px solid var(--line);
  }
  .param.set {
    background: rgba(242, 163, 58, 0.05);
  }
  .name {
    background: none;
    border: none;
    padding: 0;
    color: var(--blue);
    font-weight: 600;
  }
  .set .name {
    color: var(--amber-text);
  }
  .help {
    margin: 4px 0 6px;
    color: var(--muted);
    white-space: pre-line;
  }
  .badge {
    font-size: 11px;
    border-radius: 4px;
    padding: 1px 6px;
    border: 1px solid var(--line);
  }
  .new {
    border-color: var(--blue);
    color: var(--blue);
  }
  .old {
    border-color: var(--red);
    color: var(--red);
  }
  .changed-badge {
    border-color: var(--amber);
    color: var(--amber-text);
  }
  .default {
    font-size: 12px;
  }
  .reset {
    padding: 2px 8px;
  }
  .control {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .secret {
    color: var(--amber-text);
  }
  .secret-btn {
    padding: 2px 8px;
    font-size: 12px;
  }
  .control input,
  .control textarea {
    width: min(520px, 100%);
  }
</style>
