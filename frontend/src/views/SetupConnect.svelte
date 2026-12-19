<script lang="ts">
  // Schritt „Verbinden“ (START-003/AK8): Adresse einschalten, Testanfrage unter dem
  // Modellnamen, danach die Angaben für Clients.
  import { contextLengthOf, gatewayStateText, maxOutputTokensOf, modelName } from '../lib/gateway';
  import { store } from '../lib/store.svelte';
  import { transport } from '../lib/transport';
  import type { SmokeResult } from '../lib/types';
  import ConnectClient from './ConnectClient.svelte';
  import Copy from './Copy.svelte';
  import Terminal from './Terminal.svelte';

  let prompt = $derived(store.setupDraft.prompt);
  let busy = $state(false);
  let result = $state<SmokeResult | null>(null);
  let error = $state<string | null>(null);

  let g = $derived(store.gateway);
  let preset = $derived(store.allPresets().find((p) => p.id === store.setup.preset) ?? null);
  let name = $derived(preset ? modelName(preset) : '');
  let names = $derived(
    store
      .allPresets()
      .filter((p) => modelName(p) && store.engines.some((e) => e.id === p.engine_id))
      .map((p) => ({ id: modelName(p), contextWindow: contextLengthOf(p, store.catalog?.items), maxTokens: maxOutputTokensOf(p, store.catalog?.items) })),
  );

  async function send() {
    const id = store.setup.preset;
    busy = true;
    result = null;
    error = null;
    try {
      result = await transport.invoke<SmokeResult>('gateway.test', { model: name, prompt });
      if (store.setup.preset === id) store.setup = { ...store.setup, answered: true };
    } catch (e) {
      error = (e as Error).message;
    }
    busy = false;
  }
</script>

{#snippet output()}
  <details>
    <summary>Ausgabe der Engine anzeigen</summary>
    <div class="out"><Terminal plain title="Ausgabe" /></div>
  </details>
{/snippet}

{#if !g?.address}
  <p>InfVR nimmt Anfragen an einer Adresse an und startet das Modell, das die Anfrage nennt. Erreichbar ist sie nur an diesem Rechner.</p>
  {#if g?.error}<p class="error-text">{g.error}</p>{/if}
  <div class="row"><button class="primary" onclick={() => store.setGatewayEnabled(true)}>Adresse einschalten</button></div>
{:else}
  <div class="row address">
    <span class="mono">{g.address}</span>
    <Copy text={g.address} label="Adresse kopieren" />
  </div>
  <div class="row">
    <input class="grow" aria-label="Text der Testanfrage" bind:value={store.setupDraft.prompt} disabled={busy} />
    <button class:primary={!store.setup.answered} onclick={send} disabled={busy || !prompt.trim() || !name}>{busy ? 'wartet …' : 'Testanfrage senden'}</button>
  </div>
  {#if busy}
    <p class="muted" data-testid="setup-wait">{gatewayStateText(g)}. Das erste Laden eines Modells kann einige Minuten dauern.</p>
    {@render output()}
  {:else if error}
    <p class="error-text" data-testid="setup-error">{error}</p>
    {@render output()}
  {:else if result}
    <div class="output" data-testid="setup-answer">
      <p class="answer">{result.text.trim() || `Antwort ohne sichtbaren Text (${result.completion_tokens} Token)`}</p>
      <p class="muted small">{name}{result.tokens_per_s != null ? ` · ${result.tokens_per_s.toFixed(1)} Token/s` : ''}</p>
    </div>
  {/if}
  {#if store.setup.answered}
    <h3>Client verbinden</h3>
    <ConnectClient address={g.address} models={names} />
    <div class="row finish">
      <button onclick={() => store.openSetup()}>Weiteres Modell einrichten</button>
      <button class="primary" onclick={() => (store.setupOpen = false)}>Fertig</button>
    </div>
  {/if}
{/if}

<style>
  .address .mono {
    font-size: 16px;
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .out {
    height: 260px;
    display: grid;
    margin-top: 8px;
  }
  .answer {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .finish {
    flex-wrap: wrap;
  }
  .small {
    font-size: 12px;
  }
  p {
    margin: 0;
  }
</style>
