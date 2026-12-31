/** Keeps the screen up to date: one saved copy of each answer, loaded again when the server says it changed. */
import { useEffect, useSyncExternalStore } from 'react';
import type { Event } from '../api/Event';
import { api, messageOf, onWritten } from './client';
import { forgetKept } from './kept';
import { join } from './words';

type Topic = Exclude<Event['type'], 'words'>;
type Note = Event | { type: 'hello' } | { type: 'reload' };

/** One saved answer from the server, shared by every part of the screen. */
interface Entry {
  data: unknown;
  error: string | null;
  topics: readonly Topic[];
  users: number;
  loading: boolean;
  again: boolean;
}

const entries = new Map<string, Entry>();
const words = new Map<string, string>();
const watchers = new Set<() => void>();
/** The stream is open, so news arrives by itself. */
let open = false;
/** What people are told. A short break is normal and not worth a word. */
let online = true;

const changed = () => watchers.forEach((f) => f());
const watch = (f: () => void) => {
  watchers.add(f);
  return () => watchers.delete(f);
};

async function load(path: string) {
  const e = entries.get(path);
  if (!e) return;
  // News during a load means the answer may already be old, so load once more.
  if (e.loading) {
    e.again = true;
    return;
  }
  const next: Entry = { ...e, loading: true, again: false };
  entries.set(path, next);
  try {
    next.data = await api('GET', path);
    next.error = null;
  } catch (err) {
    next.error = messageOf(err);
  }
  const now = entries.get(path);
  if (now !== next) return;
  entries.set(path, { ...next, loading: false });
  changed();
  if (next.again) void load(path);
}

/** Loads matching answers again if they are on screen, and forgets the rest. */
export const refresh = (match: (path: string, e: Entry) => boolean) => {
  for (const [path, e] of entries) {
    if (e.users > 0 && match(path, e)) void load(path);
    else if (e.users === 0) entries.delete(path);
  }
};

/** Reads from the server, and reads again when one of the topics changes. */
export function useGet<T>(path: string | null, topics: readonly Topic[]): { data: T | undefined; error: string | null } {
  const entry = useSyncExternalStore(watch, () => (path === null ? undefined : entries.get(path)));
  const key = topics.join();
  useEffect(() => {
    if (path === null) return;
    const topics = key.split(',') as Topic[];
    const old = entries.get(path);
    // Changed in place: a load that is still running must find its own entry.
    if (old) {
      old.users += 1;
      old.topics = [...new Set([...old.topics, ...topics])];
    } else {
      entries.set(path, { data: undefined, error: null, loading: false, again: false, topics, users: 1 });
    }
    void load(path);
    return () => {
      const e = entries.get(path);
      if (e) e.users -= 1;
    };
  }, [path, key]);
  return { data: entry?.data as T | undefined, error: entry?.error ?? null };
}

/** Once a run is over, its words are in the message. */
export const dropWords = (run: string) => words.delete(run);

/** The words of an answer that is still being written. */
export const useWords = (run: string) => useSyncExternalStore(watch, () => words.get(run) ?? '');
export const useOnline = () => useSyncExternalStore(watch, () => online);

function hear(n: Note) {
  switch (n.type) {
    case 'hello':
    case 'reload':
      online = true;
      open = true;
      refresh(() => true);
      changed();
      return;
    case 'words':
      words.set(n.run, join(words.get(n.run) ?? '', n));
      changed();
      return;
    case 'message':
    case 'run': {
      // Only what shows this room, or a list of all rooms, needs to load.
      const aboutRoom = (p: string) => !/^\/(rooms|runs)[/?]/.test(p) || p.includes(n.room) || (n.type === 'run' && p.includes(n.run));
      refresh((p, e) => e.topics.includes(n.type) && aboutRoom(p));
      return;
    }
    default:
      refresh((_, e) => e.topics.includes(n.type));
  }
}

/** Keeps the live connection open. Returns a function that ends it. */
export function connect(): () => void {
  let source: EventSource | null = null;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let wait = 1000;
  const start = () => {
    source = new EventSource('/api/live');
    source.onmessage = (m: MessageEvent<string>) => {
      wait = 1000;
      hear(JSON.parse(m.data) as Note);
    };
    source.onerror = () => {
      source?.close();
      open = false;
      // The browser hides why it closed. If this person was signed out, this
      // request says so, and the page shows the log in form.
      if (wait > 1000) void api('GET', '/me').catch(() => undefined);
      // The server ends each connection after a few minutes on purpose, so a
      // quick return is normal. Random waits stop everyone returning at once.
      const pause = wait * (0.3 + Math.random() * 0.7);
      if (wait > 2000 && online) {
        online = false;
        changed();
      }
      wait = Math.min(wait * 2, 30_000);
      timer = setTimeout(start, pause);
    };
  };
  start();
  // Without the stream, a change we made ourselves would not show.
  const off = onWritten(() => { if (!open) refresh(() => true); });
  return () => {
    off();
    clearTimeout(timer);
    forgetKept();
    source?.close();
    entries.clear();
    words.clear();
  };
}
