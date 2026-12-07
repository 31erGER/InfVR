<script lang="ts">
  // Ort auf dem Datenträger des Dienstes wählen (MDL-003/AK1, MDL-004, MDL-013/AK3). Blättert
  // über den Dienst statt über einen Dateidialog des Systems, damit es auch im
  // Entwicklungsmodus im Browser funktioniert (Dienst im Container).
  import { untrack } from 'svelte';
  import { formatBytes } from '../lib/format';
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

  $effect(() => {
    untrack(() => void go(start));
  });

  const join = (dir: string, name: string) => (dir.endsWith('/') ? dir + name : `${dir}/${name}`);
</script>

<div class="backdrop">
  <div class="dialog card" role="dialog" aria-modal="true" aria-label={title}>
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
      <button onclick={() => view?.parent && go(view.parent)} disabled={!view?.parent} title="übergeordneter Ordner">↑</button>
    </div>
    {#if error}<p class="error-text">{error}</p>{/if}
    {#if view}
      <ul class="entries">
        {#each view.dirs as d (d.name)}
          <li>
            <button class="entry" onclick={() => go(join(view!.path, d.name))}>📁 {d.name}</button>
            {#if d.model}<span class="badge">Modell</span>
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
    <div class="row">
      <span class="muted small grow">Gewählt wird ein Ort, an dem der Dienst liest; im Container sind das die eingehängten Ordner.</span>
      <button onclick={onclose}>Abbrechen</button>
      <button class="primary" onclick={() => view && onpick(view.path)} disabled={!view}>Diesen Ordner wählen</button>
    </div>
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    background: rgba(5, 8, 11, 0.6);
    display: grid;
    place-items: center;
    z-index: 95;
  }
  .dialog {
    width: min(720px, calc(100vw - 32px));
    max-height: calc(100vh - 48px);
    display: grid;
    gap: 8px;
    grid-template-rows: auto auto auto 1fr auto;
  }
  h2 {
    margin: 0;
    font-size: 17px;
  }
  .entries {
    list-style: none;
    margin: 0;
    padding: 0;
    overflow: auto;
    max-height: 50vh;
    border: 1px solid var(--line);
    border-radius: 6px;
  }
  .entries li {
    display: flex;
    gap: 8px;
    align-items: center;
    padding: 2px 8px;
  }
  .entry {
    background: none;
    border: none;
    text-align: left;
    flex: 1;
    padding: 4px 0;
  }
  .badge {
    font-size: 11px;
    border: 1px solid var(--green);
    color: var(--green);
    border-radius: 4px;
    padding: 0 6px;
  }
  .small {
    font-size: 12px;
  }
</style>
