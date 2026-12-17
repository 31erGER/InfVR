<script lang="ts">
  // Smoke-Test (SMK-001): ein einzelner Prompt gegen den bereiten Server; Antwort als
  // Rohdaten mit Leistungswerten; kein Verlauf, keine Aufbereitung als Markdown.
  import { store } from '../lib/store.svelte';
  import { transport } from '../lib/transport';
  import type { SmokeResult } from '../lib/types';

  let prompt = $state('Antworte mit einem kurzen Satz: Wer bist du?');
  let result = $state<SmokeResult | null>(null);
  let busy = $state(false);
  let ready = $derived(store.state.state === 'ready');
  // GW-012/AK5: wahlweise über den Modell-Endpunkt
  let viaGateway = $state(false);
  let gatewayOn = $derived(!!store.gateway?.address);

  async function send() {
    busy = true;
    result = (await store.attempt(() => transport.invoke<SmokeResult>('smoke.run', { prompt, via_gateway: viaGateway && gatewayOn }))) ?? null;
    busy = false;
  }

  const fmt = (v: number | null, unit: string) => (v == null ? '–' : `${v.toFixed(1)} ${unit}`);
</script>

<section class="card smoke" aria-label="Testanfrage">
  <h2>Testanfrage</h2>
  <p class="muted note">{ready ? 'ein einzelner Prompt an /v1/chat/completions' : 'erst verfügbar, wenn der Server bereit ist'}</p>
  {#if gatewayOn}
    <label class="row via"><input type="checkbox" bind:checked={viaGateway} /> über den Modell-Endpunkt</label>
  {/if}
  <input bind:value={prompt} disabled={!ready} aria-label="Test-Prompt" />
  <button class="primary" onclick={send} disabled={!ready || busy || !prompt.trim()}>{busy ? 'läuft …' : 'Senden'}</button>
  {#if result}
    <dl class="metrics">
      <div><dt>TTFT</dt><dd class="mono">{fmt(result.ttft_ms, 'ms')}</dd></div>
      <div><dt>TPOT</dt><dd class="mono">{fmt(result.tpot_ms, 'ms')}</dd></div>
      <div><dt>Durchsatz</dt><dd class="mono">{fmt(result.tokens_per_s, 'Tokens/s')}</dd></div>
    </dl>
    <span class="muted small">{result.completion_tokens} Tokens · {result.model}</span>
    <pre class="output mono raw">{result.raw.join('\n')}</pre>
  {/if}
</section>

<style>
  .smoke {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .note {
    margin: 0;
    font-size: 13px;
  }
  .via {
    gap: 10px;
    font-size: 13px;
  }
  .metrics {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin: 4px 0 0;
  }
  .metrics div {
    display: flex;
    justify-content: space-between;
    gap: 8px;
  }
  .metrics dt {
    font-size: 13px;
    color: var(--muted);
  }
  .metrics dd {
    margin: 0;
  }
  .small {
    font-size: 12px;
    overflow-wrap: anywhere;
  }
  .raw {
    margin: 0;
    max-height: 200px;
    overflow: auto;
    white-space: pre-wrap;
    word-break: break-all;
  }
</style>
