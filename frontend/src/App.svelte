<script lang="ts">
  // Wurzel: wählt zwischen neuer und bisheriger Oberfläche (UI-011, Spec v1.13 §6). Verbindung
  // und Zustand liegen im gemeinsamen Store; ein Wechsel baut nur die Darstellung neu auf.
  import { externalLinks } from './lib/links';
  import { store } from './lib/store.svelte';
  import { transport } from './lib/transport';
  import Shell from './ui/Shell.svelte';
  import ClassicApp from './views/ClassicApp.svelte';
  import CloseDialog from './views/CloseDialog.svelte';
  import DaemonDialog from './views/DaemonDialog.svelte';

  store.start();

  // DIST-020/AK4: In der Desktop-App öffnen Links in einen neuen Tab im Browser des Systems.
  $effect(() => externalLinks(document, transport.openExternal && ((url: string) => store.attempt(() => transport.openExternal!(url)))));
</script>

{#if store.ui === 'classic'}
  <ClassicApp />
{:else if store.ui === 'new'}
  <Shell />
{/if}
<CloseDialog />
<DaemonDialog />
