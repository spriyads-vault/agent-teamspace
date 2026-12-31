/** Checks when a person hears about something, and when not. */
import { describe, expect, it } from 'vitest';
import { isQuiet, wants } from './notices';

const at = (h: number, m = 0) => new Date(2026, 11, 30, h, m);

describe('notices', () => {
  it('follow what the person chose', () => {
    expect(wants({}, 'mention')).toBe(true);
    expect(wants({ news: { n1: ['email'] } }, 'mention')).toBe(false);
    expect(wants({ news: { n1: ['email'] } }, 'approval')).toBe(true);
  });
  it('stay quiet at night, unless an agent waits for a yes', () => {
    expect(isQuiet({ quiet: true }, 'mention', at(19))).toBe(true);
    expect(isQuiet({ quiet: true }, 'mention', at(7, 59))).toBe(true);
    expect(isQuiet({ quiet: true }, 'mention', at(8))).toBe(false);
    expect(isQuiet({ quiet: true }, 'approval', at(23))).toBe(false);
    expect(isQuiet({}, 'mention', at(23))).toBe(false);
  });
});
