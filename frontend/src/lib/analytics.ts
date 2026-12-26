// Anzeige- und Exporthelfer für die lokale Statistik (STAT-004).
import type { AnalyticsExport, AnalyticsRange, RequestOutcome } from './types';

const intFmt = new Intl.NumberFormat('de-DE');
const dec1Fmt = new Intl.NumberFormat('de-DE', { maximumFractionDigits: 1, minimumFractionDigits: 1 });
const dec2Fmt = new Intl.NumberFormat('de-DE', { maximumFractionDigits: 2, minimumFractionDigits: 2 });

/** Ganze Zahl kompakt für Kacheln und Diagramm-Achsen (z. B. 12,4 Tsd., 1,2 Mio.). */
export function formatCompact(n: number): string {
  if (!Number.isFinite(n)) return '–';
  if (n >= 1_000_000) return `${dec1Fmt.format(n / 1_000_000)} Mio.`;
  if (n >= 10_000) return `${dec1Fmt.format(n / 1_000)} Tsd.`;
  return intFmt.format(Math.round(n));
}

export function formatInt(n: number | null | undefined): string {
  if (n === null || n === undefined || !Number.isFinite(n)) return '–';
  return intFmt.format(Math.round(n));
}

export function formatMs(ms: number | null | undefined): string {
  if (ms === null || ms === undefined || !Number.isFinite(ms)) return '–';
  if (ms >= 60_000) return `${dec1Fmt.format(ms / 60_000)} min`;
  if (ms >= 1_000) return `${dec1Fmt.format(ms / 1_000)} s`;
  return `${Math.round(ms)} ms`;
}

export function formatTps(tps: number | null | undefined): string {
  if (tps === null || tps === undefined || !Number.isFinite(tps) || tps <= 0) return '–';
  return `${dec1Fmt.format(tps)} Tok/s`;
}

export function formatPct(pct: number | null | undefined): string {
  if (pct === null || pct === undefined || !Number.isFinite(pct)) return '–';
  return `${dec1Fmt.format(pct)} %`;
}

export function formatRuntime(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds <= 0) return '0 s';
  const total = Math.round(seconds);
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  if (h > 0) return m > 0 ? `${h} h ${m} min` : `${h} h`;
  if (m > 0) return s > 0 && m < 10 ? `${m} min ${s} s` : `${m} min`;
  return `${s} s`;
}

export function formatEnergy(wh: number): string {
  if (!Number.isFinite(wh) || wh <= 0) return '0 Wh';
  if (wh >= 1000) return `${dec2Fmt.format(wh / 1000)} kWh`;
  if (wh >= 10) return `${dec1Fmt.format(wh)} Wh`;
  return `${dec2Fmt.format(wh)} Wh`;
}

export function formatBucketTime(bucketMs: number, range: AnalyticsRange): string {
  const d = new Date(bucketMs);
  if (range === '24h') {
    return d.toLocaleTimeString('de-DE', { hour: '2-digit', minute: '2-digit' });
  }
  return d.toLocaleDateString('de-DE', { day: '2-digit', month: '2-digit' });
}

export function formatClock(atMs: number): string {
  const d = new Date(atMs);
  return d.toLocaleString('de-DE', {
    day: '2-digit',
    month: '2-digit',
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
  });
}

export function outcomeLabel(outcome: RequestOutcome): string {
  switch (outcome) {
    case 'ok':
      return 'OK';
    case 'error':
      return 'Fehler';
    case 'aborted':
      return 'Abgebrochen';
    case 'rejected':
      return 'Abgewiesen';
  }
}

/** Anzeige für die protokollierte Absender-Kennung (`RequestRecord.client`, STAT-001/AK1). */
export function clientLabel(client: string | null | undefined): string {
  switch (client) {
    case 'pi':
      return 'pi';
    case 'paperclip':
      return 'Paperclip';
    case 'curl':
      return 'curl';
    case 'openai':
      return 'OpenAI';
    case 'anthropic':
      return 'Anthropic';
    case 'other':
      return 'Sonstiger';
    default:
      return '–';
  }
}

/** Anzeige für die protokollierte Anfrageart (`RequestRecord.request_kind`, STAT-001/AK1).
 * Bei Werkzeug-Anfragen nennt sie zusätzlich die Anzahl der Werkzeuge und ob die
 * Anfrage eine Fortsetzung nach einem Werkzeug-Ergebnis ist. */
export function requestKindLabel(
  kind: string | null | undefined,
  toolCount?: number | null,
): string {
  const toolsSuffix =
    toolCount !== null && toolCount !== undefined ? ` · ${toolCount} Werkzeuge` : ' · Werkzeuge';
  switch (kind) {
    case 'chat':
      return 'Chat';
    case 'chat_tools':
      return `Chat${toolsSuffix}`;
    case 'chat_tools_followup':
      return `Chat${toolsSuffix} · Fortsetzung`;
    case 'structured':
      return 'Strukturiert';
    case 'completion':
      return 'Vervollständigung';
    case 'responses':
      return 'Antworten';
    case 'responses_tools':
      return `Antworten${toolsSuffix}`;
    case 'responses_tools_followup':
      return `Antworten${toolsSuffix} · Fortsetzung`;
    case 'messages':
      return 'Nachrichten';
    case 'messages_tools':
      return `Nachrichten${toolsSuffix}`;
    case 'embeddings':
      return 'Einbettung';
    default:
      return '–';
  }
}

/** Lädt einen lokal erzeugten JSON- oder CSV-Export ohne Netzverbindung herunter. */
export function downloadExport(exp: AnalyticsExport): void {
  const blob = new Blob([exp.content], { type: exp.mime });
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = exp.filename;
  document.body.appendChild(a);
  a.click();
  a.remove();
  URL.revokeObjectURL(url);
}
