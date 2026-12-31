/** One message with the thread under it. */
import type { Message } from '../../api/Message';
import type { Run } from '../../api/Run';
import { plural, whenLong } from '../../lib/words';
import { AgentSays } from './agent-says';
import { Said } from './said';

interface Props {
  m: Message;
  /** The answers, when the thread is open. */
  answers: readonly Message[] | null;
  runs: readonly Run[];
  onThread: (open: boolean) => void;
  onEdit: (m: Message) => void;
  onDelete: (m: Message) => void;
  onGrow: () => void;
}

export function Turn({ m, answers, runs, onThread, onEdit, onDelete, onGrow }: Props) {
  const flip = () => onThread(answers === null);
  const count = answers === null ? m.replies : 0;
  const list = answers !== null && answers.length > 0 && (
    <div className="answers">
      {answers.map((x) => (x.agent
        ? <AgentSays key={x.id} agent={x.agent} run={runs.find((r) => r.id === x.run_id)} text={x.body} onGrow={onGrow} />
        : <Said key={x.id} m={x} answers={0} onThread={flip} onEdit={onEdit} onDelete={onDelete} />))}
    </div>
  );
  if (!m.agent) return <Said m={m} answers={count} onThread={flip} onEdit={onEdit} onDelete={onDelete}>{list}</Said>;
  return (
    <div className="message" tabIndex={-1}>
      <AgentSays agent={m.agent} run={runs.find((r) => r.id === m.run_id)} text={m.body} onGrow={onGrow} />
      <div className="tools"><time dateTime={m.created_at}>{whenLong(m.created_at)}</time><button type="button" onClick={flip}>Reply</button></div>
      {count > 0 && <button type="button" className="text thread" onClick={flip}>{count} {plural(count, 'reply', 'replies')}</button>}
      {list}
    </div>
  );
}
