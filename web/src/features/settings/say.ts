/** A short word that something was saved. It leaves by itself. */
import { createContext, useCallback, useContext, useEffect, useRef, useState } from 'react';
import type { Start } from '../../api/Start';
import { api, messageOf } from '../../lib/client';
import { useDesk } from '../shell/desk';

export const SayContext = createContext<(text: string) => void>(() => undefined);
export const useSay = () => useContext(SayContext);

export function useSaid() {
  const [said, setSaid] = useState('');
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const say = useCallback((text: string) => {
    setSaid(text);
    clearTimeout(timer.current);
    if (text) timer.current = setTimeout(() => setSaid(''), 4500);
  }, []);
  useEffect(() => () => clearTimeout(timer.current), []);
  return { said, say };
}

type Prefs = Start['mine']['prefs'];
/** Your own choices, or the whole company's. Each change is saved at once. */
export function usePrefs(whose: 'mine' | 'company') {
  const { start } = useDesk();
  const say = useSay();
  const saved = whose === 'mine' ? start.mine.prefs : start.workspace.prefs;
  // What was just pressed shows at once, until the server's answer arrives.
  const [ahead, setAhead] = useState<{ from: Prefs; to: Prefs } | null>(null);
  const prefs = ahead && ahead.from === saved ? ahead.to : saved;
  const put = (change: Prefs, word = 'Saved') => {
    const to = { ...prefs, ...change };
    setAhead({ from: saved, to });
    // Only the change is sent, so two people cannot undo each other.
    api('PUT', whose === 'mine' ? '/me/prefs' : '/workspace/prefs', change).then(() => say(word), (e: unknown) => { setAhead(null); say(messageOf(e)); });
  };
  return { prefs, put };
}
export const record = (v: unknown): Record<string, unknown> => (v !== null && typeof v === 'object' ? (v as Record<string, unknown>) : {});
export const words = (v: unknown, other = '') => (typeof v === 'string' ? v : other);
