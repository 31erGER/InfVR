<script lang="ts">
  // Letzte Wechsel (GW-012/AK2) und „Modell halten“ (GW-011)
  import { durationText, resultText } from '../lib/gateway';
  import { store } from '../lib/store.svelte';

  let g = $derived(store.gateway);
  let recent = $derived([...(g?.history ?? [])].reverse().slice(0, 5));
  const time = (at: string) => new Date(at).toLocaleTimeString('de-DE');
</script>

{#if g && (g.address || recent.length)}
  <section class="card switches" data-testid="switches" aria-label="Letzte Wechsel">
    <div class="row head">
      <h2>Letzte Wechsel</h2>
      <span class="grow"></span>
      {#if g.address}
        <button onclick={() => store.setGatewayLock(!g.locked)} title="Solange gehalten, lädt keine Anfrage ein anderes Modell">
          {g.locked ? 'Sperre aufheben' : 'Modell halten'}
        </button>
      {/if}
    </div>
    {#if g.locked}<p class="warn-text small">Gehalten: Anfragen nach anderen Modellen werden abgelehnt.</p>{/if}
    {#if recent.length}
      <div class="scroll">
        <table class="history small" data-testid="gateway-history">
          <thead><tr><th>Zeit</th><th>Angefragt</th><th>Wechsel</th><th>Dauer</th><th>Ergebnis</th></tr></thead>
          <tbody>
            {#each recent as r}
              <tr class:failed={r.result.kind === 'failed'}>
                <td class="mono">{time(r.at)}</td>
                <td class="mono">{r.trigger}</td>
                <td>{r.from ? `${r.from} → ` : ''}{r.to}</td>
                <td class="mono">{durationText(r.duration_ms)}</td>
                <td>{resultText(r.result)}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {:else}
      <p class="muted small">Noch keiner. Eine Anfrage mit einem anderen Modellnamen löst ihn aus.</p>
    {/if}
  </section>
{/if}

<style>
  .switches {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 22px 24px;
  }
  .head {
    flex-wrap: wrap;
  }
  .small {
    font-size: 12px;
  }
  .scroll {
    overflow-x: auto;
  }
  .history {
    border-collapse: collapse;
    width: 100%;
  }
  .history th {
    text-align: left;
    color: var(--muted);
    font-weight: normal;
  }
  .history td,
  .history th {
    padding: 6px 10px 6px 0;
    border-top: 1px solid var(--line);
  }
  .failed td:last-child {
    color: var(--red-text);
  }
  p {
    margin: 0;
  }
</style>
