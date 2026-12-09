<script lang="ts">
  // Modell-Endpunkt (GW-012): ein/aus, Adresse zum Kopieren, Zustand, Zahl laufender und
  // wartender Anfragen (AK1), die letzten Wechsel (AK2) und „Modell halten“ (GW-011).
  import { durationText, gatewayStateText, resultText } from '../lib/gateway';
  import { store } from '../lib/store.svelte';

  let g = $derived(store.gateway);
  let copied = $state(false);
  let recent = $derived([...(g?.history ?? [])].reverse().slice(0, 5));

  async function copy(text: string) {
    await navigator.clipboard.writeText(text);
    copied = true;
    setTimeout(() => (copied = false), 1500);
  }

  const time = (at: string) => new Date(at).toLocaleTimeString('de-DE');
</script>

{#if g}
  <section class="card gateway" data-testid="gateway" aria-label="Modell-Endpunkt">
    <div class="row head">
      <h2>Modell-Endpunkt</h2>
      <span class="grow"></span>
      <label class="row switch">
        eingeschaltet
        <input type="checkbox" checked={g.enabled} onchange={(e) => store.setGatewayEnabled((e.currentTarget as HTMLInputElement).checked)} />
      </label>
    </div>
    <div class="row status">
      <span class="state" data-testid="gateway-state">{gatewayStateText(g)}</span>
      {#if g.address}
        <span class="muted counts" data-testid="gateway-counts">{g.running} laufend · {g.waiting} wartend</span>
      {/if}
    </div>
    {#if g.address}
      <div class="row address">
        <div class="grow where">
          <span class="mono" data-testid="gateway-address">{g.address}</span>
          <span class="muted small">
            {g.models.length ? `Modelle: ${g.models.join(', ')}` : 'Noch kein Modell erreichbar: ein Preset als Standard seines Modells markieren.'}
          </span>
        </div>
        <button onclick={() => copy(g.address ?? '')}>{copied ? 'Kopiert' : 'Kopieren'}</button>
        <button onclick={() => store.setGatewayLock(!g.locked)} title="Solange gehalten, lädt der Endpunkt kein anderes Modell">
          {g.locked ? 'Sperre aufheben' : 'Modell halten'}
        </button>
      </div>
    {:else if g.error}
      <p class="error-text">{g.error}</p>
    {:else}
      <p class="muted small">
        Eine Adresse für alle Modelle: Eine Anfrage mit einem anderen Modellnamen beendet den laufenden Server und startet das
        Standard-Preset des angefragten Modells. Nur an diesem Rechner erreichbar.
      </p>
    {/if}
    {#if recent.length}
      <div class="scroll">
        <table class="history small" data-testid="gateway-history">
          <thead><tr><th>Zeit</th><th>Auslöser</th><th>Wechsel</th><th>Dauer</th><th>Ergebnis</th></tr></thead>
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
    {/if}
  </section>
{/if}

<style>
  .gateway {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 22px 24px;
  }
  .head,
  .status,
  .address {
    flex-wrap: wrap;
  }
  .switch {
    gap: 10px;
    font-weight: 500;
    cursor: pointer;
  }
  .status {
    gap: 16px;
    padding-top: 12px;
    border-top: 1px solid var(--line);
  }
  .where {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
    overflow-wrap: anywhere;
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
