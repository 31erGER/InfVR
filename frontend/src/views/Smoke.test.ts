// @vitest-environment jsdom
import { render, screen } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';

vi.mock('../lib/transport', () => ({ transport: { subscribe: () => () => {}, invoke: async () => null } }));

const { store } = await import('../lib/store.svelte');
const { default: Smoke } = await import('./Smoke.svelte');

describe('Smoke-Test', () => {
  it('SMK-001/AK5: ohne bereiten Server gesperrt', () => {
    store.state = { state: 'starting', pid: 1, started_at_ms: 0, stage: '' };
    render(Smoke);
    expect((screen.getByText('Senden') as HTMLButtonElement).disabled).toBe(true);
    expect((screen.getByLabelText('Test-Prompt') as HTMLInputElement).disabled).toBe(true);
  });

  it('SMK-001/AK5: bei bereitem Server freigegeben', () => {
    store.state = { state: 'ready', pid: 1, started_at_ms: 0, endpoint_url: 'http://127.0.0.1:8000' };
    render(Smoke);
    expect((screen.getByText('Senden') as HTMLButtonElement).disabled).toBe(false);
  });
});
