// @vitest-environment jsdom
import { describe, expect, it } from 'vitest';
import { store } from './store.svelte';

describe('Hinweise mit Zeitstempel', () => {
  it('merkt die Erstellungszeit und ersetzt einen gleichlautenden Hinweis', () => {
    store.notices = [];
    const before = Date.now();
    store.addNotice('Cache geleert');
    expect(store.notices).toHaveLength(1);
    expect(store.notices[0].text).toBe('Cache geleert');
    expect(store.notices[0].at).toBeGreaterThanOrEqual(before);
    expect(store.notices[0].at).toBeLessThanOrEqual(Date.now());

    store.addNotice('Anderer Hinweis');
    store.addNotice('Cache geleert');
    expect(store.notices.map((n) => n.text)).toEqual(['Anderer Hinweis', 'Cache geleert']);
  });

  it('behält höchstens fünf Hinweise', () => {
    store.notices = [];
    for (let i = 1; i <= 7; i++) store.addNotice(`Hinweis ${i}`);
    expect(store.notices.map((n) => n.text)).toEqual(['Hinweis 3', 'Hinweis 4', 'Hinweis 5', 'Hinweis 6', 'Hinweis 7']);
  });
});