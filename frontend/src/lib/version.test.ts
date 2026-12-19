import { describe, expect, it } from 'vitest';
import { fullVersion, modeLabel, shortVersion } from './version';

describe('version', () => {
  it('DIST-022/AK3: bildet Kurz- und Vollform aus Version, optionaler Bau-Revision und Betriebsart', () => {
    expect(shortVersion(null)).toBe('');
    expect(shortVersion({ version: '0.2.0' })).toBe('v0.2.0');
    expect(shortVersion({ version: 'v0.2.0' })).toBe('v0.2.0');

    expect(fullVersion({ version: '0.2.0', build: '0708cdf', mode: 'server', container: false })).toBe(
      'InfVR 0.2.0 (0708cdf) · Server-Modus',
    );
    expect(fullVersion({ version: '0.2.0', mode: 'server', container: true })).toBe('InfVR 0.2.0 · Server-Modus · Container');
    expect(fullVersion({ version: '0.2.0', build: '', mode: 'desktop', container: false })).toBe('InfVR 0.2.0 · Desktop');
    expect(modeLabel('dev')).toBe('Entwicklungsmodus');
  });
});
