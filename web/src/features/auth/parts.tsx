/** Parts that the forms for getting in share. */
import { useEffect, useState, type ReactNode } from 'react';
import { Field } from '../../ui/controls';
import { Icon } from '../../ui/icon';
import type { Frame } from './auth';

export const isEmail = (t: string) => /^\S+@\S+\.\S+$/.test(t.trim());
export const EMAIL_HELP = 'Enter an email address, like you@company.com.';
const COMMON = /^(password|12345|qwerty)/i;
export const isGood = (p: string) => p.length >= 10 && !COMMON.test(p);

/** Tells the page which picture belongs beside this form. */
export function useFrame(onFrame: (f: Frame) => void, frame: Frame) {
  const key = JSON.stringify(frame);
  useEffect(() => onFrame(JSON.parse(key) as Frame), [onFrame, key]);
}

export const Screen = ({ title, lead, after, step, onSubmit, children }: {
  title: ReactNode; lead?: ReactNode; after?: ReactNode; step?: ReactNode; onSubmit?: () => void; children: ReactNode;
}) => (
  <form noValidate onSubmit={(e) => { e.preventDefault(); onSubmit?.(); }}>
    {step}
    <h1>{title}</h1>
    {lead && <p className="lead">{lead}</p>}
    <div className="fields">{children}</div>
    {after && <p className="after">{after}</p>}
  </form>
);

export const Big = ({ children, busy = false }: { children: ReactNode; busy?: boolean }) => <button type="submit" className="big" disabled={busy}>{children}</button>;
export const News = ({ children }: { children: ReactNode }) => (children ? <div role="status" className="news"><Icon name="tick" weight={2} />{children}</div> : null);

export function Password({ label, value, onText, problem, isNew }: { label: string; value: string; onText: (v: string) => void; problem?: string | undefined; isNew: boolean }) {
  const [shown, setShown] = useState(false);
  return (
    <Field
      label={label} type={shown ? 'text' : 'password'} value={value} problem={problem} onText={onText} autoComplete={isNew ? 'new-password' : 'current-password'}
      side={<button type="button" className="text" onClick={() => setShown(!shown)}>{shown ? 'Hide' : 'Show'}</button>}
    />
  );
}

export const Rules = ({ password }: { password: string }) => (
  <ul className="rules">
    {([['At least 10 characters', password.length >= 10], ['Not a common password', password.length > 0 && !COMMON.test(password)]] as const).map(([text, ok]) => (
      <li key={text} className={ok ? 'ok' : ''}><svg aria-hidden="true" width="14" height="14" viewBox="0 0 14 14"><path d={ok ? 'M3 7.5l3 3 5.5-6' : 'M7 7h.01'} /></svg>{text}</li>
    ))}
  </ul>
);

/** Log in with another account. Each needs keys that only the server's owner can make. */
export const Others = ({ say }: { say: (t: string) => void }) => (
  <>
    <div style={{ display: 'grid', gap: 10 }}>
      {['Google', 'GitHub'].map((n) => <button key={n} type="button" className="alt" onClick={() => say(`Log in with ${n} is not ready yet. Use your email for now.`)}>Continue with {n}</button>)}
    </div>
    <div className="or">or</div>
  </>
);

export const Code = ({ value, onText, problem }: { value: string; onText: (v: string) => void; problem?: string | undefined }) => (
  <div className="code"><Field label="Six-digit code" value={value} problem={problem} placeholder="000000" autoComplete="one-time-code" inputMode="numeric" maxLength={6} onText={(t) => onText(t.replace(/\D/g, '').slice(0, 6))} /></div>
);
