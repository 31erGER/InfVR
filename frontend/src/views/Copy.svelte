<script lang="ts">
  // Schaltfläche „Kopieren“ mit kurzer Rückmeldung
  interface Props {
    text: string;
    /** was kopiert wird, für Hilfsmittel: „Adresse kopieren“ */
    label: string;
  }
  let { text, label }: Props = $props();
  let copied = $state(false);

  async function copy() {
    await navigator.clipboard.writeText(text);
    copied = true;
    setTimeout(() => (copied = false), 1500);
  }
</script>

<button class="small-button" aria-label={label} onclick={copy}>{copied ? 'Kopiert' : 'Kopieren'}</button>
