import { describe, expect, it } from 'vitest';
import { contextText } from './format';
import type { EffectiveContext } from '../lib/types';

const ctx = (over: Partial<EffectiveContext> = {}): EffectiveContext => ({
  min_tokens: 100000,
  max_tokens: 100000,
  slots: 1,
  source: '/slots',
  note: null,
  available: true,
  ...over,
});

describe('contextText (UI-008/AK6)', () => {
  it('zeigt die gemeldete Länge eines Slots', () => {
    expect(contextText(ctx())).toBe('100.000 Token');
  });

  it('zeigt bei mehreren Slots den Wert je Slot', () => {
    expect(contextText(ctx({ slots: 2 }))).toBe('100.000 Token je Slot (2 Slots)');
  });

  it('zeigt bei unterschiedlichen Slots den Bereich', () => {
    expect(contextText(ctx({ min_tokens: 32768, max_tokens: 65536, slots: 2 }))).toBe(
      '32.768–65.536 Token je Slot (2 Slots)',
    );
  });

  it('zeigt „nicht verfügbar“ ohne Meldung der Engine', () => {
    expect(contextText(null)).toBe('nicht verfügbar');
    expect(contextText(ctx({ available: false, min_tokens: null, max_tokens: null }))).toBe(
      'nicht verfügbar',
    );
  });
});
