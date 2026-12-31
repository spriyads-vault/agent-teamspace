/** Forgot a password, and choosing a new one from the link. */
import { useState } from 'react';
import { api } from '../../lib/client';
import { Field, Wrong, useWork } from '../../ui/controls';
import { go } from '../../lib/route';
import { Go, type Frame } from './auth';
import { Big, EMAIL_HELP, isEmail, isGood, Password, Rules, Screen, useFrame } from './parts';

export function Forgot({ canEmail, onFrame }: { canEmail: boolean; onFrame: (f: Frame) => void }) {
  useFrame(onFrame, { preview: null, corner: null });
  const [email, setEmail] = useState('');
  const [problem, setProblem] = useState<string | null>(null);
  const [sent, setSent] = useState(false);
  const { busy, error, work } = useWork();
  if (sent && !canEmail) {
    return (
      <Screen title="Ask whoever runs this server" lead="This server cannot send email yet. The person who runs it can make a link for you with this command." after={<Go to="login">Back to log in</Go>}>
        <div className="field"><input readOnly aria-label="Command" value={`teamspace reset-link ${email}`} /></div>
      </Screen>
    );
  }
  if (sent) {
    return (
      <Screen title="Check your email" lead={<>If <b>{email}</b> has an account, a link is on its way. It works once, for 30 minutes.</>} after={<>Nothing after five minutes? Look in spam, or <button type="button" className="text" onClick={() => setSent(false)}>try again</button>.</>}>
        <a className="big" href={`https://${email.split('@')[1] ?? ''}`} target="_blank" rel="noreferrer">Open my email</a>
      </Screen>
    );
  }
  const send = () => {
    if (!isEmail(email)) return setProblem(EMAIL_HELP);
    if (!canEmail) return setSent(true);
    void work(() => api('POST', '/forgot', { email }).then(() => setSent(true)));
  };
  return (
    <Screen title="Reset your password" lead="We will email you a link to choose a new one." after={<>Remembered it? <Go to="login">Log in</Go></>} onSubmit={send}>
      <Field label="Email" type="email" value={email} problem={problem ?? error} placeholder="you@company.com" autoComplete="username" onText={(t) => { setEmail(t); setProblem(null); }} />
      <Big busy={busy}>Send the link</Big>
    </Screen>
  );
}

export function Reset({ token, onFrame, onDone }: { token: string; onFrame: (f: Frame) => void; onDone: () => void }) {
  useFrame(onFrame, { preview: null, corner: null });
  const [password, setPassword] = useState('');
  const [problem, setProblem] = useState<string>();
  const { busy, error, work } = useWork();
  if (error?.includes('link')) return <Expired />;
  const send = () => (isGood(password) ? void work(() => api('POST', '/reset', { token, password }).then(onDone)) : setProblem('Use at least 10 characters.'));
  return (
    <Screen title="Choose a new password" lead="This logs you out on every other device." onSubmit={send}>
      <Password label="New password" isNew value={password} problem={problem} onText={(t) => { setPassword(t); setProblem(undefined); }} />
      <Rules password={password} />
      <Wrong>{error}</Wrong>
      <Big busy={busy}>Change password</Big>
    </Screen>
  );
}

export const Expired = () => (
  <Screen title="This link no longer works" lead="Links work once and run out, to keep your account safe. Ask for a new one below." after="Was this an invite? Ask the person who sent it to invite you again." onSubmit={() => go('forgot')}>
    <Big>Send a new link</Big>
    <button type="button" className="alt" onClick={() => go('login')}>Back to log in</button>
  </Screen>
);
