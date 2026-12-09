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

<div class="card smoke">
  <div class="row">
    <strong>Smoke-Test</strong>
    <span class="muted">{ready ? 'ein einzelner Prompt an /v1/chat/completions' : 'erst verfügbar, wenn der Server bereit ist'}</span>
    {#if gatewayOn}
      <span class="grow"></span>
      <label class="row"><input type="checkbox" bind:checked={viaGateway} /> über den Modell-Endpunkt</label>
    {/if}
  </div>
  <div class="row">
    <input class="grow" bind:value={prompt} disabled={!ready} aria-label="Test-Prompt" />
    <button class="primary" onclick={send} disabled={!ready || busy || !prompt.trim()}>{busy ? 'läuft …' : 'Senden'}</button>
  </div>
  {#if result}
    <div class="row metrics">
      <span>TTFT <strong class="mono">{fmt(result.ttft_ms, 'ms')}</strong></span>
      <span>TPOT <strong class="mono">{fmt(result.tpot_ms, 'ms')}</strong></span>
      <span>Durchsatz <strong class="mono">{fmt(result.tokens_per_s, 'Tokens/s')}</strong></span>
      <span class="muted">{result.completion_tokens} Tokens · {result.model}</span>
    </div>
    <pre class="mono raw">{result.raw.join('\n')}</pre>
  {/if}
</div>

<style>
  .smoke {
    display: grid;
    gap: 8px;
  }
  .metrics {
    gap: 18px;
  }
  .raw {
    margin: 0;
    max-height: 160px;
    overflow: auto;
    background: #0b0e11;
    padding: 8px;
    border-radius: 6px;
    white-space: pre-wrap;
    word-break: break-all;
  }
</style>
