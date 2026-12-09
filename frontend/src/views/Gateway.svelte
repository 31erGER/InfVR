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
  <div class="card gateway" data-testid="gateway">
    <div class="row">
      <strong>Modell-Endpunkt</strong>
      <label class="row switch">
        <input type="checkbox" checked={g.enabled} onchange={(e) => store.setGatewayEnabled((e.currentTarget as HTMLInputElement).checked)} />
        eingeschaltet
      </label>
      <span class="state" data-testid="gateway-state">{gatewayStateText(g)}</span>
      <span class="grow"></span>
      {#if g.address}
        <span class="muted counts" data-testid="gateway-counts">{g.running} laufend · {g.waiting} wartend</span>
        <button onclick={() => store.setGatewayLock(!g.locked)} title="Solange gehalten, lädt der Endpunkt kein anderes Modell">
          {g.locked ? 'Sperre aufheben' : 'Modell halten'}
        </button>
      {/if}
    </div>
    {#if g.address}
      <div class="row">
        <span class="mono" data-testid="gateway-address">{g.address}</span>
        <button onclick={() => copy(g.address ?? '')}>{copied ? 'Kopiert' : 'Kopieren'}</button>
        <span class="muted small">
          {g.models.length ? `Modelle: ${g.models.join(', ')}` : 'Noch kein Modell erreichbar: ein Preset als Standard seines Modells markieren.'}
        </span>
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
    {/if}
  </div>
{/if}

<style>
  .gateway {
    display: grid;
    gap: 8px;
  }
  .switch {
    gap: 4px;
  }
  .state {
    color: var(--muted);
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
    padding: 2px 8px 2px 0;
  }
  .failed td:last-child {
    color: var(--red);
  }
</style>
