import { describe, expect, it } from 'vitest';
import { formatNoticeTime } from './format';

describe('formatNoticeTime', () => {
  it('zeigt heute nur die Uhrzeit mit Sekunden', () => {
    const now = new Date(2026, 11, 23, 15, 42, 10).getTime();
    const at = new Date(2026, 11, 23, 9, 8, 7).getTime();
    expect(formatNoticeTime(at, now)).toBe('09:08:07');
  });

  it('zeigt an einem anderen Tag Datum und Uhrzeit', () => {
    const now = new Date(2026, 11, 23, 15, 42, 10).getTime();
    const at = new Date(2026, 11, 20, 14, 30, 0).getTime();
    expect(formatNoticeTime(at, now)).toBe(new Date(at).toLocaleString('de-DE', { dateStyle: 'medium', timeStyle: 'short' }));
  });
});