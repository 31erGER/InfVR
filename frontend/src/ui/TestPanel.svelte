<script lang="ts">
  // Testanfrage (SMK-001): ein einzelner Prompt, Antwort mit Leistungswerten, Rohdaten
  // eingeklappt. Kein Verlauf. Wahlweise über den Modell-Endpunkt (GW-012/AK5).
  import { store } from '../lib/store.svelte';
  import { transport } from '../lib/transport';
  import type { SmokeResult } from '../lib/types';
  import { number } from './format';
  import Icon from './Icon.svelte';

  let prompt = $state('Antworte mit einem kurzen Satz: Wer bist du?');
  let result = $state<SmokeResult | null>(null);
  let busy = $state(false);
  let viaGateway = $state(false);
  let ready = $derived(store.state.state === 'ready');
  let gatewayOn = $derived(!!store.gateway?.address);

  async function send() {
    busy = true;
    result = (await store.attempt(() => transport.invoke<SmokeResult>('smoke.run', { prompt, via_gateway: viaGateway && gatewayOn }))) ?? null;
    busy = false;
  }
  const ms = (v: number | null) => (v == null ? '–' : v >= 1000 ? `${number(v / 1000)} s` : `${number(v)} ms`);
</script>

<form
  class="test"
  onsubmit={(e) => {
    e.preventDefault();
    void send();
  }}
>
  {#if !ready}<p class="muted">Verfügbar, sobald ein Modell bereit ist.</p>{/if}
  <textarea rows="3" bind:value={prompt} disabled={!ready} aria-label="Test-Prompt"></textarea>
  {#if gatewayOn}
    <label class="via"><input type="checkbox" bind:checked={viaGateway} /> über die Adresse für Clients</label>
  {/if}
  <button class="primary" disabled={!ready || busy || !prompt.trim()}><Icon name="send" size={18} />{busy ? 'läuft …' : 'Senden'}</button>
</form>
{#if result}
  <div class="result" data-testid="smoke-result">
    <dl>
      <div><dt>Erstes Token</dt><dd>{ms(result.ttft_ms)}</dd></div>
      <div><dt>Je Token</dt><dd>{ms(result.tpot_ms)}</dd></div>
      <div><dt>Token/s</dt><dd>{result.tokens_per_s == null ? '–' : number(result.tokens_per_s)}</dd></div>
    </dl>
    <p class="output answer">{result.text || 'Die Antwort enthält keinen Text.'}</p>
    <p class="muted small">{result.completion_tokens} Token von <span class="mono">{result.model}</span></p>
    <details>
      <summary>Rohdaten</summary>
      <pre class="output mono">{result.raw.join('\n')}</pre>
    </details>
  </div>
{/if}

<style>
  .test,
  .result {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 12px;
  }
  .result {
    padding-top: 18px;
  }
  textarea {
    width: 100%;
    resize: vertical;
  }
  .via {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 40px;
    font-weight: 600;
    cursor: pointer;
  }
  dl {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    margin: 0;
  }
  dl > div + div {
    padding-left: 14px;
    border-left: 2px dotted var(--meter-track);
  }
  dt {
    font-size: 12px;
    color: var(--muted);
  }
  dd {
    margin: 0;
    font-size: 18px;
    font-weight: 800;
  }
  .answer {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  pre {
    max-height: 240px;
    margin: 8px 0 0;
    overflow: auto;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .small {
    font-size: 13px;
  }
</style>
