<script lang="ts">
  // Ereignisse der Leitplanken und Wächter (UI-008/AK2): begrenzte Liste, neueste zuerst.
  // Die Ereignisse tragen keine Inhalte von Anfragen (GW-014); gezeigt werden Regel, Feld und
  // Wirkung bzw. Zählwerte des Wächters.
  import { CONTROL_EVENTS, store } from '../lib/store.svelte';
  import type { ControlEvent } from '../lib/types';

  let list = $derived([...store.controlEvents].reverse());

  const time = (at: string) => {
    const d = new Date(at);
    return Number.isNaN(d.getTime()) ? at : d.toLocaleTimeString('de-DE');
  };
  const short = (v: unknown) => {
    const t = typeof v === 'string' ? v : JSON.stringify(v);
    return t.length > 40 ? `${t.slice(0, 39)}…` : t;
  };

  function detail(e: ControlEvent): string {
    if (e.kind === 'guard') {
      const f = e.effect;
      const change = f.old != null || f.new != null ? ` (${f.old != null ? short(f.old) : '–'} → ${f.new != null ? short(f.new) : '–'})` : '';
      const counts = e.counts ? ` · ${e.counts.reason}: ${e.counts.repeats}× ${e.counts.unit_len} Zeichen nach ${e.counts.chars} Zeichen` : '';
      return `${f.kind}: ${f.field}${change} · Regel ${f.rule}${f.note ? ` · ${f.note}` : ''}${counts}`;
    }
    const gpu = e.gpu_busy_pct != null ? `GPU höchstens ${e.gpu_busy_pct.toFixed(0)} %` : 'GPU-Auslastung nicht verfügbar';
    return `${e.open} offene Anfragen seit ${Math.round(e.silent_ms / 1000)} s ohne Ausgabe · ${gpu}${e.restart ? ' · Neustart ausgelöst' : ''}${e.note ? ` · ${e.note}` : ''}`;
  }
</script>

<section class="card events" aria-label="Leitplanken und Wächter" data-testid="control-events">
  <div class="row">
    <h2>Leitplanken und Wächter</h2>
    <span class="grow"></span>
    <span class="muted small">die letzten {CONTROL_EVENTS}</span>
  </div>
  {#if list.length}
    <ol class="list small">
      {#each list as e, i (i)}
        <li>
          <span class="mono muted">{time(e.at)}</span>
          <span class="badge">{e.kind === 'guard' ? `Leitplanke ${e.rule_set}` : 'Wächter'}</span>
          <span class="muted">{e.preset}</span>
          <span class="what">{detail(e)}</span>
        </li>
      {/each}
    </ol>
  {:else}
    <p class="muted small">Noch keine Ereignisse. Sie erscheinen, wenn ein Regelsatz eine Anfrage ändert oder der Wächter eine hängende Anfrage meldet.</p>
  {/if}
</section>

<style>
  .events {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
    max-height: 260px;
    overflow: auto;
  }
  .list li {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 10px;
    align-items: baseline;
  }
  .what {
    flex: 1 1 100%;
    overflow-wrap: anywhere;
  }
  .small {
    font-size: 12px;
  }
</style>
