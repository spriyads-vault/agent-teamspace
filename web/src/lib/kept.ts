/** Keeps what people typed but did not send yet. */
import { useCallback, useState } from 'react';

/** What people typed but did not save yet. It survives leaving the part of the
 *  page that shows it, but not closing the tab or signing out. */
const kept = new Map<string, unknown>();

export function useKept<T>(name: string, empty: T): [T, (v: T | ((old: T) => T)) => void] {
  const read = useCallback(() => (kept.has(name) ? (kept.get(name) as T) : empty), [name, empty]);
  const [value, setValue] = useState<T>(read);
  // Changes the map first. A request may end after this part of the page is
  // gone, and then React no longer runs anything for it.
  const keep = useCallback((v: T | ((old: T) => T)) => {
    const next = typeof v === 'function' ? (v as (old: T) => T)(read()) : v;
    if (next === empty) kept.delete(name);
    else kept.set(name, next);
    setValue(() => next);
  }, [name, empty, read]);
  return [value, keep];
}

export const forgetKept = () => kept.clear();
