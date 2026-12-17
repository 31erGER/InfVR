<script lang="ts">
  // Zugangsdaten (MDL-002, DIST-014): Werte gehen nur in den Schlüsselbund und kommen nie zurück.
  import { store } from '../lib/store.svelte';
  import { transport } from '../lib/transport';
  import type { SecretList } from '../lib/types';
  import Confirm from './Confirm.svelte';
  import Icon from './Icon.svelte';
  import { ui } from './state.svelte';

  let list = $state<SecretList | null>(null);
  let name = $state('hf_token');
  let value = $state('');
  let error = $state<string | null>(null);
  let removing = $state<string | null>(null);
  // DIST-014/AK5: Wo Werte einen Neustart nicht überdauern, steht das bei der Eingabe.
  let volatile = $derived(list?.persistent === false);

  async function load() {
    list = (await store.attempt(() => transport.invoke<SecretList>('secrets.list'))) ?? list;
  }
  void load();

  async function save() {
    try {
      await transport.invoke('secrets.set', { name: name.trim(), value });
    } catch (e) {
      error = (e as Error).message;
      return;
    }
    value = '';
    error = null;
    ui.say('Zugangsdaten hinterlegt');
    await load();
  }
  async function remove() {
    const n = removing!;
    removing = null;
    await store.attempt(() => transport.invoke('secrets.delete', { name: n }));
    await load();
  }
</script>

{#if list}
  <div class="secrets">
    <p class="muted">Abgelegt in: {list.store}. <span class="mono">hf_token</span> geht als <span class="mono">HF_TOKEN</span> an jeden Start. Andere Werte nennt ein Template mit <span class="mono">@geheim:name</span>.</p>
    {#if list.secrets.length}
      <ul class="lined">
        {#each list.secrets as s (s.name)}
          <li>
            <span class="tile" aria-hidden="true"><Icon name="key" /></span>
            <strong class="mono">{s.name}</strong>
            <span class="chip" class:ok={s.stored} class:error={!s.stored}>{s.stored ? 'hinterlegt' : 'fehlt'}</span>
            <button class="icon ghost" aria-label="„{s.name}“ löschen" title="Löschen" onclick={() => (removing = s.name)}><Icon name="trash" size={18} /></button>
          </li>
        {/each}
      </ul>
    {/if}
    {#if volatile}<p class="banner warn" data-testid="secrets-volatile"><span>Hier eingegebene Werte gelten nur bis zum Neustart. Dauerhaft kommen sie von außen, als Umgebungsvariable oder eingehängte Datei.</span></p>{/if}
    <form
      onsubmit={(e) => {
        e.preventDefault();
        void save();
      }}
    >
      <label>Name<input class="mono" bind:value={name} aria-label="Name des geheimen Werts" /></label>
      <label>Wert<input type="password" bind:value autocomplete="off" aria-label="Geheimer Wert" /></label>
      <button class="primary" disabled={!name.trim() || !value}>{volatile ? 'Bis zum Neustart übernehmen' : 'Hinterlegen'}</button>
    </form>
    {#if error}<p class="error-text">{error}</p>{/if}
  </div>
{/if}
{#if removing}
  <Confirm title="„{removing}“ löschen?" text="Templates, die darauf verweisen, starten erst wieder, wenn der Wert neu hinterlegt ist." confirm="Löschen" danger onconfirm={remove} oncancel={() => (removing = null)} />
{/if}

<style>
  .secrets {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 16px;
  }
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 10px 0;
  }
  li strong {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .tile {
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    border-radius: 13px;
    background: var(--blue-tint);
    color: var(--rose-ink);
  }
  form {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1.6fr) auto;
    align-items: end;
    gap: 12px;
  }
  label {
    display: grid;
    gap: 6px;
    font-weight: 700;
  }
  label input {
    width: 100%;
  }
  @media (max-width: 759.98px) {
    form {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
