<script lang="ts">
  // Einrichtung (START-003) im neuen Rahmen: die vier Schritte stehen links mit ihrem Ergebnis,
  // rechts ist genau der offene zu sehen. Inhalt und Ablauf der Schritte sind geteilt.
  import { currentStep, keep, setupSteps, type StepId } from '../lib/setup';
  import { store } from '../lib/store.svelte';
  import SetupConnect from '../views/SetupConnect.svelte';
  import SetupEngine from '../views/SetupEngine.svelte';
  import SetupModel from '../views/SetupModel.svelte';
  import SetupTemplate from '../views/SetupTemplate.svelte';
  import Icon from './Icon.svelte';

  // Ab jetzt bleibt er offen, auch wenn die Engine eingerichtet ist (AK3).
  store.setupOpen = true;

  let steps = $derived(setupSteps(store.setup, store.engines, store.allPresets()));
  let current = $derived<StepId>(currentStep(store.setup, steps));
  let step = $derived(steps.find((s) => s.id === current)!);

  /** der Schritt „Template“ erklärt sich selbst */
  const WHY: Partial<Record<StepId, string>> = {
    engine: 'Sie führt das Modell aus. InfVR startet und überwacht sie.',
    model: 'Es liegt schon auf dem Rechner, oder InfVR lädt es.',
    connect: 'Ein Client braucht die Adresse und den Modellnamen.',
  };

  function leave() {
    store.setupOpen = false;
    if (!store.engines.length) void store.setSetupGuide('hidden');
  }
</script>

<div class="setup" data-testid="setup">
  <nav class="card steps" aria-label="Schritte">
    <ol>
      {#each steps as s, i (s.id)}
        <li class:done={s.done} class:open={s.id === current} data-testid="setup-{s.id}" aria-current={s.id === current ? 'step' : undefined}>
          <span class="mark" aria-hidden="true">{#if s.done}<Icon name="check" size={18} />{:else}{i + 1}{/if}</span>
          <div class="what">
            <strong>{s.title}</strong>
            <span class="state">{#if s.done}{s.result}<span class="sr-only">, erledigt</span>{:else}<span class="sr-only">offen</span>{/if}</span>
          </div>
          {#if s.done && s.id !== 'connect'}
            {#if s.id !== current}
              <button class="link" onclick={() => (store.setup = { ...store.setup, open: s.id })} aria-label="{s.title} ändern">Ändern</button>
            {:else if !store.setup.installing}
              <button class="link" onclick={() => (store.setup = keep(store.setup))} title="Auswahl behalten und weiter">Beibehalten</button>
            {/if}
          {/if}
        </li>
      {/each}
    </ol>
    <button class="ghost leave" onclick={leave}>{store.engines.length ? 'Schließen' : 'Überspringen'}</button>
  </nav>

  <section class="card body" aria-label={step.title} data-testid="setup-body">
    <header>
      <h2>{step.title}</h2>
      {#if WHY[current]}<p class="muted">{WHY[current]}</p>{/if}
    </header>
    {#if current === 'engine'}<SetupEngine />
    {:else if current === 'model'}<SetupModel />
    {:else if current === 'template'}<SetupTemplate />
    {:else}<SetupConnect />{/if}
  </section>
</div>

<style>
  .setup {
    display: grid;
    grid-template-columns: 320px minmax(0, 1fr);
    align-items: start;
    gap: var(--gap);
  }
  .steps {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 18px;
  }
  ol {
    display: grid;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li {
    position: relative;
    display: flex;
    align-items: flex-start;
    gap: 14px;
    min-height: 68px;
  }
  /* Verbindung zum nächsten Schritt */
  li:not(:last-child)::before {
    content: '';
    position: absolute;
    top: 40px;
    bottom: 4px;
    left: 17px;
    width: 2px;
    background: var(--meter-track);
  }
  .mark {
    flex: 0 0 auto;
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: 50%;
    background: var(--control-bg);
    color: var(--muted);
    font-weight: 800;
  }
  .done .mark {
    background: var(--ok-tint);
    color: var(--green-text);
  }
  .open .mark {
    background: var(--primary-bg);
    color: var(--on-primary);
  }
  .what {
    flex: 1;
    display: grid;
    min-width: 0;
    padding: 7px 0 12px;
  }
  .what strong {
    font-weight: 700;
  }
  li:not(.open):not(.done) strong {
    color: var(--muted);
  }
  .state {
    font-size: 13px;
    color: var(--muted);
    overflow-wrap: anywhere;
  }
  li .link {
    padding-top: 7px;
  }
  .leave {
    justify-self: start;
    margin-left: -18px;
  }
  .body {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 16px;
  }
  header {
    display: grid;
    gap: 2px;
  }
  header h2 {
    font-size: 21px;
  }
  @media (max-width: 1023.98px) {
    .setup {
      grid-template-columns: minmax(0, 1fr);
    }
    li {
      min-height: 52px;
    }
  }
</style>
