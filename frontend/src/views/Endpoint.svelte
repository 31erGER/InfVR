<script lang="ts">
  // Kopf der Startseite (UI-009): eine Adresse, darunter die Modellnamen, die dort je ein
  // Template starten. Zustand, Schalter und Zähler des Modell-Endpunkts nach GW-012/AK1.
  import { contextLengthOf, gatewayStateText, maxOutputTokensOf, modelName, templateState } from '../lib/gateway';
  import { isRunning, store } from '../lib/store.svelte';
  import type { ServerPreset } from '../lib/types';
  import ConnectClient from './ConnectClient.svelte';
  import Copy from './Copy.svelte';

  let g = $derived(store.gateway);
  let templates = $derived(store.allPresets());
  // nur die mit Modellnamen: die übrigen sind nicht per Anfrage erreichbar
  let standards = $derived(store.standards.map((s) => s.preset).filter((p) => modelName(p)));
  const modelOf = (p: ServerPreset) => store.standards.find((s) => s.preset.id === p.id)?.model ?? '';
  let running = $derived([...templates, ...standards].find((p) => store.isActive(p)) ?? null);
  let pending = $state<ServerPreset | null>(null);
  let connecting = $state(false);

  const engineOf = (p: ServerPreset) => store.engines.find((e) => e.id === p.engine_id)?.name ?? null;

  // AK4: Endet für den Start ein laufender Server, fragt die Oberfläche vorher.
  function start(p: ServerPreset) {
    if (isRunning(store.state) && !store.isActive(p)) pending = p;
    else void store.startPreset(p);
  }
  function confirmed() {
    const p = pending;
    pending = null;
    if (p) void store.startPreset(p);
  }
</script>

{#snippet line(p: ServerPreset, model: string | null = null)}
  {@const s = templateState(p, store)}
  {@const name = modelName(p)}
  <tr data-testid="template-{p.id}" class:active={store.isActive(p)}>
    <td>
      <div class="row">
        <span class="mono name">{name}</span>
        <Copy text={name} label="Modellname {name} kopieren" />
      </div>
    </td>
    <td>
      <span class="title">{p.name}</span>
      <span class="muted small">{model ? `${model} · ` : ''}{engineOf(p) ?? 'Engine nicht mehr vorhanden'}</span>
    </td>
    <td>
      <span class="state {s.tone}"><span class="dot {s.tone}" aria-hidden="true"></span>{s.text}</span>
    </td>
    <td>
      <div class="row acts">
        {#if store.isActive(p)}
          <button onclick={() => store.stopServer()} disabled={store.state.state === 'stopping'}>Stopp</button>
        {:else}
          <button onclick={() => start(p)} disabled={!engineOf(p) || store.state.state === 'stopping'}>Starten</button>
        {/if}
        <button onclick={() => store.openTemplate(p.id)}>{model === null ? 'Bearbeiten' : 'Ansehen'}</button>
      </div>
    </td>
  </tr>
{/snippet}

{#snippet head()}
  <thead>
    <tr><th>Modellname in der Anfrage</th><th>startet Template</th><th>Zustand</th><th><span class="sr-only">Aktionen</span></th></tr>
  </thead>
{/snippet}

<section class="card endpoint" data-testid="gateway" aria-label="Modell-Endpunkt">
  <div class="head">
    <div class="where">
      <h2>Eine Adresse für alle Modelle</h2>
      {#if g?.address}
        <div class="row">
          <span class="mono address" data-testid="gateway-address">{g.address}</span>
          <Copy text={g.address} label="Adresse kopieren" />
        </div>
        <p class="muted small">
          <span data-testid="gateway-state">{gatewayStateText(g)}</span> ·
          <span data-testid="gateway-counts">{g.running} laufend · {g.waiting} wartend</span>
        </p>
      {/if}
    </div>
    {#if g}
      <label class="row switch">
        Adresse eingeschaltet
        <input type="checkbox" checked={g.enabled} onchange={(e) => store.setGatewayEnabled((e.currentTarget as HTMLInputElement).checked)} />
      </label>
    {/if}
  </div>

  {#if g && !g.address}
    <!-- AK3: aus heißt, dass niemand durchkommt; das steht hier und nicht erst in den Einstellungen -->
    <div class="off" data-testid="gateway-off">
      {#if g.error}
        <p class="error-text"><span data-testid="gateway-state">{gatewayStateText(g)}</span>: {g.error}</p>
      {:else}
        <p>
          <strong data-testid="gateway-state">{gatewayStateText(g)}</strong> – Anfragen von Paperclip, Pi oder anderen Clients
          erreichen noch kein Modell. Eingeschaltet ist die Adresse nur an diesem Rechner erreichbar.
        </p>
        <button class="primary" onclick={() => store.setGatewayEnabled(true)}>Einschalten</button>
      {/if}
    </div>
  {/if}

  {#if templates.length || standards.length}
    {#if templates.length}
    <div class="scroll">
      <table data-testid="templates">
        {@render head()}
        <tbody>
          {#each templates as p (p.id)}{@render line(p)}{/each}
        </tbody>
      </table>
    </div>
    {/if}
    {#if standards.length}
      <!-- CMD-010/AK4: dieselbe Adresse startet auch die Standard-Templates -->
      <details class="more" data-testid="standard-names" open={standards.some((p) => store.isActive(p))}>
        <summary>{standards.length} {standards.length === 1 ? 'weiterer Modellname' : 'weitere Modellnamen'} aus den Standard-Templates</summary>
        <div class="scroll">
          <table>
            {@render head()}
            <tbody>
              {#each standards as p (p.id)}{@render line(p, modelOf(p))}{/each}
            </tbody>
          </table>
        </div>
      </details>
    {/if}
    <div class="row foot">
      <button onclick={() => store.openSetup()}>+ Weiteres Modell einrichten</button>
      <button aria-expanded={connecting} onclick={() => (connecting = !connecting)} disabled={!g?.address} title={g?.address ? undefined : 'Erst die Adresse einschalten'}>
        Client verbinden
      </button>
    </div>
    {#if connecting && g?.address}
      <ConnectClient
        address={g.address}
        models={(templates.length ? templates : standards)
          .filter(engineOf)
          .map((p) => ({ id: modelName(p), contextWindow: contextLengthOf(p, store.catalog?.items), maxTokens: maxOutputTokensOf(p, store.catalog?.items) }))}
      />
    {/if}
  {:else if store.loaded}
    <div class="off" data-testid="empty-dashboard">
      <p>{store.engines.length ? 'Noch gibt es kein Template, das eine Anfrage starten könnte.' : 'Noch ist keine Engine eingerichtet.'}</p>
      <button class="primary" onclick={() => store.openSetup()}>Modell einrichten</button>
    </div>
  {/if}
  {#each store.presetErrors as e}<p class="error-text small">{e}</p>{/each}
</section>

{#if pending}
  <div class="scrim">
    <div class="dialog float" role="dialog" aria-modal="true" aria-labelledby="start-confirm-title">
      <h2 id="start-confirm-title">Modell wechseln?</h2>
      <p>Für „{pending.name}“ wird „{running?.name ?? store.run?.label ?? 'der laufende Server'}“ beendet.</p>
      <div class="actions">
        <button onclick={() => (pending = null)}>Abbrechen</button>
        <button class="primary" onclick={confirmed}>Beenden und starten</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .more summary {
    padding: 4px 0;
    cursor: pointer;
    font-size: 13px;
    color: var(--muted);
  }
  .endpoint {
    display: flex;
    flex-direction: column;
    gap: 16px;
    padding: 24px 26px;
  }
  .head {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    align-items: flex-start;
    gap: 12px 24px;
  }
  .where {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
  }
  .where .row {
    flex-wrap: wrap;
  }
  .address {
    font-size: 20px;
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .switch {
    gap: 10px;
    font-weight: 500;
    cursor: pointer;
  }
  .off {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 12px 16px;
    padding-top: 14px;
    border-top: 1px solid var(--line);
  }
  .off p {
    flex: 1 1 320px;
  }
  .scroll {
    overflow-x: auto;
  }
  table {
    width: 100%;
    border-collapse: collapse;
  }
  th {
    text-align: left;
    font-size: 12px;
    font-weight: 500;
    color: var(--muted);
    padding: 0 16px 8px 0;
  }
  td {
    padding: 10px 16px 10px 0;
    border-top: 1px solid var(--line);
    vertical-align: middle;
  }
  td:last-child,
  th:last-child {
    padding-right: 0;
  }
  .name {
    font-size: 14px;
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .title {
    display: block;
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .state {
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }
  .state.ok {
    color: var(--green-text);
  }
  .state.warn {
    color: var(--amber-text);
  }
  .state.error {
    color: var(--red-text);
  }
  .state.idle {
    color: var(--muted);
  }
  .acts {
    justify-content: flex-end;
    flex-wrap: nowrap;
  }
  .foot {
    flex-wrap: wrap;
  }
  p {
    margin: 0;
  }
  .small {
    font-size: 12px;
  }
  /* Schmal steht jedes Template untereinander statt in Spalten. */
  @media (max-width: 719.98px) {
    thead {
      display: none;
    }
    table,
    tbody,
    tr,
    td {
      display: block;
    }
    tr {
      padding: 12px 0;
      border-top: 1px solid var(--line);
    }
    td {
      padding: 4px 0;
      border: 0;
    }
    .acts {
      justify-content: flex-start;
    }
  }
</style>
