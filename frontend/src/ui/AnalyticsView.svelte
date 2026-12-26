<script lang="ts">
  // Lokale Nutzungs-, Leistungs-, Zuverlässigkeits- und Energie-Statistik (STAT-004/AK1).
  // Zeigt ausschließlich aggregierte Zahlen und Metadaten, niemals Gesprächsinhalte (GW-014).
  import {
    clientLabel,
    downloadExport,
    formatBucketTime,
    formatClock,
    formatCompact,
    formatEnergy,
    formatInt,
    formatMs,
    formatPct,
    formatRuntime,
    formatTps,
    outcomeLabel,
    requestKindLabel,
  } from '../lib/analytics';
  import { formatBytes, measured } from '../lib/format';
  import { store } from '../lib/store.svelte';
  import { transport } from '../lib/transport';
  import type {
    AnalyticsExport,
    AnalyticsRange,
    AnalyticsSummary,
    ExportFormat,
    RequestRecord,
    TimeBucket,
  } from '../lib/types';
  import Confirm from './Confirm.svelte';
  import Icon from './Icon.svelte';
  import { ui } from './state.svelte';

  const RANGES: Array<{ id: AnalyticsRange; label: string }> = [
    { id: '24h', label: '24 h' },
    { id: '7d', label: '7 Tage' },
    { id: '30d', label: '30 Tage' },
    { id: '90d', label: '90 Tage' },
    { id: 'all', label: 'Gesamt' },
  ];

  let range = $state<AnalyticsRange>('7d');
  // Tagesansicht der Zeitverläufe: Start (lokal, 00:00) des gewählten Tages in ms,
  // null = Übersicht über den gewählten Zeitraum.
  let selectedDay = $state<number | null>(null);
  let model = $state<string>('');
  let summary = $state<AnalyticsSummary | null>(null);
  let recent = $state<RequestRecord[]>([]);
  let loading = $state(false);
  let exporting = $state<ExportFormat | null>(null);
  let confirmReset = $state(false);
  // „Letzte Anfragen“ ist standardmäßig aufgeklappt; der Schalter blendet sie ein-/aus.
  let showRecent = $state(true);

  // Spalten der Tabelle „Letzte Anfragen“, einzeln abschaltbar (STAT-004/AK1).
  const RECENT_COLUMNS = [
    { id: 'time', label: 'Zeit' },
    { id: 'model', label: 'Template / Modell' },
    { id: 'client', label: 'Client' },
    { id: 'path', label: 'Pfad' },
    { id: 'kind', label: 'Art' },
    { id: 'mode', label: 'Modus' },
    { id: 'outcome', label: 'Ergebnis' },
    { id: 'effort', label: 'Denkstufe' },
    { id: 'acceptance', label: 'Draft-Akzeptanz' },
    { id: 'ttft', label: 'TTFT', num: true },
    { id: 'duration', label: 'Dauer', num: true },
    { id: 'tps', label: 'Tempo', num: true },
    { id: 'tokens', label: 'Tokens', num: true },
  ] as const;
  type RecentColumnId = (typeof RECENT_COLUMNS)[number]['id'];
  const COLUMNS_KEY = 'infvr.analytics.recent-columns';

  function loadVisibleColumns(): Record<RecentColumnId, boolean> {
    const all = Object.fromEntries(RECENT_COLUMNS.map((c) => [c.id, true])) as Record<RecentColumnId, boolean>;
    try {
      const stored = window.localStorage?.getItem(COLUMNS_KEY);
      if (!stored) return all;
      const ids = JSON.parse(stored) as unknown;
      if (!Array.isArray(ids)) return all;
      const known = new Set<string>(RECENT_COLUMNS.map((c) => c.id));
      const visible = ids.filter((id): id is RecentColumnId => typeof id === 'string' && known.has(id));
      if (visible.length === 0) return all;
      return Object.fromEntries(RECENT_COLUMNS.map((c) => [c.id, visible.includes(c.id)])) as Record<RecentColumnId, boolean>;
    } catch {
      return all;
    }
  }

  let visibleColumns = $state<Record<RecentColumnId, boolean>>(loadVisibleColumns());
  let columnsOpen = $state(false);
  let columnsWrap: HTMLDivElement | undefined = $state();
  let columnsButton: HTMLButtonElement | undefined = $state();

  let visibleColumnCount = $derived(RECENT_COLUMNS.filter((c) => visibleColumns[c.id]).length);

  function toggleColumn(id: RecentColumnId) {
    if (visibleColumns[id] && visibleColumnCount <= 1) return;
    visibleColumns = { ...visibleColumns, [id]: !visibleColumns[id] };
    try {
      window.localStorage?.setItem(
        COLUMNS_KEY,
        JSON.stringify(RECENT_COLUMNS.filter((c) => visibleColumns[c.id]).map((c) => c.id)),
      );
    } catch {
      /* Sichtbarkeit bleibt für diese Ansicht erhalten */
    }
  }

  $effect(() => {
    if (!columnsOpen) return;
    const outside = (e: Event) => {
      const t = e.target as Node;
      if (!columnsWrap?.contains(t)) columnsOpen = false;
    };
    const key = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        columnsOpen = false;
        columnsButton?.focus();
      }
    };
    window.addEventListener('pointerdown', outside, true);
    window.addEventListener('keydown', key, true);
    return () => {
      window.removeEventListener('pointerdown', outside, true);
      window.removeEventListener('keydown', key, true);
    };
  });

  let activityMode = $state<'tokens' | 'requests'>('tokens');
  let perfMode = $state<'tps' | 'energy' | 'gpu'>('tps');
  let hoverAct = $state<number | null>(null);
  let hoverPerf = $state<number | null>(null);

  let loadSeq = 0;

  async function refresh() {
    const seq = ++loadSeq;
    loading = true;
    try {
      const filter = model || null;
      const [sum, rec] = await Promise.all([
        transport.invoke<AnalyticsSummary>('analytics.summary', {
          range,
          model: filter,
          ...(selectedDay !== null ? { day: selectedDay } : {}),
        }),
        transport.invoke<RequestRecord[]>('analytics.recent', { limit: 50, model: filter }),
      ]);
      if (seq !== loadSeq) return;
      summary = sum ?? null;
      recent = Array.isArray(rec) ? rec : [];
      hoverAct = null;
      hoverPerf = null;
    } catch (e) {
      if (seq !== loadSeq) return;
      store.error = e instanceof Error ? e.message : String(e);
    } finally {
      if (seq === loadSeq) loading = false;
    }
  }

  $effect(() => {
    void range;
    void model;
    void selectedDay;
    if (store.connected) void refresh();
  });

  // Tagesnavigation: nur Kalendertage innerhalb des gewählten Zeitraums.
  const DAY_MS = 86_400_000;
  function startOfDay(ms: number): number {
    const d = new Date(ms);
    d.setHours(0, 0, 0, 0);
    return d.getTime();
  }
  // dayOffset zählt Tage zurück ab heute: 0 = heute, größer = älter.
  function dayOffsetBounds(): { min: number; max: number } {
    const spanDays = range === '24h' ? 1 : range === '7d' ? 6 : range === '30d' ? 29 : range === '90d' ? 89 : 364;
    return { min: 0, max: spanDays };
  }
  let dayOffset = $derived(selectedDay === null ? 0 : Math.round((startOfDay(Date.now()) - selectedDay) / DAY_MS));
  let canPrevDay = $derived(dayOffset < dayOffsetBounds().max);
  let canNextDay = $derived(selectedDay !== null && dayOffset > 0);
  function stepDay(delta: number) {
    const today = startOfDay(Date.now());
    const target = startOfDay(selectedDay ?? today) + delta * DAY_MS;
    const bounds = dayOffsetBounds();
    const offset = Math.round((today - target) / DAY_MS);
    if (offset < bounds.min || offset > bounds.max) return;
    selectedDay = target;
  }
  function showOverview() {
    selectedDay = null;
  }
  // In der Tagesansicht sind die Eimer Stunden, sonst die des Zeitraums.
  let chartRange = $derived<AnalyticsRange>(selectedDay === null ? range : '24h');
  function dayLabel(ms: number): string {
    return new Date(ms).toLocaleDateString('de-DE', { weekday: 'short', day: '2-digit', month: '2-digit', year: 'numeric' });
  }

  async function doExport(format: ExportFormat) {
    exporting = format;
    try {
      const exp = await store.attempt(() =>
        transport.invoke<AnalyticsExport>('analytics.export', {
          format,
          range,
          model: model || null,
        }),
      );
      if (exp) {
        downloadExport(exp);
        ui.say(format === 'csv' ? 'CSV exportiert' : 'JSON exportiert');
      }
    } finally {
      exporting = null;
    }
  }

  async function doReset() {
    confirmReset = false;
    const ok = await store.attempt(() => transport.invoke<boolean>('analytics.reset', { confirm: true }));
    if (ok) {
      model = '';
      ui.say('Statistik zurückgesetzt');
      await refresh();
    }
  }

  function openHistorySettings() {
    ui.settings = 'history';
    store.navigate = { tab: 'settings' };
  }

  function toggleModel(name: string) {
    model = model === name ? '' : name;
  }

  let ov = $derived(summary?.overview ?? null);
  let hw = $derived(summary?.hardware ?? null);
  let buckets = $derived(summary?.buckets ?? []);
  let models = $derived(summary?.models ?? []);
  let availableModels = $derived(summary?.available_models ?? []);

  let totalTokens = $derived(ov ? ov.prompt_tokens + ov.completion_tokens : 0);
  let successRate = $derived(ov && ov.requests > 0 ? (ov.ok_requests / ov.requests) * 100 : null);
  let nonOk = $derived(ov ? ov.error_requests + ov.aborted_requests + ov.rejected_requests : 0);
  let hasAnyData = $derived(
    !!ov && (ov.requests > 0 || ov.switches > 0 || ov.active_runtime_s > 0 || (hw?.sample_seconds ?? 0) > 0),
  );

  // Diagramm-Geometrie (reines SVG, ohne feste Farbwerte — UI-013/AK1, AK2)
  const SVG_W = 560;
  const SVG_H = 148;
  const PAD_B = 18;
  const PLOT_H = SVG_H - PAD_B - 6;

  let actMax = $derived.by(() => {
    let m = 0;
    for (const b of buckets) {
      const v = activityMode === 'tokens' ? b.prompt_tokens + b.completion_tokens : b.requests;
      if (v > m) m = v;
    }
    return m;
  });

  function perfValue(b: TimeBucket): number {
    if (perfMode === 'tps') return b.tps_avg ?? 0;
    if (perfMode === 'energy') return b.energy_wh;
    return b.gpu_util_avg ?? 0;
  }

  let perfMax = $derived.by(() => {
    if (perfMode === 'gpu') return 100;
    let m = 0;
    for (const b of buckets) {
      const v = perfValue(b);
      if (v > m) m = v;
    }
    return m;
  });

  let hoveredActBucket = $derived(hoverAct !== null ? (buckets[hoverAct] ?? null) : null);
  let hoveredPerfBucket = $derived(hoverPerf !== null ? (buckets[hoverPerf] ?? null) : null);

  function tickIndices(len: number): number[] {
    if (len <= 0) return [];
    if (len === 1) return [0];
    const mid = Math.floor((len - 1) / 2);
    return len <= 2 ? [0, len - 1] : [0, mid, len - 1];
  }

  function barGeometry(index: number, count: number) {
    const slot = SVG_W / Math.max(count, 1);
    const width = Math.max(2, Math.min(26, slot * 0.68));
    const x = index * slot + (slot - width) / 2;
    return { x, width, slot, slotX: index * slot };
  }
</script>

<div class="analytics" data-testid="analytics-view">
  <div class="toolbar card">
    <div class="seg" role="group" aria-label="Zeitraum">
      {#each RANGES as r (r.id)}
        <button
          aria-pressed={range === r.id}
          onclick={() => {
            range = r.id;
            selectedDay = null;
          }}
        >{r.label}</button>
      {/each}
    </div>

    <label class="model-pick">
      <span class="sr-only">Modellfilter</span>
      <select aria-label="Modellfilter" bind:value={model}>
        <option value="">Alle Modelle</option>
        {#each availableModels as name (name)}
          <option value={name}>{name}</option>
        {/each}
      </select>
    </label>

    <span class="grow"></span>

    <div class="actions">
      <button onclick={() => void refresh()} disabled={loading} aria-label="Statistik aktualisieren">
        <Icon name="restart" size={16} />Aktualisieren
      </button>
      <button onclick={() => void doExport('json')} disabled={exporting !== null}>
        <Icon name="download" size={16} />JSON
      </button>
      <button onclick={() => void doExport('csv')} disabled={exporting !== null}>
        <Icon name="download" size={16} />CSV
      </button>
      <button class="danger" onclick={() => (confirmReset = true)} disabled={!hasAnyData}>
        <Icon name="trash" size={16} />Zurücksetzen
      </button>
    </div>
  </div>

  {#if !summary && loading}
    <section class="card empty">
      <p class="muted">Statistik wird geladen …</p>
    </section>
  {:else if ov}
    {#if ov.requests > 0 && totalTokens === 0}
      <div class="banner" data-testid="include-usage-hint">
        <p>
          <strong>Keine Token-Zahlen in den Antworten gefunden.</strong>
          Manche Clients fordern bei Streams keine Token-Zählung an. Du kannst in den Einstellungen aktivieren, dass InfVR sie automatisch ergänzt.
        </p>
        <button onclick={openHistorySettings}>In den Einstellungen aktivieren</button>
      </div>
    {/if}

    <section class="kpis" aria-label="Übersicht" data-testid="analytics-kpis">
      <article class="card kpi">
        <p class="label">Anfragen</p>
        <p class="big" data-testid="kpi-requests">{formatCompact(ov.requests)}</p>
        <dl class="meta">
          <div><dt>Erfolg</dt><dd>{formatPct(successRate)}</dd></div>
          <div>
            <dt>Fehler / Abbruch</dt>
            <dd class:warn-num={nonOk > 0}>{formatInt(nonOk)}</dd>
          </div>
          <div><dt>Ø Wartezeit</dt><dd>{formatMs(ov.queue_wait_avg_ms)}</dd></div>
        </dl>
      </article>

      <article class="card kpi">
        <p class="label">Tokens gesamt</p>
        <p class="big" data-testid="kpi-tokens">{formatCompact(totalTokens)}</p>
        <dl class="meta">
          <div><dt>Eingabe / Ausgabe</dt><dd>{formatCompact(ov.prompt_tokens)} / {formatCompact(ov.completion_tokens)}</dd></div>
          <div><dt>Cache-Treffer</dt><dd>{ov.cached_tokens > 0 ? `${formatCompact(ov.cached_tokens)} (${formatPct(ov.cache_hit_pct)})` : '–'}</dd></div>
          <div><dt>Denk-Tokens</dt><dd>{ov.reasoning_tokens > 0 ? formatCompact(ov.reasoning_tokens) : '–'}</dd></div>
          <div><dt>Draft-Akzeptanz</dt><dd>{ov.draft_acceptance_avg !== null ? `${formatPct(ov.draft_acceptance_avg * 100)} · Ø ${ov.mean_acceptance_length_avg?.toFixed(1) ?? '–'}` : '–'}</dd></div>
        </dl>
      </article>

      <article class="card kpi">
        <p class="label">Tempo &amp; Latenz</p>
        <p class="big" data-testid="kpi-tps">{formatTps(ov.tps_p50 ?? ov.tps_avg)}</p>
        <dl class="meta">
          <div><dt>TTFT (p50 / p95)</dt><dd>{formatMs(ov.ttft_p50_ms)} / {formatMs(ov.ttft_p95_ms)}</dd></div>
          <div><dt>Tempo (Ø / p95)</dt><dd>{formatTps(ov.tps_avg)} / {formatTps(ov.tps_p95)}</dd></div>
          <div><dt>Ø Dauer</dt><dd>{formatMs(ov.duration_avg_ms)}</dd></div>
        </dl>
      </article>

      <article class="card kpi">
        <p class="label">Hardware &amp; Energie</p>
        <p class="big" data-testid="kpi-energy">{formatEnergy(ov.energy_wh)}</p>
        <dl class="meta">
          <div>
            <dt>Leistung (Ø / Spitze)</dt>
            <dd>{ov.power_avg_w !== null ? `${measured(ov.power_avg_w, 'W')} / ${measured(ov.power_max_w, 'W')}` : '–'}</dd>
          </div>
          <div>
            <dt>VRAM / Temp Spitze</dt>
            <dd>
              {ov.vram_peak_bytes !== null ? formatBytes(ov.vram_peak_bytes) : '–'} · {ov.temp_peak_c !== null ? measured(ov.temp_peak_c, '°C') : '–'}
            </dd>
          </div>
          <div><dt>Aktive Laufzeit</dt><dd>{formatRuntime(ov.active_runtime_s)}</dd></div>
        </dl>
      </article>
    </section>

    <div class="day-nav" data-testid="analytics-day-nav">
      <button onclick={() => stepDay(-1)} disabled={!canPrevDay} aria-label="Vorheriger Tag">‹</button>
      <span>
        {selectedDay === null
          ? `Übersicht: ${RANGES.find((r) => r.id === range)?.label ?? range}`
          : `Tag: ${dayLabel(selectedDay)}`}
      </span>
      <button onclick={() => stepDay(1)} disabled={!canNextDay} aria-label="Nächster Tag">›</button>
      {#if selectedDay !== null}
        <button onclick={showOverview}>Zur Übersicht</button>
      {/if}
    </div>

    <section class="charts" aria-label="Zeitverlauf">
      <article class="card chart-card" data-testid="chart-activity">
        <div class="chart-head">
          <div>
            <h2>Nutzung im Zeitverlauf</h2>
            <p class="readout muted">
              {#if hoveredActBucket}
                <strong>{formatBucketTime(hoveredActBucket.bucket_ms, chartRange)}</strong> ·
                {formatInt(hoveredActBucket.requests)} Anfragen ·
                {formatCompact(hoveredActBucket.prompt_tokens)} rein / {formatCompact(hoveredActBucket.completion_tokens)} raus
                {#if hoveredActBucket.errors > 0} · {formatInt(hoveredActBucket.errors)} Fehler{/if}
              {:else if activityMode === 'tokens'}
                <span class="swatch blue"></span>Eingabe
                <span class="swatch green"></span>Ausgabe
              {:else}
                Anfragen je Zeitabschnitt
              {/if}
            </p>
          </div>
          <div class="seg compact" role="group" aria-label="Anzeige Nutzung">
            <button aria-pressed={activityMode === 'tokens'} onclick={() => (activityMode = 'tokens')}>Tokens</button>
            <button aria-pressed={activityMode === 'requests'} onclick={() => (activityMode = 'requests')}>Anfragen</button>
          </div>
        </div>

        {#if buckets.length > 0 && actMax > 0}
          <svg
            class="plot"
            viewBox="0 0 {SVG_W} {SVG_H}"
            role="img"
            aria-label={activityMode === 'tokens' ? 'Tokens im Zeitverlauf' : 'Anfragen im Zeitverlauf'}
            onpointerleave={() => (hoverAct = null)}
          >
            <line class="axis" x1="0" y1={PLOT_H + 4} x2={SVG_W} y2={PLOT_H + 4} />
            {#each buckets as b, i (b.bucket_ms)}
              {@const g = barGeometry(i, buckets.length)}
              {@const dim = hoverAct !== null && hoverAct !== i}
              {#if activityMode === 'tokens'}
                {@const total = b.prompt_tokens + b.completion_tokens}
                {@const hTotal = total > 0 ? Math.max(3, (total / actMax) * PLOT_H) : 0}
                {@const hComp = total > 0 ? (b.completion_tokens / total) * hTotal : 0}
                {@const hPrompt = Math.max(0, hTotal - hComp)}
                {#if hTotal > 0}
                  <rect
                    class="bar-blue"
                    class:dim
                    x={g.x}
                    y={PLOT_H + 4 - hPrompt}
                    width={g.width}
                    height={hPrompt}
                    rx="2"
                  />
                  {#if hComp > 0}
                    <rect
                      class="bar-green"
                      class:dim
                      x={g.x}
                      y={PLOT_H + 4 - hTotal}
                      width={g.width}
                      height={hComp}
                      rx="2"
                    />
                  {/if}
                {:else}
                  <rect class="bar-empty" x={g.x} y={PLOT_H + 2} width={g.width} height="2" rx="1" />
                {/if}
              {:else}
                {@const hReq = b.requests > 0 ? Math.max(3, (b.requests / actMax) * PLOT_H) : 0}
                {#if hReq > 0}
                  <rect
                    class={b.errors > 0 && b.errors === b.requests ? 'bar-red' : 'bar-blue'}
                    class:dim
                    x={g.x}
                    y={PLOT_H + 4 - hReq}
                    width={g.width}
                    height={hReq}
                    rx="2"
                  />
                {:else}
                  <rect class="bar-empty" x={g.x} y={PLOT_H + 2} width={g.width} height="2" rx="1" />
                {/if}
              {/if}
              <!-- svelte-ignore a11y_no_static_element_interactions -->
              <rect
                class="hit-area"
                x={g.slotX}
                y="0"
                width={g.slot}
                height={PLOT_H + 4}
                onpointerenter={() => (hoverAct = i)}
              />
            {/each}
            {#each tickIndices(buckets.length) as idx (idx)}
              {@const g = barGeometry(idx, buckets.length)}
              <text
                class="tick"
                x={idx === 0 ? 2 : idx === buckets.length - 1 ? SVG_W - 2 : g.x + g.width / 2}
                y={SVG_H - 2}
                text-anchor={idx === 0 ? 'start' : idx === buckets.length - 1 ? 'end' : 'middle'}
              >
                {formatBucketTime(buckets[idx].bucket_ms, chartRange)}
              </text>
            {/each}
          </svg>
        {:else}
          <p class="muted empty-chart">Noch keine Anfragen in diesem Zeitraum.</p>
        {/if}
      </article>

      <article class="card chart-card" data-testid="chart-perf">
        <div class="chart-head">
          <div>
            <h2>Tempo &amp; Hardware</h2>
            <p class="readout muted">
              {#if hoveredPerfBucket}
                <strong>{formatBucketTime(hoveredPerfBucket.bucket_ms, chartRange)}</strong> ·
                {#if perfMode === 'tps'}
                  {formatTps(hoveredPerfBucket.tps_avg)}
                {:else if perfMode === 'energy'}
                  {formatEnergy(hoveredPerfBucket.energy_wh)}
                {:else}
                  {formatPct(hoveredPerfBucket.gpu_util_avg)} GPU
                {/if}
              {:else if perfMode === 'tps'}
                Durchschnittliche Ausgabegeschwindigkeit (Token/s)
              {:else if perfMode === 'energy'}
                Geschätzter Energieverbrauch (Wh) bei aktivem Server
              {:else}
                Durchschnittliche GPU-Auslastung (%)
              {/if}
            </p>
          </div>
          <div class="seg compact" role="group" aria-label="Anzeige Leistung">
            <button aria-pressed={perfMode === 'tps'} onclick={() => (perfMode = 'tps')}>Tok/s</button>
            <button aria-pressed={perfMode === 'energy'} onclick={() => (perfMode = 'energy')}>Energie</button>
            <button aria-pressed={perfMode === 'gpu'} onclick={() => (perfMode = 'gpu')}>GPU</button>
          </div>
        </div>

        {#if buckets.length > 0 && perfMax > 0}
          <svg
            class="plot"
            viewBox="0 0 {SVG_W} {SVG_H}"
            role="img"
            aria-label={perfMode === 'tps' ? 'Token pro Sekunde im Zeitverlauf' : perfMode === 'energy' ? 'Energieverbrauch im Zeitverlauf' : 'GPU-Auslastung im Zeitverlauf'}
            onpointerleave={() => (hoverPerf = null)}
          >
            <line class="axis" x1="0" y1={PLOT_H + 4} x2={SVG_W} y2={PLOT_H + 4} />
            {#each buckets as b, i (b.bucket_ms)}
              {@const g = barGeometry(i, buckets.length)}
              {@const val = perfValue(b)}
              {@const h = val > 0 ? Math.max(3, (val / perfMax) * PLOT_H) : 0}
              {@const dim = hoverPerf !== null && hoverPerf !== i}
              {#if h > 0}
                <rect
                  class={perfMode === 'tps' ? 'bar-blue' : perfMode === 'energy' ? 'bar-amber' : 'bar-green'}
                  class:dim
                  x={g.x}
                  y={PLOT_H + 4 - h}
                  width={g.width}
                  height={h}
                  rx="2"
                />
              {:else}
                <rect class="bar-empty" x={g.x} y={PLOT_H + 2} width={g.width} height="2" rx="1" />
              {/if}
              <!-- svelte-ignore a11y_no_static_element_interactions -->
              <rect
                class="hit-area"
                x={g.slotX}
                y="0"
                width={g.slot}
                height={PLOT_H + 4}
                onpointerenter={() => (hoverPerf = i)}
              />
            {/each}
            {#each tickIndices(buckets.length) as idx (idx)}
              {@const g = barGeometry(idx, buckets.length)}
              <text
                class="tick"
                x={idx === 0 ? 2 : idx === buckets.length - 1 ? SVG_W - 2 : g.x + g.width / 2}
                y={SVG_H - 2}
                text-anchor={idx === 0 ? 'start' : idx === buckets.length - 1 ? 'end' : 'middle'}
              >
                {formatBucketTime(buckets[idx].bucket_ms, chartRange)}
              </text>
            {/each}
          </svg>
        {:else}
          <p class="muted empty-chart">Noch keine Messwerte in diesem Zeitraum.</p>
        {/if}
      </article>
    </section>

    <section class="card reliability" aria-label="Zuverlässigkeit und Wächter" data-testid="analytics-reliability">
      <h2>Zuverlässigkeit &amp; Betrieb</h2>
      <dl class="rel-grid">
        <div>
          <dt>Modellwechsel</dt>
          <dd>{formatInt(ov.switches)} <span class="muted small">{ov.switch_avg_ms !== null ? `Ø ${formatMs(ov.switch_avg_ms)}` : ''}</span></dd>
        </div>
        <div>
          <dt>Stillstände / Neustarts</dt>
          <dd>{formatInt(ov.stalls)} / {formatInt(ov.stall_restarts)}</dd>
        </div>
        <div>
          <dt>Leitplanken-Eingriffe</dt>
          <dd>{formatInt(ov.guard_triggers)}</dd>
        </div>
        <div>
          <dt>Ø GPU-Auslastung / VRAM</dt>
          <dd>
            {formatPct(hw?.gpu_util_avg)} · {hw?.vram_avg_bytes !== null && hw?.vram_avg_bytes !== undefined ? formatBytes(hw.vram_avg_bytes) : '–'}
          </dd>
        </div>
      </dl>
    </section>

    <section class="card" aria-label="Aufschlüsselung nach Template" data-testid="analytics-models">
      <div class="section-head">
        <h2>Nach Template / Modell</h2>
        {#if model}
          <button class="ghost" onclick={() => (model = '')}>Filter „{model}“ aufheben</button>
        {/if}
      </div>
      {#if models.length > 0}
        <div class="table-wrap">
          <table>
            <thead>
              <tr>
                <th>Template / Modell</th>
                <th>Engine</th>
                <th class="num">Anfragen</th>
                <th class="num">Fehler</th>
                <th class="num">Tokens (Rein / Raus / Cache)</th>
                <th class="num">TTFT (p50)</th>
                <th class="num">Tempo (p50)</th>
                <th class="num">Laufzeit</th>
                <th class="num">Energie</th>
              </tr>
            </thead>
            <tbody>
              {#each models as m (m.preset_name)}
                <tr class:active-row={model === m.preset_name} onclick={() => toggleModel(m.preset_name)}>
                  <td><strong>{m.preset_name}</strong></td>
                  <td class="muted">{m.engine_kind || '–'}</td>
                  <td class="num">{formatInt(m.requests)}</td>
                  <td class="num" class:warn-num={m.errors > 0}>{formatInt(m.errors)}</td>
                  <td class="num mono">
                    {formatCompact(m.prompt_tokens)} / {formatCompact(m.completion_tokens)} / {formatCompact(m.cached_tokens)}
                  </td>
                  <td class="num">{formatMs(m.ttft_p50_ms)}</td>
                  <td class="num">{formatTps(m.tps_p50)}</td>
                  <td class="num">{formatRuntime(m.runtime_s)}</td>
                  <td class="num">{formatEnergy(m.energy_wh)}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      {:else}
        <p class="muted">Noch keine Einträge im gewählten Zeitraum. Sobald Anfragen über den Modell-Endpunkt laufen, erscheinen sie hier.</p>
      {/if}
    </section>

    <section class="card" aria-label="Letzte Anfragen" data-testid="analytics-recent">
      <div class="section-head">
        <div>
          <h2>Letzte Anfragen</h2>
          <p class="muted small">Nur Kennzahlen und Struktur-Metadaten – keine Gesprächsinhalte, Antworten oder Zugangsdaten.</p>
        </div>
        <div class="actions">
          <button onclick={() => (showRecent = !showRecent)} aria-expanded={showRecent}>
            {showRecent ? 'Ausblenden' : `Anzeigen (${recent.length})`}
          </button>
          <div class="columns-menu" bind:this={columnsWrap}>
            <button
              bind:this={columnsButton}
              aria-haspopup="true"
              aria-expanded={columnsOpen}
              aria-label="Spalten anzeigen"
              onclick={() => (columnsOpen = !columnsOpen)}
            >
              Spalten
            </button>
            {#if columnsOpen}
              <div class="columns-panel" role="group" aria-label="Spalten anzeigen">
                {#each RECENT_COLUMNS as col (col.id)}
                  <label class="column-option">
                    <input
                      type="checkbox"
                      checked={visibleColumns[col.id]}
                      disabled={visibleColumns[col.id] && visibleColumnCount <= 1}
                      onchange={() => toggleColumn(col.id)}
                    />
                    {col.label}
                  </label>
                {/each}
              </div>
            {/if}
          </div>
        </div>
      </div>
      {#if showRecent}
        {#if recent.length > 0}
          <div class="table-wrap">
            <table>
              <thead>
                <tr>
                  {#each RECENT_COLUMNS as col (col.id)}
                    {#if visibleColumns[col.id]}<th class:num={'num' in col && col.num}>{col.label}</th>{/if}
                  {/each}
                </tr>
              </thead>
              <tbody>
                {#each recent as r, i (`${r.at_ms}-${i}`)}
                  <tr>
                    {#if visibleColumns.time}<td class="mono small">{formatClock(r.at_ms)}</td>{/if}
                    {#if visibleColumns.model}<td>{r.preset_name || r.model_alias || '–'}</td>{/if}
                    {#if visibleColumns.client}<td>{clientLabel(r.client)}</td>{/if}
                    {#if visibleColumns.path}<td class="mono small muted">{r.path}</td>{/if}
                    {#if visibleColumns.kind}<td>{requestKindLabel(r.request_kind, r.tool_count)}</td>{/if}
                    {#if visibleColumns.mode}<td><span class="badge">{r.stream ? 'Stream' : 'JSON'}</span></td>{/if}
                    {#if visibleColumns.outcome}
                      <td>
                        <span class="outcome" class:ok={r.outcome === 'ok'} class:bad={r.outcome !== 'ok'}>
                          {outcomeLabel(r.outcome)} ({r.status})
                        </span>
                      </td>
                    {/if}
                    {#if visibleColumns.effort}<td class="mono small">{r.reasoning_effort ?? '–'}</td>{/if}
                    {#if visibleColumns.acceptance}<td class="num">{r.draft_acceptance_rate !== null && r.draft_acceptance_rate !== undefined ? formatPct(r.draft_acceptance_rate * 100) : '–'}</td>{/if}
                    {#if visibleColumns.ttft}<td class="num">{formatMs(r.ttft_ms)}</td>{/if}
                    {#if visibleColumns.duration}<td class="num">{formatMs(r.duration_ms)}</td>{/if}
                    {#if visibleColumns.tps}<td class="num">{formatTps(r.tokens_per_s)}</td>{/if}
                    {#if visibleColumns.tokens}
                      <td class="num mono small">
                        {r.prompt_tokens !== null || r.completion_tokens !== null
                          ? `${formatInt(r.prompt_tokens)} / ${formatInt(r.completion_tokens)}`
                          : '–'}
                      </td>
                    {/if}
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        {:else}
          <p class="muted">Keine Anfragen gespeichert.</p>
        {/if}
      {/if}
    </section>
  {/if}
</div>

{#if confirmReset}
  <Confirm
    title="Statistik zurücksetzen?"
    text="Alle lokal gespeicherten Nutzungs-, Latenz-, Zuverlässigkeits- und Energie-Daten werden unwiderruflich gelöscht."
    confirm="Alles löschen"
    danger={true}
    onconfirm={() => void doReset()}
    oncancel={() => (confirmReset = false)}
  />
{/if}

<style>
  .analytics {
    display: grid;
    gap: var(--gap);
    align-content: start;
  }
  .toolbar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 12px;
    padding: 14px 18px;
  }
  .grow {
    flex: 1;
  }
  .model-pick select {
    min-height: 40px;
    padding: 0 12px;
    border-radius: var(--radius-control);
    border: 1px solid var(--field-border);
    background: var(--field-bg);
    color: var(--text);
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .kpis {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: var(--gap);
  }
  .kpi {
    display: grid;
    gap: 10px;
    align-content: start;
  }
  .kpi .label {
    color: var(--muted);
    font-weight: 700;
    font-size: 13px;
  }
  .kpi .big {
    font-size: 30px;
    font-weight: 800;
    line-height: 1.1;
    letter-spacing: -0.02em;
    font-variant-numeric: tabular-nums;
  }
  .meta {
    display: grid;
    gap: 6px;
    margin: 4px 0 0;
    padding-top: 10px;
    border-top: 1px solid var(--line);
    font-size: 13px;
  }
  .meta > div {
    display: flex;
    justify-content: space-between;
    gap: 8px;
  }
  .meta dt {
    color: var(--muted);
  }
  .meta dd {
    margin: 0;
    font-weight: 700;
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  .charts {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--gap);
  }
  .chart-card {
    display: grid;
    gap: 12px;
    align-content: start;
  }
  .chart-head {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    justify-content: space-between;
    gap: 8px 12px;
  }
  .readout {
    margin-top: 4px;
    font-size: 13px;
    min-height: 20px;
  }
  .swatch {
    display: inline-block;
    width: 10px;
    height: 10px;
    margin: 0 5px 0 10px;
    border-radius: 3px;
    vertical-align: -1px;
  }
  .swatch:first-child {
    margin-left: 0;
  }
  .swatch.blue {
    background: var(--blue);
  }
  .swatch.green {
    background: var(--green);
  }
  .plot {
    width: 100%;
    height: 160px;
    display: block;
    overflow: visible;
  }
  .axis {
    stroke: var(--line);
    stroke-width: 1;
  }
  .bar-blue {
    fill: var(--blue);
    transition: opacity var(--dur) ease;
  }
  .bar-green {
    fill: var(--green);
    transition: opacity var(--dur) ease;
  }
  .bar-amber {
    fill: var(--amber);
    transition: opacity var(--dur) ease;
  }
  .bar-red {
    fill: var(--red);
    transition: opacity var(--dur) ease;
  }
  .bar-empty {
    fill: var(--meter-track);
  }
  .dim {
    opacity: 0.35;
  }
  .hit-area {
    fill: transparent;
    cursor: pointer;
  }
  .tick {
    fill: var(--muted);
    font-size: 11px;
    font-family: var(--font-mono);
  }
  .empty-chart {
    padding: 36px 0;
    text-align: center;
  }
  .reliability {
    display: grid;
    gap: 12px;
  }
  .rel-grid {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 16px;
    margin: 0;
  }
  .rel-grid dt {
    color: var(--muted);
    font-size: 13px;
  }
  .rel-grid dd {
    margin: 4px 0 0;
    font-size: 18px;
    font-weight: 800;
    font-variant-numeric: tabular-nums;
  }
  .section-head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px 16px;
    margin-bottom: 12px;
  }
  .columns-menu {
    position: relative;
  }
  .columns-panel {
    position: absolute;
    right: 0;
    top: calc(100% + 6px);
    z-index: 20;
    display: grid;
    gap: 4px;
    min-width: 210px;
    padding: 10px 12px;
    border: 1px solid var(--line);
    border-radius: var(--radius-float);
    background: var(--surface);
  }
  .column-option {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 4px 2px;
    font-size: 13.5px;
    cursor: pointer;
  }
  .column-option:has(input:disabled) {
    color: var(--muted);
    cursor: default;
  }
  .table-wrap {
    overflow-x: auto;
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 13.5px;
  }
  th,
  td {
    padding: 10px 12px;
    text-align: left;
    border-bottom: 1px solid var(--line);
    white-space: nowrap;
  }
  th {
    color: var(--muted);
    font-weight: 700;
    font-size: 12px;
  }
  th.num,
  td.num {
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  tbody tr:hover {
    background: var(--surface-2);
  }
  tr.active-row {
    background: var(--selected-bg);
    color: var(--selected-text);
  }
  .badge {
    display: inline-block;
    padding: 2px 8px;
    border-radius: 999px;
    background: var(--blue-tint);
    color: var(--blue-text);
    font-size: 11.5px;
    font-weight: 700;
  }
  .outcome.ok {
    color: var(--green-text);
    font-weight: 700;
  }
  .outcome.bad,
  .warn-num {
    color: var(--red-text);
    font-weight: 700;
  }
  .small {
    font-size: 12.5px;
  }
  .empty {
    padding: 32px;
    text-align: center;
  }
  @media (max-width: 1239.98px) {
    .kpis,
    .rel-grid {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
    .charts {
      grid-template-columns: minmax(0, 1fr);
    }
  }
  @media (max-width: 679.98px) {
    .kpis,
    .rel-grid {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
