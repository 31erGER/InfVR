<script lang="ts">
  // Systemprüfung (START-005, START-008): je Punkt ein Ergebnis, bei einem Mangel die Abhilfe;
  // als Text kopierbar, derselbe wie `infvr-ctl check`.
  import { checkStatus } from '../lib/remedy';
  import { store } from '../lib/store.svelte';
  import { transport } from '../lib/transport';
  import type { CheckItem, SystemReport } from '../lib/types';
  import Checks from '../views/Checks.svelte';
  import CopyButton from './CopyButton.svelte';
  import Icon from './Icon.svelte';

  const ORDER = ['error', 'warning', 'info', 'ok'] as const;
  const PLURAL: Record<CheckItem['status'], string> = { ok: 'in Ordnung', info: 'Hinweise', warning: 'Warnungen', error: 'Mängel' };
  const TONE: Record<CheckItem['status'], string> = { ok: 'ok', info: '', warning: 'warn', error: 'error' };

  let report = $state<SystemReport | null>(null);
  let checking = $state(false);
  let only = $state(false);

  const OTHER_AREA = 'Weitere Engines & Varianten';
  let counts = $derived(Object.fromEntries(ORDER.map((s) => [s, (report?.items ?? []).filter((i) => i.status === s).length])) as Record<CheckItem['status'], number>);
  let areas = $derived.by(() => {
    const out: Array<{ area: string; items: CheckItem[] }> = [];
    for (const item of (report?.items ?? []).filter((i) => !only || i.status === 'error' || i.status === 'warning')) {
      const last = out[out.length - 1];
      if (last?.area === item.area) last.items.push(item);
      else out.push({ area: item.area, items: [item] });
    }
    return out;
  });
  let primaryAreas = $derived(areas.filter((a) => a.area !== OTHER_AREA));
  let otherArea = $derived(areas.find((a) => a.area === OTHER_AREA) ?? null);

  async function check() {
    checking = true;
    report = (await store.attempt(() => transport.invoke<SystemReport>('system.check'))) ?? report;
    checking = false;
  }
</script>

<div class="check" data-testid="system-check">
  <p class="muted">
    Prüft GPU, Engines, Voraussetzungen, Verzeichnisse, Ports und Schlüsselbund und nennt bei einem Mangel die Abhilfe. Das Ergebnis enthält keine Geheimnisse.
    {#if store.info}InfVR {store.info.version}, {store.info.container ? 'im Container' : { desktop: 'als Desktop-App', server: 'als Server', dev: 'in Entwicklung' }[store.info.mode]}.{/if}
  </p>
  <div class="bar">
    <button class="primary" onclick={check} disabled={checking}><Icon name="check" size={18} />{checking ? 'prüft …' : report ? 'Erneut prüfen' : 'Prüfen'}</button>
    {#if report}
      <div class="counts" data-testid="check-summary">
        {#each ORDER as s (s)}{#if counts[s]}<span class="chip {TONE[s]}">{counts[s]} {counts[s] === 1 ? checkStatus[s] : PLURAL[s]}</span>{/if}{/each}
      </div>
      <label><input type="checkbox" bind:checked={only} disabled={!only && !counts.error && !counts.warning} /> nur Mängel und Warnungen</label>
      <CopyButton text={report.text} label="Ergebnis als Text kopieren" />
    {/if}
  </div>
  {#each primaryAreas as a (a.area)}
    <h3>{a.area}</h3>
    <Checks items={a.items} recheck={check} />
  {/each}
  {#if otherArea}
    <details class="other" data-testid="other-prereqs">
      <summary>{otherArea.area} <span class="muted">({otherArea.items.length})</span></summary>
      <Checks items={otherArea.items} recheck={check} />
    </details>
  {/if}
</div>

<style>
  .check {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 16px;
  }
  .bar,
  .counts {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 14px;
  }
  .counts {
    flex: 1;
    gap: 6px;
  }
  label {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 40px;
    font-weight: 600;
    cursor: pointer;
  }
  h3 {
    padding-top: 8px;
  }
  .other {
    padding-top: 8px;
  }
  .other summary {
    cursor: pointer;
    font-weight: 700;
  }
</style>
