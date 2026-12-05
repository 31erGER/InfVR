// Gemeinsamer Zustand der Oberfläche: Verbindung, Serverzustand, Terminal, Presets.
import { TerminalModel } from './terminal';
import { transport } from './transport';
import type {
  EngineInstallation,
  JobView,
  PresetGroup,
  PresetList,
  RunInfo,
  ServerEvent,
  ServerPreset,
  ServerState,
  Snapshot,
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
  error = $state<string | null>(null);

  start() {
    transport.subscribe(
      (e) => this.onEvent(e),
      (c) => (this.connected = c),
    );
    void this.refreshPresets();
    void this.refreshEngines();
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
        this.job = e.snapshot.job;
        this.jobTerminal.clear();
        if (e.snapshot.job_lines.length) this.jobTerminal.write(e.snapshot.job_lines.join('\n'));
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
    }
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
