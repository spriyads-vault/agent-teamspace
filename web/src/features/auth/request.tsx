/** Asking for an invite, for a new team or to join one that is here already. */
import { useState } from 'react';
import { api } from '../../lib/client';
import { go } from '../../lib/route';
import { Area, Choice, Field, Wrong, useWork } from '../../ui/controls';
import type { Frame } from './auth';
import { Big, EMAIL_HELP, isEmail, Screen, useFrame } from './parts';

export function RequestInvite({ onFrame }: { onFrame: (f: Frame) => void }) {
  const [join, setJoin] = useState(false);
  const [email, setEmail] = useState('');
  const [company, setCompany] = useState('');
  const [why, setWhy] = useState('');
  const [sent, setSent] = useState(false);
  const [wrong, setWrong] = useState<{ email?: string; company?: string }>({});
  const { busy, error, work } = useWork();
  useFrame(onFrame, { preview: sent ? null : { is: 'work' }, corner: sent ? null : 'login' });
  if (sent) {
    return (
      <Screen
        title={join ? 'Your team has your request' : 'You are on the list'} after="Teamspace is open source, so you can also run it on your own server today." onSubmit={() => go('login')}
        lead={join ? `An owner or admin will say yes or no. We will email you at ${email}.` : `We invite teams in small groups. We will email you at ${email} when it is your turn.`}
      >
        <button type="submit" className="alt">Back to log in</button>
      </Screen>
    );
  }
  const send = () => {
    const found = {
      ...(isEmail(email) ? {} : { email: EMAIL_HELP }),
      ...(company.trim() ? {} : { company: join ? 'Enter the company name or address.' : 'Enter your company or project name.' }),
    };
    setWrong(found);
    if (Object.keys(found).length === 0) void work(() => api('POST', '/requests', { email, company, why, join }).then(() => setSent(true)));
  };
  return (
    <Screen title="Request an invite" lead="Teamspace is opening to teams a few at a time." onSubmit={send}>
      <div style={{ display: 'grid', gap: 8 }}>
        <Choice name="kind" on={!join} onPick={() => setJoin(false)} title="I want it for my team" hint="You join the list, and we email you when it is your turn" />
        <Choice name="kind" on={join} onPick={() => setJoin(true)} title="My team already uses it" hint="Your request goes to their owner and admins" />
      </div>
      <Field label="Work email" type="email" value={email} problem={wrong.email} placeholder="you@company.com" autoComplete="email" onText={setEmail} />
      <Field label={join ? 'Company name or address' : 'Company or project'} value={company} problem={wrong.company} autoComplete="organization" onText={setCompany} />
      {!join && <Area label={<>What would you use it for? <span className="mut" style={{ fontWeight: 400 }}>Optional</span></>} rows={2} value={why} onText={setWhy} />}
      <Wrong>{error}</Wrong>
      <Big busy={busy}>Send request</Big>
    </Screen>
  );
}
