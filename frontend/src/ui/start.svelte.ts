// Ein Template starten (UI-009/AK4): Endet dafür ein laufender Server, fragt die Oberfläche
// vorher. Die Rückfrage zeichnet der Rahmen einmal, gleich woher der Start kommt.
import { isRunning, store } from '../lib/store.svelte';
import type { ServerPreset } from '../lib/types';

class Starter {
  /** wartet auf die Antwort; `target`: zugleich Ziel des festen Modellnamens (UI-006/AK2) */
  pending = $state<{ preset: ServerPreset; target: boolean } | null>(null);

  start(preset: ServerPreset, target = false) {
    if (isRunning(store.state) && !store.isActive(preset)) this.pending = { preset, target };
    else void this.run(preset, target);
  }

  confirm() {
    const p = this.pending;
    this.pending = null;
    if (p) void this.run(p.preset, p.target);
  }

  cancel() {
    this.pending = null;
  }

  private async run(preset: ServerPreset, target: boolean) {
    if (target) await store.setTarget(preset.id, true);
    else await store.startPreset(preset);
  }
}

export const starter = new Starter();

/** Name dessen, was gerade läuft, für Rückfragen */
export function runningName(): string {
  return store.findPreset(store.run?.preset_id)?.name ?? store.run?.label ?? 'der laufende Server';
}
