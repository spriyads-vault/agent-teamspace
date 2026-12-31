/** Small helpers for text and time. */
import type { Event } from '../api/Event';

type Words = Extract<Event, { type: 'words' }>;

/**
 * Adds words that just arrived to the text so far. `at` is where they belong.
 * If some were missed, the old text stays; the finished message has it all.
 */
export function join(old: string, w: Pick<Words, 'at' | 'text'>): string {
  return w.at <= old.length ? old.slice(0, w.at) + w.text : old;
}

/** Finds the agent a message is addressed to: the first one it names. */
export function mentioned(text: string, agents: readonly string[]): string | null {
  const found = [...text.toLowerCase().matchAll(/(?:^|[\s(])@([a-z]+)\b/g)].map((m) => m[1]);
  return found.find((f) => f !== undefined && agents.includes(f)) ?? null;
}

const DAY = 86_400_000;
const midnight = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
/** Whole days between two moments, by the calendar. */
export const daysBetween = (from: Date, to: Date) => Math.round((midnight(to) - midnight(from)) / DAY);

/** A date such as `2026-12-30`, in this person's own time zone. */
export const dayOf = (text: string) => {
  const [y = 0, m = 1, d = 1] = text.split('-').map(Number);
  return new Date(y, m - 1, d);
};
/** Today as `2026-12-30`, in this person's own time zone. */
export const today = (n = new Date()) => `${n.getFullYear()}-${String(n.getMonth() + 1).padStart(2, '0')}-${String(n.getDate()).padStart(2, '0')}`;
export const clock = (d: Date) => `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`;
export const weekday = (d: Date) => d.toLocaleDateString('en-GB', { weekday: 'long' });
export const monthName = (d: Date) => d.toLocaleDateString('en-GB', { month: 'long' });
/** "30 December" */
export const longDay = (d: Date) => `${d.getDate()} ${monthName(d)}`;

/** "08:14" today, then "Yesterday", then "Monday", then "12 December". */
export function when(iso: string, now = new Date()): string {
  const d = new Date(iso);
  const days = daysBetween(d, now);
  if (days <= 0) return clock(d);
  if (days === 1) return 'Yesterday';
  return days < 7 ? weekday(d) : longDay(d);
}

/** "Due today", "Due Friday" or "Overdue", so that yesterday's "today" never stays. */
export function dueWord(on: string, now = new Date()): string {
  const d = dayOf(on);
  const days = daysBetween(now, d);
  if (days < 0) return 'Overdue';
  return `Due ${days === 0 ? 'today' : days === 1 ? 'tomorrow' : days < 7 ? weekday(d) : longDay(d)}`;
}

/** "Today, 10:14" */
export function whenLong(iso: string, now = new Date()): string {
  const d = new Date(iso);
  return `${daysBetween(d, now) <= 0 ? 'Today' : when(iso, now)}, ${clock(d)}`;
}

/** "Now", "5 minutes ago", "2 hours ago", then the day. */
export function ago(iso: string, now = new Date()): string {
  const minutes = Math.floor((now.getTime() - Date.parse(iso)) / 60_000);
  if (minutes < 2) return 'Now';
  if (minutes < 60) return `${minutes} minutes ago`;
  if (minutes < 24 * 60) {
    const h = Math.floor(minutes / 60);
    return h === 1 ? '1 hour ago' : `${h} hours ago`;
  }
  return when(iso, now);
}

export const seconds = (from: string, to: string) => Math.max(1, Math.round((Date.parse(to) - Date.parse(from)) / 1000));

const NUMBERS = ['no', 'one', 'two', 'three', 'four', 'five', 'six', 'seven', 'eight', 'nine', 'ten'];
/** "three" up to ten, then "11". */
export const inWords = (n: number) => NUMBERS[n] ?? String(n);
export const capital = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);
export const plural = (n: number, one: string, many = `${one}s`) => (n === 1 ? one : many);
export const firstName = (name: string) => name.split(' ')[0] ?? name;
/** "Maya, Tom and Ines" */
export const list = (names: readonly string[]) =>
  names.length > 1 ? `${names.slice(0, -1).join(', ')} and ${names[names.length - 1] ?? ''}` : (names[0] ?? '');
/** Says "you" where a text names the person who reads it. */
export const youFor = (text: string, name: string) => text.replace(firstName(name), 'You');
export const percent = (part: number, whole: number) => (whole > 0 ? Math.round((part / whole) * 100) : 0);
