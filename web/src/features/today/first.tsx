/** The big block on Today: the most urgent thing, ready for a yes. */
import { api } from '../../lib/client';
import { useKept } from '../../lib/kept';
import { capital, inWords, longDay, plural, weekday } from '../../lib/words';
import { useWork } from '../../ui/controls';
import { useDesk } from '../shell/desk';
import type { Need } from './needs';

/** More dots than this are too small to count, so a bar says it instead. */
const DOTS = 60;

export function First({ all }: { all: readonly Need[] }) {
  const d = useDesk();
  const n = all[0];
  const now = new Date();
  const { goal_target: target } = d.start.workspace;
  const ask = d.rooms.find((r) => r.kind === 'ask');
  /** A company that has just started is told what to do first. */
  const fresh = !n && target <= 0;
  return (
    <section className="urgent" aria-label="Most urgent">
      <div>
        <div>
          <p>{weekday(now)} {longDay(now)}. {all.length === 0 ? 'Nothing needs you' : `${capital(inWords(all.length))} ${plural(all.length, 'thing needs', 'things need')} you`}</p>
          <h1>{n ? n.title : fresh ? 'Start with your goal' : 'You are all caught up'}</h1>
          <p>{n ? (n.due && n.due !== 'No date' && n.due !== 'Failed' ? (n.mail ? `Due ${n.due.toLowerCase()}` : n.due) : n.why) : fresh ? 'Say what you want to reach and by when. Then connect your email or GitHub in Settings, and what needs you appears here.' : 'Ask an agent for something, or look at how things are going below.'}</p>
        </div>
        {target > 0 && target <= DOTS && <Dots />}
      </div>
      {n?.mail?.work.reply ? <ReadyReply key={n.key} need={n} id={n.mail.id} base={n.mail.work.reply.base} /> : (
        <div className="readycard">
          <div><span className="grow">{n ? n.why : 'Agents prepare the work. Nothing leaves the company without your yes.'}</span>
            {n ? <button type="button" className="main" onClick={n.open}>{n.button}</button> : fresh ? <button type="button" className="main" onClick={() => d.show({ is: 'add', what: 'goal' })}>Set your goal</button> : ask && <button type="button" className="main" onClick={() => d.openRoom(ask.id)}>Ask something</button>}
          </div>
        </div>
      )}
    </section>
  );
}

/** The words here are the words that leave, so all of them can be read. */
function ReadyReply({ need, id, base }: { need: Need; id: string; base: string }) {
  const d = useDesk();
  const { busy, error, work } = useWork();
  // If the person already changed the reply under Emails, theirs is shown.
  const [words] = useKept(`reply ${id}`, base);
  const send = () => void work(() => api('POST', `/work/${id}/send`, { body: words }).then(() => d.say('Your reply is on its way.')));
  return (
    <div className="readycard">
      <div className="readywords thin" role="region" aria-label="The reply">{words}</div>
      <div>
        <button type="button" className="main" disabled={busy || !words.trim()} onClick={send}>Send reply</button>
        <button type="button" className="quiet" onClick={need.open}>Edit</button>
        <span className="sm push">{error ? <span className="wrong" role="alert">{error}</span> : 'Written by an agent. Nothing is sent until you press send'}</span>
      </div>
    </div>
  );
}

/** One dot for each step to the goal. */
function Dots() {
  const { goal_done: done, goal_target: target, goal_unit: unit } = useDesk().start.workspace;
  const left = Math.max(0, target - done);
  return (
    <div className="goaldots">
      <div role="img" aria-label={`${done} of ${target} ${unit}`}>{Array.from({ length: target }, (_, i) => <i key={i} className={i < done ? 'on' : ''} />)}</div>
      <span><b>{done}</b> {unit}</span><span>{left > 0 ? `${left} to go` : 'Goal reached'}</span>
    </div>
  );
}
