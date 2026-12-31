/** Tells a person about what needs them: a short message in the app, and one
 *  from the browser when they look at something else. */
import { useEffect, useMemo, useRef } from 'react';
import type { Notice } from '../../api/Notice';
import { api } from '../../lib/client';
import { useGet } from '../../lib/live';

/** Which row of the settings page decides about each kind. */
const ROW: Record<string, string> = { mention: 'n1', message: 'n1', approval: 'n2', review: 'n3', conflict: 'n4' };

type Prefs = Record<string, unknown>;
export const wants = (prefs: Prefs, kind: string): boolean => {
  const news = prefs['news'];
  const places = news && typeof news === 'object' ? (news as Prefs)[ROW[kind] ?? ''] : undefined;
  return Array.isArray(places) ? places.includes('app') : true;
};
/** From 18:30 to 08:00 only an agent that waits for a yes may speak up. */
export function isQuiet(prefs: Prefs, kind: string, now = new Date()): boolean {
  const minutes = now.getHours() * 60 + now.getMinutes();
  return prefs['quiet'] === true && kind !== 'approval' && (minutes >= 18 * 60 + 30 || minutes < 8 * 60);
}

/** What the person has in front of them. News from there needs no message. */
let looking: readonly string[] = [];
export const lookAt = (links: readonly string[]) => { looking = links; };

export function useNotices(prefs: Prefs, say: (text: string) => void, open: (link: string) => void) {
  const { data } = useGet<Notice[]>('/notices', ['notices']);
  const seen = useRef<Set<string> | null>(null);
  const unread = useMemo(() => (data ?? []).filter((n) => !n.read), [data]);
  useEffect(() => {
    if (!data) return;
    const before = seen.current;
    seen.current = new Set(data.map((n) => n.id));
    // What was already there when the page opened is not news.
    if (!before) return;
    for (const n of data.filter((x) => !x.read && !before.has(x.id)).slice(0, 3)) {
      if (!wants(prefs, n.kind) || isQuiet(prefs, n.kind) || looking.includes(n.link)) continue;
      say(n.body ? `${n.title}: ${n.body}` : n.title);
      if (document.hidden && 'Notification' in window && Notification.permission === 'granted') {
        // The same tag replaces an older one, so a busy room makes one note.
        const note = new Notification(n.title, { body: n.body, tag: n.link });
        note.onclick = () => { window.focus(); open(n.link); note.close(); };
      }
    }
  }, [data, prefs, say, open]);
  useEffect(() => {
    document.title = unread.length > 0 ? `(${unread.length}) Teamspace` : 'Teamspace';
  }, [unread.length]);
  return { all: data ?? [], unread };
}

export const markRead = (link: string) => void api('POST', '/notices/read', { link }).catch(() => undefined);
