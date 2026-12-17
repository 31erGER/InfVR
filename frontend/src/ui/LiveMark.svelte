<script lang="ts">
  // Kachel mit Symbol. Den Verlauf trägt sie nur für das geladene Modell (UI-013/AK2).
  import Icon, { type IconName } from './Icon.svelte';
  import type { SlotState } from './format';
  let { icon = 'models', state = 'empty', size = 44 }: { icon?: IconName; state?: SlotState; size?: number } = $props();
</script>

<span class="mark {state}" style="width:{size}px;height:{size}px;border-radius:{Math.round(size * 0.32)}px" aria-hidden="true">
  <Icon name={state === 'crashed' ? 'warning' : icon} size={Math.round(size * 0.5)} />
</span>

<style>
  .mark {
    flex: 0 0 auto;
    display: grid;
    place-items: center;
    background: var(--blue-tint);
    color: var(--rose-ink);
  }
  .mark.ready {
    background: var(--live-bg);
    color: var(--live-text);
  }
  .mark.loading,
  .mark.stopping {
    background: var(--warn-tint);
    color: var(--amber-text);
  }
  .mark.crashed {
    background: var(--error-tint);
    color: var(--red-text);
  }
</style>
