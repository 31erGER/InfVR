// Gemeinsamer Zustand der Oberfläche: Verbindung, Serverzustand, Terminal, Presets.
import { TerminalModel } from './terminal';
import { inDesktopApp, transport } from './transport';
import type {
  CatalogList,
  DaemonInfo,
  EngineInstallation,
  JobView,
  PresetGroup,
  PresetList,
  RunInfo,
  ServerEvent,
  ServerPreset,
  ServerState,
  SettingsResponse,
  SetupGuide,
  Snapshot,
  SystemInfo,
} from './types';

class AppStore {
  connected = $state(false);
  state = $state<ServerState>({ state: 'idle' });
  run = $state<RunInfo | null>(null);
  notices = $state<string[]>([]);
  terminal = new TerminalModel(5000);
  /** Zähler, damit die Terminalansicht neu zeichnet. */
  terminalVersion = $state(0);
  dropped = $state(0);
  presets = $state<PresetGroup[]>([]);
  presetErrors = $state<string[]>([]);
  engines = $state<EngineInstallation[]>([]);
  selectedPresetId = $state<string | null>(null);
  /** Bezug oder Aktualisierung einer Engine mit eigener Ausgabe (ENG-014/AK3) */
  job = $state<JobView | null>(null);
  jobTerminal = new TerminalModel(2000);
  jobVersion = $state(0);
  /** Modellkatalog (MDL-010); `null`, bis er einmal geladen ist */
  catalog = $state<CatalogList | null>(null);
  /** Wechsel des Reiters, angestoßen aus einer Ansicht (z. B. „Preset anlegen“) */
  navigate = $state<{ tab: 'dashboard' | 'editor' | 'models' | 'engines' | 'settings'; entry?: string } | null>(null);
  /** Vorbelegung des nächsten neuen Presets (MDL-011/AK2) */
  presetSeed: { engine_id: string; model_ref: string; model_entry: string } | null = null;
  private catalogTimer: ReturnType<typeof setTimeout> | undefined;
  error = $state<string | null>(null);
  /**
   * Engines, Presets und Einstellungen sind einmal geladen. Erst dann zeigen die Ansichten
   * ihren leeren Zustand und die Ersteinrichtung – sonst blitzten sie bei jedem Start auf.
   */
  loaded = $state(false);
  /** Stand der Ersteinrichtung (START-003/AK3) */
  setupGuide = $state<SetupGuide>('guide');
  /** wo und wie die Anwendung läuft (START-003/AK5, DIST-014/AK5); `null`, bis geladen */
  info = $state<SystemInfo | null>(null);
  /** Dienst einer anderen Version, den diese Oberfläche ersetzen kann (DIST-017) */
  foreignDaemon = $state<DaemonInfo | null>(null);

  start() {
    transport.subscribe(
      (e) => this.onEvent(e),
      (c) => (this.connected = c),
    );
    void Promise.allSettled([this.refreshPresets(), this.refreshEngines(), this.refreshSetup()]).then(
      () => (this.loaded = true),
    );
    // Lief der Dienst schon vor dem Start der Oberfläche in einer anderen Version, ist sein
    // Ereignis vorbei; die Hülle gibt Auskunft (nur Desktop-App).
    if (inDesktopApp()) {
      void transport
        .invoke<DaemonInfo | null>('daemon.foreign')
        .then((d) => {
          if (d && typeof d === 'object' && 'daemon_pid' in d) this.foreignDaemon = d;
        })
        .catch(() => {});
    }
    // Die Presetleiste zeigt Anzeigenamen aus dem Katalog (MDL-012/AK1); mit verbundener
    // Oberfläche darf der Dienst einlesen (MDL-014/AK4).
    void this.refreshCatalog(false).catch(() => {});
  }

  private onEvent(e: ServerEvent) {
    switch (e.kind) {
      case 'resync':
        this.state = e.snapshot.state;
        this.run = e.snapshot.run;
        this.dropped = e.snapshot.dropped;
        this.terminal.setMaxLines(e.snapshot.ring_capacity);
        this.terminal.clear();
        for (const line of e.snapshot.lines) this.terminal.write(line + '\n');
        this.terminal.write(e.snapshot.partial);
        this.terminalVersion++;
        this.job = e.snapshot.job ?? null; // ein Dienst älteren Stands liefert keinen Auftrag
        this.jobTerminal.clear();
        if (e.snapshot.job_lines?.length) this.jobTerminal.write(e.snapshot.job_lines.join('\n'));
        this.jobVersion++;
        break;
      case 'job': {
        // Ein neuer Auftrag beginnt mit leerer Ausgabe.
        if (!e.job || e.job.id !== this.job?.id) this.jobTerminal.clear();
        const finished = this.job?.state.state === 'running' && e.job?.state.state === 'succeeded';
        this.job = e.job;
        this.jobVersion++;
        if (finished) void this.refreshEngines();
        break;
      }
      case 'job_output':
        this.jobTerminal.write(e.text);
        this.jobVersion++;
        break;
      case 'catalog_progress':
        if (this.catalog) this.catalog = { ...this.catalog, scan: e.scan };
        break;
      case 'catalog_changed':
        // gebündelt nachladen; die Gruppen der Presetleiste hängen am Katalog
        clearTimeout(this.catalogTimer);
        this.catalogTimer = setTimeout(() => {
          void this.refreshCatalog(false).catch(() => {});
          void this.refreshPresets().catch(() => {});
        }, 100);
        break;
      case 'state':
        if (e.state.state === 'inspecting') {
          this.terminal.clear();
        }
        this.state = e.state;
        if (e.state.state === 'starting' || e.state.state === 'inspecting') void this.refreshStatus();
        break;
      case 'output':
        this.terminal.write(e.text);
        this.terminalVersion++;
        break;
      case 'notice':
        this.notices = [...this.notices.slice(-4), e.message];
        break;
      case 'foreign_daemon':
        this.foreignDaemon = e.daemon;
        break;
    }
  }

  /** Stand der Ersteinrichtung und Auskunft über die Betriebsart laden. */
  async refreshSetup() {
    const [settings, info] = await Promise.all([
      transport.invoke<SettingsResponse | null>('settings.get'),
      transport.invoke<SystemInfo | null>('system.info'),
    ]);
    this.setupGuide = settings?.settings?.setup_guide ?? 'guide';
    this.info = info ?? null;
  }

  /** Ersteinrichtung überspringen (`list`), ausblenden (`hidden`) oder wieder zeigen (`guide`). */
  async setSetupGuide(value: SetupGuide) {
    const r = await this.attempt(() =>
      transport.invoke<SettingsResponse | null>('settings.set', { key: 'setup_guide', value }),
    );
    if (r !== undefined) this.setupGuide = r?.settings?.setup_guide ?? value;
  }

  /** Nach dem Ersetzen des Dienstes (DIST-017): alles neu vom neuen Dienst. */
  async reloadAll() {
    await Promise.allSettled([
      this.refreshPresets(),
      this.refreshEngines(),
      this.refreshSetup(),
      this.refreshCatalog(false),
      this.refreshStatus(),
    ]);
  }

  async refreshStatus() {
    const snap = await transport.invoke<Snapshot>('status');
    this.run = snap.run;
  }

  async refreshPresets() {
    const r = await transport.invoke<PresetList>('presets.list');
    this.presets = r.groups;
    this.presetErrors = r.errors;
  }

  async refreshEngines() {
    this.engines = await transport.invoke<EngineInstallation[]>('engines.list');
  }

  /** Katalog laden; `scan` liest neu ein (MDL-014). */
  async refreshCatalog(scan: boolean) {
    this.catalog = await transport.invoke<CatalogList>(scan ? 'catalog.scan' : 'catalog.list');
  }

  /** Neues Preset mit Modell und Engine aus dem Katalog anlegen (MDL-011/AK2). */
  newPresetFor(engineId: string, modelRef: string, entryId: string) {
    this.presetSeed = { engine_id: engineId, model_ref: modelRef, model_entry: entryId };
    this.selectedPresetId = null;
    this.navigate = { tab: 'editor' };
  }

  allPresets(): ServerPreset[] {
    return this.presets.flatMap((g) => g.presets);
  }

  /** Führt eine Aktion aus und zeigt Fehler an, statt sie zu verschlucken (RES-005). */
  async attempt<T>(action: () => Promise<T>): Promise<T | undefined> {
    this.error = null;
    try {
      return await action();
    } catch (e) {
      this.error = (e as Error).message;
      return undefined;
    }
  }
}

export const store = new AppStore();

export function isRunning(s: ServerState): boolean {
  return ['inspecting', 'downloading', 'starting', 'ready', 'stopping'].includes(s.state);
}

export function stateLabel(s: ServerState): string {
  switch (s.state) {
    case 'idle':
      return 'untätig';
    case 'inspecting':
      return 'prüft';
    case 'downloading':
      return `lädt herunter${s.progress_pct != null ? ` ${s.progress_pct.toFixed(0)} %` : ''}`;
    case 'starting':
      return `startet – ${s.stage}`;
    case 'ready':
      return 'bereit';
    case 'stopping':
      return s.escalated ? 'wird beendet (SIGKILL)' : 'wird beendet';
    case 'crashed':
      return 'abgestürzt';
  }
}
