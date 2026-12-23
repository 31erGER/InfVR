// Gemeinsamer Zustand der Oberfläche: Verbindung, Serverzustand, Terminal, Presets.
import { isInterface, rememberedInterface, rememberInterface } from './interface';
import { emptyDraft, startChoice, type SetupChoice, type SetupDraft } from './setup';
import { TerminalModel } from './terminal';
import { browserThemeController, isAppearance, type Theme, type ThemeController } from './theme';
import { inDesktopApp, transport } from './transport';
import type {
  Appearance,
  AutoSearch,
  CatalogList,
  ControlEvent,
  DaemonInfo,
  DownloadJob,
  EngineInstallation,
  GatewayStatus,
  GatewayTarget,
  Interface,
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
  StandardPreset,
  StartResponse,
  SystemInfo,
  UpdateInfo,
  UpdateSearch,
} from './types';

/** Ereignisse der Leitplanken und Wächter in der Liste (UI-008/AK2) */
export const CONTROL_EVENTS = 50;

/** Hinweis mit Erstellungszeit (UI-012/AK5); höchstens fünf, älteste zuerst. */
export interface Notice {
  text: string;
  /** Zeitpunkt der Erstellung, Unix-Millisekunden. */
  at: number;
}

/** Ansicht der Oberfläche (UI-010/AK3); „server“ gibt es nur in der neuen (UI-012/AK1) */
export type Tab = 'start' | 'server' | 'templates' | 'models' | 'engines' | 'analytics' | 'settings';

class AppStore {
  connected = $state(false);
  /** Gibt es schon eine Auskunft zur Verbindung? Vorher heißt es „verbindet …“ (UI-010/AK5). */
  connectionKnown = $state(false);
  state = $state<ServerState>({ state: 'idle' });
  run = $state<RunInfo | null>(null);
  notices = $state<Notice[]>([]);

  /** Hinweis mit Erstellungszeit merken; gleicher Text ersetzt den früheren und rückt nach hinten. */
  addNotice(text: string) {
    this.notices = [...this.notices.filter((n) => n.text !== text).slice(-4), { text, at: Date.now() }];
  }

  addNotices(texts: string[]) {
    for (const text of texts) this.addNotice(text);
  }
  terminal = new TerminalModel(5000);
  /** Zähler, damit die Terminalansicht neu zeichnet. */
  terminalVersion = $state(0);
  dropped = $state(0);
  presets = $state<PresetGroup[]>([]);
  presetErrors = $state<string[]>([]);
  /** unveränderliche Standard-Templates je Modell und Engine (CMD-010) */
  standards = $state<StandardPreset[]>([]);
  engines = $state<EngineInstallation[]>([]);
  selectedPresetId = $state<string | null>(null);
  /** Bezug oder Aktualisierung einer Engine mit eigener Ausgabe (ENG-014/AK3) */
  job = $state<JobView | null>(null);
  jobTerminal = new TerminalModel(2000);
  jobVersion = $state(0);
  /** Modellkatalog (MDL-010); `null`, bis er einmal geladen ist */
  catalog = $state<CatalogList | null>(null);
  /** Wechsel des Reiters, angestoßen aus einer Ansicht (z. B. „Preset anlegen“) */
  navigate = $state<{ tab: Tab; entry?: string; section?: 'own' | 'load' } | null>(null);
  /** Einrichtungsassistent, vom Benutzer geöffnet (START-003/AK3) */
  setupOpen = $state(false);
  /** was darin gewählt ist; bleibt beim Wechsel des Reiters erhalten */
  setup = $state<SetupChoice>(startChoice([]));
  /** angefangene Eingaben des Assistenten (START-003/AK10) */
  setupDraft = $state<SetupDraft>(emptyDraft());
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
  private loadedBuild: string | null = null;
  private stopSub: (() => void) | null = null;
  /** Dienst einer anderen Version, den diese Oberfläche ersetzen kann (DIST-017) */
  foreignDaemon = $state<DaemonInfo | null>(null);
  /** Versionsstand je Installation (ENG-020) */
  updates = $state<UpdateInfo[]>([]);
  /** Entscheidung zur selbsttätigen Suche (ENG-019/AK2); ohne Antwort gilt Nein */
  updateSearch = $state<UpdateSearch>('unasked');
  /** zuletzt erfolgreich aktualisierte Installation, deren Folgen die Oberfläche zeigt (ENG-024/AK2) */
  lastUpgrade = $state<string | null>(null);
  /** Modell-Endpunkt (GW-012); `null` bei einem Dienst ohne Endpunkt */
  gateway = $state<GatewayStatus | null>(null);
  /** Ziel des festen Modellnamens (UI-006); `null`, bis geladen oder bei einem Dienst ohne */
  target = $state<GatewayTarget | null>(null);
  /** Download-Aufträge mit ihrem zuletzt gemeldeten Stand (UI-007/AK2) */
  downloads = $state<DownloadJob[]>([]);
  /** Ereignisse der Leitplanken und Wächter, älteste zuerst, höchstens CONTROL_EVENTS (UI-008/AK2) */
  controlEvents = $state<ControlEvent[]>([]);
  /** Erscheinungsbild (UI-001/AK1); maßgeblich ist die Wahl beim Dienst (AK4) */
  appearance = $state<Appearance>('system');
  /** Meldet das System ein Farbschema? Sonst zeigt „System“ dunkel (UI-001 Details). */
  themeReported = $state(true);
  /** wirksames Farbschema, auch wenn „System“ gewählt ist */
  theme = $state<Theme>('dark');
  private themeCtl: ThemeController | null = null;
  /**
   * Neue oder bisherige Oberfläche (UI-011); `null`, solange es keine gemerkte Wahl gibt und
   * der Dienst noch nicht geantwortet hat. Dann zeichnet der Rahmen nichts (AK4).
   */
  ui = $state<Interface | null>(null);

  private applyInterface(value: Interface) {
    this.ui = value;
    rememberInterface(value);
  }

  /** Oberfläche wählen: wirkt sofort und wird beim Dienst gespeichert (UI-011/AK2, AK3). */
  async setInterface(value: Interface) {
    const before = this.ui;
    this.applyInterface(value);
    const r = await this.attempt(() =>
      transport.invoke<SettingsResponse | null>('settings.set', { key: 'interface', value }),
    );
    if (r === undefined && before) this.applyInterface(before);
  }

  private onTheme(c: ThemeController) {
    this.themeReported = c.reported;
    this.theme = c.theme;
  }

  /** Farbschema anwenden (UI-001/AK3: setzt nur das Attribut am Wurzelelement). */
  applyAppearance(choice: Appearance) {
    this.appearance = choice;
    if (!this.themeCtl) {
      this.themeCtl = browserThemeController();
      if (this.themeCtl) this.themeCtl.onApply = (c) => this.onTheme(c);
    }
    this.themeCtl?.setChoice(choice);
  }

  /** Erscheinungsbild wählen: wirkt sofort und wird beim Dienst gespeichert (UI-001/AK3, AK4). */
  async setAppearance(value: Appearance) {
    const before = this.appearance;
    this.applyAppearance(value);
    const r = await this.attempt(() =>
      transport.invoke<SettingsResponse | null>('settings.set', { key: 'appearance', value }),
    );
    if (r === undefined) this.applyAppearance(before);
  }

  start() {
    this.ui ??= rememberedInterface();
    // Bis die Wahl des Dienstes vorliegt, gilt die zuletzt gemerkte (UI-001/AK5).
    if (!this.themeCtl) {
      this.themeCtl = browserThemeController();
      if (this.themeCtl) {
        this.themeCtl.onApply = (c) => this.onTheme(c);
        this.appearance = this.themeCtl.choice;
        this.onTheme(this.themeCtl);
      }
    }
    let seenConnect = false;
    let disconnected = false;
    this.stopSub?.();
    this.stopSub = transport.subscribe(
      (e) => this.onEvent(e),
      (c) => {
        this.connected = c;
        this.connectionKnown = true;
        if (!c) disconnected = true;
        else if (seenConnect && disconnected) {
          disconnected = false;
          void this.refreshSetup().catch(() => {});
        }
        if (c) seenConnect = true;
      },
    );
    void this.refreshGateway().catch(() => {});
    void this.refreshTarget().catch(() => {});
    void this.refreshDownloads().catch(() => {});
    void this.refreshControlEvents().catch(() => {});
    void Promise.allSettled([this.refreshPresets(), this.refreshEngines(), this.refreshSetup()]).then(() => {
      this.loaded = true;
      // ohne gemerkte Wahl und ohne Auskunft des Dienstes gilt die Vorgabe (UI-011/AK1)
      if (!this.ui) this.applyInterface('new');
      // ENG-019/AK3, AK4: Gesucht wird beim Öffnen nur nach Zustimmung; der Dienst sucht
      // höchstens einmal in 24 Stunden und liefert sonst den bekannten Stand.
      void this.openUpdates().catch(() => {});
    });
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
        if (finished) {
          void this.refreshEngines();
          void this.refreshUpdates().catch(() => {});
          // ENG-024/AK2: nach einer Aktualisierung die Folgen zeigen
          if (e.job?.kind === 'update' && e.job.state.state === 'succeeded') this.lastUpgrade = e.job.state.installation_id;
        }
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
        // UI-006/AK3: das laufende Preset gehört zum Ziel-Stand
        if (['ready', 'idle', 'crashed'].includes(e.state.state)) void this.refreshTarget().catch(() => {});
        break;
      case 'output':
        this.terminal.write(e.text);
        this.terminalVersion++;
        break;
      case 'notice':
        // UI-009/AK7: Gewöhnliches steht im Terminal und unter „Letzte Wechsel“
        if (!e.routine) this.addNotice(e.message);
        break;
      case 'foreign_daemon':
        this.foreignDaemon = e.daemon;
        break;
      case 'gateway':
        this.gateway = e.status;
        void this.refreshTarget().catch(() => {});
        break;
      case 'download': {
        const prev = this.downloads.find((j) => j.id === e.job.id);
        const i = this.downloads.findIndex((j) => j.id === e.job.id);
        this.downloads = i < 0 ? [...this.downloads, e.job] : this.downloads.map((j, k) => (k === i ? e.job : j));
        // Ein geladenes Image trägt der Dienst als Installation ein (ENG-028/AK1).
        if (e.job.state === 'done' && prev?.state !== 'done') {
          void this.refreshEngines().catch(() => {});
          if (e.job.entry.startsWith('engine:')) {
            void this.refreshUpdates().catch(() => {});
            this.addNotice(`${e.job.title}: ${e.job.message || 'fertig'}`);
          }
        } else if (e.job.state === 'failed' && prev?.state !== 'failed' && e.job.entry.startsWith('engine:')) {
          this.addNotice(`${e.job.title} gescheitert: ${e.job.message}`);
        }
        break;
      }
      case 'control':
        this.controlEvents = [...this.controlEvents, e.event].slice(-CONTROL_EVENTS);
        break;
    }
  }

  /** Stand der Ersteinrichtung und Auskunft über die Betriebsart laden. */
  async refreshSetup() {
    const [settingsRes, infoRes] = await Promise.allSettled([
      transport.invoke<SettingsResponse | null>('settings.get'),
      transport.invoke<SystemInfo | null>('system.info'),
    ]);
    if (settingsRes.status === 'fulfilled') {
      const settings = settingsRes.value;
      this.setupGuide = settings?.settings?.setup_guide ?? 'guide';
      this.updateSearch = settings?.settings?.update_search ?? 'unasked';
      // Ein Dienst älteren Stands kennt die Einstellung nicht; dann bleibt die gemerkte Wahl.
      const appearance = settings?.settings?.appearance;
      if (isAppearance(appearance)) this.applyAppearance(appearance);
      const ui = settings?.settings?.interface;
      if (isInterface(ui)) this.applyInterface(ui);
    }
    if (infoRes.status === 'fulfilled') {
      const info = infoRes.value ?? null;
      this.info = info;
      if (info?.version) {
        const stamp = `${info.version}+${info.build ?? ''}`;
        if (!this.loadedBuild) this.loadedBuild = stamp;
        else if (this.loadedBuild !== stamp && !inDesktopApp()) {
          this.addNotice(`InfVR wurde aktualisiert (${info.version}) – Seite neu laden, um die neue Oberfläche zu sehen.`);
        }
      }
    }
  }

  /** Assistent von selbst zeigen (`guide`) oder nicht (`hidden`; START-003/AK3). */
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
      this.refreshGateway(),
      this.refreshTarget(),
      this.refreshDownloads(),
      this.refreshControlEvents(),
    ]);
  }

  /** Ziel des festen Modellnamens und laufendes Preset (UI-006/AK1). */
  async refreshTarget() {
    const t = await transport.invoke<GatewayTarget | null>('gateway.target');
    this.target = t && typeof t === 'object' && 'fixed_name' in t ? t : null;
  }

  /** Ziel setzen; mit `start` wechselt der Dienst dorthin (UI-006/AK2, AK3). */
  async setTarget(presetId: string, start: boolean): Promise<GatewayTarget | undefined> {
    const t = await this.attempt(() => transport.invoke<GatewayTarget>('gateway.set_target', { preset_id: presetId, start }));
    if (t) this.target = t;
    return t;
  }

  /** Download-Aufträge (UI-007/AK2). */
  async refreshDownloads() {
    const list = await transport.invoke<DownloadJob[] | null>('downloads.list');
    if (Array.isArray(list)) this.downloads = list;
  }

  /** Bisherige Ereignisse der Steuerungsebene (UI-008/AK2). */
  async refreshControlEvents() {
    const list = await transport.invoke<ControlEvent[] | null>('guards.events');
    this.controlEvents = Array.isArray(list) ? list.slice(-CONTROL_EVENTS) : [];
  }

  /** Stand des Modell-Endpunkts (GW-012/AK1). */
  async refreshGateway() {
    const s = await transport.invoke<GatewayStatus | null>('gateway.status');
    this.gateway = s && typeof s === 'object' && 'enabled' in s ? s : null;
  }

  /** Modell-Endpunkt ein- oder ausschalten (GW-001/AK1). */
  async setGatewayEnabled(enabled: boolean) {
    const r = await this.attempt(() => transport.invoke('settings.set', { key: 'gateway_enabled', value: enabled }));
    if (r !== undefined) await this.attempt(() => this.refreshGateway());
  }

  /** „Modell halten“: Wechsel sperren oder freigeben (GW-011). */
  async setGatewayLock(locked: boolean) {
    const s = await this.attempt(() => transport.invoke<GatewayStatus>('gateway.lock', { locked }));
    if (s) this.gateway = s;
  }

  async refreshStatus() {
    const snap = await transport.invoke<Snapshot>('status');
    this.run = snap.run;
  }

  async refreshPresets() {
    const r = await transport.invoke<PresetList>('presets.list');
    this.presets = r.groups;
    this.standards = r.standards ?? [];
    this.presetErrors = r.errors;
  }

  async refreshEngines() {
    this.engines = await transport.invoke<EngineInstallation[]>('engines.list');
  }

  /** Bekannter Versionsstand, ohne zu suchen (ENG-020/AK1). */
  async refreshUpdates() {
    this.updates = (await transport.invoke<UpdateInfo[]>('engines.updates.list')) ?? [];
  }

  /** Beim Öffnen: mit Zustimmung über den Dienst suchen, sonst nur den bekannten Stand laden. */
  async openUpdates() {
    if (this.updateSearch === 'allowed') {
      const r = await transport.invoke<AutoSearch>('engines.updates.auto');
      this.updates = r?.updates ?? [];
      // DL-011/AK3: kuratierte Marketplace-Liste ebenfalls höchstens einmal in 24h prüfen
      void transport.invoke('recommendations.sync_auto').catch(() => {});
    } else {
      await this.refreshUpdates();
    }
  }

  /** „Nach Updates suchen" (ENG-019/AK1). */
  async checkUpdates() {
    const r = await this.attempt(() => transport.invoke<UpdateInfo[]>('engines.updates.check'));
    if (r) this.updates = r;
  }

  /** Antwort auf die Frage nach der selbsttätigen Suche (ENG-019/AK2, AK6). */
  async setUpdateSearch(value: UpdateSearch) {
    const r = await this.attempt(() =>
      transport.invoke<SettingsResponse | null>('settings.set', { key: 'update_search', value }),
    );
    if (r !== undefined) this.updateSearch = r?.settings?.update_search ?? value;
  }

  /** Zahl der Installationen mit verfügbarem Update (ENG-020/AK2). */
  updateCount(): number {
    return this.updates.filter((u) => u.update_available).length;
  }

  /** Installation, mit der der laufende Server gestartet wurde. */
  runningEngine(): string | null {
    if (!isRunning(this.state) || !this.run) return null;
    return this.findPreset(this.run?.preset_id)?.engine_id ?? null;
  }

  /** Katalog laden; `scan` liest neu ein (MDL-014). */
  async refreshCatalog(scan: boolean) {
    this.catalog = await transport.invoke<CatalogList>(scan ? 'catalog.scan' : 'catalog.list');
  }

  /** Neues Preset mit Modell und Engine aus dem Katalog anlegen (MDL-011/AK2). */
  newPresetFor(engineId: string, modelRef: string, entryId: string) {
    this.presetSeed = { engine_id: engineId, model_ref: modelRef, model_entry: entryId };
    this.selectedPresetId = null;
    this.navigate = { tab: 'templates' };
  }

  /** Template zum Bearbeiten öffnen; `null` legt ein neues an. */
  openTemplate(id: string | null) {
    this.selectedPresetId = id;
    this.navigate = { tab: 'templates' };
  }

  /**
   * Einrichtungsassistent auf der Startseite öffnen (START-003/AK3). Ein angefangener
   * Durchgang geht weiter, nach einem gespeicherten Template beginnt ein neuer (AK10).
   */
  openSetup() {
    const s = this.setup;
    if (s.preset || s.answered) this.setupDraft = emptyDraft();
    if (s.preset || s.answered || !this.engines.some((e) => e.id === s.engine)) this.setup = { ...startChoice(this.engines), installing: s.installing };
    this.setupOpen = true;
    this.navigate = { tab: 'start' };
  }

  /** Antwort auf den Start eines Downloads merken; kam der Fortschritt schon an, ist sie älter. */
  trackDownload(job: DownloadJob) {
    if (!this.downloads.some((j) => j.id === job.id)) this.downloads = [...this.downloads, job];
  }

  /** Läuft dieses Template gerade, oder lädt oder endet es? */
  isActive(p: ServerPreset): boolean {
    return isRunning(this.state) && this.run?.preset_id === p.id;
  }

  /** Startet ein Template; ein laufender Server endet dafür (UI-009/AK4). */
  async startPreset(p: ServerPreset): Promise<boolean> {
    const r = await this.attempt(() =>
      transport.invoke<StartResponse>(isRunning(this.state) ? 'server.restart' : 'server.start', { preset: $state.snapshot(p) }),
    );
    if (r?.warnings.length) this.addNotices(r.warnings);
    return r !== undefined;
  }

  async stopServer() {
    await this.attempt(() => transport.invoke('stop'));
  }

  /** eigene Templates; die Standard-Templates stehen in `standards` (CMD-010) */
  allPresets(): ServerPreset[] {
    return this.presets.flatMap((g) => g.presets);
  }

  /** eigenes oder Standard-Template */
  findPreset(id: string | null | undefined): ServerPreset | null {
    return this.allPresets().find((p) => p.id === id) ?? this.standards.find((s) => s.preset.id === id)?.preset ?? null;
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
