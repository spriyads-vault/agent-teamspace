/** Light, dark, or the same as the device. Also turns movement off. */
import { useSyncExternalStore } from 'react';

export type Theme = 'light' | 'dark' | 'system';
const watchers = new Set<() => void>();
const system = matchMedia('(prefers-color-scheme: dark)');

function read(): Theme {
  try {
    const t = localStorage.getItem('teamspace-theme');
    return t === 'light' || t === 'dark' ? t : 'system';
  } catch {
    return 'system';
  }
}
let theme = read();

const apply = () => {
  const dark = theme === 'dark' || (theme === 'system' && system.matches);
  document.documentElement.dataset['theme'] = dark ? 'dark' : 'light';
  watchers.forEach((f) => f());
};
system.addEventListener('change', apply);
apply();

export const setTheme = (t: Theme) => {
  theme = t;
  try {
    localStorage.setItem('teamspace-theme', t);
  } catch {
    // Private windows may refuse to save. The choice still works until closed.
  }
  apply();
};
const watch = (f: () => void) => {
  watchers.add(f);
  return () => watchers.delete(f);
};
export const useTheme = () => useSyncExternalStore(watch, () => theme);
export const useDark = () => useSyncExternalStore(watch, () => document.documentElement.dataset['theme'] === 'dark');

const CALM = 'teamspace-calm';
let calm = false;
try {
  calm = localStorage.getItem(CALM) === 'yes';
} catch {
  // The choice still works until the page closes.
}
const showCalm = () => {
  document.documentElement.dataset['calm'] = calm ? 'yes' : 'no';
  watchers.forEach((f) => f());
};
showCalm();
export const setCalm = (on: boolean) => {
  calm = on;
  try {
    localStorage.setItem(CALM, on ? 'yes' : 'no');
  } catch {
    // See above.
  }
  showCalm();
};
export const useCalm = () => useSyncExternalStore(watch, () => calm);
