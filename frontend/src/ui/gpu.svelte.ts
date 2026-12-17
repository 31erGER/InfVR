// Welche GPU die Startseite zeigt: die gewählte, sonst die mit dem größten Speicher. So steht
// neben einer Grafikkarte nicht zuerst der Grafikteil des Prozessors.
import type { GpuSample } from '../lib/types';

export const gpuChoice = $state<{ index: number | null }>({ index: null });

export function chosenGpu(gpus: GpuSample[]): GpuSample | null {
  const own = gpus.find((g) => g.index === gpuChoice.index);
  if (own) return own;
  return gpus.reduce<GpuSample | null>((best, g) => ((g.vram_total_bytes ?? 0) > (best?.vram_total_bytes ?? -1) ? g : best), null);
}
