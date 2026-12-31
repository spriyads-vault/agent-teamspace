/** Joining a company from the link in an invite. */
import { useEffect, useState } from 'react';
import type { InviteInfo } from '../../api/InviteInfo';
import { ApiError, api, messageOf } from '../../lib/client';
import { goInstead } from '../../lib/route';
import { inWords, plural } from '../../lib/words';
import { Field, Wrong, useWork } from '../../ui/controls';
import { anyFace } from '../../ui/robot';
import type { Frame } from './auth';
import { Big, isGood, Password, Rules, Screen, useFrame } from './parts';
import { Expired } from './password';
import { You } from './sign-up';

export function Invite({ token, onIn, onFrame, say }: { token: string; onIn: () => void; onFrame: (f: Frame) => void; say: (t: string) => void }) {
  const [info, setInfo] = useState<InviteInfo | null>(null);
  const [failed, setFailed] = useState<unknown>(null);
  const [tries, setTries] = useState(0);
  const [password, setPassword] = useState('');
  const [name, setName] = useState('');
  const [face, setFace] = useState(anyFace);
  const [second, setSecond] = useState(false);
  const [problem, setProblem] = useState<string>();
  const { busy, error, work } = useWork();
  const ended = failed instanceof ApiError && failed.status === 422;
  useFrame(onFrame, {
    corner: ended ? null : 'login',
    preview: ended ? null : second ? { is: 'you', own: false, name, face, email: info?.email ?? '' } : { is: 'work', company: info?.company, people: info?.faces },
  });
  useEffect(() => {
    let old = false;
    api<InviteInfo>('POST', '/invite/look', { token }).then((i) => { if (!old) setInfo(i); }, (e: unknown) => { if (!old) setFailed(e); });
    return () => { old = true; };
  }, [token, tries]);

  if (ended) return <Expired />;
  if (failed) return <Screen title="We could not check your invite" lead={messageOf(failed)} onSubmit={() => { setFailed(null); setTries(tries + 1); }}><Big>Try again</Big></Screen>;
  if (!info) return <p aria-busy="true">Checking your invite…</p>;
  if (second) {
    const join = () => work(() => api('POST', '/invite/accept', { token, name, password, face }).then(() => { goInstead(''); onIn(); }));
    return (
      <Screen title="Set up your profile" lead="This is how your team and the agents see you." onSubmit={() => (name.trim() ? void join() : setProblem('Enter your name.'))}>
        <You name={name} setName={(t) => { setName(t); setProblem(undefined); }} face={face} setFace={setFace} problem={problem} say={say} />
        <Wrong>{error}</Wrong><Big busy={busy}>Join {info.company}</Big>
      </Screen>
    );
  }
  const people = `${inWords(info.people)} ${plural(info.people, 'person', 'people')}`;
  return (
    <Screen
      title={info.by ? `${info.by} invited you to ${info.company}` : `Join ${info.company}`} lead={`Choose a password to join ${people} and three agents.`}
      after="Not expecting this? You can close this page. Nothing happens until you accept."
      onSubmit={() => (isGood(password) ? setSecond(true) : setProblem('Use at least 10 characters.'))}
    >
      <Field label="Email" type="email" readOnly value={info.email} autoComplete="username" />
      <Password label="Choose a password" isNew value={password} problem={problem} onText={(t) => { setPassword(t); setProblem(undefined); }} />
      <Rules password={password} /><Big>Accept the invite</Big>
    </Screen>
  );
}
