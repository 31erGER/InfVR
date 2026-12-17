<script lang="ts">
  // Ort auf dem Datenträger des Dienstes wählen (MDL-003/AK1, MDL-004, MDL-013/AK3). Blättert
  // über den Dienst statt über einen Dateidialog des Systems, damit es auch im
  // Entwicklungsmodus im Browser funktioniert (Dienst im Container).
  import { untrack } from 'svelte';
  import { formatBytes } from '../lib/format';
  import { store } from '../lib/store.svelte';
  import { transport } from '../lib/transport';
  import type { Browse } from '../lib/types';

  interface Props {
    title: string;
    start?: string | null;
    /** auch Dateien wählbar (Modelldateien eines Adapters) */
    files?: boolean;
    onpick: (path: string) => void;
    onclose: () => void;
  }
  let { title, start = null, files = false, onpick, onclose }: Props = $props();

  let view = $state<Browse | null>(null);
  let typed = $state('');
  let error = $state<string | null>(null);

  async function go(path: string | null) {
    try {
      view = await transport.invoke<Browse>('fs.browse', { path });
      typed = view.path;
      error = null;
    } catch (e) {
      error = (e as Error).message;
    }
  }

  // Gibt es den vorgeschlagenen Ordner nicht, beginnt die Auswahl an der Vorgabe des Dienstes.
  async function open() {
    if (start) await go(start);
    if (!view) await go(null);
  }
  $effect(() => {
    untrack(() => void open());
  });

  const join = (dir: string, name: string) => (dir.endsWith('/') ? dir + name : `${dir}/${name}`);
</script>

<div class="scrim">
  <div class="dialog float" role="dialog" aria-modal="true" aria-label={title}>
    <h2>{title}</h2>
    <div class="row">
      <input
        class="mono grow"
        aria-label="Pfad"
        bind:value={typed}
        onkeydown={(e) => e.key === 'Enter' && go(typed)}
        placeholder="/modelle"
      />
      <button onclick={() => go(typed)}>Öffnen</button>
      <button onclick={() => view?.parent && go(view.parent)} disabled={!view?.parent} title="übergeordneter Ordner" aria-label="übergeordneter Ordner">↑</button>
    </div>
    {#if error}<p class="error-text">{error}</p>{/if}
    {#if view}
      <ul class="entries">
        {#each view.dirs as d (d.name)}
          <li>
            <button class="entry" onclick={() => go(join(view!.path, d.name))}>📁 {d.name}</button>
            {#if d.model}<span class="badge ok-text">Modell</span>
              <button onclick={() => onpick(join(view!.path, d.name))}>wählen</button>{/if}
          </li>
        {/each}
        {#if files}
          {#each view.files as [name, size] (name)}
            <li>
              <button class="entry" onclick={() => onpick(join(view!.path, name))}>📄 {name}</button>
              <span class="muted small">{formatBytes(size)}</span>
            </li>
          {/each}
        {/if}
        {#if !view.dirs.length && !(files && view.files.length)}<li class="muted">leer</li>{/if}
      </ul>
    {/if}
    <div class="actions">
      <span class="muted small grow">{#if store.info?.container}InfVR läuft im Container und sieht nur die dort eingehängten Ordner.{/if}</span>
      <button onclick={onclose}>Abbrechen</button>
      <button class="primary" onclick={() => view && onpick(view.path)} disabled={!view}>Diesen Ordner wählen</button>
    </div>
  </div>
</div>

<style>
  .scrim {
    z-index: 95;
  }
  .dialog {
    width: min(720px, 100%);
    gap: 10px;
    grid-template-rows: auto auto auto minmax(0, 1fr) auto;
  }
  .actions {
    align-items: center;
  }
  .entries {
    list-style: none;
    margin: 0;
    padding: 2px;
    overflow: auto;
    max-height: 50vh;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 8px;
  }
  .entries li {
    display: flex;
    gap: 10px;
    align-items: center;
  }
  .entry {
    flex: 1;
    justify-content: flex-start;
    min-width: 0;
    text-align: left;
    font-weight: 500;
    overflow-wrap: anywhere;
  }
  .small {
    font-size: 12px;
  }
</style>
