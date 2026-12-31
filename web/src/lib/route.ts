/** The part of the address after `#/`. It says which screen is open. */
import { useSyncExternalStore } from 'react';

const watch = (f: () => void) => {
  addEventListener('hashchange', f);
  return () => removeEventListener('hashchange', f);
};

/** The address after `#/`, in parts. It never reaches the server. */
export const useRoute = () =>
  useSyncExternalStore(watch, () => location.hash).replace(/^#\/?/, '').split('/').filter(Boolean).map(decodeURIComponent);

export const go = (path: string) => {
  location.hash = `/${path}`;
};
/** For links that hold a one-time token: removes it from the address and history. */
export const goInstead = (path: string) => {
  history.replaceState(null, '', `#/${path}`);
  dispatchEvent(new HashChangeEvent('hashchange'));
};
