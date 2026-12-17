<script lang="ts">
  // Ein Ordner mit Auswahl und Prüfung (MDL-018/AK1, AK2): Ein Modellordner wird durchsucht,
  // bevor er gilt; was dagegen spricht, steht am Feld.
  import { untrack } from 'svelte';
  import { folderProblem, folderResult } from '../lib/folders';
  import { store } from '../lib/store.svelte';
  import { transport } from '../lib/transport';
  import type { FolderCheck } from '../lib/types';
  import PathPicker from './PathPicker.svelte';

  interface Props {
    id: string;
    label: string;
    /** gewählter Ordner; leer, solange keiner gewählt ist */
    value: string;
    placeholder?: string;
    /** nach Modellen durchsuchen; sonst nur übernehmen */
    models?: boolean;
    /** Engine, deren lesbare Modelle gezählt werden; `null`: alle */
    engineId?: string | null;
    /** angefangene Eingabe, die das Feld beim Öffnen zeigt (START-003/AK10) */
    draft?: string | null;
    ondraft?: (text: string | null) => void;
    /** Leer lassen nimmt die Wahl zurück */
    clearable?: boolean;
    /** Beschriftung nur für Vorlesehilfen, wenn darüber schon eine Überschrift steht */
    hideLabel?: boolean;
    onuse: (path: string) => Promise<unknown>;
    /** Der Ordner ist selbst ein Modell und wird als solches gewählt. */
    onmodel?: (path: string) => void;
  }
  let { id, label, value, placeholder = '', models = false, engineId = null, draft = null, ondraft, clearable = false, hideLabel = false, onuse, onmodel }: Props = $props();

  let typed = $state(untrack(() => draft ?? value));
  let check = $state<FolderCheck | null>(null);
  let error = $state<string | null>(null);
  let busy = $state(false);
  let picking = $state(false);

  let problem = $derived(check && folderProblem(check));
  let result = $derived(check && !problem ? folderResult(check, engineId) : null);

  async function inspect(path: string, create = false) {
    check = await transport.invoke<FolderCheck>('folders.check', { path, create });
    return check;
  }

  /** Prüft und übernimmt; ein untauglicher Ordner bleibt mit Grund stehen. */
  export async function use(path: string, create = false) {
    typed = path;
    ondraft?.(path);
    busy = true;
    error = null;
    check = null;
    try {
      let target = path.trim();
      if (models && target) {
        const c = await inspect(target, create);
        if (c.state !== 'ok') return;
        target = typed = c.path;
      }
      await onuse(target);
      ondraft?.(null);
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }

  // Was im gewählten oder zuletzt angegebenen Ordner liegt, steht ohne Zutun da.
  $effect(() => {
    untrack(() => {
      if (models && typed.trim()) void inspect(typed.trim()).catch(() => {});
    });
  });
</script>

<div class="field" data-testid="folder-{id}">
  <label for="folder-{id}-path" class:sr-only={hideLabel}>{label}</label>
  <div class="row line">
    <input
      id="folder-{id}-path"
      class="mono grow"
      bind:value={typed}
      {placeholder}
      spellcheck="false"
      autocomplete="off"
      oninput={() => ondraft?.(typed)}
      onkeydown={(e) => e.key === 'Enter' && (typed.trim() || clearable) && use(typed)}
    />
    <button onclick={() => (picking = true)} aria-label="{label} durchsuchen">Durchsuchen</button>
    <button class:primary={typed.trim() !== value} onclick={() => use(typed)} disabled={busy || (!typed.trim() && !clearable)} aria-label="{label} übernehmen">
      {busy ? (models ? 'sucht …' : 'speichert …') : 'Übernehmen'}
    </button>
  </div>
  <div aria-live="polite">
    {#if error}<p class="error-text" data-testid="folder-problem">{error}</p>{/if}
    {#if problem && check}
      <p class="error-text" data-testid="folder-problem">{problem}</p>
      {#if check.state === 'missing'}<button onclick={() => check && use(check.path, true)}>Ordner anlegen und übernehmen</button>{/if}
      {#if check.state === 'model' && onmodel}<button onclick={() => check && onmodel(check.path)}>Dieses Modell verwenden</button>{/if}
    {/if}
    {#if result}
      <p data-testid="folder-result"><strong>{result.found}</strong></p>
      {#each result.usable as u (u)}<p class="muted">{u}</p>{/each}
      {#each result.notes as n (n)}<p class="warn-text">{n}</p>{/each}
    {/if}
  </div>
</div>

{#if picking}
  <PathPicker
    title="{label} wählen"
    start={typed.trim() || value || store.info?.model_root || null}
    onpick={(p) => {
      picking = false;
      void use(p);
    }}
    onclose={() => (picking = false)}
  />
{/if}

<style>
  .field {
    display: grid;
    gap: 8px;
  }
  .field > label {
    font-weight: 500;
  }
  .line {
    flex-wrap: wrap;
  }
  .line input {
    flex: 1 1 260px;
    min-width: 0;
  }
  p {
    margin: 0 0 4px;
    font-size: 13px;
    overflow-wrap: anywhere;
  }
</style>
