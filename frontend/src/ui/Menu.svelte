<script lang="ts" module>
  import type { IconName } from './Icon.svelte';
  export interface MenuItem {
    label: string;
    icon?: IconName;
    /** Nebentext, z. B. warum etwas gesperrt ist */
    hint?: string;
    danger?: boolean;
    disabled?: boolean;
    onselect: () => void;
  }
</script>

<script lang="ts">
  // Menü mit weiteren Aktionen (UI-012/AK6): Pfeiltasten, Pos1/Ende, Escape schließt und gibt
  // den Fokus zurück. Es steht fest zum Fenster, damit ihn kein rollender Bereich abschneidet.
  import type { Snippet } from 'svelte';
  import Icon from './Icon.svelte';

  interface Props {
    /** Beschriftung für Hilfstechnik */
    label: string;
    items: MenuItem[];
    /** Inhalt der Schaltfläche; ohne Angabe „…“ */
    trigger?: Snippet;
    class?: string;
    disabled?: boolean;
  }
  let { label, items, trigger, class: cls = 'icon ghost', disabled = false }: Props = $props();

  let open = $state(false);
  let place = $state('');
  let button: HTMLButtonElement | undefined = $state();
  let menu: HTMLDivElement | undefined = $state();

  function toggle() {
    if (open) return close();
    const r = button!.getBoundingClientRect();
    const right = Math.max(8, window.innerWidth - r.right);
    const below = window.innerHeight - r.bottom;
    place = below < 56 + items.length * 44 && r.top > below ? `right:${right}px;bottom:${window.innerHeight - r.top + 6}px` : `right:${right}px;top:${r.bottom + 6}px`;
    open = true;
  }
  function close(focus = false) {
    open = false;
    if (focus) button?.focus();
  }

  $effect(() => {
    if (!open) return;
    menu?.querySelector<HTMLButtonElement>('button:not(:disabled)')?.focus();
    const outside = (e: Event) => {
      const t = e.target as Node;
      if (!menu?.contains(t) && !button?.contains(t)) close();
    };
    const away = (e: Event) => {
      if (!menu?.contains(e.target as Node)) close();
    };
    window.addEventListener('pointerdown', outside, true);
    window.addEventListener('scroll', away, true);
    window.addEventListener('resize', away);
    return () => {
      window.removeEventListener('pointerdown', outside, true);
      window.removeEventListener('scroll', away, true);
      window.removeEventListener('resize', away);
    };
  });

  function onKey(e: KeyboardEvent) {
    const all = [...(menu?.querySelectorAll<HTMLButtonElement>('button:not(:disabled)') ?? [])];
    const i = all.indexOf(document.activeElement as HTMLButtonElement);
    const go = (n: number) => {
      e.preventDefault();
      all[(n + all.length) % all.length]?.focus();
    };
    if (e.key === 'Escape') {
      e.stopPropagation();
      close(true);
    } else if (e.key === 'ArrowDown') go(i + 1);
    else if (e.key === 'ArrowUp') go(i - 1);
    else if (e.key === 'Home') go(0);
    else if (e.key === 'End') go(-1);
    else if (e.key === 'Tab') close();
  }

  function choose(item: MenuItem) {
    close(true);
    item.onselect();
  }
</script>

<button bind:this={button} class={cls} aria-label={label} title={trigger ? undefined : label} aria-haspopup="menu" aria-expanded={open} {disabled} onclick={toggle}>
  {#if trigger}{@render trigger()}{:else}<Icon name="more" />{/if}
</button>
{#if open}
  <!-- svelte-ignore a11y_interactive_supports_focus -->
  <div class="menu float" role="menu" aria-label={label} style={place} bind:this={menu} onkeydown={onKey}>
    {#each items as item}
      <button class="item" class:bad={item.danger} role="menuitem" disabled={item.disabled} onclick={() => choose(item)}>
        {#if item.icon}<Icon name={item.icon} size={18} />{/if}
        <span class="text">{item.label}{#if item.hint}<span class="hint">{item.hint}</span>{/if}</span>
      </button>
    {/each}
  </div>
{/if}

<style>
  .menu {
    position: fixed;
    z-index: 50;
    display: grid;
    gap: 2px;
    min-width: 220px;
    max-width: min(360px, calc(100vw - 16px));
    padding: 8px;
    border-radius: 20px;
  }
  .item {
    justify-content: flex-start;
    min-height: 42px;
    padding: 6px 14px;
    border-radius: 13px;
    background: none;
    font-weight: 600;
    text-align: left;
    white-space: normal;
  }
  .item:hover:not(:disabled),
  .item:focus-visible {
    background: var(--control-bg);
  }
  .item:focus-visible {
    outline-offset: -2px;
  }
  .item.bad {
    color: var(--red-text);
  }
  .text {
    display: grid;
  }
  .hint {
    font-size: 12px;
    font-weight: 500;
    color: var(--muted);
  }
</style>
