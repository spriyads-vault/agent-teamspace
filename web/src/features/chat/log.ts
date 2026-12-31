/** The messages on screen: how a new page joins them, and one changed message. */
import type { Message } from '../../api/Message';

/** `from` is the newest page they were made with. */
export interface Log { all: Message[]; from: Message[] | null; noMore: boolean }
/** How many messages the server gives at once. */
export const PAGE = 60;

/** Joins what we have with the newest page from the server. */
export function merge(old: Log, newest: Message[]): Log {
  // This is the whole room, so whatever is not in it was deleted.
  if (newest.length < PAGE) return { all: newest, from: newest, noMore: true };
  const first = newest[0]?.seq ?? 0;
  const before = old.all.filter((m) => m.seq < first);
  // A full page that touches nothing we have means messages in between were
  // missed. Start from the page, so that no gap is hidden.
  const gap = before.length > 0 && before.length === old.all.length;
  return gap ? { all: newest, from: newest, noMore: false } : { all: [...before, ...newest], from: newest, noMore: old.noMore };
}

/** Shows an edit at once, also in an older page that is not loaded again. */
export const replace = (log: Log, m: Message): Log => ({ ...log, all: log.all.map((x) => (x.id === m.id ? m : x)) });
export const remove = (log: Log, m: Message): Log =>
  m.replies > 0 ? replace(log, { ...m, body: '', deleted: true, mentions: [] }) : { ...log, all: log.all.filter((x) => x.id !== m.id) };
