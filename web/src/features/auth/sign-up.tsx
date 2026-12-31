/** Creating an account and a company, one short step at a time. Nothing is
 *  saved until the company has a name, so leaving halfway leaves nothing behind. */
import { useState } from 'react';
import type { Start } from '../../api/Start';
import { api, messageOf } from '../../lib/client';
import { goInstead } from '../../lib/route';
import { plural } from '../../lib/words';
import { Field, RobotPicker, Wrong, surprise, useWork } from '../../ui/controls';
import { Icon, Tile, type IconName } from '../../ui/icon';
import { Robot, anyFace, faceOf } from '../../ui/robot';
import { Go, type Frame } from './auth';
import { Big, Code, EMAIL_HELP, isEmail, isGood, News, Others, Password, Rules, Screen, useFrame } from './parts';

type StepName = 'signup' | 'check' | 'you' | 'company' | 'team' | 'connect' | 'ready';
const SIZES = ['Just me', '2 to 10', '11 to 40', 'More'] as const;
const APPS: readonly (readonly [string, IconName, string, string])[] = [
  ['mail', 'mail', 'Gmail', 'Emails that need a reply'], ['git', 'change', 'GitHub', 'Changes waiting for review'], ['cal', 'calendar', 'Google Calendar', 'Meetings to prepare for'],
];

export function SignUp({ canEmail, link, blocked, onIn, onFrame, say }: {
  canEmail: boolean;
  /** The code from the link that setting up the server printed. */
  link: string | null;
  /** This server is new, and only that link may open it. */
  blocked: boolean;
  onIn: () => void; onFrame: (f: Frame) => void; say: (t: string) => void }) {
  const [at, setAt] = useState<StepName>('signup');
  const [email, setEmail] = useState('');
  const [password, setPassword] = useState('');
  const [code, setCode] = useState('');
  const [name, setName] = useState('');
  const [face, setFace] = useState(anyFace);
  const [company, setCompany] = useState('');
  const [size, setSize] = useState<(typeof SIZES)[number]>('2 to 10');
  const [one, setOne] = useState('');
  const [team, setTeam] = useState<string[]>([]);
  const [apps, setApps] = useState<string[]>([]);
  /** True once the company exists. Going back then changes it. */
  const [created, setCreated] = useState(false);
  const [news, setNews] = useState('');
  const [wrong, setWrong] = useState<Record<string, string>>({});
  const { busy, error, setError, work } = useWork();
  useFrame(onFrame, {
    corner: at === 'signup' ? 'login' : null,
    preview: at === 'signup' || at === 'check' ? { is: 'work' } : at === 'you' ? { is: 'you', own: true, name, email, face }
      : at === 'company' || at === 'team' ? { is: 'team', name, face, company, team } : { is: 'apps', name, face, company, team, apps },
  });
  const go = (to: StepName) => { setAt(to); setWrong({}); setError(null); };
  const back: Partial<Record<StepName, StepName>> = { company: 'you', team: 'company', connect: 'team', ...(created ? {} : { you: canEmail ? 'check' : 'signup' }) };
  const steps = (n: number) => (
    <div className="progress">
      {back[at] ? <button type="button" className="quiet" aria-label="Back" onClick={() => go(back[at] ?? 'signup')}><Icon name="back" size={16} /></button> : <span />}
      <div aria-hidden="true">{[1, 2, 3, 4].map((i) => <i key={i} className={i <= n ? 'on' : ''} />)}</div><span>Step {n} of 4</span>
    </div>
  );
  const sendCode = () => work(() => api('POST', '/signup/code', { email }));

  switch (at) {
    case 'signup': {
      const send = async () => {
        const found = { ...(isEmail(email) ? {} : { email: EMAIL_HELP }), ...(isGood(password) ? {} : { password: 'Use at least 10 characters.' }) };
        setWrong(found);
        if (Object.keys(found).length > 0) return;
        if (!canEmail) return go('you');
        if (await sendCode()) go('check');
      };
      return (
        <Screen title="Create your account" lead="Free to start, for you or your whole team." after={<>Not open to you yet? <Go to="request">Request an invite</Go></>} onSubmit={() => void send()}>
          <Others say={say} />
          <Field label="Work email" type="email" value={email} problem={wrong['email']} placeholder="you@company.com" autoComplete="email" onText={setEmail} />
          <Password label="Password" isNew value={password} problem={wrong['password']} onText={setPassword} />
          <Rules password={password} />
          <Wrong>{blocked ? 'This server is new. To make the first account, open the link that was shown when it was set up.' : error}</Wrong>
          <Big busy={busy || blocked}>Create account</Big>
          <p className="sm" style={{ margin: '-6px 0 0' }}>By creating an account you agree to the <a href="https://github.com/spriyads-vault/agent-teamspace/blob/main/LICENSE">terms</a> and the <a href="https://github.com/spriyads-vault/agent-teamspace/blob/main/docs/privacy.md">privacy notice</a>.</p>
        </Screen>
      );
    }
    case 'check':
      return (
        <Screen
          title="Check your email" lead={<>We sent a code to <b>{email}</b>. It works for 10 minutes.</>}
          onSubmit={() => (code.length < 6 ? setWrong({ code: 'Enter all six digits.' }) : void work(() => api('POST', '/signup/check', { email, code })).then((ok) => { if (ok) go('you'); }))}
          after={<>Nothing there? Look in spam, or <button type="button" className="text" onClick={() => void sendCode().then((ok) => { if (ok) { setCode(''); setNews('A new code is on its way.'); } })}>send a new code</button>.<br />Wrong address? <button type="button" className="text" onClick={() => go('signup')}>Change it</button></>}
        >
          <News>{news}</News><Code value={code} problem={wrong['code'] ?? error ?? undefined} onText={(t) => { setCode(t); setWrong({}); }} /><Big busy={busy}>Continue</Big>
        </Screen>
      );
    case 'you':
      return (
        <Screen title="Set up your profile" lead="This is how your team and the agents see you." step={steps(1)} onSubmit={() => (name.trim() ? go('company') : setWrong({ name: 'Enter your name.' }))}>
          <You name={name} setName={setName} face={face} setFace={setFace} problem={wrong['name']} say={say} /><Big>Continue</Big>
        </Screen>
      );
    case 'company': {
      const create = () => work(async () => {
        if (!created) await api('POST', '/signup', { company, name, email, password, face, code: code || null, setup: link });
        else {
          const { workspace } = await api<Start>('GET', '/me');
          await api('PUT', '/workspace', { ...workspace, name: company });
          await api('PUT', '/me', { name, face, title: '', writing: '' });
        }
        setCreated(true);
      }).then((ok) => { if (ok) go('team'); });
      return (
        <Screen title="Name your company" lead="A project name is fine too. You can change it later." step={steps(2)} onSubmit={() => (company.trim() ? void create() : setWrong({ company: 'Enter your company or project name.' }))}>
          <Field label="Company or project" value={company} maxLength={80} problem={wrong['company']} placeholder="For example, Mendwell" autoComplete="organization" onText={setCompany} />
          <fieldset><legend style={{ marginBottom: 8 }}>How many people</legend><div className="sizes">{SIZES.map((s) => <button key={s} type="button" aria-pressed={s === size} onClick={() => setSize(s)}>{s}</button>)}</div></fieldset>
          <Wrong>{error}</Wrong><Big busy={busy}>Continue</Big>
        </Screen>
      );
    }
    case 'team': {
      const add = () => (isEmail(one) ? (setTeam([...new Set([...team, one.trim()])]), setOne(''), setWrong({})) : setWrong({ one: EMAIL_HELP }));
      const send = () => work(async () => {
        const failed: string[] = [];
        for (const e of team) await api('POST', '/invites', { email: e, role: 'member' }).catch((x: unknown) => failed.push(`${e}: ${messageOf(x)}`));
        if (failed.length > 0) say(failed.join(' '));
      }).then(() => go('connect'));
      return (
        <Screen title="Bring your team" lead="They get an email with a link that works for 7 days." step={steps(3)} onSubmit={() => (one.trim() ? add() : void send())}>
          <div>
            <div style={{ display: 'flex', gap: 8, alignItems: 'end' }}>
              <div className="grow"><Field label="Email address" type="email" value={one} placeholder="teammate@company.com" autoComplete="off" onText={setOne} /></div>
              <button type="button" className="alt" onClick={add}>Add</button>
            </div>
            <Wrong>{wrong['one']}</Wrong>
          </div>
          {team.length > 0 && (
            <ul className="team">{team.map((e, n) => <li key={e}><Robot face={TEAM_FACES[n % TEAM_FACES.length]} size={30} /><span className="grow">{e}</span><button type="button" className="text mut" style={{ fontWeight: 500 }} onClick={() => setTeam(team.filter((x) => x !== e))}>Remove</button></li>)}</ul>
          )}
          {!canEmail && team.length > 0 && <p className="sm" style={{ margin: 0 }}>This server cannot send email yet. You will find each link under Settings, People.</p>}
          <Big busy={busy}>{team.length ? `Send ${team.length} ${plural(team.length, 'invite')}` : 'Skip for now'}</Big>
        </Screen>
      );
    }
    case 'connect':
      return (
        <Screen title="Connect your first app" lead="Teamspace reads it to find what needs you. It cannot send or change anything until you allow it." step={steps(4)} onSubmit={() => go('ready')}>
          <div style={{ marginTop: -10 }}>
            {APPS.map(([id, icon, app, about]) => {
              const on = apps.includes(id);
              const flip = () => {
                if (id === 'cal') return say('Google Calendar is not ready yet. Gmail and GitHub are.');
                setApps(on ? apps.filter((a) => a !== id) : [...apps, id]);
              };
              return (
                <div key={id} className="connectrow"><Tile name={icon} /><div className="grow"><b style={{ display: 'block' }}>{app}</b><div className="sm">{about}</div></div>
                  <button type="button" className={on ? 'quiet on' : 'quiet'} aria-label={`${on ? 'Disconnect' : 'Connect'} ${app}`} onClick={flip}>{on && <Icon name="tick" size={15} weight={2.2} />}{on ? 'Connected' : 'Connect'}</button>
                </div>
              );
            })}
          </div>
          <Big>{apps.length ? 'Finish' : 'Skip for now'}</Big>
        </Screen>
      );
    default:
      return (
        <Screen
          title={`${company} is ready`} lead={apps.length ? 'One thing is left: a key for each app you picked. Settings opens at the right place.' : 'You can connect an app from Settings whenever you like.'}
          onSubmit={() => { goInstead(apps.length ? 'settings/apps' : ''); onIn(); }}
        ><Big>Open Teamspace</Big></Screen>
      );
  }
}
/** Stand-in robots until each person picks their own. */
export const TEAM_FACES = [[1, 0, 3], [3, 1, 1], [0, 2, 2], [2, 3, 4], [5, 4, 5]].map(([shape = 0, expression = 0, colour = 0]) => faceOf({ shape, expression, colour }));

export const You = ({ name, setName, face, setFace, problem, say }: { name: string; setName: (t: string) => void; face: number; setFace: (n: number) => void; problem?: string | undefined; say: (t: string) => void }) => (
  <>
    <div style={{ display: 'flex', alignItems: 'flex-end', gap: 18 }}><Robot face={face} size={76} /><div className="grow"><Field label="Your name" value={name} maxLength={80} problem={problem} placeholder="First and last name" autoComplete="name" onText={setName} /></div></div>
    <RobotPicker face={face} onPick={setFace} size={42} titles="legend" />
    <div style={{ display: 'flex', gap: 18, margin: '-6px 0 0' }}><button type="button" className="text" onClick={surprise(setFace)}>Surprise me</button><button type="button" className="text" onClick={() => say('Photos are not ready yet. Your robot is.')}>Use a photo</button></div>
  </>
);
