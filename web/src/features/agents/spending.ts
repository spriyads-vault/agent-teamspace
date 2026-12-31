/** What agents cost. In pounds when the owner said what a model costs, and in
 *  tokens when not, because Teamspace does not guess prices. */
import type { Usage } from '../../api/Usage';
import type { UsageRow } from '../../api/UsageRow';
import type { Workspace } from '../../api/Workspace';

export interface Spent { cost: number; tokens: number }
const PENNY = 1000;
const none = (): Spent => ({ cost: 0, tokens: 0 });

export function spending(usage: Usage | undefined) {
  // The server says which month counts now, because its midnight may differ.
  const month = usage?.month ?? '';
  const total = none();
  const before = none();
  const byAgent: Record<string, Spent> = {};
  const byPerson: Record<string, Spent & { questions: number }> = {};
  let questions = 0;
  let finished = 0;
  const rows: UsageRow[] = [];
  for (const r of usage?.rows ?? []) {
    const to = r.day.startsWith(month) ? total : before;
    to.cost += r.cost;
    to.tokens += r.tokens;
    if (to === before) continue;
    rows.push(r);
    questions += r.runs;
    finished += r.finished;
    const a = (byAgent[r.agent] ??= none());
    a.cost += r.cost;
    a.tokens += r.tokens;
    const p = (byPerson[r.person_id] ??= { ...none(), questions: 0 });
    p.cost += r.cost;
    p.tokens += r.tokens;
    p.questions += r.runs;
  }
  return { total, before, byAgent, byPerson, questions, finished, rows };
}

const tokensText = (n: number) => (n >= 1_000_000 ? `${(n / 1_000_000).toFixed(1)}m tokens` : n >= 1000 ? `${Math.round(n / 1000)}k tokens` : `${n} tokens`);

/** "£31", or "40k tokens" when there is no price. */
export function money(s: Spent | undefined): string {
  if (!s || (s.cost === 0 && s.tokens === 0)) return '£0';
  if (s.cost === 0) return tokensText(s.tokens);
  const pounds = s.cost / PENNY / 100;
  return pounds >= 10 || Number.isInteger(pounds) ? `£${Math.round(pounds)}` : `£${pounds.toFixed(2)}`;
}
export const exact = (cost: number) => `£${(cost / PENNY / 100).toFixed(2)}`;
export const pounds = (cost: number) => cost / PENNY / 100;

export function limitOf(w: Workspace, agent: string): number {
  const limits = w.prefs['limits'];
  return limits && typeof limits === 'object' ? Number((limits as Record<string, unknown>)[agent] ?? 0) : 0;
}
