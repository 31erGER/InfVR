<script lang="ts">
  // Letzte Wechsel (GW-012/AK2): neueste zuerst, gescheiterte mit Grund.
  import { durationText, resultText } from '../lib/gateway';
  import { store } from '../lib/store.svelte';

  let recent = $derived([...(store.gateway?.history ?? [])].reverse().slice(0, 20));
  const time = (at: string) => new Date(at).toLocaleTimeString('de-DE', { hour: '2-digit', minute: '2-digit' });
</script>

{#if recent.length}
  <ul class="lined" data-testid="gateway-history">
    {#each recent as r}
      <li>
        <span class="muted">{time(r.at)}</span>
        <div class="what">
          <strong>{r.to}</strong>
          <span class="muted">angefragt als <span class="mono">{r.trigger}</span>{r.from ? `, davor „${r.from}“` : ''}</span>
          {#if r.result.kind === 'failed'}<span class="error-text">{resultText(r.result)}</span>{/if}
        </div>
        <span class="chip" class:ok={r.result.kind === 'ok'} class:warn={r.result.kind === 'running'} class:error={r.result.kind === 'failed'}>
          {r.result.kind === 'ok' ? `geladen in ${durationText(r.duration_ms)}` : r.result.kind === 'running' ? 'läuft' : 'gescheitert'}
        </span>
      </li>
    {/each}
  </ul>
{:else}
  <p class="muted none">Noch keiner. Eine Anfrage mit einem anderen Modellnamen löst ihn aus.</p>
{/if}

<style>
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li {
    display: grid;
    grid-template-columns: 52px minmax(0, 1fr) auto;
    align-items: center;
    gap: 6px 12px;
    padding: 12px 0;
  }
  .what {
    display: grid;
    overflow-wrap: anywhere;
  }
  .none {
    padding: 16px 0;
  }
  @media (max-width: 479.98px) {
    li {
      grid-template-columns: 52px minmax(0, 1fr);
    }
    .chip {
      grid-column: 2;
      justify-self: start;
    }
  }
</style>
