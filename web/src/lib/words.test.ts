/** Checks the small helpers for text and time. */
import { describe, expect, it } from 'vitest';
import { ago, dueWord, inWords, join, list, mentioned, seconds, when, youFor } from './words';

describe('join', () => {
  it('puts words where they belong, and ignores a gap', () => {
    expect(join('Hello', { at: 5, text: ' you' })).toBe('Hello you');
    expect(join('Hello', { at: 0, text: 'Bye' })).toBe('Bye');
    expect(join('Hi', { at: 9, text: 'lost' })).toBe('Hi');
  });
});

describe('mentioned', () => {
  it('finds the first agent a message names', () => {
    expect(mentioned('Hey @Claude, and @grok', ['claude', 'grok'])).toBe('claude');
    expect(mentioned('mail me@claude.example', ['claude'])).toBeNull();
    expect(mentioned('@someone', ['claude'])).toBeNull();
  });
});

describe('time', () => {
  const now = new Date(2026, 11, 30, 10, 30);
  const at = (d: number, h: number, m = 0) => new Date(2026, 11, d, h, m).toISOString();
  it('says when, the way people do', () => {
    expect(when(at(30, 8, 14), now)).toBe('08:14');
    expect(when(at(29, 23, 59), now)).toBe('Yesterday');
    expect(when(at(28, 9), now)).toBe('Monday');
    expect(when(at(12, 9), now)).toBe('12 December');
  });
  it('says how long ago', () => {
    expect(ago(at(30, 10, 30), now)).toBe('Now');
    expect(ago(at(30, 10, 25), now)).toBe('5 minutes ago');
    expect(ago(at(30, 8, 30), now)).toBe('2 hours ago');
  });
  it('never says zero seconds', () => {
    expect(seconds(at(30, 10), at(30, 10))).toBe(1);
  });
});

describe('small words', () => {
  it('reads like a sentence', () => {
    expect(list(['Maya', 'Tom', 'Ines'])).toBe('Maya, Tom and Ines');
    expect(list(['Maya'])).toBe('Maya');
    expect([inWords(3), inWords(11)]).toEqual(['three', '11']);
    expect(youFor('Priya and Tom', 'Priya Raman')).toBe('You and Tom');
  });
});

describe('a due day', () => {
  it('is said in words that stay true', () => {
    const now = new Date(2026, 11, 30, 22);
    expect(['2026-12-29', '2026-12-30', '2026-12-31', '2027-01-02', '2027-01-20'].map((d) => dueWord(d, now)))
      .toEqual(['Overdue', 'Due today', 'Due tomorrow', 'Due Saturday', 'Due 20 January']);
  });
});
