<script lang="ts">
  // Terminalausgabe (TERM-001 bis TERM-003): Farben und Wagenrücklauf wie im Terminal,
  // nur der sichtbare Ausschnitt wird gezeichnet, Zurückscrollen hält die Position.
  import { store } from '../lib/store.svelte';
  import { followsEnd, visibleRange, type Line, type TerminalModel } from '../lib/terminal';

  interface Props {
    /** Ausgabe; ohne Angabe die des Servers */
    model?: TerminalModel;
    version?: number;
    title?: string;
    dropped?: number;
    /** ohne eigene Kachel, z. B. in der Kachel eines Bezugs */
    plain?: boolean;
  }
  let { model, version, title = 'Terminal', dropped, plain = false }: Props = $props();
  let source = $derived(model ?? store.terminal);
  let tick = $derived(version ?? store.terminalVersion);
  let droppedLines = $derived(dropped ?? (model ? 0 : store.dropped));

  // Zeilenhöhe 1,75 bei 12,5 px (Spec v1.7 §3.5)
  const ROW = 22;
  let viewport: HTMLDivElement | undefined = $state();
  let scrollTop = $state(0);
  let height = $state(400);
  let follow = $state(true);
  let query = $state('');

  let lines = $derived.by((): Line[] => {
    void tick;
    return source.lines();
  });
  let hits = $derived.by(() => {
    void tick;
    return new Set(source.search(query));
  });
  let range = $derived(visibleRange(scrollTop, height, ROW, lines.length, 5));
  let first = $derived(range[0]);
  let last = $derived(range[1]);

  $effect(() => {
    void lines.length;
    if (follow && viewport) viewport.scrollTop = viewport.scrollHeight;
  });

  function onScroll() {
    if (!viewport) return;
    scrollTop = viewport.scrollTop;
    follow = followsEnd(viewport.scrollTop, viewport.clientHeight, viewport.scrollHeight, ROW);
  }

  function toEnd() {
    follow = true;
    if (viewport) viewport.scrollTop = viewport.scrollHeight;
  }

  function copyAll() {
    void navigator.clipboard.writeText(lines.map((l) => l.map((s) => s.text).join('')).join('\n'));
  }
</script>

<section class="terminal" class:card={!plain} aria-label={title}>
  <div class="row bar">
    <h2>{title}</h2>
    {#if droppedLines > 0}
      <span class="muted small">{droppedLines} ältere Zeilen verworfen</span>
    {/if}
    <span class="grow"></span>
    <input class="search" type="search" placeholder="Im Verlauf suchen" aria-label="Im Verlauf suchen" bind:value={query} />
    {#if query}<span class="muted small">{hits.size} Treffer</span>{/if}
    <button onclick={copyAll}>Kopieren</button>
    <button onclick={toEnd} disabled={follow}>Ans Ende</button>
  </div>
  <div class="viewport well" bind:this={viewport} bind:clientHeight={height} onscroll={onScroll}>
    <div style="height: {lines.length * ROW}px; position: relative">
      {#each lines.slice(first, last) as line, i (first + i)}
        <div class="line" class:hit={hits.has(first + i)} style="top: {(first + i) * ROW}px">
          {#each line as span}<span class="fg-{span.fg ?? 'default'}" class:bold={span.bold}>{span.text}</span>{/each}
        </div>
      {/each}
    </div>
  </div>
</section>

<style>
  .terminal {
    display: flex;
    flex-direction: column;
    gap: 14px;
    min-height: 0;
  }
  .bar {
    flex-wrap: wrap;
    gap: 10px 12px;
  }
  .search {
    flex: 0 1 240px;
  }
  .small {
    font-size: 13px;
  }
  .viewport {
    flex: 1 1 240px;
    overflow: auto;
    padding: 12px 16px;
    min-height: 200px;
  }
  .line {
    position: absolute;
    left: 0;
    right: 0;
    height: 22px;
    line-height: 22px;
    white-space: pre;
  }
  .hit {
    background: var(--term-hit);
  }
  .bold {
    font-weight: 700;
  }
  .fg-red,
  .fg-bright-red {
    color: var(--term-red);
  }
  .fg-green,
  .fg-bright-green {
    color: var(--term-ok);
  }
  .fg-yellow,
  .fg-bright-yellow {
    color: var(--term-warn);
  }
  .fg-blue,
  .fg-bright-blue {
    color: var(--term-blue);
  }
  .fg-magenta,
  .fg-bright-magenta {
    color: var(--term-magenta);
  }
  .fg-cyan,
  .fg-bright-cyan {
    color: var(--term-cyan);
  }
  .fg-black,
  .fg-bright-black {
    color: var(--term-dim);
  }
</style>
