/** How far a task is, on a line of five steps. */
import type { Desk } from '../shell/desk';

/** Five when it ended. While it works, a step for each thing it did, up to four. */
export function progress(d: Desk, run: string): number {
  const r = d.runs.find((x) => x.id === run);
  if (!r) return 0;
  return r.status === 'done' ? 5 : Math.min(4, Math.max(1, r.steps));
}
