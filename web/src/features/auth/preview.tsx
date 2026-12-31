/** The picture beside the forms: a small Teamspace that fills in as people type. */
import type { ReactNode } from 'react';
import type { Greeting } from '../../api/Greeting';
import { capital, plural } from '../../lib/words';
import { Icon, Tile, type IconName } from '../../ui/icon';
import { Logo, Robot, agentName, faceOf } from '../../ui/robot';
import { TEAM_FACES } from './sign-up';

export type PreviewOf =
  | { is: 'work'; company?: string | undefined; people?: Greeting[] | undefined }
  | { is: 'you'; name: string; email: string; face: number; own: boolean }
  | { is: 'team'; name: string; face: number; company: string; team: string[] }
  | { is: 'apps'; name: string; face: number; company: string; team: string[]; apps: string[] };

const robot = (shape: number, expression: number, colour: number) => faceOf({ shape, expression, colour });
const SAMPLE: Greeting[] = [
  { name: 'Priya', face: robot(4, 1, 0) }, { name: 'Maya', face: robot(1, 0, 3) }, { name: 'Tom', face: robot(3, 1, 1) }, { name: 'Ines', face: robot(0, 2, 2) },
];
const AGENTS = ['claude', 'chatgpt', 'grok'];
const LINES = { you: 'Your profile, as the team sees it.', team: 'Your workspace, filling in as you go.', apps: 'It starts by reading. You decide the rest.', work: 'Agents do the work. You say yes before it leaves.' };
const nameOf = (email: string) => capital(email.split('@')[0] ?? '');

export function Preview({ of }: { of: PreviewOf }) {
  const own = of.is === 'team' || of.is === 'apps' || (of.is === 'you' && of.own);
  const team = of.is === 'team' || of.is === 'apps' ? of.team : [];
  const people = own ? [{ name: of.name || 'You', face: of.face }, ...team.slice(0, 4).map((e, n) => ({ name: nameOf(e), face: TEAM_FACES[n % 5] ?? 0 }))]
    : of.is === 'work' && of.people ? of.people : SAMPLE;
  const company = own ? ((of.is !== 'you' && of.company) || 'Your company') : (of.is === 'work' && of.company) || 'Mendwell';
  const row = (icon: IconName, text: string, on = false) => <div className={on ? 'on' : ''}><Icon name={icon} size={16} />{text}</div>;
  return (
    <aside className="wall" aria-hidden="true">
      <p>{LINES[of.is]}</p>
      <div className="window">
        <div className="miniside">
          <div className="top"><Logo size={22} /><span className="cut">{company}</span></div>
          {row('chat', 'Ask Teamspace', true)}{row('search', 'Search')}{row('goal', 'Goal')}{row('review', 'Review')}
          <div className="word">People</div>
          {people.map((p) => <div key={`${p.name} ${p.face}`}><Robot face={p.face} size={21} /><span className="cut">{p.name}</span></div>)}
          <div className="word">Agents</div>
          {AGENTS.map((a) => <div key={a}><Robot agent={a} size={21} />{agentName(a)}</div>)}
        </div>
        <div className="minimain">
          <div>
            {of.is === 'work' && <Working />}
            {of.is === 'you' && <You name={of.name || 'Your name'} email={of.email} face={of.face} />}
            {of.is === 'team' && (
              <>
                <div className="minititle">{company}</div><div className="mut" style={{ marginTop: 2 }}>{people.length} {plural(people.length, 'person', 'people')} and 3 agents</div>
                <div className="minilist">
                  {people.map((p, n) => <div key={`${p.name} ${p.face}`}><Robot face={p.face} size={34} /><b className="cut">{p.name}</b><span className="sm">{n ? 'Invited' : 'Owner'}</span></div>)}
                  {AGENTS.map((a) => <div key={a}><Robot agent={a} size={34} /><b className="grow">{agentName(a)}</b><span className="sm">Agent</span></div>)}
                </div>
              </>
            )}
            {of.is === 'apps' && <Apps apps={of.apps} />}
          </div>
          <div><div className="miniask"><span className="grow">Ask anything about the company</span><span><Icon name="up" size={17} weight={2} /></span></div></div>
        </div>
      </div>
    </aside>
  );
}

const Button = ({ dark = false, children }: { dark?: boolean; children: ReactNode }) => <span className={dark ? 'minibtn dark' : 'minibtn'}>{children}</span>;

const Working = () => (
  <>
    <div className="minisays"><Robot agent="claude" size={34} /><div><b>Claude finished the Halden NDA</b><span className="sm">Version 3, two minutes ago</span></div></div>
    <ol className="ministeps">
      {[['Read Maya’s three notes', 'Layout, key terms and length'], ['Checked the two-year term', 'It matches the call on 18 December'], ['Kept every other clause the same', 'Compared with version 2']].map(([a, b]) => (
        <li key={a}><span><Icon name="tick" size={11} weight={2.6} /></span><span><b>{a}</b><span className="sm">{b}</span></span></li>
      ))}
    </ol>
    <div className="minipaper"><b>Mutual non-disclosure agreement</b><p>Each side keeps the other’s information private. <mark>This lasts for two years from the date of signing.</mark> It covers designs, prices, customer lists and plans shared in writing or in meetings.</p></div>
    <div className="miniyes"><b>Send it to Elena Costa at Halden Tools?</b><span className="sm">Nothing leaves until you say yes</span><div><Button dark>Send for signature</Button><Button>Ask for a change</Button></div></div>
  </>
);

const Says = ({ who, name, children }: { who: ReactNode; name: string; children: string }) => <div className="minimsg">{who}<div><b>{name}</b><p>{children}</p></div></div>;
const You = ({ name, email, face }: { name: string; email: string; face: number }) => (
  <>
    <div className="minime"><Robot face={face} size={92} /><div><div className="minititle">{name}</div><div className="mut">{email}</div></div></div>
    <Says who={<Robot face={face} size={32} />} name={name}>Can someone check the Halden NDA before Friday?</Says>
    <Says who={<Robot agent="claude" size={32} />} name="Claude">I have read it. One term does not match your call notes, so I drafted a fix for you to approve.</Says>
    <Says who={<Robot face={robot(1, 0, 3)} size={32} />} name="Maya">I will look at the layout after lunch.</Says>
  </>
);

const FOUND: readonly (readonly [string, IconName, string, string])[] = [
  ['mail', 'mail', 'Jonas wants the December numbers', 'A reply is ready to read'], ['git', 'change', 'Photo upload needs a reviewer', 'Opened yesterday by Tom'], ['cal', 'calendar', 'Call with Halden Tools at 15:00', 'A one-page brief is ready'],
];
const Apps = ({ apps }: { apps: string[] }) => (
  <>
    <div className="minititle">Today</div><div className="mut" style={{ marginTop: 2 }}>{apps.length === 0 ? 'Nothing connected yet' : apps.length === 1 ? 'One thing needs you' : `${apps.length} things need you`}</div>
    <div className="minilist tallrows">{FOUND.filter(([id]) => apps.includes(id)).map(([id, icon, title, about]) => <div key={id} className="in"><Tile name={icon} /><div className="grow"><b style={{ display: 'block' }}>{title}</b><span className="sm">{about}</span></div><Button>Open</Button></div>)}</div>
    {apps.length === 0 && <div className="mininone">Connect an app and what needs you appears here.</div>}
  </>
);
