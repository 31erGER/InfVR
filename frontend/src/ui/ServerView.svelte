<script lang="ts">
  // Server (Spec v1.13 §4): Ausgabe in voller Höhe, daneben Testen, Parameter und Ereignisse.
  // Zum Beobachten und zur Fehlersuche gehört das zusammen (E-043).
  import { formatBytes } from '../lib/format';
  import { isRunning, stateLabel, store } from '../lib/store.svelte';
  import { transport } from '../lib/transport';
  import type { LoadedFileKind, ServerInspection } from '../lib/types';
  import ControlEvents from '../views/ControlEvents.svelte';
  import Terminal from '../views/Terminal.svelte';
  import { now } from './clock.svelte';
  import CopyButton from './CopyButton.svelte';
  import { contextText, number, since, slotState } from './format';
  import Icon from './Icon.svelte';
  import LiveMark from './LiveMark.svelte';
  import { metrics } from './metrics.svelte';
  import { ui, type ServerPanel } from './state.svelte';
  import TestPanel from './TestPanel.svelte';

  const PANELS: Array<[ServerPanel, string]> = [
    ['test', 'Testen'],
    ['params', 'Parameter'],
    ['files', 'Dateien'],
    ['events', 'Ereignisse'],
  ];
  const FILE_KIND_LABEL: Record<LoadedFileKind, string> = {
    model: 'Modell',
    template: 'Vorlage',
    config: 'Konfiguration',
    log: 'Protokoll',
    engine: 'Engine',
    data: 'Statistik',
    other: 'Datei',
  };
  let s = $derived(store.state);
  let slot = $derived(slotState(s));
  let preset = $derived(store.findPreset(store.run?.preset_id));
  let isStandard = $derived(!!preset && store.standards.some((st) => st.preset.id === preset!.id));
  let title = $derived(slot === 'empty' && !store.run ? 'Kein Modell geladen' : (preset?.name ?? store.run?.label ?? 'Server'));
  let rate = $derived(metrics.throughput?.available ? metrics.throughput.tokens_per_s : null);
  let inspection = $state<ServerInspection | null>(null);
  let inspecting = $state(false);
  $effect(() => metrics.use());

  async function refreshInspection() {
    if (!store.connected) return;
    inspecting = true;
    try {
      const res = await transport.invoke<ServerInspection>('server.inspect');
      if (res) inspection = res;
    } catch {
      // ältere Dienste oder minimale Test-Attrappen kennen server.inspect evtl. nicht
    } finally {
      inspecting = false;
    }
  }

  $effect(() => {
    void store.state.state;
    if (!store.connected) return;
    void refreshInspection();
    const timer = setInterval(() => void refreshInspection(), 5_000);
    return () => clearInterval(timer);
  });

  function baseName(path: string): string {
    const idx = path.lastIndexOf('/');
    return idx >= 0 ? path.slice(idx + 1) : path;
  }

  // Flags mit ihrem Wert aus der Einteilung des Befehls (FLAG-008/AK2)
  let params = $derived.by(() => {
    const out: Array<{ flag: string; value: string }> = [];
    for (const seg of store.run?.segments ?? []) {
      if (seg.kind === 'flag') out.push({ flag: seg.text, value: '' });
      else if (seg.kind === 'value' && out.length && !out[out.length - 1].value) out[out.length - 1].value = seg.text;
    }
    return out;
  });
</script>

<div class="server">
  <section class="card head" aria-label="Server" data-testid="server-head">
    <LiveMark icon="server" state={slot} size={52} />
    <div class="who">
      <h2>{title}</h2>
      <p class="muted" role="status">
        {#if slot === 'empty'}{store.run ? 'beendet; die Ausgabe des letzten Laufs steht unten' : 'Starte ein Template auf Start oder unter Templates.'}
        {:else if s.state === 'crashed'}<span class="error-text">{stateLabel(s)}{s.exit_code != null ? `, Exit-Code ${s.exit_code}` : ''}{s.signal != null ? `, Signal ${s.signal}` : ''}</span>
        {:else}{stateLabel(s)}{/if}
      </p>
    </div>
    <dl>
      {#if s.state === 'ready'}
        <div><dt>Adresse der Engine</dt><dd><span class="mono">{s.endpoint_url}</span><CopyButton text={s.endpoint_url} label="Adresse der Engine kopieren" /></dd></div>
        <div><dt>Durchsatz</dt><dd title={metrics.throughput?.note ?? metrics.throughput?.metric ?? ''}>{rate == null ? (metrics.throughput?.available === false ? 'nicht verfügbar' : 'wird gemessen …') : `${number(rate)} Token/s`}</dd></div>
        <div><dt>Kontext</dt><dd data-testid="server-context" title={metrics.context?.note ?? (metrics.context?.source ? `gemeldet über ${metrics.context.source}` : '')}>{contextText(metrics.context)}</dd></div>
      {/if}
      {#if 'started_at_ms' in s}<div><dt>Läuft seit</dt><dd>{since(s.started_at_ms, now())}</dd></div>{/if}
      {#if 'pid' in s}
        <div>
          <dt>Prozess</dt>
          <dd class="mono">{inspection?.engine_process?.name ? `${inspection.engine_process.name} (${s.pid})` : s.pid}</dd>
        </div>
      {/if}
      {#if inspection?.engine_process}
        <div>
          <dt>RAM (Engine)</dt>
          <dd>
            <button class="ghost ram-btn" onclick={() => (ui.server = 'files')} title="Speicher-Aufteilung und geladene Dateien anzeigen">
              {formatBytes(inspection.engine_process.rss_bytes)}
            </button>
          </dd>
        </div>
      {:else if inspection?.infvr_process}
        <div>
          <dt>RAM (InfVR)</dt>
          <dd>
            <button class="ghost ram-btn" onclick={() => (ui.server = 'files')} title="Speicher und Dateien anzeigen">
              {formatBytes(inspection.infvr_process.rss_bytes)}
            </button>
          </dd>
        </div>
      {/if}
    </dl>
    <div class="acts">
      {#if s.state === 'crashed' && preset}<button onclick={() => store.openTemplate(preset!.id)}><Icon name="edit" size={18} />{isStandard ? 'Template anpassen' : 'Template bearbeiten'}</button>{/if}
      {#if s.state === 'crashed'}<button class="ghost" onclick={() => store.attempt(() => transport.invoke('acknowledge'))}>Zur Kenntnis genommen</button>{/if}
      {#if store.run}<button onclick={() => store.attempt(() => transport.invoke('server.restart'))} disabled={s.state === 'stopping'}><Icon name="restart" size={18} />{isRunning(s) ? 'Neu starten' : 'Erneut starten'}</button>{/if}
      {#if isRunning(s)}<button class="danger" onclick={() => store.stopServer()} disabled={s.state === 'stopping'}><Icon name="stop" size={18} />Stopp</button>{/if}
    </div>
    {#if s.state === 'crashed'}<p class="mono cause error-text">{s.last_error}</p>{/if}
  </section>

  <div class="terminal"><Terminal title="Ausgabe" /></div>

  <section class="card side" aria-label="Werkzeuge">
    <div class="tabline" role="tablist" aria-label="Werkzeuge">
      {#each PANELS as [id, label]}
        <button role="tab" aria-selected={ui.server === id} onclick={() => (ui.server = id)}>{label}{#if id === 'events' && store.controlEvents.length}<span class="muted">&nbsp;{store.controlEvents.length}</span>{/if}</button>
      {/each}
    </div>
    <div class="panel">
      {#if ui.server === 'test'}<TestPanel />
      {:else if ui.server === 'params'}
        {#if store.run}
          <div class="stack">
            {#if params.length}
              <dl class="flags lined">
                {#each params as p}<div><dt class="mono">{p.flag}</dt><dd class="mono">{p.value || 'an'}</dd></div>{/each}
              </dl>
            {/if}
            {#if store.run.config_file}
              <div class="row"><h3 class="grow">Konfigurationsdatei</h3><CopyButton text={store.run.config_file} label="Konfigurationsdatei kopieren" /></div>
              <pre class="output mono config" data-testid="server-config">{store.run.config_file}</pre>
            {/if}
            <div class="row"><h3 class="grow">Befehl</h3><CopyButton text={store.run.command_line} label="Befehl kopieren" /></div>
            <p class="output mono command">{store.run.command_line}</p>
            {#if preset}<button onclick={() => store.openTemplate(preset!.id)}><Icon name="edit" size={18} />Template bearbeiten</button>{/if}
          </div>
        {:else}<p class="muted">Seit dem Start des Dienstes lief noch kein Server.</p>{/if}
      {:else if ui.server === 'files'}
        <div class="stack" data-testid="server-files">
          <div class="row">
            <h3 class="grow">Arbeitsspeicher (RAM)</h3>
            <button class="ghost small-btn" onclick={() => void refreshInspection()} disabled={inspecting} aria-label="Speicher und Dateien aktualisieren">
              <Icon name="restart" size={15} />Aktualisieren
            </button>
          </div>
          {#if inspection}
            {@const eng = inspection.engine_process}
            {@const inf = inspection.infvr_process}
            <dl class="flags lined">
              {#if eng}
                <div>
                  <dt>Engine (<span class="mono">{eng.name}</span>, PID {eng.pid})</dt>
                  <dd class="mono">{formatBytes(eng.rss_bytes)}</dd>
                </div>
                <div><dt>Puffer / Host-Pools (anonym)</dt><dd class="mono">{formatBytes(eng.anon_bytes)}</dd></div>
                <div><dt>Eingeblendete Dateien</dt><dd class="mono">{formatBytes(eng.file_bytes)}</dd></div>
                <div><dt>Geteilter / GPU-Speicher</dt><dd class="mono">{formatBytes(eng.shmem_bytes)}</dd></div>
                {#if eng.locked_bytes > 0}
                  <div><dt>Gesperrter RAM (mlock)</dt><dd class="mono">{formatBytes(eng.locked_bytes)}</dd></div>
                {/if}
                <div>
                  <dt>Threads{eng.process_count > 1 ? ` (${eng.process_count} Prozesse)` : ''}</dt>
                  <dd class="mono">{eng.threads}</dd>
                </div>
              {/if}
              <div>
                <dt>InfVR-Dienst (<span class="mono">{inf.name}</span>, PID {inf.pid})</dt>
                <dd class="mono">{formatBytes(inf.rss_bytes)}</dd>
              </div>
            </dl>
            {#if inspection.explanation}
              <p class="muted mem-note" data-testid="memory-explanation">{inspection.explanation}</p>
            {/if}
            <h3>Geladene &amp; verwaltete Dateien ({inspection.files.length})</h3>
            {#if inspection.files.length}
              <ul class="file-list">
                {#each inspection.files as f (f.path)}
                  <li>
                    <div class="file-top">
                      <span class="file-tag">{FILE_KIND_LABEL[f.kind]}</span>
                      <strong class="file-name">{baseName(f.path)}</strong>
                      {#if f.size_bytes !== null}<span class="mono muted file-size">{formatBytes(f.size_bytes)}</span>{/if}
                    </div>
                    <p class="muted file-role">{f.source}</p>
                    <p class="mono muted file-path">{f.path}</p>
                  </li>
                {/each}
              </ul>
            {:else}
              <p class="muted">Keine Dateien erkannt.</p>
            {/if}
          {:else}
            <p class="muted">Speicher- und Dateidaten werden geladen …</p>
          {/if}
        </div>
      {:else}<div class="embed"><ControlEvents /></div>{/if}
    </div>
  </section>
</div>

<style>
  .server {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(300px, 380px);
    grid-template-rows: auto minmax(0, 1fr);
    gap: var(--gap);
    height: 100%;
    min-height: 520px;
  }
  .head {
    grid-column: 1 / -1;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 14px 20px;
    padding-block: 18px;
  }
  .who {
    flex: 1 1 220px;
    min-width: 0;
  }
  h2 {
    overflow-wrap: anywhere;
  }
  .head dl {
    display: flex;
    flex-wrap: wrap;
    gap: 8px 28px;
    margin: 0;
  }
  .head dt {
    font-size: 12px;
    color: var(--muted);
  }
  .head dd {
    display: flex;
    align-items: center;
    min-height: 28px;
    margin: 0;
    font-weight: 700;
  }
  .head dd :global(button.icon) {
    --control-h: 28px;
    min-height: 28px;
  }
  .ram-btn {
    min-height: 28px;
    padding: 0 6px;
    margin-left: -6px;
    font-weight: 700;
    color: var(--blue-text);
  }
  .small-btn {
    min-height: 32px;
    padding: 4px 10px;
    font-size: 12.5px;
  }
  .mem-note {
    padding: 10px 12px;
    border-radius: var(--radius-field);
    background: var(--surface-2);
    font-size: 12.5px;
    line-height: 1.45;
  }
  .file-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 10px;
  }
  .file-list li {
    padding: 10px 12px;
    border-radius: var(--radius-field);
    background: var(--surface-2);
    display: grid;
    gap: 3px;
  }
  .file-top {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }
  .file-tag {
    flex: 0 0 auto;
    padding: 1px 7px;
    border-radius: 999px;
    background: var(--blue-tint);
    color: var(--blue-text);
    font-size: 11px;
    font-weight: 700;
  }
  .file-name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 13px;
  }
  .file-size {
    margin-left: auto;
    flex: 0 0 auto;
    font-size: 12px;
  }
  .file-role {
    font-size: 12px;
  }
  .file-path {
    font-size: 11.5px;
    overflow-wrap: anywhere;
  }
  .acts {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .cause {
    flex: 1 1 100%;
    max-height: 96px;
    overflow: auto;
    overflow-wrap: anywhere;
  }
  .terminal {
    display: grid;
    min-width: 0;
    min-height: 0;
  }
  .terminal :global(h2) {
    flex: 0 0 auto;
  }
  @media (max-width: 759.98px) {
    .terminal :global(input) {
      flex: 1 1 100%;
    }
  }
  .side {
    display: grid;
    grid-template-rows: auto minmax(0, 1fr);
    gap: 14px;
    padding-top: 14px;
    min-height: 0;
  }
  .panel {
    overflow: auto;
    margin: 0 -8px;
    padding: 4px 8px;
  }
  .stack {
    display: grid;
    gap: 14px;
    justify-items: start;
  }
  .stack > * {
    width: 100%;
  }
  .flags {
    margin: 0;
  }
  .flags > div {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    gap: 12px;
    padding: 8px 0;
  }
  .flags dt {
    color: var(--muted);
    overflow-wrap: anywhere;
  }
  .flags dd {
    margin: 0;
    font-weight: 700;
    overflow-wrap: anywhere;
  }
  .command {
    overflow-wrap: anywhere;
  }
  .config {
    margin: 0;
    overflow: auto;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  /* geteilter Baustein ohne eigene Karte */
  .embed :global(.card) {
    padding: 0;
    border-radius: 0;
    background: none;
  }
  .embed :global(.list) {
    max-height: none;
  }
  @media (max-width: 1099.98px) {
    .server {
      grid-template-columns: minmax(0, 1fr);
      grid-template-rows: auto minmax(360px, 60vh) auto;
      height: auto;
    }
  }
</style>
