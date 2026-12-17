// Download-Aufträge in der Oberfläche (UI-007/AK2, START-003/AK7): Auswahl und Texte.
import { formatBytes } from './format';
import type { DownloadJob } from './types';

export function isActive(j: DownloadJob | null | undefined): j is DownloadJob & { state: 'running' | 'queued' } {
  return j?.state === 'running' || j?.state === 'queued';
}

/** laufender oder wartender Auftrag eines Eintrags, sonst der zuletzt gemeldete */
export function jobOf(jobs: DownloadJob[], entry: string): DownloadJob | null {
  const own = jobs.filter((j) => j.entry === entry);
  return own.find(isActive) ?? own[own.length - 1] ?? null;
}

export function progressOf(j: DownloadJob): { value: number; max: number } | null {
  if (j.bytes_total) return { value: j.bytes_done ?? 0, max: j.bytes_total };
  if (j.layers_total) return { value: j.layers_done ?? 0, max: j.layers_total };
  return null;
}

function eta(s: number): string {
  if (s < 60) return `${Math.round(s)} s`;
  const m = Math.floor(s / 60);
  return m < 60 ? `${m} min ${Math.round(s % 60)} s` : `${Math.floor(m / 60)} h ${m % 60} min`;
}

export function progressText(j: DownloadJob): string {
  const parts = [
    j.bytes_total
      ? `${formatBytes(j.bytes_done ?? 0)} von ${formatBytes(j.bytes_total)}`
      : j.layers_total
        ? `${j.layers_done ?? 0} von ${j.layers_total} Schichten`
        : j.message || (j.state === 'queued' ? 'wartet' : 'läuft'),
  ];
  if (j.speed_bps != null) parts.push(`${formatBytes(j.speed_bps)}/s`);
  if (j.eta_s != null) parts.push(`noch ${eta(j.eta_s)}`);
  return parts.join(' · ');
}
