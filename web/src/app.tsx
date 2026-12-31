/** Decides what to show: the log in form, the app, or a problem. */
import { useCallback, useEffect, useState } from 'react';
import type { Setup } from './api/Setup';
import type { Start } from './api/Start';
import { Auth } from './features/auth/auth';
import { Shell } from './features/shell/shell';
import { ApiError, api, messageOf, onSignedOut } from './lib/client';
import { connect, useGet } from './lib/live';
import { useRoute } from './lib/route';
import { Logo } from './ui/robot';

type State = { is: 'loading' } | { is: 'out'; setup: Setup } | { is: 'in' } | { is: 'broken'; why: string };

export function App() {
  const [state, setState] = useState<State>({ is: 'loading' });
  const [first] = useRoute();

  const look = useCallback(async () => {
    try {
      await api('GET', '/me');
      setState({ is: 'in' });
    } catch (e) {
      if (e instanceof ApiError && e.status === 401) {
        try {
          setState({ is: 'out', setup: await api<Setup>('GET', '/setup') });
          return;
        } catch (e2) {
          setState({ is: 'broken', why: messageOf(e2) });
          return;
        }
      }
      setState({ is: 'broken', why: messageOf(e) });
    }
  }, []);

  useEffect(() => {
    // Checking the session is the first thing the page does.
    // eslint-disable-next-line react-hooks/set-state-in-effect
    void look();
  }, [look]);
  useEffect(() => {
    if (state.is !== 'in') return;
    const off = onSignedOut(() => void look());
    return () => void off();
  }, [state.is, look]);

  if (state.is === 'loading') return <div className="middle" aria-busy="true"><Logo size={40} /></div>;
  if (state.is === 'broken') {
    return <div className="middle"><Logo size={40} /><p role="alert">{state.why}</p><button type="button" className="quiet" onClick={() => void look()}>Try again</button></div>;
  }
  // An invite or reset link works even when someone is signed in here.
  if (state.is === 'out' || first === 'invite' || first === 'reset') {
    return <Auth setup={state.is === 'out' ? state.setup : null} onIn={() => void look()} />;
  }
  return <SignedIn />;
}

function SignedIn() {
  useEffect(() => connect(), []);
  const { data, error } = useGet<Start>('/me', ['people', 'notices']);
  if (data) return <Shell start={data} />;
  return <div className="middle"><Logo size={40} />{error && <p role="alert">{error}</p>}</div>;
}
