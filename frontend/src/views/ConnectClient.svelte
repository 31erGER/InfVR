<script lang="ts">
  // „Client verbinden“ (UI-009/AK5): Adresse und Modellnamen als fertige Angaben zum Kopieren.
  import { clientConfigs, type ClientId, type ClientModel } from '../lib/clients';
  import Copy from './Copy.svelte';

  interface Props {
    address: string;
    models: ClientModel[];
  }
  let { address, models }: Props = $props();
  let chosen = $state<ClientId>('openai');
  let configs = $derived(clientConfigs(address, models));
  let config = $derived(configs.find((c) => c.id === chosen) ?? configs[0]);
</script>

<div class="connect" data-testid="connect-client">
  <div class="row kinds" role="group" aria-label="Art des Clients">
    {#each configs as c (c.id)}
      <button aria-pressed={c.id === chosen} onclick={() => (chosen = c.id)}>{c.title}</button>
    {/each}
  </div>
  <div class="row">
    <span class="grow">{config.where}</span>
    <Copy text={config.text} label="Angaben für {config.title} kopieren" />
  </div>
  <pre class="output mono" data-testid="client-text">{config.text}</pre>
  <p class="muted small">{config.note}</p>
</div>

<style>
  .connect {
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-width: 0;
  }
  .kinds {
    flex-wrap: wrap;
  }
  pre {
    margin: 0;
    max-height: 320px;
    overflow: auto;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  p {
    margin: 0;
  }
  .small {
    font-size: 12px;
  }
</style>
