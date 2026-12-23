<script lang="ts">
  // Meldungen an einer Stelle (UI-012/AK5): Hinweise des Dienstes, Engine-Updates, Absturz.
  import { formatNoticeTime } from '../lib/format';
  import { stateLabel, store } from '../lib/store.svelte';
  import Icon from './Icon.svelte';
  import { ui } from './state.svelte';

  let open = $state(false);
  let root: HTMLDivElement | undefined = $state();
  let button: HTMLButtonElement | undefined = $state();
  let updates = $derived(store.updates.filter((u) => u.update_available));
  let crashed = $derived(store.state.state === 'crashed' ? store.state : null);
  let count = $derived(store.notices.length + updates.length + (crashed ? 1 : 0) + store.presetErrors.length);

  const engine = (id: string) => store.engines.find((e) => e.id === id)?.name ?? 'Engine';

  function go(view: 'server' | 'engines') {
    open = false;
    ui.go(view);
  }

  $effect(() => {
    if (!open) return;
    const outside = (e: Event) => {
      if (!root?.contains(e.target as Node)) open = false;
    };
    window.addEventListener('pointerdown', outside, true);
    return () => window.removeEventListener('pointerdown', outside, true);
  });
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="notices"
  bind:this={root}
  onkeydown={(e) => {
    if (e.key === 'Escape' && open) {
      open = false;
      button?.focus();
    }
  }}
>
  <button class="icon" bind:this={button} aria-label={count ? `${count} Meldungen` : 'Keine Meldungen'} title="Meldungen" aria-expanded={open} onclick={() => (open = !open)}>
    <Icon name="bell" />
    {#if count}<span class="count" aria-hidden="true">{count}</span>{/if}
  </button>
  {#if open}
    <div class="panel float menu" role="dialog" aria-label="Meldungen" data-testid="notices">
      <div class="row">
        <h2 class="grow">Meldungen</h2>
        {#if store.notices.length}<button class="link" onclick={() => (store.notices = [])}>Hinweise entfernen</button>{/if}
      </div>
      {#if !count}<p class="muted">Nichts zu melden.</p>{/if}
      <ul>
        {#if crashed}
          <li>
            <span class="chip error">{stateLabel(crashed)}</span>
            <span class="mono what">{crashed.last_error}</span>
            <button class="link" onclick={() => go('server')}>Ausgabe ansehen</button>
          </li>
        {/if}
        {#each updates as u (u.installation_id)}
          <li>
            <span class="chip warn">Update</span>
            <span class="what">{engine(u.installation_id)}: {u.installed} → {u.available}</span>
            <button class="link" onclick={() => go('engines')}>Zu den Engines</button>
          </li>
        {/each}
        {#each store.presetErrors as e}<li><span class="chip error">Template</span><span class="what">{e}</span></li>{/each}
        {#each [...store.notices].reverse() as n (n.text)}
          <li>
            <span class="chip">Hinweis</span>
            <span class="what">{n.text}</span>
            <time class="when muted" datetime={new Date(n.at).toISOString()}>{formatNoticeTime(n.at)}</time>
          </li>
        {/each}
      </ul>
    </div>
  {/if}
</div>

<style>
  .notices {
    position: relative;
  }
  button.icon {
    position: relative;
    width: 44px;
    height: 44px;
    background: var(--surface);
  }
  .count {
    position: absolute;
    top: -3px;
    right: -3px;
    min-width: 20px;
    height: 20px;
    padding: 0 5px;
    border-radius: 999px;
    background: var(--amber);
    color: var(--on-amber);
    font-size: 11px;
    line-height: 20px;
    text-align: center;
  }
  .panel {
    position: absolute;
    top: calc(100% + 8px);
    right: 0;
    z-index: 30;
    width: min(420px, calc(100vw - 32px));
    max-height: min(560px, 70vh);
    overflow: auto;
    display: grid;
    gap: 12px;
    padding: 20px;
    border-radius: 24px;
  }
  ul {
    display: grid;
    gap: 14px;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li {
    display: grid;
    justify-items: start;
    gap: 6px;
  }
  .what {
    overflow-wrap: anywhere;
  }
  .when {
    font-size: 12px;
  }
</style>
