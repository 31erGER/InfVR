<script lang="ts" module>
  // Symbole der neuen Oberfläche: eigene Strichzeichnungen im Raster 24 × 24, liegen im
  // Programm, nicht im Netz (UI-005/AK1).
  const PATHS = {
    start: 'M4 11.2 12 4.5l8 6.7V19a1.5 1.5 0 0 1-1.5 1.5h-13A1.5 1.5 0 0 1 4 19zM9.5 20.5v-6h5v6',
    server: 'M4.5 5h15v14h-15zM8 9.5l2.8 2.5L8 14.5M13 15h3.5',
    templates: 'M4 7h9M17 7h3M4 12h3M11 12h9M4 17h7M15 17h5M15 5v4M9 10v4M13 15v4',
    models: 'M12 3.5 19.5 7.7v8.6L12 20.5l-7.5-4.2V7.7zM4.7 7.8 12 12l7.3-4.2M12 12v8.3',
    engines: 'M7 7h10v10H7zM10 10.5h4v3h-4zM9.5 7V4M14.5 7V4M9.5 20v-3M14.5 20v-3M7 9.5H4M7 14.5H4M20 9.5h-3M20 14.5h-3',
    settings: 'M12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6zM12 3.5v2.5M12 18v2.5M3.5 12H6M18 12h2.5M6 6l1.8 1.8M16.2 16.2 18 18M18 6l-1.8 1.8M7.8 16.2 6 18',
    search: 'M10.8 4.5a6.3 6.3 0 1 0 0 12.6 6.3 6.3 0 0 0 0-12.6zM15.5 15.5 20 20',
    plus: 'M12 5v14M5 12h14',
    bell: 'M6 16.5V11a6 6 0 0 1 12 0v5.5l1.5 1.5h-15zM10 20.5h4',
    copy: 'M9 9h10v10.5H9zM15 9V4.5H5V15h4',
    more: 'M5.5 12h.01M12 12h.01M18.5 12h.01',
    play: 'M8 5.5v13l10.5-6.5z',
    stop: 'M7 7h10v10H7z',
    restart: 'M19 12a7 7 0 1 1-2.2-5.1M19 4v4h-4',
    edit: 'M5 19l.8-3.8L15.5 5.5l3 3L8.8 18.2zM13.5 7.5l3 3',
    check: 'M5 12.5l4.5 4.5L19 7.5',
    close: 'M6 6l12 12M18 6 6 18',
    down: 'M6.5 9.5 12 15l5.5-5.5',
    right: 'M9.5 6.5 15 12l-5.5 5.5',
    sun: 'M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM12 3v2M12 19v2M3 12h2M19 12h2M5.6 5.6 7 7M17 17l1.4 1.4M18.4 5.6 17 7M7 17l-1.4 1.4',
    moon: 'M19.5 14.2A8 8 0 0 1 9.8 4.5a8 8 0 1 0 9.7 9.7z',
    lock: 'M6 11h12v9H6zM8.5 11V8a3.5 3.5 0 0 1 7 0v3',
    target: 'M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16zM12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6z',
    plug: 'M9 3.5v5M15 3.5v5M6.5 8.5h11V12a5.5 5.5 0 0 1-11 0zM12 17.5v3',
    trash: 'M5 7h14M9.5 7V4.5h5V7M7 7l.8 12.5h8.4L17 7M10.5 10.5v5.5M13.5 10.5v5.5',
    download: 'M12 4v11M7.5 11 12 15.5 16.5 11M5 19.5h14',
    folder: 'M4 6.5h5.5l2 2.5H20v10H4z',
    key: 'M8 11.5a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM11 13l8-8M16 8l2.5 2.5',
    clock: 'M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16zM12 8v4.5l3 1.8',
    shield: 'M12 3.5l7 2.5v5.5c0 4.3-2.9 7.4-7 9-4.1-1.6-7-4.7-7-9V6z',
    filter: 'M4 6.5h16M7 12h10M10 17.5h4',
    info: 'M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16zM12 11v5M12 8h.01',
    warning: 'M12 4.5 20.5 19h-17zM12 10v4M12 16.5h.01',
    send: 'M4.5 12 20 4.5 14.5 20l-3-6.5z',
    gauge: 'M4.5 17a8.5 8.5 0 1 1 15 0M12 14l4-5',
    queue: 'M4.5 7h15M4.5 12h15M4.5 17h9',
    palette: 'M12 4a8 8 0 1 0 0 16c1.5 0 2-.9 1.6-2-.5-1.3.2-2.5 1.7-2.5H17a3 3 0 0 0 3-3C20 7.5 16.5 4 12 4zM8.5 11h.01M11 7.8h.01M15 8.5h.01',
    external: 'M13.5 5H19v5.5M19 5l-8 8M16.5 14v5h-11V8H10',
    save: 'M5 5h11l3 3v11H5zM8.5 5v4.5h6V5M8.5 19v-5h7v5',
    compare: 'M4.5 5.5h6v13h-6zM13.5 5.5h6v13h-6zM10.5 9.5h3M10.5 14.5h3',
    swap: 'M7 8h11M14.5 4.5 18 8l-3.5 3.5M17 16H6M9.5 12.5 6 16l3.5 3.5',
    chart: 'M4.5 19.5h15M7.5 16v-5M12 16V7.5M16.5 16v-8',
  } as const;
  export type IconName = keyof typeof PATHS;
</script>

<script lang="ts">
  let { name, size = 20 }: { name: IconName; size?: number } = $props();
  let thick = $derived(name === 'more' ? 3 : 1.8);
</script>

<svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width={thick} stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
  <path d={PATHS[name]} />
</svg>

<style>
  svg {
    flex: 0 0 auto;
    display: block;
  }
</style>
