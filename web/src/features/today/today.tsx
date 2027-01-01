/** The day at a glance: what needs you, then how things are going. */
import { capital, inWords, longDay, monthName, percent, plural } from '../../lib/words';
import { ACCEPTED, Columns, Key, SENT, Totals } from '../../ui/charts';
import { Tile } from '../../ui/icon';
import { Bar, Numbers, Panel, SeeAll, Steps, View } from '../../ui/panel';
import { agentName } from '../../ui/robot';
import { progress } from '../agents/progress';
import { agreements, code, compared, goalPoints, outreach, shortWeekday, unitTitle } from '../shell/numbers';
import { ofKind, useDesk } from '../shell/desk';
import { First } from './first';
import { needs } from './needs';

export function Today() {
  const d = useDesk();
  const { workspace } = d.start;
  const now = new Date();
  const all = needs(d);
  const c = code(d.items, now);
  const o = outreach(d.work, now);
  const a = agreements(d.work);
  const moves = ofKind(d.work, 'move').filter((m) => !m.work.approved).length;
  const points = goalPoints(d.work);
  const first = points[0];
  const grown = first ? workspace.goal_done - first.value : 0;
  const before = new Date(now.getFullYear(), now.getMonth() - 1, 1);
  const working = d.runs.filter((r) => r.title && ['queued', 'working'].includes(r.status)).reverse();
  const hasGoal = workspace.goal_target > 0;
  const quiet = d.items.length === 0 && o.month.length === 0 && a.all.length === 0;
  const beside = all.slice(1, 3);
  return (
    <View className="today">
      <div className="blocks">
        <First all={all} />
        {(beside.length > 0 || hasGoal) && (
          <div className="nextblocks">
            {beside.map((n) => (
              <section key={n.key} className="block">
                <h2>{n.title}</h2><p>{[n.why, n.due !== 'No date' && n.due].filter(Boolean).join('. ')}</p>
                <div><button type="button" className="quiet" onClick={n.open}>{n.button}</button></div>
              </section>
            ))}
            {beside.length < 2 && hasGoal && (
              <section className="block">
                <h2>{workspace.goal}</h2><p>{moves > 0 ? `${capital(inWords(moves))} ${plural(moves, 'move is', 'moves are')} ready for your yes` : 'No move waits for you'}</p>
                <div><button type="button" className="quiet" onClick={() => d.open('goal')}>Open the goal</button></div>
              </section>
            )}
          </div>
        )}
      </div>
      {all.length > 3 && (
        <ul className="needs panel" aria-label="Also waiting for you">
          {all.slice(3).map((n) => (
            <li key={n.key}>
              <Tile name={n.icon} />
              <div className="grow"><div className="med">{n.title}</div><div className="sm">{n.why}</div></div>
              <span className="due">{n.due}</span>
              <button type="button" className="quiet" onClick={n.open}>{n.button}</button>
            </li>
          ))}
        </ul>
      )}
      {(hasGoal || working.length > 0) && (
        <div className="strip">
          {hasGoal && (
            <button type="button" onClick={() => d.open('goal')} aria-label={`Goal: ${workspace.goal}, ${workspace.goal_done} of ${workspace.goal_target}`}>
              <strong>{workspace.goal_done}</strong><span className="grow"><b>of {workspace.goal_target} {workspace.goal_unit}</b><Bar part={percent(workspace.goal_done, workspace.goal_target)} /></span>
            </button>
          )}
          {working.slice(0, 3).map((r) => <div key={r.id}><b>{agentName(r.agent)}</b><span className="mut">{r.title}</span></div>)}
        </div>
      )}
      {(!quiet || hasGoal) && (
        <>
          <Numbers
            all={[
              ['Merged, 7 days', c.merged, compared(c.more, 'last week')],
              ['NDAs signed', `${a.signed.length} of ${a.all.length}`, `${a.ours.length} waiting for you`],
              ['LinkedIn accepted', `${o.accepted.length} of ${o.month.length}`, `${percent(o.accepted.length, o.month.length)}% this month`],
              [hasGoal ? `Active ${workspace.goal_unit}` : 'Goal', workspace.goal_done, first ? `${Math.abs(grown)} ${grown < 0 ? 'fewer' : 'more'} than ${monthName(before)}` : unitTitle(workspace.goal_unit)],
            ]}
          />
          <div className="two gap">
            <Panel title="Merged per day" side={<SeeAll onClick={() => d.open('code')}>Open code</SeeAll>}>
              <Columns label="Merged per day" height={130} all={c.week.map((x) => ({ value: x.merged, label: shortWeekday(x.day), tip: `${shortWeekday(x.day)} ${longDay(x.day)}`, note: `${x.merged} merged` }))} />
            </Panel>
            <Panel title="LinkedIn requests" side={<span className="keys push"><Key colour={SENT}>Sent</Key><Key colour={ACCEPTED}>Accepted</Key></span>}>
              {o.reports.length > 1 ? <Totals all={o.reports} height={130} name={longDay} /> : <p className="mut">The chart starts with your second request this month.</p>}
            </Panel>
          </div>
          <Panel title="Agents at work" note={working.length ? 'None needs you' : 'None is working'} side={<SeeAll onClick={() => d.open('agents')}>See all</SeeAll>}>
            {working.map((r) => (
              <div key={r.id} className="atwork"><div><span className="med">{r.title}</span> <span className="sm">{agentName(r.agent)}</span></div><Steps at={progress(d, r.id)} /></div>
            ))}
          </Panel>
        </>
      )}
    </View>
  );
}
