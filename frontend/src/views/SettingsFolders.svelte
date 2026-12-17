<script lang="ts">
  // Ordner in den Einstellungen (MDL-018/AK1, AK3; CMD-005/AK5): der Modellordner für alle
  // Engines, abweichende je Engine und der Ordner der Templates.
  import { store } from '../lib/store.svelte';
  import { transport } from '../lib/transport';
  import type { Folders } from '../lib/types';
  import FolderField from './FolderField.svelte';

  let folders = $state<Folders | null>(null);

  async function load() {
    folders = (await store.attempt(() => transport.invoke<Folders>('folders.get'))) ?? folders;
  }
  void load();

  // Ein leerer Pfad nimmt die eigene Wahl zurück; es gilt wieder die Vorgabe.
  async function set(key: string, value: unknown) {
    await transport.invoke('settings.set', { key, value });
    await load();
    if (key === 'template_dir') await store.refreshPresets();
    else await store.refreshCatalog(true);
  }
  const overrides = (kind: string, path: string) => ({
    ...Object.fromEntries((folders?.engines ?? []).filter((e) => e.path).map((e) => [e.kind, e.path])),
    [kind]: path,
  });
  const engineOf = (kind: string) => store.engines.find((e) => e.kind === kind)?.id ?? null;
</script>

{#if folders}
  {@const f = folders}
  <div class="card folders" data-testid="folders">
    <h2>Ordner</h2>
    <section>
      <FolderField id="models" label="Modellordner" models clearable value={f.models_chosen ? f.models : ''} placeholder={f.models} onuse={(p) => set('download_dir', p)} />
      <p class="muted small">Gilt für alle Engines: InfVR sucht hier nach Modellen, auch in Unterordnern, und legt Downloads hier ab.</p>
    </section>
    <section>
      {#key f.templates}
        <FolderField id="templates" label="Ordner für Templates" clearable value={f.templates_chosen ? f.templates : ''} placeholder={f.templates} onuse={(p) => set('template_dir', p)} />
      {/key}
      <p class="muted small">
        Je Template eine kleine Textdatei, derzeit {f.template_count}. Beim Wechsel ziehen sie mit um.
        {#if f.templates_suggested}<button class="link" onclick={() => store.attempt(() => set('template_dir', f.templates_suggested))}>{f.templates_suggested} verwenden</button>{/if}
      </p>
    </section>
    {#if f.engines.length}
      <details open={f.engines.some((e) => e.path)}>
        <summary>Anderer Modellordner für eine einzelne Engine</summary>
        <p class="muted small">Downloads für diese Engine landen dann dort; im Modellordner wird weiter gesucht. Leer heißt: Es gilt der Modellordner.</p>
        {#each f.engines as e (e.kind)}
          <section>
            <FolderField id="engine-{e.kind}" label={e.title} models clearable engineId={engineOf(e.kind)} value={e.path ?? ''} placeholder={f.models} onuse={(p) => set('engine_model_dirs', overrides(e.kind, p))} />
          </section>
        {/each}
      </details>
    {/if}
  </div>
{/if}

<style>
  .folders {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 16px;
  }
  section {
    display: grid;
    gap: 6px;
  }
  details section {
    margin-top: 14px;
  }
  details p {
    margin-top: 8px;
  }
  p {
    margin: 0;
  }
  .small {
    font-size: 13px;
    overflow-wrap: anywhere;
  }
</style>
