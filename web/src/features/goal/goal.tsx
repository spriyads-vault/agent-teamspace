/** One goal, what holds it back, and the next moves towards it. */
import type { Record as WorkRecord } from '../../api/Record';
import { messageOf } from '../../lib/client';
import { capital, dayOf, inWords, longDay, monthName, plural } from '../../lib/words';
import { Pace } from '../../ui/charts';
import { Empty, Head, Panel, View } from '../../ui/panel';
import { Robot } from '../../ui/robot';
import { goalPoints, unitTitle } from '../shell/numbers';
import { ofKind, saveWork, useDesk, type Of } from '../shell/desk';

/** "one and a half", for the small numbers people plan with. */
function halves(n: number): string {
  const whole = Math.floor(n);
  const half = n - whole >= 0.25 && n - whole < 0.75;
  if (half) return whole === 0 ? 'half a' : `${inWords(whole)} and a half`;
  return inWords(Math.max(1, Math.round(n)));
}

export function Goal() {
  const d = useDesk();
  const w = d.start.workspace;
  const points = goalPoints(d.work);
  const set = () => d.show({ is: 'add', what: 'goal' });
  if (w.goal_target <= 0) {
    return (
      <View>
        <Head title="Your goal" lead="One number that everyone works towards." />
        <Empty title="No goal yet" action={<button type="button" className="main" onClick={set}>Set your goal</button>}>Pick something you can count, such as customers, and the day you want to reach it.</Empty>
      </View>
    );
  }
  const by = w.goal_by ? dayOf(w.goal_by) : null;
  const left = Math.max(0, w.goal_target - w.goal_done);
  const now = new Date();
  const weeks = by ? Math.max(1, (by.getTime() - now.getTime()) / (7 * 86_400_000)) : 1;
  const first = points[0];
  const grown = first ? w.goal_done - first.value : 0;
  const blockers = ofKind(d.work, 'blocker');
  const moves = ofKind(d.work, 'move');
  const parked = ofKind(d.work, 'parked');
  const lead = left === 0 ? 'You are there. Set the next one when you are ready.'
    : `You need about ${halves(left / weeks)} new ${w.goal_unit} a week.${grown > 0 ? ` ${monthName(now)} brought ${inWords(grown)}.` : ''}`;
  return (
    <View>
      <Head title={left === 0 ? 'You reached your goal' : `${capital(inWords(left))} more ${w.goal_unit}${by ? ` by ${longDay(by)}` : ''}`} lead={lead} />
      <div className="two">
        <Panel title={unitTitle(`active ${w.goal_unit}`)} note="Dashed line is the pace you need">
          {points.length > 1 && by ? <Pace points={points} target={w.goal_target} by={by} unit={`active ${w.goal_unit}`} name={longDay} /> : <p className="mut">The chart starts when you have two numbers. <button type="button" className="text" onClick={set}>Add today’s</button></p>}
        </Panel>
        <Panel title="What holds you back" note="Last 7 days">
          {blockers.length > 0 ? <ol className="reasons">{blockers.map((b) => <li key={b.id}><b>{b.work.title}</b> {b.work.detail}</li>)}</ol> : <p className="mut">Nothing noted yet. Add it with the plus button in the chat.</p>}
        </Panel>
      </div>
      <div className="gap">
        <Panel title={moves.length ? `Next ${inWords(moves.length)} ${plural(moves.length, 'move')}` : 'Next moves'} note="In order of how much they help">
          {moves.length > 0 ? <ul className="moves">{moves.map((m) => <Move key={m.id} m={m} />)}</ul> : <p className="mut">No moves yet. Ask Teamspace what to work on next.</p>}
        </Panel>
      </div>
      {parked.length > 0 && (
        <Panel title={by ? `Parked until ${monthName(new Date(by.getFullYear(), by.getMonth() + 1, 1))}` : 'Parked'} note="These are good ideas that do not help this goal">
          <div className="tags parked">{parked.map((p) => <b key={p.id}>{p.work.title}</b>)}</div>
        </Panel>
      )}
      <p className="foot">{d.start.workspace.demo ? 'Every Friday at 4 pm, Teamspace shows you what you planned, what happened and what to drop.' : 'Ask Teamspace what to drop when the list grows. A short list gets done.'}</p>
    </View>
  );
}

function Move({ m }: { m: WorkRecord & { work: Of<'move'> } }) {
  const d = useDesk();
  const flip = async () => {
    try {
      await saveWork(m, { ...m.work, approved: !m.work.approved });
      // In a real company an agent starts the work, and anything it wants to
      // send still waits for its own yes.
      if (!m.work.approved && !d.start.workspace.demo) await d.ask(`Please start on this: ${m.work.title}. ${m.work.why}`);
    } catch (e) {
      d.say(messageOf(e));
    }
  };
  return (
    <li>
      <Robot agent={m.work.agent} size={30} />
      <div className="grow"><div className="med">{m.work.title}</div><div className="sm">{m.work.why}</div><div className="good">{m.work.approved ? m.work.news : ''}</div></div>
      <button type="button" className="quiet" onClick={() => void flip()}>{m.work.approved ? 'Undo' : 'Approve'}</button>
    </li>
  );
}
