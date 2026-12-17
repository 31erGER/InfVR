<script lang="ts">
  // Rezept anzeigen und bearbeiten (ENG-017): Varianten, Voraussetzungen und Schritte
  // sichtbar (AK1), Text bearbeiten und speichern (AK2), duplizieren und auf die Vorlage
  // zurücksetzen (AK3), ungültige Fassungen werden nicht gespeichert (AK4).
  import { untrack } from 'svelte';
  import { store } from '../lib/store.svelte';
  import { transport } from '../lib/transport';
  import type { RecipeDoc } from '../lib/types';

  interface Props {
    kind: string;
    onchange?: () => void;
  }
  let { kind, onchange }: Props = $props();

  let doc = $state<RecipeDoc | null>(null);
  let text = $state('');
  let saveError = $state<string | null>(null);
  let dirty = $derived(doc !== null && text !== doc.text);

  async function load() {
    const d = await store.attempt(() => transport.invoke<RecipeDoc>('recipes.get', { kind }));
    if (d) apply(d, false);
  }

  /** Übernimmt einen Stand; `notify` meldet eine Änderung nach außen (nicht beim Laden,
   *  sonst lädt die Liste neu, baut den Editor neu auf und lädt wieder – endlos). */
  function apply(d: RecipeDoc, notify = true) {
    doc = d;
    text = d.text;
    saveError = null;
    if (notify) onchange?.();
  }

  // Neu laden nur, wenn eine andere Engine gewählt wird – nie über Änderungen, die das
  // Laden selbst auslöst; sonst ginge eine noch nicht gespeicherte Eingabe verloren.
  $effect(() => {
    void kind;
    untrack(() => void load());
  });

  async function save() {
    try {
      apply(await transport.invoke<RecipeDoc>('recipes.save', { kind, text }));
    } catch (e) {
      saveError = (e as Error).message;
    }
  }

  async function reset() {
    if (!confirm('Rezept auf die mitgelieferte Fassung zurücksetzen? Eigene Änderungen gehen verloren.')) return;
    const d = await store.attempt(() => transport.invoke<RecipeDoc>('recipes.reset', { kind }));
    if (d) apply(d);
  }

  async function duplicate(variant: string) {
    const id = prompt('Kennung der Kopie (Kleinbuchstaben, Ziffern, - und _):', `${variant}-kopie`)?.trim();
    if (!id) return;
    const d = await store.attempt(() => transport.invoke<RecipeDoc>('recipes.duplicate_variant', { kind, variant, id }));
    if (d) apply(d);
  }
</script>

{#if doc}
  <div class="editor" data-testid="recipe-{kind}">
    <div class="row">
      <h3>Rezept {doc.title}</h3>
      {#if doc.customized}<span class="badge changed">vom Benutzer angepasst</span>{:else}<span class="badge">mitgeliefert</span>{/if}
      <span class="grow"></span>
      {#if doc.customized && doc.has_template}<button onclick={reset}>Auf mitgelieferte Fassung zurücksetzen</button>{/if}
    </div>
    {#if doc.error}<p class="error-text">Die Datei ist ungültig: {doc.error}</p>{/if}
    {#if doc.recipe}
      <div class="overview">
        <div>
          <h4>Voraussetzungen</h4>
          {#each doc.recipe.prerequisites as p}
            <p>
              <strong>{p.title}</strong>
              <span class="mono muted">{p.check.join(' ')}</span>
              {#if p.minimum}<span class="muted">ab {p.minimum}</span>{/if}
              {#if p.below}<span class="muted">unter {p.below}</span>{/if}
              {#if p.needed_for?.length}<span class="muted">· für {p.needed_for.map((n) => (n === 'install' ? 'Installation' : 'Registrieren')).join(', ')}</span>{/if}
            </p>
            {#if p.hints.default}<p class="muted small">Hinweis: {p.hints.default}</p>{/if}
          {/each}
        </div>
        {#each doc.recipe.variants as v}
          <div class="variant">
            <div class="row">
              <h4>{v.title}</h4>
              <span class="mono muted">{v.id}</span>
              <span class="grow"></span>
              <button onclick={() => duplicate(v.id)}>Duplizieren</button>
            </div>
            {#if v.description}<p class="muted small">{v.description}</p>{/if}
            <ol>
              {#each v.steps as s}<li>{s.title}: <code class="mono">{s.run.join(' ')}</code></li>{/each}
            </ol>
            {#if v.update_steps.length}
              <p class="muted small">Eigene Schritte für die Aktualisierung: {v.update_steps.length}</p>
            {/if}
            <!-- ENG-018/AK1, AK4, AK5: wie die neueste Version ermittelt wird; änderbar im Text unten -->
            {#if v.latest}
              <p class="small">
                Neueste Version: <code class="mono">{v.latest.run.join(' ')}</code>, gelesen per
                {'json' in v.latest.extract ? `JSON-Pfad ${v.latest.extract.json}` : `Muster ${v.latest.extract.regex}`}
                · Quelle: {v.latest.source}{#if v.latest.changes} · Änderungen: <span class="mono">{v.latest.changes}</span>{/if}
              </p>
            {:else}
              <p class="muted small">Diese Variante nennt keine Abfrage der neuesten Version; für sie wird nicht nach Updates gesucht.</p>
            {/if}
            {#each v.inputs ?? [] as i}
              <p class="muted small">Eingabe {i.title} (<span class="mono">{'{'}{i.id}{'}'}</span>){i.default ? `, Vorgabe ${i.default}` : ''}{i.detect.length ? ', wird erkannt' : ''}</p>
            {/each}
          </div>
        {/each}
      </div>
    {/if}
    <label class="text">
      Rezept als Text (TOML) – <span class="mono">{'{dir}'}</span> steht für das Verzeichnis der Installation
      <textarea class="mono" rows="14" bind:value={text} spellcheck="false"></textarea>
    </label>
    {#if saveError}<p class="error-text" data-testid="recipe-error">Nicht gespeichert: {saveError}</p>{/if}
    <div class="row">
      <span class="grow"></span>
      <button onclick={() => doc && (text = doc.text)} disabled={!dirty}>Verwerfen</button>
      <button class="primary" onclick={save} disabled={!dirty}>Speichern</button>
    </div>
  </div>
{/if}

<style>
  .editor {
    display: grid;
    gap: 10px;
    border-top: 1px solid var(--line);
    padding-top: 12px;
  }
  .editor .row {
    flex-wrap: wrap;
  }
  h3 {
    font: 800 15px var(--font-head);
    color: var(--text);
  }
  h4 {
    margin: 0;
    font-size: 14px;
    font-family: var(--font-ui);
    font-weight: 600;
  }
  .overview {
    display: grid;
    gap: 12px;
  }
  .overview p {
    margin: 2px 0;
  }
  .variant {
    padding-top: 10px;
    border-top: 1px solid var(--line);
  }
  .variant ol {
    margin: 4px 0;
    padding-left: 20px;
  }
  code {
    background: var(--surface-2);
    padding: 1px 5px;
    border-radius: 6px;
    word-break: break-all;
  }
  .text {
    display: grid;
    gap: 4px;
    color: var(--muted);
    font-size: 12px;
  }
  .text textarea {
    color: var(--text);
  }
  .small {
    font-size: 12px;
  }
</style>
