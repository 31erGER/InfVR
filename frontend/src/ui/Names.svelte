<script lang="ts">
  // Modellnamen (UI-009/AK2, AK4, UI-006): je Template eine Zeile mit Name, Zustand und einer
  // Hauptaktion; der Rest liegt im Menü (UI-012/AK6). Standard-Templates mit Modellnamen
  // stehen darunter eingeklappt (CMD-010/AK4).
  import { modelName, paramSummary, templateState } from '../lib/gateway';
  import { store } from '../lib/store.svelte';
  import type { ServerPreset } from '../lib/types';
  import CopyButton from './CopyButton.svelte';
  import { slotState } from './format';
  import LiveMark from './LiveMark.svelte';
  import Menu, { type MenuItem } from './Menu.svelte';
  import { starter } from './start.svelte';

  let own = $derived(store.allPresets());
  let standards = $derived(store.standards.map((s) => s.preset).filter((p) => modelName(p)));
  // „Vorgaben der Engine“ heißt bei jedem Modell so; erst das Modell macht die Zeile eindeutig.
  let modelOf = $derived(new Map(store.standards.map((s) => [s.preset.id, s.model])));
  let fixed = $derived(store.target?.fixed_name ?? '');

  const engineOf = (p: ServerPreset) => store.engines.find((e) => e.id === p.engine_id)?.name ?? null;

  function menu(p: ServerPreset): MenuItem[] {
    const items: MenuItem[] = [{ label: modelOf.has(p.id) ? 'Ansehen' : 'Bearbeiten', icon: 'edit', onselect: () => store.openTemplate(p.id) }];
    if (fixed && store.target?.target?.id !== p.id) {
      items.push(
        { label: `Als „${fixed}“ setzen`, icon: 'target', hint: 'Clients mit dem festen Namen bekommen dieses Template', disabled: !engineOf(p), onselect: () => void store.setTarget(p.id, false) },
        ...(store.isActive(p) ? [] : [{ label: 'Setzen und starten', icon: 'play' as const, disabled: !engineOf(p), onselect: () => starter.start(p, true) }]),
      );
    }
    return items;
  }
</script>

{#snippet line(p: ServerPreset)}
  {@const s = templateState(p, store)}
  {@const name = modelName(p)}
  {@const active = store.isActive(p)}
  {@const summary = paramSummary(p)}
  <li data-testid="template-{p.id}">
    <LiveMark state={store.run?.preset_id === p.id ? slotState(store.state) : 'empty'} />
    <div class="what">
      <div class="first">
        {#if name}<span class="mono name">{name}</span><CopyButton text={name} label="Modellname {name} kopieren" />{:else}<span class="name">{p.name}</span>{/if}
      </div>
      <span class="muted second">{name ? p.name : 'ohne Modellnamen'}, {modelOf.has(p.id) ? `${modelOf.get(p.id)}, ` : ''}{engineOf(p) ?? 'Engine nicht mehr vorhanden'}{#if summary.length} · {summary.join(' · ')}{/if}</span>
    </div>
    <div class="marks">
      {#if fixed && store.target?.target?.id === p.id}<span class="chip" title="Clients mit dem festen Namen bekommen dieses Template">{fixed}</span>{/if}
      <span class="chip {s.tone === 'idle' ? '' : s.tone}">{s.text}</span>
    </div>
    <div class="acts">
      {#if active}
        <button onclick={() => store.stopServer()} disabled={store.state.state === 'stopping'} aria-label="„{p.name}“ stoppen">Stopp</button>
      {:else}
        <button onclick={() => starter.start(p)} disabled={!engineOf(p) || store.state.state === 'stopping'} aria-label="„{p.name}“ starten">Starten</button>
      {/if}
      <Menu label="Weitere Aktionen für „{p.name}“" items={menu(p)} />
    </div>
  </li>
{/snippet}

{#if store.target?.target_missing}
  <p class="banner warn"><span>Das Ziel von „{fixed}“ gibt es nicht mehr. Wähle im Menü einer Zeile ein anderes.</span></p>
{/if}
{#if own.length}
  <ul class="lined" data-testid="templates">
    {#each own as p (p.id)}{@render line(p)}{/each}
  </ul>
{:else if store.loaded && !standards.length}
  <div class="empty" data-testid="empty-dashboard">
    <p>{store.engines.length ? 'Noch gibt es kein Template, das eine Anfrage starten könnte.' : 'Noch ist keine Engine eingerichtet.'}</p>
    <button class="primary" onclick={() => store.openSetup()}>Modell einrichten</button>
  </div>
{/if}
{#if standards.length}
  <details data-testid="standard-names" open={!own.length || standards.some((p) => store.isActive(p))}>
    <summary>{standards.length} {standards.length === 1 ? 'weiterer Modellname' : 'weitere Modellnamen'} aus den Standard-Templates</summary>
    <ul class="lined">
      {#each standards as p (p.id)}{@render line(p)}{/each}
    </ul>
  </details>
{/if}

<style>
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto auto;
    align-items: center;
    gap: 8px 16px;
    padding: 12px 0;
  }
  .what {
    min-width: 0;
  }
  .first {
    display: flex;
    align-items: center;
    gap: 2px;
    min-height: 28px;
  }
  .first :global(button.icon) {
    --control-h: 32px;
    min-height: 32px;
  }
  .name {
    min-width: 0;
    font-size: 15px;
    font-weight: 700;
    overflow-wrap: anywhere;
  }
  .second {
    font-size: 13px;
    overflow-wrap: anywhere;
  }
  .marks {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 6px;
  }
  .marks .chip {
    white-space: normal;
  }
  .acts {
    display: flex;
    align-items: center;
    gap: 2px;
  }
  .acts button {
    min-width: 92px;
  }
  details {
    padding-top: 12px;
  }
  @media (max-width: 899.98px) {
    li {
      grid-template-columns: auto minmax(0, 1fr) auto;
    }
    .marks {
      grid-column: 2 / -1;
      grid-row: 2;
      justify-content: flex-start;
    }
  }
  @media (max-width: 479.98px) {
    li {
      grid-template-columns: minmax(0, 1fr) auto;
    }
    li > :global(.mark) {
      display: none;
    }
    .marks {
      grid-column: 1 / -1;
    }
    .acts button {
      min-width: 0;
      padding: 0 14px;
    }
  }
</style>
