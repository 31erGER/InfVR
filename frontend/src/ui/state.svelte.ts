// Zustand der neuen Oberfläche, der den Wechsel der Ansicht überdauert (UI-012/AK7): wo man
// ist, welche Reiter offen sind und kurze Bestätigungen.
import { store, type Tab } from '../lib/store.svelte';

export type ServerPanel = 'test' | 'params' | 'files' | 'events';
export type SettingsPanel = 'look' | 'gateway' | 'folders' | 'secrets' | 'history' | 'guard' | 'updates' | 'check';

export const VIEWS: Array<{ id: Tab; label: string; icon: 'start' | 'server' | 'templates' | 'models' | 'engines' | 'chart' | 'settings' }> = [
  { id: 'start', label: 'Start', icon: 'start' },
  { id: 'server', label: 'Server', icon: 'server' },
  { id: 'templates', label: 'Templates', icon: 'templates' },
  { id: 'models', label: 'Modelle', icon: 'models' },
  { id: 'engines', label: 'Engines', icon: 'engines' },
  { id: 'analytics', label: 'Statistik', icon: 'chart' },
  { id: 'settings', label: 'Einstellungen', icon: 'settings' },
];

export const SETTINGS: Array<{ id: SettingsPanel; label: string; icon: 'palette' | 'plug' | 'folder' | 'key' | 'clock' | 'shield' | 'download' | 'check'; words: string }> = [
  { id: 'look', label: 'Darstellung', icon: 'palette', words: 'hell dunkel farbschema erscheinungsbild oberfläche bisherig neu version build' },
  { id: 'gateway', label: 'Modell-Endpunkt', icon: 'plug', words: 'adresse port fester name local-default frist leerlauf herkunft autostart' },
  { id: 'folders', label: 'Ordner', icon: 'folder', words: 'modellordner templates downloads reserve' },
  { id: 'secrets', label: 'Zugangsdaten', icon: 'key', words: 'token schlüssel geheimnis hf_token' },
  { id: 'history', label: 'Verlauf und Protokolle', icon: 'clock', words: 'terminal zeilen sitzungen protokoll beenden frist statistik aufbewahrung token stream' },
  { id: 'guard', label: 'Wächter', icon: 'shield', words: 'stillstand neustart gpu speicher freigabe' },
  { id: 'updates', label: 'Updates', icon: 'download', words: 'engine version suchen marketplace liste quelle' },
  { id: 'check', label: 'Systemprüfung', icon: 'check', words: 'gpu treiber mängel voraussetzungen' },
];

class UiState {
  view = $state<Tab>('start');
  models = $state<'own' | 'load'>('own');
  /** Eintrag, den die Ansicht „Modelle“ zeigen soll */
  entry = $state<string | null>(null);
  engines = $state<'installed' | 'add'>('installed');
  server = $state<ServerPanel>('test');
  settings = $state<SettingsPanel>('look');
  search = $state(false);
  connect = $state(false);
  /** kurze Bestätigung, etwa „Gespeichert“ */
  toast = $state<string | null>(null);
  private timer: ReturnType<typeof setTimeout> | undefined;

  go(view: Tab) {
    this.view = view;
  }

  say(text: string) {
    clearTimeout(this.timer);
    this.toast = text;
    this.timer = setTimeout(() => (this.toast = null), 4000);
  }
}

export const ui = new UiState();
