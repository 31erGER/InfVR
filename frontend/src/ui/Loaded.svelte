<script lang="ts">
  // Große Karte „Geladen“ auf Start (Spec v1.13 §4, E-043): was im Steckplatz steckt, was es
  // gerade leistet und was man damit tun kann. Den Verlauf trägt sie nur, wenn ein Modell
  // bereit ist (UI-013/AK2); leer sagt sie, was als Nächstes zu tun ist.
  import { durationText, modelName } from '../lib/gateway';
  import { stateLabel, store } from '../lib/store.svelte';
  import { transport } from '../lib/transport';
  import { now } from './clock.svelte';
  import CopyButton from './CopyButton.svelte';
  import { lineMax, linePath, number, since, slotState } from './format';
  import Icon from './Icon.svelte';
  import Menu, { type MenuItem } from './Menu.svelte';
  import { metrics } from './metrics.svelte';
  import { starter } from './start.svelte';
  import { ui } from './state.svelte';

  let s = $derived(store.state);
  let slot = $derived(slotState(s));
  let preset = $derived(store.findPreset(store.run?.preset_id));
  let isStandard = $derived(!!preset && store.standards.some((st) => st.preset.id === preset!.id));
  let title = $derived(preset?.name ?? store.run?.label ?? 'Server');
  let engine = $derived(store.engines.find((e) => e.id === preset?.engine_id)?.name ?? null);
  let name = $derived(preset ? modelName(preset) : '');
  let uptime = $derived('started_at_ms' in s ? since(s.started_at_ms, now()) : null);
  // Dauer des letzten geglückten Wechsels zu diesem Template, sofern ihn der Endpunkt auslöste
  let loadTime = $derived([...(store.gateway?.history ?? [])].reverse().find((h) => h.to === preset?.name && h.result.kind === 'ok')?.duration_ms ?? null);

  let rate = $derived(metrics.throughput?.tokens_per_s ?? null);
  let hasRate = $derived(metrics.throughput?.available !== false);
  let hover = $state<number | null>(null);
  let plot: HTMLDivElement | undefined = $state();
  const W = 600;
  const H = 90;
  // Die Linie zeigt die Zeit seit dem Öffnen, höchstens zwei Minuten, über die ganze Breite.
  let slots = $derived(Math.max(10, metrics.rates.length));
  let path = $derived(linePath(metrics.rates, slots, W, H));
  let end = $derived(((metrics.rates.length - 1) / (slots - 1)) * W);
  let at = $derived.by(() => {
    if (hover === null || metrics.rates.length < 2) return null;
    const i = Math.round(hover * (slots - 1));
    if (i < 0 || i >= metrics.rates.length) return null;
    return { i, rate: metrics.rates[i], ago: (metrics.rates.length - 1 - i) * 2 };
  });

  let last = $derived(slot === 'empty' ? store.findPreset(store.target?.target?.id ?? store.run?.preset_id) : null);
  let any = $derived(store.allPresets().length + store.standards.length > 0);

  function restart() {
    void store.attempt(() => transport.invoke('server.restart'));
  }
  function show(panel: 'test' | 'params' | 'events') {
    ui.server = panel;
    ui.go('server');
  }
  let more = $derived.by((): MenuItem[] => [
    { label: 'Ausgabe ansehen', icon: 'server', onselect: () => ui.go('server') },
    { label: 'Neu starten', icon: 'restart', onselect: restart },
    ...(preset ? [{ label: 'Template bearbeiten', icon: 'edit' as const, onselect: () => store.openTemplate(preset!.id) }] : []),
  ]);
</script>

<section class="card hero {slot}" aria-label="Geladenes Modell" data-testid="loaded">
  {#if slot === 'ready'}
    <div class="row top">
      <div class="who">
        <h2>{title}</h2>
        {#if engine}<p>{engine}</p>{/if}
      </div>
      <div class="acts">
        <button class="solid" onclick={() => show('test')}><Icon name="send" size={18} />Testen</button>
        <button class="veil" onclick={() => store.stopServer()}><Icon name="stop" size={18} />Stopp</button>
        <Menu label="Weitere Aktionen" items={more} class="icon veil" />
      </div>
    </div>
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="figure"
      onpointermove={(e) => {
        const r = (plot ?? e.currentTarget).getBoundingClientRect();
        hover = (e.clientX - r.left) / r.width;
      }}
      onpointerleave={() => (hover = null)}
    >
      {#if hasRate}
        <p class="big" data-testid="throughput">
          {#if rate === null && !at}<span class="wait">wird gemessen …</span>{:else}{number(at?.rate ?? rate ?? 0)} <span class="unit">Token je Sekunde{at ? `, vor ${at.ago} s` : ''}</span>{/if}
        </p>
        {#if path}
          {@const i = at?.i ?? metrics.rates.length - 1}
          <div class="plot" bind:this={plot} aria-hidden="true">
            <svg viewBox="0 0 {W} {H}" preserveAspectRatio="none">
              <path d="{path} L{end} {H} L0 {H} Z" class="area" />
              <path d={path} class="line" vector-effect="non-scaling-stroke" />
            </svg>
            <span class="point" style="left:{(i / (slots - 1)) * 100}%;bottom:{(metrics.rates[i] / lineMax(metrics.rates)) * H}px"></span>
          </div>
        {/if}
      {:else}
        <p class="big" data-testid="throughput">{uptime} <span class="unit">geladen</span></p>
        <p class="note">Durchsatz nicht verfügbar{metrics.throughput?.note ? `: ${metrics.throughput.note}` : ''}</p>
      {/if}
    </div>
    <dl>
      <div class="first"><dt>Modellname</dt><dd class="row"><span class="mono name">{name || '–'}</span>{#if name}<CopyButton text={name} label="Modellname {name} kopieren" />{/if}</dd></div>
      <div><dt>Geladen seit</dt><dd>{uptime}</dd></div>
      <div><dt>Ladezeit</dt><dd>{durationText(loadTime)}</dd></div>
    </dl>
  {:else if slot === 'loading' || slot === 'stopping'}
    {@const stage = s.state === 'starting' ? s.stage : stateLabel(s)}
    <div class="row top">
      <div class="who">
        <h2>{title}</h2>
        {#if engine}<p class="muted">{engine}</p>{/if}
      </div>
      <button onclick={() => ui.go('server')}>Ausgabe ansehen</button>
      {#if slot === 'loading'}<button class="ghost" onclick={() => store.stopServer()}>Abbrechen</button>{/if}
    </div>
    <div class="middle">
      <p class="big small" role="status">{slot === 'loading' ? 'Modell wird geladen' : 'Modell wird entladen'}</p>
      <p class="muted">{stage}{uptime ? `, seit ${uptime}` : ''}</p>
      <div class="progress" role="progressbar" aria-label="Fortschritt" aria-valuenow={s.state === 'downloading' && s.progress_pct != null ? Math.round(s.progress_pct) : undefined}>
        {#if s.state === 'downloading' && s.progress_pct != null}<span style="width:{s.progress_pct}%"></span>{:else}<span class="run"></span>{/if}
      </div>
    </div>
  {:else if s.state === 'crashed'}
    <div class="row top">
      <div class="who">
        <h2>{title}</h2>
        <p>Abgestürzt{s.exit_code != null ? ` mit Exit-Code ${s.exit_code}` : ''}{s.signal != null ? ` durch Signal ${s.signal}` : ''}</p>
      </div>
      {#if preset}<button onclick={() => store.openTemplate(preset!.id)}><Icon name="edit" size={18} />{isStandard ? 'Template anpassen' : 'Template bearbeiten'}</button>{/if}
      <button class="primary" onclick={restart} disabled={!store.run}><Icon name="restart" size={18} />Erneut starten</button>
      <button class="ghost" onclick={() => store.attempt(() => transport.invoke('acknowledge'))}>Zur Kenntnis genommen</button>
    </div>
    <div class="middle">
      <p class="mono cause">{s.last_error}</p>
      <p><button class="link" onclick={() => ui.go('server')}>Ausgabe ansehen</button></p>
    </div>
  {:else}
    <div class="middle">
      <p class="big small">Kein Modell geladen</p>
      {#if !any}
        <p class="muted">Richte ein Modell ein: Engine, Modell und ein Name, unter dem Clients es anfragen.</p>
        <p><button class="primary" onclick={() => store.openSetup()}>Modell einrichten</button></p>
      {:else}
        <p class="muted">{store.gateway?.address ? 'Die nächste Anfrage mit einem der Modellnamen unten lädt das passende Template.' : 'Starte ein Template aus der Liste, oder schalte die Adresse ein, damit Anfragen es laden.'}</p>
        {#if last}<p><button class="primary" onclick={() => starter.start(last!)}><Icon name="play" size={18} />„{last.name}“ starten</button></p>{/if}
      {/if}
    </div>
  {/if}
</section>

<style>
  .hero {
    display: flex;
    flex-direction: column;
    gap: 14px;
    min-height: 316px;
  }
  .hero.ready {
    background: var(--live-bg);
    color: var(--live-text);
  }
  .hero.ready :global(:focus-visible) {
    outline-color: var(--live-text);
  }
  .hero.empty {
    max-width: none;
    padding: var(--pad-tile);
    background: none;
    border: 2px dashed color-mix(in srgb, var(--muted) 45%, transparent);
  }
  .hero.crashed {
    background: var(--error-tint);
  }
  .top {
    flex-wrap: wrap;
    align-items: flex-start;
  }
  .who {
    flex: 1 1 200px;
    min-width: 0;
  }
  .acts {
    display: flex;
    gap: 8px;
  }
  h2 {
    font-size: 21px;
    overflow-wrap: anywhere;
  }
  .who p {
    font-weight: 600;
  }
  .hero .solid,
  .hero .solid:hover {
    background: var(--live-text);
    color: var(--rail-on-text);
  }
  .hero .veil,
  .hero :global(button.veil) {
    background: var(--live-veil);
    color: var(--live-text);
  }
  .hero .veil:hover,
  .hero :global(button.veil:hover) {
    background: color-mix(in srgb, var(--live-veil), var(--live-text) 12%);
  }
  .figure {
    position: relative;
    flex: 1;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    min-height: 150px;
    margin: 0 calc(var(--pad-tile) * -1);
    padding: 0 var(--pad-tile);
  }
  .big {
    font-size: 54px;
    font-weight: 800;
    line-height: 1.1;
    letter-spacing: -0.03em;
  }
  .big.small {
    font-size: 30px;
    letter-spacing: -0.02em;
  }
  .hero .unit {
    color: inherit;
    font-size: 15px;
    font-weight: 700;
    letter-spacing: 0;
  }
  .wait {
    font-size: 22px;
    letter-spacing: 0;
  }
  .note {
    font-weight: 600;
  }
  /* vom linken Kartenrand bis zur Textkante rechts, damit der Endpunkt in der Karte bleibt */
  .plot {
    position: absolute;
    left: 0;
    right: var(--pad-tile);
    bottom: 0;
    height: 90px;
  }
  svg {
    display: block;
    width: 100%;
    height: 100%;
    overflow: visible;
  }
  .line {
    fill: none;
    stroke: var(--live-text);
    stroke-width: 2;
    stroke-linejoin: round;
  }
  .area {
    fill: var(--live-veil);
  }
  .point {
    position: absolute;
    width: 12px;
    height: 12px;
    margin: 0 0 -6px -6px;
    border-radius: 50%;
    background: var(--live-text);
    pointer-events: none;
  }
  dl {
    display: grid;
    grid-template-columns: minmax(0, 1.6fr) minmax(0, 1fr) minmax(0, 1fr);
    margin: 0;
  }
  dl > div {
    padding-left: 18px;
    border-left: 2px dotted var(--live-line);
  }
  dl > .first {
    padding-left: 0;
    border: 0;
  }
  dt {
    font-size: 13px;
    font-weight: 600;
  }
  dd {
    min-height: 32px;
    margin: 0;
    display: flex;
    align-items: center;
    font-size: 18px;
    font-weight: 800;
  }
  dd .name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 16px;
    font-weight: 700;
  }
  dd :global(button.icon.ghost) {
    --control-h: 32px;
    color: var(--live-text);
  }
  .middle {
    flex: 1;
    display: grid;
    align-content: center;
    gap: 12px;
    max-width: 62ch;
  }
  .cause {
    max-height: 120px;
    overflow: auto;
    overflow-wrap: anywhere;
  }
  .progress {
    height: 8px;
    border-radius: 999px;
    background: var(--meter-track);
    overflow: hidden;
  }
  .progress span {
    display: block;
    height: 100%;
    border-radius: 999px;
    background: var(--amber);
  }
  .progress .run {
    width: 34%;
    animation: slide 1.6s ease-in-out infinite alternate;
  }
  @keyframes slide {
    from {
      transform: translateX(-20%);
    }
    to {
      transform: translateX(215%);
    }
  }
  @media (max-width: 639.98px) {
    .big {
      font-size: 42px;
    }
    dl {
      grid-template-columns: 1fr 1fr;
      gap: 12px 0;
    }
    dl > .first {
      grid-column: 1 / -1;
    }
    dl > .first + div {
      padding-left: 0;
      border: 0;
    }
  }
</style>
