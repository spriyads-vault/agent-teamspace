/** The figures that more than one screen shows, worked out in one place. */
import type { Item } from '../../api/Item';
import type { Record as WorkRecord } from '../../api/Record';
import type { Report } from '../../ui/charts';
import { capital, dayOf, daysBetween, percent, weekday } from '../../lib/words';
import { ofKind } from './desk';

export interface DayCount { day: Date; merged: number }

/** Changes merged on each of the last `days` days, oldest first. */
export function mergedByDay(items: readonly Item[], days: number, now = new Date()): DayCount[] {
  const merged = items.filter((i) => i.kind === 'change' && i.state === 'merged' && i.closed_at);
  return Array.from({ length: days }, (_, n) => {
    const day = new Date(now.getFullYear(), now.getMonth(), now.getDate() - (days - 1 - n));
    return { day, merged: merged.filter((i) => daysBetween(new Date(i.closed_at ?? 0), day) === 0).length };
  });
}
export const sum = (all: readonly DayCount[]) => all.reduce((n, d) => n + d.merged, 0);

export function code(items: readonly Item[], now = new Date()) {
  const recent = (iso: string | null, days: number) => iso !== null && daysBetween(new Date(iso), now) < days;
  const week = mergedByDay(items, 7, now);
  const before = sum(mergedByDay(items, 14, now)) - sum(week);
  const open = items.filter((i) => i.kind === 'change' && i.state === 'open');
  const issues = items.filter((i) => i.kind === 'issue');
  return {
    week, merged: sum(week), more: sum(week) - before, open,
    needReviewer: open.filter((i) => i.waits_for === 'Needs a reviewer'),
    closed: issues.filter((i) => i.state === 'closed' && recent(i.closed_at, 7)).length,
    opened: issues.filter((i) => recent(i.created_at, 7)).length,
    issues,
  };
}
/** "4 more than last week" */
export const compared = (more: number, than: string) => (more === 0 ? `Same as ${than}` : `${Math.abs(more)} ${more > 0 ? 'more' : 'fewer'} than ${than}`);

export function outreach(work: readonly WorkRecord[], now = new Date()) {
  const all = ofKind(work, 'contact').map((r) => ({ ...r.work, day: dayOf(r.work.on) }));
  const month = all.filter((c) => c.stage !== 'planned' && c.day.getMonth() === now.getMonth() && c.day.getFullYear() === now.getFullYear());
  const accepted = month.filter((c) => c.stage === 'accepted');
  const pending = month.filter((c) => c.stage === 'sent');
  const planned = all.filter((c) => c.stage === 'planned').sort((a, b) => a.day.getTime() - b.day.getTime());
  const names = [...new Set(month.map((c) => c.group))];
  const groups = names.map((name) => {
    const mine = month.filter((c) => c.group === name);
    const yes = mine.filter((c) => c.stage === 'accepted').length;
    return { name, sent: mine.length, accepted: yes, part: percent(yes, mine.length) };
  }).sort((a, b) => b.part - a.part || b.sent - a.sent);
  // One point for every day on which something was sent.
  const days = [...new Set(month.map((c) => c.on))].sort();
  const reports: Report[] = days.map((on) => ({
    day: dayOf(on),
    sent: month.filter((c) => c.on <= on).length,
    accepted: accepted.filter((c) => (c.accepted_on ?? c.on) <= on).length,
  }));
  return { month, accepted, pending, planned, groups, reports, old: pending.filter((c) => daysBetween(c.day, now) > 14).length };
}

export function agreements(work: readonly WorkRecord[]) {
  const all = ofKind(work, 'agreement');
  const at = (...stages: string[]) => all.filter((r) => stages.includes(r.work.stage));
  return { all, ours: at('draft'), theirs: at('sent', 'opened'), signed: at('signed') };
}

export function goalPoints(work: readonly WorkRecord[]) {
  return ofKind(work, 'point').map((r) => ({ day: dayOf(r.work.on), value: r.work.value })).sort((a, b) => a.day.getTime() - b.day.getTime());
}

/** "Thu 24", and "Thursday" shortened to three letters for small charts. */
export const shortWeekday = (d: Date) => weekday(d).slice(0, 3);
/** "Active cafés" from "active cafés". */
export const unitTitle = (unit: string) => (unit ? capital(unit) : 'Goal');
