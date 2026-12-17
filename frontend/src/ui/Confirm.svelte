<script lang="ts">
  // Rückfrage vor einer Aktion mit Folgen. Hauptaktion rechts und im Fokus, Escape bricht ab.
  interface Props {
    title: string;
    text: string;
    confirm: string;
    danger?: boolean;
    /** dritter Weg, z. B. „Nur Ziel setzen“ */
    other?: { label: string; onselect: () => void };
    onconfirm: () => void;
    oncancel: () => void;
  }
  let { title, text, confirm, danger = false, other, onconfirm, oncancel }: Props = $props();
  const id = $props.id();
  let main: HTMLButtonElement | undefined = $state();
  let cancel: HTMLButtonElement | undefined = $state();
  // Bei einer zerstörenden Aktion hat die sichere Wahl den Fokus.
  $effect(() => (danger ? cancel : main)?.focus());
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && oncancel()} />
<div class="scrim">
  <div class="dialog float" role="alertdialog" aria-modal="true" aria-labelledby="{id}-title" aria-describedby="{id}-text">
    <h2 id="{id}-title">{title}</h2>
    <p id="{id}-text">{text}</p>
    <div class="actions">
      <button class="ghost" bind:this={cancel} onclick={oncancel}>Abbrechen</button>
      {#if other}<button onclick={other.onselect}>{other.label}</button>{/if}
      <button class={danger ? 'danger' : 'primary'} bind:this={main} onclick={onconfirm}>{confirm}</button>
    </div>
  </div>
</div>
