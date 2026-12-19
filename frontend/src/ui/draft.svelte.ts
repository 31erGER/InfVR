// Entwurf des geöffneten Templates (UI-012/AK7). Er liegt außerhalb der Ansicht und überlebt
// deshalb ihren Wechsel; wer mit ungespeicherten Änderungen ein anderes Template wählt, wird
// gefragt. Prüfen, Vorschau und Schema liefert der Dienst wie bisher.
import { untrack } from 'svelte';
import { aliasesFromText, aliasesText, modelName } from '../lib/gateway';
import { savedAs, suggestSaveAs, type SaveAs } from '../lib/standards';
import { isRunning, store } from '../lib/store.svelte';
import { transport } from '../lib/transport';
import type { Deviation, Export, ExportKind, Preview, SchemaResponse, ServerPreset } from '../lib/types';
import { ui } from './state.svelte';

export type EditorPanel = 'basics' | 'params' | 'command';

/** Geheime Umgebungsvariablen schreiben sich `NAME=@geheim:name` (FLAG-011). */
const SECRET = '@geheim:';

const sorted = (o: Record<string, unknown> | undefined) => Object.entries(o ?? {}).sort(([a], [b]) => a.localeCompare(b));

/**
 * Inhalt zum Vergleich: ohne das, was der Benutzer nicht ändert (Zeitpunkt, Schemastand), und
 * unabhängig davon, ob eine Vorgabe ausdrücklich dasteht oder fehlt.
 */
export function content(p: ServerPreset): string {
  const { updated_at: _u, schema_version_snapshot: _s, settings, ...rest } = p;
  return JSON.stringify([
    rest.id,
    rest.name,
    rest.engine_id,
    rest.aliases ?? [],
    rest.default_for_model ?? false,
    rest.single_model ?? false,
    rest.guard ?? null,
    settings.model_ref ?? null,
    settings.model_entry ?? null,
    sorted(settings.values),
    sorted(settings.env),
    sorted(settings.secret_env),
    settings.raw_extra,
  ]);
}

class TemplateDraft {
  draft = $state<ServerPreset | null>(null);
  panel = $state<EditorPanel>('basics');
  schema = $state<SchemaResponse | null>(null);
  schemaError = $state<string | null>(null);
  loadingSchema = $state(false);
  preview = $state<Preview | null>(null);
  previewError = $state<string | null>(null);
  deviations = $state<Deviation[]>([]);
  exportNotes = $state<string[]>([]);
  /** offene Eingabe zu „Speichern unter …“ (CMD-004/AK2) */
  saveAs = $state<SaveAs | null>(null);
  saveAsError = $state<string | null>(null);
  saving = $state(false);
  /** anderes Template gewählt, obwohl etwas ungespeichert ist */
  asking = $state<{ id: string | null } | null>(null);
  private base = $state('');

  dirty = $derived(this.draft !== null && content(this.draft) !== this.base);
  /** noch nie gespeichert */
  isNew = $derived(this.draft !== null && store.findPreset(this.draft.id) === null);
  standard = $derived(store.standards.find((s) => s.preset.id === this.draft?.id) ?? null);
  running = $derived(isRunning(store.state) && !!this.draft && store.run?.preset_id === this.draft.id);
  pendingRestart = $derived(this.running && JSON.stringify(this.draft!.settings) !== JSON.stringify(store.run?.settings));
  modelItem = $derived(this.draft?.settings.model_entry ? (store.catalog?.items.find((i) => i.entry.id === this.draft!.settings.model_entry) ?? null) : null);
  /** MDL-013/AK4: Das zugeordnete Modell ist nicht auffindbar. */
  modelMissing = $derived(this.modelItem !== null && this.modelItem.state !== 'present');

  /** In einem $effect rufen: folgt der Auswahl und dem gespeicherten Stand. */
  follow() {
    const id = store.selectedPresetId;
    const found = store.findPreset(id);
    const ready = store.loaded;
    const copy = found ? (structuredClone($state.snapshot(found)) as ServerPreset) : null;
    untrack(() => {
      const here = this.draft && (this.isNew ? null : this.draft.id);
      if (this.draft && this.dirty) {
        if (here === id && !store.presetSeed) return;
        this.asking = { id };
        store.selectedPresetId = here;
        return;
      }
      if (copy) {
        if (copy.id !== this.draft?.id) this.forget();
        this.draft = copy;
        this.base = content(copy);
      } else if (ready && !(id === null && this.draft && this.isNew && !store.presetSeed)) {
        this.forget();
        const fresh = blank();
        this.draft = fresh;
        this.base = content(fresh);
        this.panel = 'basics';
      }
    });
  }

  private forget() {
    this.saveAs = null;
    this.exportNotes = [];
    this.preview = null;
    this.previewError = null;
    this.deviations = [];
  }

  /** Antwort auf die Frage nach ungespeicherten Änderungen */
  leave() {
    const to = this.asking;
    this.asking = null;
    if (!to) return;
    this.draft = null;
    store.selectedPresetId = to.id;
    // gleiche Auswahl, etwa zweimal „Neues Template“: Der Effekt liefe nicht noch einmal.
    this.follow();
  }
  stay() {
    this.asking = null;
    store.presetSeed = null;
  }

  discard() {
    const found = this.draft && store.findPreset(this.draft.id);
    if (found) {
      this.draft = structuredClone($state.snapshot(found)) as ServerPreset;
      this.base = content(this.draft);
    } else {
      this.draft = null;
      const all = store.allPresets();
      store.selectedPresetId = all[0]?.id ?? null;
      this.follow();
    }
  }

  async loadSchema(id: string, refresh: boolean) {
    this.loadingSchema = true;
    this.schemaError = null;
    try {
      const s = await transport.invoke<SchemaResponse>('engines.schema', { id, refresh });
      if (this.draft?.engine_id !== id) return;
      this.schema = s;
      this.draft.schema_version_snapshot = s.version;
    } catch (e) {
      if (this.draft?.engine_id !== id) return;
      this.schemaError = (e as Error).message;
      this.schema = null;
    } finally {
      this.loadingSchema = false;
    }
  }

  /** Vorschau und Prüfung nach einer Änderung (FLAG-006/AK1, FLAG-009); in einem $effect rufen. */
  watch(): (() => void) | undefined {
    if (!this.draft || !this.schema) return;
    const preset = $state.snapshot(this.draft);
    const timer = setTimeout(async () => {
      try {
        this.preview = await transport.invoke<Preview>('command.preview', { preset });
        this.previewError = null;
      } catch (e) {
        this.previewError = (e as Error).message;
      }
      this.deviations = (await transport.invoke<Deviation[]>('presets.check', { preset }).catch(() => [])) ?? [];
    }, 120);
    return () => clearTimeout(timer);
  }

  /** Speichert; bei einem abgelehnten Namen bleiben die Eingaben stehen. */
  async save(): Promise<boolean> {
    if (!this.draft || this.standard) return false;
    this.saving = true;
    const id = this.draft.id;
    const r = await store.attempt(() => transport.invoke('presets.save', { preset: $state.snapshot(this.draft) }));
    this.saving = false;
    if (r === undefined) return false;
    this.base = content(this.draft);
    store.selectedPresetId = id;
    await store.refreshPresets();
    ui.say('Template gespeichert');
    return true;
  }

  openSaveAs() {
    if (!this.draft) return;
    this.saveAsError = null;
    this.saveAs = suggestSaveAs(this.draft, this.standard, store.allPresets());
  }

  async saveUnder(): Promise<ServerPreset | null> {
    if (!this.draft || !this.saveAs?.name.trim()) return null;
    const preset = savedAs($state.snapshot(this.draft) as ServerPreset, this.saveAs, crypto.randomUUID());
    const r = await store.attempt(() => transport.invoke('presets.save', { preset }));
    if (r === undefined) {
      this.saveAsError = store.error;
      store.error = null;
      return null;
    }
    this.saveAs = null;
    // Das Original bleibt, wie es gespeichert war (CMD-004/AK2).
    this.draft = null;
    await store.refreshPresets();
    store.selectedPresetId = preset.id;
    ui.say('Als eigenes Template gespeichert');
    return store.findPreset(preset.id) ?? preset;
  }

  async remove() {
    if (!this.draft) return;
    const id = this.draft.id;
    const r = await store.attempt(() => transport.invoke('presets.delete', { id }));
    if (r === undefined) return;
    this.draft = null;
    store.selectedPresetId = store.allPresets().find((p) => p.id !== id)?.id ?? null;
    await store.refreshPresets();
    ui.say('Template gelöscht');
  }

  // ---------- Werte ----------

  set(key: string, value: unknown) {
    if (this.draft) this.draft.settings.values[key] = value;
  }
  reset(key: string) {
    if (this.draft) delete this.draft.settings.values[key];
  }
  setModel(ref: string | null, entry: string | null) {
    if (!this.draft) return;
    this.draft.settings.model_ref = ref;
    if (entry) this.draft.settings.model_entry = entry;
    else delete this.draft.settings.model_entry;
  }
  /** GW-003/AK1: Der erste Name ist der Modellname, die übrigen gelten zusätzlich. */
  setFirstName(text: string) {
    if (this.draft) this.draft.aliases = aliasesFromText(`${text} ${aliasesText(this.draft.aliases?.slice(1))}`);
  }
  setMoreNames(text: string) {
    if (this.draft) this.draft.aliases = aliasesFromText(`${modelName(this.draft)} ${text}`);
  }

  envText(): string {
    const s = this.draft?.settings;
    return [...Object.entries(s?.env ?? {}).map(([k, v]) => `${k}=${v}`), ...Object.entries(s?.secret_env ?? {}).map(([k, n]) => `${k}=${SECRET}${n}`)].join('\n');
  }
  setEnv(text: string) {
    if (!this.draft) return;
    const env: Record<string, string> = {};
    const secret: Record<string, string> = {};
    for (const line of text.split('\n')) {
      const i = line.indexOf('=');
      if (i <= 0) continue;
      const name = line.slice(0, i).trim();
      const value = line.slice(i + 1);
      if (value.startsWith(SECRET)) secret[name] = value.slice(SECRET.length).trim();
      else env[name] = value;
    }
    this.draft.settings.env = env;
    this.draft.settings.secret_env = secret;
  }

  async resolve(path: string, resolution: unknown) {
    const updated = await store.attempt(() => transport.invoke<ServerPreset>('presets.resolve', { preset: $state.snapshot(this.draft), path, resolution }));
    if (updated) this.draft = updated;
  }

  /** Befehl oder Konfigurationsdatei übernehmen; bei einem Fehler bleiben die Werte (FLAG-010). */
  async parse(kind: 'command' | 'config', text: string): Promise<string | null> {
    if (!this.draft) return null;
    const engine_id = this.draft.engine_id;
    try {
      this.draft.settings =
        kind === 'command'
          ? await transport.invoke<ServerPreset['settings']>('command.parse', { engine_id, line: text })
          : await transport.invoke<ServerPreset['settings']>('config.parse', { engine_id, text, settings: $state.snapshot(this.draft.settings) });
      return null;
    } catch (e) {
      return (e as Error).message;
    }
  }

  /** FLAG-011/AK2: Befehl mit geheimen Werten, nur nach ausdrücklicher Bestätigung */
  async revealedLine(): Promise<string | null> {
    const p = await store.attempt(() => transport.invoke<Preview>('command.preview', { preset: $state.snapshot(this.draft), reveal: true }));
    return p?.line ?? null;
  }

  /** CMD-006, CMD-007: Export als Dateien zum Herunterladen */
  async exportAs(kind: ExportKind) {
    const result = await store.attempt(() => transport.invoke<Export>('presets.export', { preset: $state.snapshot(this.draft), kind }));
    if (!result) return;
    this.exportNotes = result.notes;
    for (const file of result.files) {
      const url = URL.createObjectURL(new Blob([file.content], { type: 'text/plain' }));
      const a = document.createElement('a');
      a.href = url;
      a.download = file.name;
      a.click();
      URL.revokeObjectURL(url);
    }
  }
}

function blank(): ServerPreset {
  // MDL-011/AK2: „Template anlegen“ im Katalog belegt Modell und Engine vor.
  const seed = store.presetSeed;
  store.presetSeed = null;
  return {
    id: crypto.randomUUID(),
    name: 'Neues Template',
    engine_id: seed?.engine_id ?? store.engines[0]?.id ?? '',
    settings: { model_ref: seed?.model_ref ?? null, model_entry: seed?.model_entry, values: {}, env: {}, raw_extra: [], secret_env: {} },
    schema_version_snapshot: '',
    updated_at: '',
  };
}

export const editor = new TemplateDraft();
