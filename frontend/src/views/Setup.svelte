<script lang="ts">
  // Einrichtungsassistent (START-003, Spec v1.12 §4): vier Schritte auf einer Seite. Offen ist
  // der erste ohne Ergebnis; erledigte stehen mit Ergebnis in einer Zeile und lassen sich ändern.
  import { currentStep, keep, setupSteps, type StepId } from '../lib/setup';
  import { store } from '../lib/store.svelte';
  import SetupConnect from './SetupConnect.svelte';
  import SetupEngine from './SetupEngine.svelte';
  import SetupModel from './SetupModel.svelte';
  import SetupTemplate from './SetupTemplate.svelte';

  // Ab jetzt bleibt er offen, auch wenn die Engine eingerichtet ist (AK3).
  store.setupOpen = true;

  let steps = $derived(setupSteps(store.setup, store.engines, store.allPresets()));
  let current = $derived<StepId>(currentStep(store.setup, steps));

  function leave() {
    store.setupOpen = false;
    if (!store.engines.length) void store.setSetupGuide('hidden');
  }
</script>

<div class="card setup" data-testid="setup">
  <div class="row">
    <h2 class="grow">Modell einrichten</h2>
    <button onclick={leave} title="Auf der Startseite und unter „Engines“ lässt sich der Assistent wieder öffnen">{store.engines.length ? 'Schließen' : 'Überspringen'}</button>
  </div>
  <ol>
    {#each steps as s, i (s.id)}
      <li class:done={s.done} class:open={s.id === current} data-testid="setup-{s.id}" aria-current={s.id === current ? 'step' : undefined}>
        <div class="row line">
          <span class="mark" aria-hidden="true">{s.done ? '✓' : i + 1}</span>
          <strong>{s.title}</strong>
          <span class="state grow">{#if s.done}{s.result}<span class="sr-only"> – erledigt</span>{:else}<span class="sr-only">offen</span>{/if}</span>
          {#if s.done && s.id !== 'connect'}
            {#if s.id !== current}
              <button onclick={() => (store.setup = { ...store.setup, open: s.id })} aria-label="{s.title} ändern">Ändern</button>
            {:else if !store.setup.installing}
              <button onclick={() => (store.setup = keep(store.setup))} title="Auswahl behalten und weiter">Beibehalten</button>
            {/if}
          {/if}
        </div>
        {#if s.id === current}
          <div class="body">
            {#if s.id === 'engine'}<SetupEngine />
            {:else if s.id === 'model'}<SetupModel />
            {:else if s.id === 'template'}<SetupTemplate />
            {:else}<SetupConnect />{/if}
          </div>
        {/if}
      </li>
    {/each}
  </ol>
</div>

<style>
  .setup {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 12px;
    max-width: 880px;
  }
  ol {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  li {
    padding: 12px 0;
    border-top: 1px solid var(--line);
  }
  .line {
    gap: 12px;
    min-height: var(--control-h);
  }
  .mark {
    flex: none;
    width: 26px;
    height: 26px;
    border-radius: 50%;
    border: 1px solid var(--line);
    display: grid;
    place-items: center;
    font-size: 12px;
    color: var(--muted);
  }
  .open .mark {
    border-color: var(--blue);
    color: var(--blue-text);
  }
  .done .mark {
    border-color: var(--green);
    color: var(--green-text);
  }
  li:not(.open):not(.done) strong {
    color: var(--muted);
    font-weight: 500;
  }
  .state {
    color: var(--muted);
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .body {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 12px;
    padding: 8px 0 8px 38px;
  }
  @media (max-width: 639.98px) {
    .body {
      padding-left: 0;
    }
  }
</style>
