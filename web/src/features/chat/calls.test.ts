/** Checks who can be called, and that a name is found at the cursor. */
import { describe, expect, it } from 'vitest';
import type { Person } from '../../api/Person';
import { callable, typing } from './calls';

const person = (id: string, name: string) => ({ id, name, face: 1 }) as Person;

describe('calling people', () => {
  it('finds the name at the cursor, not only at the end', () => {
    expect(typing('ask @ma about it', 7)).toEqual({ from: 4, name: 'ma' });
    expect(typing('ask @ma about it', 16)).toBeNull();
    expect(typing('write to jo@company', 19)).toBeNull();
    expect(typing('@', 1)).toEqual({ from: 0, name: '' });
  });
  it('shows full names when two people share the first', () => {
    const all = callable([person('1', 'Maya Chen'), person('2', 'Maya Odell'), person('3', 'Tom Reed')], ['claude'], true);
    expect(all.map((c) => c.label)).toEqual(['Maya Chen', 'Maya Odell', 'Tom', 'claude', 'everyone']);
    expect(new Set(all.map((c) => c.key)).size).toBe(5);
  });
});
