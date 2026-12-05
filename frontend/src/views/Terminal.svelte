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
  }
  let { model, version, title = 'Terminal', dropped }: Props = $props();
  let source = $derived(model ?? store.terminal);
  let tick = $derived(version ?? store.terminalVersion);
  let droppedLines = $derived(dropped ?? (model ? 0 : store.dropped));

  const ROW = 18;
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

<div class="terminal card">
  <div class="row bar">
    <strong>{title}</strong>
    {#if droppedLines > 0}
      <span class="muted">{droppedLines} ältere Zeilen verworfen</span>
    {/if}
    <span class="grow"></span>
    <input placeholder="Im Verlauf suchen" bind:value={query} />
    {#if query}<span class="muted">{hits.size} Treffer</span>{/if}
    <button onclick={copyAll}>Kopieren</button>
    <button onclick={toEnd} disabled={follow}>Ans Ende</button>
  </div>
  <div class="viewport mono" bind:this={viewport} bind:clientHeight={height} onscroll={onScroll}>
    <div style="height: {lines.length * ROW}px; position: relative">
      {#each lines.slice(first, last) as line, i (first + i)}
        <div class="line" class:hit={hits.has(first + i)} style="top: {(first + i) * ROW}px">
          {#each line as span}<span class="fg-{span.fg ?? 'default'}" class:bold={span.bold}>{span.text}</span>{/each}
        </div>
      {/each}
    </div>
  </div>
</div>

<style>
  .terminal {
    display: flex;
    flex-direction: column;
    min-height: 0;
    padding: 0;
    overflow: hidden;
  }
  .bar {
    padding: 8px 12px;
    border-bottom: 1px solid var(--line);
  }
  .viewport {
    flex: 1;
    overflow: auto;
    background: #0b0e11;
    padding: 6px 10px;
    min-height: 200px;
  }
  .line {
    position: absolute;
    left: 0;
    right: 0;
    height: 18px;
    white-space: pre;
  }
  .hit {
    background: rgba(242, 163, 58, 0.18);
  }
  .bold {
    font-weight: 700;
  }
  .fg-red,
  .fg-bright-red {
    color: #f2727f;
  }
  .fg-green,
  .fg-bright-green {
    color: #5fd38d;
  }
  .fg-yellow,
  .fg-bright-yellow {
    color: #ffd79a;
  }
  .fg-blue,
  .fg-bright-blue {
    color: #7cc4f4;
  }
  .fg-magenta,
  .fg-bright-magenta {
    color: #d69cf2;
  }
  .fg-cyan,
  .fg-bright-cyan {
    color: #6fd6d6;
  }
  .fg-black,
  .fg-bright-black {
    color: #7a8591;
  }
</style>
