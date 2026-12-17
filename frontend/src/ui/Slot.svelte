<script lang="ts">
  // Steckplatz (UI-012/AK2, E-043): Was geladen ist, steht in jeder Ansicht an derselben
  // Stelle der Leiste. Ein Klick führt zum Server.
  import { store } from '../lib/store.svelte';
  import Icon from './Icon.svelte';
  import { slotState, slotText } from './format';
  import { ui } from './state.svelte';

  let state = $derived(slotState(store.state));
  let name = $derived(state === 'empty' ? null : (store.findPreset(store.run?.preset_id)?.name ?? store.run?.label ?? 'Server'));
</script>

<button class="slot" data-testid="slot" aria-label="Steckplatz: {name ? `${name}, ` : ''}{slotText[state]}" title={name ?? 'Kein Modell geladen'} onclick={() => ui.go('server')}>
  <span class="disc {state}" aria-hidden="true">
    <Icon name={state === 'crashed' ? 'warning' : 'models'} size={22} />
  </span>
  <span class="text">
    {#if name}<span class="name">{name}</span>{/if}
    <span class="state">{name ? slotText[state] : 'kein Modell'}</span>
  </span>
</button>

<style>
  .slot {
    flex-direction: column;
    gap: 8px;
    width: 100%;
    height: auto;
    padding: 10px 4px;
    border-radius: 20px;
    background: none;
    color: var(--rail-text);
    white-space: normal;
  }
  .slot:hover:not(:disabled) {
    background: var(--rail-on);
  }
  .disc {
    position: relative;
    display: grid;
    place-items: center;
    width: 52px;
    height: 52px;
    border-radius: 50%;
    border: 2px dashed var(--rail-text);
    color: var(--rail-text);
  }
  .disc.ready {
    border: 0;
    background: var(--live-bg);
    color: var(--live-text);
  }
  .disc.crashed {
    border: 0;
    background: var(--error-tint);
    color: var(--red-text);
  }
  .disc.loading,
  .disc.stopping {
    border: 0;
    background: var(--rail-on);
    color: var(--rail-on-text);
  }
  .disc.loading::after,
  .disc.stopping::after {
    content: '';
    position: absolute;
    inset: 0;
    border-radius: 50%;
    border: 3px solid transparent;
    border-top-color: var(--term-warn);
    border-right-color: var(--term-warn);
    animation: turn 1.1s linear infinite;
  }
  @keyframes turn {
    to {
      transform: rotate(1turn);
    }
  }
  .text {
    display: grid;
    gap: 1px;
    width: 100%;
    font-size: 12px;
    line-height: 1.3;
    text-align: center;
  }
  .name {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
    overflow-wrap: anywhere;
    color: var(--rail-on-text);
    font-weight: 700;
  }
  .state {
    font-weight: 600;
  }
  @media (max-width: 759.98px) {
    .slot {
      width: auto;
      padding: 4px;
    }
    .disc {
      width: 40px;
      height: 40px;
    }
    .text {
      display: none;
    }
  }
</style>
