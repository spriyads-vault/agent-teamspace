/** Finished work with every claim tested, so a person can say yes quickly. */
import { messageOf } from '../../lib/client';
import { Icon } from '../../ui/icon';
import { Bar, Empty, Head, Panel, Table, View } from '../../ui/panel';
import { agentName } from '../../ui/robot';
import type { Work } from '../../api/Work';
import { ofKind, saveWork, useDesk } from '../shell/desk';
import { firstName } from '../../lib/words';
import { waitingReviews } from './waiting';

export function Review() {
  const d = useDesk();
  const all = ofKind(d.work, 'review');
  const r = waitingReviews(d.work)[0] ?? all[all.length - 1];
  if (!r) {
    return (
      <View>
        <Head title="Nothing is waiting for you" lead="Finished work comes here with its proof." />
        <Empty title="No reviews yet">Your own tests can send a finished change here, with each claim and whether it held. The API guide shows how.</Empty>
      </View>
    );
  }
  const w = r.work;
  const good = w.claims.filter((c) => c.proven).length;
  const wrong = w.claims.length - good;
  const by = agentName(w.by);
  const set = async (state: typeof w.state, then: string) => {
    try {
      await saveWork(r, { ...w, state } satisfies Work);
      if (then) d.say(then);
    } catch (e) {
      d.say(messageOf(e));
    }
  };
  const sendBack = async () => {
    await set('fixing', '');
    const bad = w.claims.filter((c) => !c.proven).map((c) => c.claim).join('; ');
    await d.ask(d.start.workspace.demo ? `${by}, fix the double reminder and prove it.` : `${by}, this claim about “${w.title}” is not true yet: ${bad}. Please fix it and prove it.`);
  };
  const title = w.state === 'live' ? 'Nothing is waiting for you' : wrong === 0 ? (d.start.workspace.demo ? `${w.title} are ready to go live` : `${w.title} is ready for your yes`) : `${wrong === 1 ? 'One claim is' : `${wrong} claims are`} not true yet`;
  // A sample company goes live here. In a real one this only records your yes.
  const { demo } = d.start.workspace;
  const owner = d.people.find((p) => p.title === 'Engineering');
  return (
    <View>
      <Head title={title} lead={`${w.title}, built by ${by}${demo && owner ? ` for ${firstName(owner.name)}` : ''}. About a minute to read.`}>
        <div>
          {w.state === 'live' ? <button type="button" className="quiet" onClick={() => void set('open', '')}>Undo, take it back</button>
            : wrong === 0 ? <button type="button" className="main" onClick={() => void set('live', demo ? `${w.title} are live. You can undo this for 7 days.` : `You approved ${w.title}. Release it the way you usually do.`)}>{demo ? 'Approve and go live' : 'Approve'}</button>
              : w.state === 'fixing' ? <span className="shine" style={{ lineHeight: '34px' }}>{by} is fixing it</span>
                : <button type="button" className="main" onClick={() => void sendBack()}>Send back to {by}</button>}
        </div>
      </Head>
      <section className="panel">
        <h2>What changes for people</h2>
        <p style={{ margin: '6px 0 14px', fontSize: 15, lineHeight: 1.55 }}>{w.about}</p>
        <div className="tags">
          <span className="sm">Touches</span>{w.touches.map((t) => <b key={t} className="on">{t}</b>)}
          <span className="sm" style={{ marginLeft: 10 }}>Leaves alone</span>{w.leaves_alone.map((t) => <b key={t}>{t}</b>)}
        </div>
      </section>
      <div className="gap">
        <Panel title={`What ${by} said, and what we found`} note={`${good} of ${w.claims.length} proven`}>
          <Bar part={(good / Math.max(1, w.claims.length)) * 100} style={{ marginBottom: 14 }} />
          <Table
            head={[['Claim', '36%'], ['How it was tested', '44%'], ['Result', '20%']]}
            rows={w.claims.map((c) => [c.claim, c.test, c.proven
              ? <span key="r" className="verdict good"><Icon name="tick" size={15} weight={2.2} />Proven</span>
              : <span key="r" className="verdict wrong"><Icon name="close" size={14} weight={2.2} />Not true</span>])}
          />
        </Panel>
      </div>
      <Panel title="Safe to go live?">
        <div className="three">{w.checks.map((c) => <div key={c.title} className="safe"><Icon name="tick" weight={2} /><div><div className="med">{c.title}</div><div className="sm">{c.detail}</div></div></div>)}</div>
      </Panel>
      <p className="foot">{demo ? 'Teamspace tests claims itself. It never relies on the agent’s own summary.' : 'Each result comes from the test that sent it, not from the agent’s own summary.'}</p>
    </View>
  );
}
