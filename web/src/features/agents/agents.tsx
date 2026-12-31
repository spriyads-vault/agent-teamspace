/** What the agents are doing now, what it costs, and a way to pause them. */
import type { Run } from '../../api/Run';
import type { RunDetail } from '../../api/RunDetail';
import type { Usage } from '../../api/Usage';
import { api } from '../../lib/client';
import { useGet } from '../../lib/live';
import { capital, daysBetween, firstName, inWords, plural } from '../../lib/words';
import { useWork } from '../../ui/controls';
import { Empty, Head, Numbers, Panel, Steps, Table, View } from '../../ui/panel';
import { Robot, agentName } from '../../ui/robot';
import { isWaiting, ofKind, useDesk } from '../shell/desk';
import { limitOf, money, spending } from './spending';
import { progress } from './progress';

export function Agents() {
  const d = useDesk();
  const usage = useGet<Usage>('/usage', ['run']).data;
  // The sample company shows only its long tasks.
  const tasks = d.runs.filter((r) => r.title || !d.start.workspace.demo).map((r) => ({ ...r, title: r.title || r.question || 'A deleted question' }));
  const going = tasks.filter((r) => ['queued', 'working', 'paused'].includes(r.status)).reverse();
  const working = going.filter((r) => r.status !== 'paused').length;
  const now = new Date();
  const ended = tasks.filter((r) => r.status === 'done' && daysBetween(new Date(r.finished_at ?? 0), now) <= 1);
  const waiting = d.drafts.filter(isWaiting).length;
  const spent = spending(usage);
  const total = Object.values(d.start.workspace.prefs['limits'] ?? {}).reduce<number>((n, x) => n + Number(x), 0);
  if (tasks.length === 0) {
    return (
      <View>
        <Head title="No agent is working" lead="Long tasks show here while they run. Anything that leaves the company waits for a person." />
        <Empty title="Give an agent something to do" action={<button type="button" className="main" onClick={() => { const ask = d.rooms.find((r) => r.kind === 'ask'); if (ask) d.openRoom(ask.id); }}>Ask Teamspace</button>}>
          {d.start.agents.length === 0 ? 'First connect Claude, ChatGPT or Grok under Settings, Agents.' : 'Write what you need in the chat.'}
        </Empty>
      </View>
    );
  }
  const stuck = waiting > 0 ? `${waiting} ${plural(waiting, 'draft waits', 'drafts wait')} for your yes.` : 'None needs you.';
  return (
    <View>
      <Head title={working ? `${capital(inWords(working))} ${plural(working, 'agent is', 'agents are')} working` : 'No agent is working'} lead={`${stuck} Anything that leaves the company waits for a person.`} />
      <Numbers
        all={[
          ['Working', working, 'None stuck'], ['Finished', ended.length, 'Since yesterday'],
          ['Waiting for you', waiting, waiting ? 'Open them in Emails' : 'No approvals open'], ['Spent', money(spent.total), total ? `Of £${total} this month` : 'This month'],
        ]}
      />
      {going.map((r) => <Task key={r.id} run={r} spent={spent.byAgent[r.agent]} />)}
      {ended.length > 0 && (
        <div className="gap"><Panel title="Finished since yesterday">
          <Table head={[['Work', '56%'], ['By', '20%'], ['Result', '24%']]} rows={ended.map((r) => [r.title, agentName(r.agent), r.answer.slice(0, 80)])} />
        </Panel></div>
      )}
      {ofKind(d.work, 'conflict').some((c) => c.work.state === 'open') && !d.start.workspace.demo && <p className="foot">One agent stopped at a decision. Open Decisions to answer it.</p>}
    </View>
  );
}

function Task({ run, spent }: { run: Run; spent: { cost: number; tokens: number } | undefined }) {
  const d = useDesk();
  const { data } = useGet<RunDetail>(`/runs/${run.id}`, ['run']);
  const { busy, error, work } = useWork();
  const steps = data?.steps ?? [];
  const last = steps[steps.length - 1];
  const before = steps[steps.length - 2];
  const by = d.people.find((p) => p.id === run.asked_by);
  const paused = run.status === 'paused';
  const limit = limitOf(d.start.workspace, run.agent);
  return (
    <section className="panel agentcard">
      <div>
        <Robot agent={run.agent} size={34} />
        <div><b style={{ display: 'block' }}>{run.question || run.title}</b><div className="sm">{agentName(run.agent)}, asked by {firstName(by?.name ?? 'someone')}</div></div>
        <span className="med" style={{ fontSize: 13 }}>{paused ? 'Paused' : 'Working'}</span>
        <button type="button" className="quiet low" disabled={busy} onClick={() => void work(() => api('POST', `/runs/${run.id}/${paused ? 'resume' : 'pause'}`, {}))}>{paused ? 'Resume' : 'Pause'}</button>
      </div>
      <Steps at={progress(d, run.id)} />
      <div className="now"><span><b>Now:</b> {last?.title ?? 'getting ready'}</span><span className="sm">{money(spent)}{limit ? ` of £${limit}` : ''} this month</span></div>
      <div className="sm">{error ?? (before ? `Before this: ${before.title}` : '')}</div>
    </section>
  );
}
