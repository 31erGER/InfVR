<script lang="ts">
  // Ersteinrichtung (START-003): drei Schritte bis zum ersten laufenden Server. Jeder
  // Schritt führt in die vorhandene Ansicht, in der er erledigt wird (AK2); abgehakt wird,
  // was vorliegt, gleich auf welchem Weg es entstand (AK1).
  import { mountHint, setupSteps, type SetupStep } from '../lib/setup';
  import { store } from '../lib/store.svelte';

  interface Props {
    /** kleine Liste auf dem Dashboard statt der führenden Fassung */
    compact?: boolean;
  }
  let { compact = false }: Props = $props();

  let steps = $derived(setupSteps(store.engines, store.catalog, store.presets));
  let next = $derived(steps.find((s) => !s.done)?.id ?? null);
  // AK5: im Container die eingehängten Ordner und wie weitere eingehängt werden
  let mounts = $derived(mountHint(store.info));

  function go(step: SetupStep) {
    if (step.tab === 'editor') store.selectedPresetId = null;
    store.navigate = { tab: step.tab };
  }
</script>

<div class="card setup" class:compact data-testid="setup">
  <div class="row">
    <h2>{compact ? 'Erste Schritte' : 'Willkommen bei InfVR'}</h2>
    <span class="muted">{steps.filter((s) => s.done).length} von {steps.length} erledigt</span>
    <span class="grow"></span>
    {#if compact}
      <button onclick={() => store.setSetupGuide('hidden')} title="Die Liste lässt sich in den Einstellungen wieder einblenden">Ausblenden</button>
    {:else}
      <button onclick={() => store.setSetupGuide('list')} title="Die Schritte bleiben als kleine Liste auf dem Dashboard">Überspringen</button>
    {/if}
  </div>
  {#if !compact}
    <p class="muted">
      InfVR startet und überwacht eine Engine, bringt aber keine mit. Drei Schritte führen zum ersten laufenden Server;
      jeder öffnet die Ansicht, in der er erledigt wird.
    </p>
  {/if}
  <ol>
    {#each steps as step, i (step.id)}
      <li class:done={step.done} class:next={step.id === next} data-testid="setup-{step.id}" aria-current={step.id === next ? 'step' : undefined}>
        <span class="mark" aria-hidden="true">{step.done ? '✓' : i + 1}</span>
        <div class="what">
          <strong>{step.title}</strong>
          <span class="state">{step.done ? 'erledigt' : 'offen'}</span>
          {#if !compact || step.id === next}
            <p class="muted">{step.text}</p>
            {#if step.id === 'models' && mounts}
              <p class="muted mounts" data-testid="setup-mounts">{mounts.mounts} {mounts.more}</p>
            {/if}
          {/if}
        </div>
        <button class:primary={step.id === next} onclick={() => go(step)}>{step.action}</button>
      </li>
    {/each}
  </ol>
</div>

<style>
  .setup {
    display: grid;
    gap: 10px;
    align-content: start;
  }
  .setup:not(.compact) {
    max-width: 760px;
  }
  ol {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 2px;
  }
  li {
    display: grid;
    grid-template-columns: 28px 1fr auto;
    gap: 12px;
    align-items: center;
    padding: 10px 0;
    border-top: 1px solid var(--line);
  }
  .compact li {
    padding: 6px 0;
  }
  .mark {
    width: 24px;
    height: 24px;
    border-radius: 50%;
    border: 1px solid var(--line);
    display: grid;
    place-items: center;
    font-size: 12px;
    color: var(--muted);
  }
  li.next .mark {
    border-color: var(--blue);
    color: var(--blue-text);
  }
  li.done .mark {
    border-color: var(--green);
    color: var(--green-text);
  }
  .state {
    margin-left: 8px;
    font-size: 12px;
    color: var(--muted);
  }
  li.done .state {
    color: var(--green-text);
  }
  p {
    margin: 2px 0 0;
  }
  .mounts {
    font-size: 12px;
  }
</style>
