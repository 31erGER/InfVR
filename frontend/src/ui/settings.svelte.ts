// Einstellungen des Dienstes lesen und setzen (RES-006). Ein Fehler steht am Feld und nennt den
// zulässigen Bereich; die bisherige Einstellung bleibt.
import { store } from '../lib/store.svelte';
import { transport } from '../lib/transport';
import type { AppSettings, SettingsResponse } from '../lib/types';

export type Key = keyof AppSettings;

class Settings {
  current = $state<SettingsResponse | null>(null);
  errors = $state<Partial<Record<Key, string>>>({});
  values = $derived(this.current?.settings ?? null);

  async load() {
    this.current = (await store.attempt(() => transport.invoke<SettingsResponse>('settings.get'))) ?? this.current;
  }

  async set(key: Key, value: unknown) {
    await this.apply(key, () => transport.invoke<SettingsResponse>('settings.set', { key, value }));
  }

  async reset(key: Key) {
    await this.apply(key, () => transport.invoke<SettingsResponse>('settings.reset', { key }));
  }

  private async apply(key: Key, call: () => Promise<SettingsResponse>) {
    try {
      this.current = await call();
      this.errors = { ...this.errors, [key]: undefined };
    } catch (e) {
      this.errors = { ...this.errors, [key]: (e as Error).message };
      return;
    }
    if (key === 'ring_lines') store.terminal.setMaxLines(this.current.settings.ring_lines);
    if (key === 'update_search') store.updateSearch = this.current.settings.update_search;
    if (key.startsWith('gateway_')) {
      void store.refreshGateway().catch(() => {});
      void store.refreshTarget?.().catch(() => {});
    }
  }
}

export const settings = new Settings();
