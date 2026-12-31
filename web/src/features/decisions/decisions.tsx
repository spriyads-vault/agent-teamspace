/** What the company decided. Agents read these before they start. */
import type { Record as WorkRecord } from '../../api/Record';
import { api, messageOf } from '../../lib/client';
import { dayOf, longDay, youFor } from '../../lib/words';
import { Empty, Head, Panel, Table, View } from '../../ui/panel';
import { Logo, Robot, agentName } from '../../ui/robot';
import { ofKind, saveWork, useDesk, type Of } from '../shell/desk';

export function Decisions() {
  const d = useDesk();
  const saved = d.decisions.filter((x) => x.status === 'saved');
  const heard = d.decisions.filter((x) => x.status === 'suggested');
  const me = d.start.person.name;
  const run = (path: string, method: 'POST' | 'DELETE', done: string) =>
    api(method, path, method === 'POST' ? {} : undefined).then(() => done && d.say(done), (e: unknown) => d.say(messageOf(e)));
  const note = 'Every agent reads these before it starts, and stops if its work goes against one.';
  return (
    <View>
      <Head title={`${saved.length} ${saved.length === 1 ? 'decision' : 'decisions'}, kept for you`} lead={note} />
      {ofKind(d.work, 'conflict').map((c) => <Clash key={c.id} c={c} />)}
      {heard.map((h) => (
        <div key={h.id} className="softbar" style={{ marginBottom: 16 }}>
          <Logo size={26} />
          <span style={{ flex: '1 1 240px' }}><b>Heard in {agentName(h.decided_by)}:</b> “{h.body}” Save it as a decision?</span>
          <button type="button" className="main" onClick={() => void run(`/decisions/${h.id}/save`, 'POST', 'Saved. Agents follow it from now on.')}>Save</button>
          <button type="button" className="quiet" onClick={() => void run(`/decisions/${h.id}`, 'DELETE', '')}>Not a decision</button>
        </div>
      ))}
      {saved.length > 0 ? (
        <Panel title="Used most by your agents">
          <Table
            head={[['Decision', '36%'], ['Why', '34%'], ['Decided', '30%']]}
            rows={saved.slice(0, 5).map((x) => [x.body, x.why, `${youFor(x.decided_by, me).replace(me.split(' ').slice(1).join(' '), '').replace(/ +/g, ' ').trim()}, ${longDay(new Date(x.created_at))}`])}
          />
        </Panel>
      ) : (
        <Empty title="No decisions yet" action={<button type="button" className="main" onClick={() => d.show({ is: 'add', what: 'decision' })}>Save the first one</button>}>
          Write down what you agreed and why. An agent stops and asks when its work goes against it.
        </Empty>
      )}
      <p className="foot">Teamspace suggests decisions it hears in rooms, calls and email. A person always saves them.</p>
    </View>
  );
}

/** An agent stopped at a decision, and a person says which side is right. */
function Clash({ c }: { c: WorkRecord & { work: Of<'conflict'> } }) {
  const d = useDesk();
  const w = c.work;
  const agent = agentName(w.agent);
  const set = (state: typeof w.state) => void saveWork(c, { ...w, state }).catch((e: unknown) => d.say(messageOf(e)));
  const undo = <button type="button" className="quiet" onClick={() => set('open')}>Undo</button>;
  if (w.state === 'kept') {
    return <div className="notebar panel"><Robot agent={w.agent} size={28} /><span>You kept the decision. {agent} is rewriting the page to {w.decision.split(',')[0]?.toLowerCase()}.</span>{undo}</div>;
  }
  if (w.state === 'changed') {
    return <div className="notebar panel"><Logo size={26} /><span>You changed your mind about “{w.decision}”. Save the new decision, so every agent follows it.</span>{undo}</div>;
  }
  return (
    <section className="panel clash">
      <div>
        <Robot agent={w.agent} size={32} />
        <div className="grow">
          <h2>{agent} stopped, because its work goes against a decision</h2>
          <div className="two">
            <div><div className="sm">You decided on {longDay(dayOf(w.decided_on))}</div><div className="med" style={{ marginTop: 2 }}>{w.decision}</div><div className="sm">{w.why}</div></div>
            <div><div className="sm">{w.said}</div><div className="med" style={{ marginTop: 2 }}>{w.problem}</div><div className="sm">{w.problem_from}</div></div>
          </div>
          <div className="tags" style={{ gap: 8 }}>
            <button type="button" className="main" onClick={() => set('kept')}>Keep our decision</button>
            <button type="button" className="quiet" onClick={() => set('changed')}>Change the decision</button>
          </div>
        </div>
      </div>
    </section>
  );
}
