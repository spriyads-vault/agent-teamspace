/** What the agents cost this month, day by day and person by person. */
import { useState } from 'react';
import type { Usage } from '../../api/Usage';
import { useGet } from '../../lib/live';
import { firstName, longDay, monthName, plural } from '../../lib/words';
import { Key, Spending, shortDay } from '../../ui/charts';
import { Segments, Switch } from '../../ui/controls';
import { Bar, Head, Numbers, Panel } from '../../ui/panel';
import { Robot, agentName } from '../../ui/robot';
import { exact, limitOf, money, pounds, spending } from '../agents/spending';
import { useDesk } from '../shell/desk';
import { usePrefs, words } from './say';

const COLOURS: Record<string, string> = { claude: 'var(--acc)', chatgpt: 'var(--s2)', grok: 'var(--s3)', local: 'var(--dim)' };

export function UsagePage() {
  const d = useDesk();
  const w = d.start.workspace;
  const { prefs, put } = usePrefs('company');
  const usage = useGet<Usage>('/usage', ['run']).data;
  const [by, setBy] = useState<'agent' | 'person'>('agent');
  const now = new Date();
  const s = spending(usage);
  const agents = Object.keys(COLOURS).filter((a) => (s.byAgent[a]?.cost ?? 0) + (s.byAgent[a]?.tokens ?? 0) > 0);
  const people = Object.entries(s.byPerson).map(([id, x]) => ({ p: d.people.find((q) => q.id === id), ...x })).filter((x) => x.p).sort((a, b) => b.cost - a.cost || b.tokens - a.tokens);
  const last = new Date(now.getFullYear(), now.getMonth() + 1, 0);
  const pace = Math.round((pounds(s.total.cost) / now.getDate()) * last.getDate());
  const limit = agents.reduce((n, a) => n + limitOf(w, a), 0);
  const days = Array.from({ length: now.getDate() }, (_, n) => {
    const day = new Date(now.getFullYear(), now.getMonth(), n + 1);
    const key = `${day.getFullYear()}-${String(day.getMonth() + 1).padStart(2, '0')}-${String(day.getDate()).padStart(2, '0')}`;
    const parts = [...agents].reverse().map((a) => {
      const cost = s.rows.filter((r) => r.day === key && r.agent === a).reduce((m, r) => m + r.cost, 0);
      return { name: agentName(a), value: pounds(cost), text: exact(cost), colour: COLOURS[a] ?? '' };
    });
    return { tip: longDay(day), total: `£${parts.reduce((m, p) => m + p.value, 0).toFixed(2)}`, parts };
  });
  const more = Math.round(pounds(s.total.cost) - pounds(s.before.cost));
  const before = monthName(new Date(now.getFullYear(), now.getMonth() - 1, 1));
  const priced = s.total.cost > 0;
  const files = words(w.plan?.['files']);
  const approved = Number(w.plan?.['approved'] ?? 0);
  return (
    <>
      <Head
        title={priced || s.total.tokens === 0 ? `${money(s.total)} spent on agents this month` : `${money(s.total)} used this month`}
        lead={priced ? `On course for £${pace} by ${longDay(last)}.${limit ? ` Your limit is £${limit}.` : ''}` : `Your limit is ${((usage?.limit ?? 0) / 1_000_000).toFixed(1)}m tokens a month. Add a price to a key to see money here.`}
      >
        <a className="quiet link" href="#/settings/agents">Change limits</a>
      </Head>
      <div className="stack">
        <Numbers
          all={[
            ['Agent spending', money(s.total), priced && s.before.cost > 0 ? `£${Math.abs(more)} ${more < 0 ? 'less' : 'more'} than ${before}` : 'This month'],
            ['Questions asked', s.questions, `By ${d.people.filter((p) => !p.removed).length} ${plural(d.people.filter((p) => !p.removed).length, 'person', 'people')}`],
            ['Agent work finished', s.finished, approved ? `${approved} approved` : 'This month'], ['Files stored', files || d.docs.length, files ? 'Of 50 GB' : plural(d.docs.length, 'Page', 'Pages')],
          ]}
        />
        {priced && (
          <Panel title="Spending per day" note={monthName(now)}>
            <div className="keys" style={{ gap: 16, margin: '-6px 0 6px' }}>{agents.map((a) => <Key key={a} colour={COLOURS[a] ?? ''}>{agentName(a)}</Key>)}</div>
            <Spending
              days={days} label={`Agent spending per day in ${monthName(now)}. ${agents.map((a) => `${agentName(a)} ${money(s.byAgent[a])}`).join(', ')}.`}
              ends={[1, Math.ceil(now.getDate() / 2), now.getDate()].map((n) => shortDay(new Date(now.getFullYear(), now.getMonth(), n)))}
            />
          </Panel>
        )}
        {(agents.length > 0 || people.length > 0) && (
          <Panel title="Where it went" side={<span className="push"><Segments label="Group by" className="fit" value={by} onPick={setBy} options={[['agent', 'By agent'], ['person', 'By person']]} /></span>}>
            {by === 'agent' ? agents.map((a) => {
              const most = limitOf(w, a);
              return <Used key={a} robot={<Robot agent={a} size={30} />} name={agentName(a)} amount={money(s.byAgent[a])} note={most ? `of £${most}` : ''} part={most ? (pounds(s.byAgent[a]?.cost ?? 0) / most) * 100 : 0} />;
            }) : people.map((x) => <Used key={x.p?.id} robot={<Robot face={x.p?.face} size={30} />} name={firstName(x.p?.name ?? '')} amount={money(x)} note={`${x.questions} ${plural(x.questions, 'question')}`} part={priced ? (x.cost / s.total.cost) * 100 : (x.tokens / Math.max(1, s.total.tokens)) * 100} />)}
          </Panel>
        )}
        <Panel title="When you get close">
          <Switch label="Tell owners at 80% of a limit" on={prefs['warn'] !== false} onChange={(warn) => put({ warn })} />
          <Switch label="Pause an agent at its limit" hint="It finishes the step it is on, then waits for an admin" on={prefs['stopLimit'] !== false} onChange={(stopLimit) => put({ stopLimit })} />
        </Panel>
        <p className="sm" style={{ margin: '0 2px' }}>You pay Anthropic, OpenAI and xAI for this directly, through your own keys. It is not part of your Teamspace bill.</p>
      </div>
    </>
  );
}

const Used = ({ robot, name, amount, note, part }: { robot: React.ReactNode; name: string; amount: string; note: string; part: number }) => (
  <div className="usedby">{robot}<div><div><span className="grow med">{name}</span><span><b>{amount}</b> <span className="sm">{note}</span></span></div><Bar part={part} /></div></div>
);
