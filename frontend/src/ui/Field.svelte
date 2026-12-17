<script lang="ts">
  // Eine Einstellung: links Name und Wirkung, rechts das Bedienelement, dahinter zurück zur
  // Vorgabe (RES-006). Ein abgelehnter Wert wird darunter begründet.
  import Icon from './Icon.svelte';
  import { settings, type Key } from './settings.svelte';

  interface Props {
    key: Key;
    label: string;
    hint?: string;
    kind?: 'number' | 'switch' | 'text' | 'list';
    /** hinter dem Feld, z. B. „Sekunden“ */
    unit?: string;
    placeholder?: string;
    /** leer heißt „keine Angabe“ statt 0 */
    optional?: boolean;
    /** Anzeige = gespeicherter Wert / factor */
    factor?: number;
  }
  let { key, label, hint, kind = 'number', unit, placeholder, optional = false, factor = 1 }: Props = $props();

  let value = $derived(settings.values?.[key]);
  let shown = $derived(value == null ? '' : kind === 'list' ? (value as string[]).join(', ') : kind === 'number' ? String((value as number) / factor) : String(value));
  let error = $derived(settings.errors[key]);

  function commit(e: Event) {
    const el = e.currentTarget as HTMLInputElement;
    if (kind === 'switch') void settings.set(key, el.checked);
    else if (kind === 'list') void settings.set(key, el.value.split(/[\s,]+/).filter(Boolean));
    else if (kind === 'text') void settings.set(key, el.value.trim());
    else if (el.value === '') void (optional ? settings.set(key, null) : settings.reset(key));
    else void settings.set(key, Math.round(Number(el.value) * factor));
  }
</script>

<div class="setting" data-testid="setting-{key}">
  <label for="set-{key}">
    <span class="name">{label}</span>
    {#if hint}<span class="hint">{hint}</span>{/if}
  </label>
  <div class="control" class:wide={kind === 'text' || kind === 'list'}>
    {#if kind === 'switch'}
      <input id="set-{key}" type="checkbox" checked={value === true} onchange={commit} />
    {:else}
      <input id="set-{key}" class:mono={kind !== 'number'} type={kind === 'number' ? 'number' : 'text'} value={shown} {placeholder} onchange={commit} aria-invalid={error ? 'true' : undefined} />
      {#if unit}<span class="unit">{unit}</span>{/if}
    {/if}
    <button class="icon ghost reset" aria-label="„{label}“ auf die Vorgabe zurücksetzen" title="Auf die Vorgabe zurücksetzen" onclick={() => settings.reset(key)}><Icon name="restart" size={18} /></button>
  </div>
  {#if error}<p class="error-text" role="alert">{error}</p>{/if}
</div>

<style>
  .setting {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    gap: 6px 28px;
    padding: 14px 0;
  }
  label {
    display: grid;
    gap: 2px;
    cursor: pointer;
  }
  .name {
    font-weight: 700;
  }
  .hint {
    max-width: 62ch;
    font-size: 13px;
    color: var(--muted);
  }
  .control {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 8px;
  }
  /* links vom Feld, damit alle Bedienelemente rechts fluchten; erscheint mit dem Zeiger oder Fokus */
  .reset {
    order: -1;
    color: var(--muted);
  }
  @media (hover: hover) {
    .setting:not(:hover):not(:focus-within) .reset {
      opacity: 0;
    }
  }
  .control input[type='number'] {
    width: 112px;
  }
  .wide input {
    width: 260px;
  }
  .unit {
    min-width: 64px;
    font-size: 13px;
    color: var(--muted);
  }
  .error-text {
    grid-column: 1 / -1;
  }
  @media (max-width: 759.98px) {
    .setting {
      grid-template-columns: minmax(0, 1fr);
    }
    .control {
      justify-content: flex-start;
    }
    .reset {
      order: 0;
    }
    .wide input {
      flex: 1;
      width: auto;
      min-width: 0;
    }
  }
</style>
