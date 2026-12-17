<script lang="ts">
  // Kopieren als Symbol mit kurzer Rückmeldung; die Beschriftung nennt, was kopiert wird.
  import Icon from './Icon.svelte';
  let { text, label }: { text: string; label: string } = $props();
  let copied = $state(false);
  async function copy() {
    await navigator.clipboard.writeText(text);
    copied = true;
    setTimeout(() => (copied = false), 1500);
  }
</script>

<button class="icon ghost" class:done={copied} aria-label={copied ? 'Kopiert' : label} title={copied ? 'Kopiert' : label} onclick={copy}>
  <Icon name={copied ? 'check' : 'copy'} size={18} />
</button>

<style>
  .done {
    color: var(--green-text);
  }
</style>
