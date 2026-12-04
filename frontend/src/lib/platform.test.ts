import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';

function sources(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return sources(path);
    return /\.(ts|svelte)$/.test(name) && !name.includes('.test.') ? [path] : [];
  });
}

describe('DEV-001/AK3', () => {
  it('Oberfläche und Transportschicht enthalten keine Annahme über das Betriebssystem', () => {
    const forbidden = /\b(linux|win32|darwin|navigator\.platform|process\.platform)\b|\/proc\/|[A-Z]:\\\\/i;
    const offenders = sources(join(__dirname, '..')).filter((f) => forbidden.test(readFileSync(f, 'utf8')));
    expect(offenders).toEqual([]);
  });
});
