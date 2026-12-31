/** Log in with an email and a password. */
import { useState } from 'react';
import { api } from '../../lib/client';
import { Field, useWork } from '../../ui/controls';
import { Go, type Frame } from './auth';
import { Big, EMAIL_HELP, isEmail, News, Others, Password, Screen, useFrame } from './parts';

export function LogIn({ note, onIn, onFrame, say }: { note: string; onIn: () => void; onFrame: (f: Frame) => void; say: (t: string) => void }) {
  useFrame(onFrame, { preview: { is: 'work' }, corner: 'signup' });
  const [email, setEmail] = useState('');
  const [password, setPassword] = useState('');
  const [wrong, setWrong] = useState<{ email?: string; password?: string }>({});
  const { busy, error, work } = useWork();
  const send = () => {
    const found = { ...(isEmail(email) ? {} : { email: EMAIL_HELP }), ...(password ? {} : { password: 'Enter your password.' }) };
    setWrong(found);
    if (Object.keys(found).length === 0) void work(() => api('POST', '/login', { email, password }).then(onIn));
  };
  return (
    <Screen title="Log in to Teamspace" onSubmit={send}>
      <News>{note}</News>
      <Others say={say} />
      <Field label="Email" type="email" value={email} problem={wrong.email} placeholder="you@company.com" autoComplete="username" onText={setEmail} />
      <Password label="Password" isNew={false} value={password} problem={wrong.password ?? error ?? undefined} onText={setPassword} />
      <Big busy={busy}>Log in</Big>
      <div style={{ display: 'flex', justifyContent: 'space-between', marginTop: -4, fontSize: 15 }}>
        <Go to="forgot">Forgot your password?</Go><button type="button" className="text" onClick={() => say('Passkeys are not ready yet. Use your password for now.')}>Use a passkey</button>
      </div>
    </Screen>
  );
}
