<script lang="ts">
  // Adresse des Modell-Endpunkts in der Kopfzeile jeder Ansicht (UI-012/AK3): kopierbar, mit
  // Zustand und den Wegen dahinter (einschalten, Client verbinden, Einstellungen).
  import { gatewayStateText } from '../lib/gateway';
  import { store } from '../lib/store.svelte';
  import CopyButton from './CopyButton.svelte';
  import Icon from './Icon.svelte';
  import Menu, { type MenuItem } from './Menu.svelte';
  import { ui } from './state.svelte';

  let g = $derived(store.gateway);
  let items = $derived.by((): MenuItem[] => [
    { label: 'Client verbinden', icon: 'plug', disabled: !g?.address, hint: g?.address ? undefined : 'erst die Adresse einschalten', onselect: () => (ui.connect = true) },
    g?.enabled
      ? { label: 'Adresse ausschalten', icon: 'close', onselect: () => void store.setGatewayEnabled(false) }
      : { label: 'Adresse einschalten', icon: 'check', onselect: () => void store.setGatewayEnabled(true) },
    {
      label: 'Einstellungen',
      icon: 'settings',
      onselect: () => {
        ui.settings = 'gateway';
        ui.go('settings');
      },
    },
  ]);
</script>

{#if g}
  <div class="address" role="group" aria-label="Modell-Endpunkt">
    <span class="dot" class:ok={g.address} class:error={g.error} aria-hidden="true"></span>
    {#if g.address}
      <span class="mono url" data-testid="address" title={gatewayStateText(g)}>{g.address}</span>
      <span class="sr-only">{gatewayStateText(g)}</span>
      <CopyButton text={g.address} label="Adresse kopieren" />
    {:else}
      <span class="off" data-testid="address">{g.error ? 'Adresse nicht verfügbar' : 'Adresse ist aus'}</span>
    {/if}
    <Menu label="Adresse verwalten" {items}>
      {#snippet trigger()}<Icon name="down" size={18} />{/snippet}
    </Menu>
  </div>
{/if}

<style>
  .address {
    display: flex;
    align-items: center;
    gap: 2px;
    min-width: 0;
    min-height: 44px;
    padding: 0 4px 0 18px;
    border-radius: 999px;
    background: var(--surface);
  }
  .url,
  .off {
    min-width: 0;
    padding: 0 6px 0 10px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .off {
    color: var(--muted);
    font-weight: 600;
  }
</style>
