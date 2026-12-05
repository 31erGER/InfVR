<script lang="ts">
  // Abschätzung des GPU-Speicherbedarfs (RES-004): Bestandteile getrennt (AK1),
  // aktualisiert bei jeder Änderung (AK2), dreistufig eingeordnet (AK3). Die Warnung hält
  // den Start nicht auf (AK6).
  import { formatBytes } from '../lib/format';
  import { transport } from '../lib/transport';
  import type { Rating, ServerPreset, VramResponse } from '../lib/types';

  interface Props {
    preset: ServerPreset;
  }
  let { preset }: Props = $props();

  let result = $state<VramResponse | null>(null);
  let error = $state<string | null>(null);

  $effect(() => {
    const snapshot = $state.snapshot(preset);
    const timer = setTimeout(async () => {
      try {
        result = await transport.invoke<VramResponse>('vram.estimate', { preset: snapshot });
        error = null;
      } catch (e) {
        error = (e as Error).message;
      }
    }, 150);
    return () => clearTimeout(timer);
  });

  const labels: Record<Rating, string> = {
    uncritical: 'unkritisch',
    tight: 'knapp',
    too_large: 'voraussichtlich zu groß',
  };
  let e = $derived(result?.estimate ?? null);
</script>

<div class="card vram">
  <div class="row">
    <h3>GPU-Speicher (Schätzung)</h3>
    <span class="grow"></span>
    {#if e?.rating}<span class="badge {e.rating}" data-testid="vram-rating">{labels[e.rating]}</span>{/if}
  </div>
  {#if error}
    <p class="error-text">{error}</p>
  {:else if result && !e}
    <p class="muted">Keine Schätzung möglich: {result.reason}</p>
  {:else if e}
    <dl class="parts">
      <dt>Gewichte</dt>
      <dd class="mono">{formatBytes(e.weights_bytes)}</dd>
      <dt>KV-Cache</dt>
      <dd class="mono">
        {formatBytes(e.kv_cache_bytes)}
        {#if e.max_model_len}<span class="muted">für {e.max_model_len.toLocaleString('de-DE')} Tokens</span>{/if}
      </dd>
      <dt>Grundbedarf</dt>
      <dd class="mono">{formatBytes(e.overhead_bytes)} <span class="muted">(Annahme)</span></dd>
      <dt class="sum">Zusammen</dt>
      <dd class="mono sum">{formatBytes(e.total_bytes)}{#if e.budget_bytes !== null} von {formatBytes(e.budget_bytes)}{/if}</dd>
    </dl>
    {#if e.kv_capacity_tokens !== null}
      <p class="muted small">
        Der KV-Cache fasst etwa {e.kv_capacity_tokens.toLocaleString('de-DE')} Tokens
        ({formatBytes(e.kv_bytes_per_token * 1000)} je 1 000 Tokens).
      </p>
    {/if}
    {#if e.rating === 'too_large'}
      <p class="changed small">Der Start ist trotzdem möglich; die Engine meldet dann selbst, was fehlt.</p>
    {/if}
    {#each e.notes as n}<p class="muted small">{n}</p>{/each}
  {/if}
</div>

<style>
  h3 {
    margin: 0;
  }
  .parts {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 2px 12px;
    margin: 8px 0 4px;
  }
  .parts dt {
    color: var(--muted);
  }
  .parts dd {
    margin: 0;
  }
  .sum {
    border-top: 1px solid var(--line);
    padding-top: 2px;
    font-weight: 600;
  }
  .small {
    font-size: 12px;
    margin: 2px 0;
  }
  .badge {
    font-size: 12px;
    border-radius: 4px;
    padding: 1px 8px;
    border: 1px solid var(--line);
  }
  .badge.uncritical {
    border-color: var(--green);
    color: var(--green);
  }
  .badge.tight {
    border-color: var(--amber);
    color: var(--amber-text);
  }
  .badge.too_large {
    border-color: var(--red);
    color: var(--red);
  }
</style>
