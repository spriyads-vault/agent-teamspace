/** One message from a person, its thread, and what you can do with it. */
import { useState, type ReactNode } from 'react';
import type { Message } from '../../api/Message';
import { api, messageOf } from '../../lib/client';
import { firstName, plural, whenLong } from '../../lib/words';
import { Robot } from '../../ui/robot';
import { useDesk } from '../shell/desk';

/** Marks the names a message calls, so people see it is for them. */
function Body({ m }: { m: Message }) {
  if (m.mentions.length === 0) return <>{m.body}</>;
  return <>{m.body.split(/(@[\p{L}\p{N}]+)/u).map((t, n) => (t.startsWith('@') ? <b key={n} className="call">{t}</b> : t))}</>;
}

interface Props { m: Message; answers: number; onThread: () => void; onEdit: (m: Message) => void; onDelete: (m: Message) => void; children?: ReactNode }

export function Said({ m, answers, onThread, onEdit, onDelete, children }: Props) {
  const d = useDesk();
  const mine = m.person_id === d.start.person.id;
  const who = d.people.find((p) => p.id === m.person_id);
  const [editing, setEditing] = useState<string | null>(null);
  const [sure, setSure] = useState(false);
  const fail = (e: unknown) => d.say(messageOf(e));
  const save = () => {
    const body = editing?.trim();
    if (body) api<Message>('PUT', `/messages/${m.id}`, { body }).then((now) => { onEdit(now); setEditing(null); }, fail);
  };
  const drop = () => { if (sure) api('DELETE', `/messages/${m.id}`).then(() => onDelete(m), fail); else setSure(true); };
  const tools = !m.deleted && (
    <div className="tools" onBlur={() => setSure(false)} onMouseLeave={() => setSure(false)}>
      <time dateTime={m.created_at}>{whenLong(m.created_at)}</time>
      {!m.parent_id && <button type="button" onClick={onThread}>Reply</button>}
      {mine && <button type="button" onClick={() => setEditing(m.body)}>Edit</button>}
      {mine && <button type="button" onClick={drop}>{sure ? 'Press again to delete' : 'Delete'}</button>}
    </div>
  );
  const words = m.deleted ? <span className="mut">This message was deleted</span> : editing === null ? <><Body m={m} />{m.edited_at && <span className="sm"> (edited)</span>}</> : (
    <textarea
      aria-label="Edit your message" className="editing" rows={2} value={editing} onChange={(e) => setEditing(e.target.value)}
      onKeyDown={(e) => { if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); save(); } if (e.key === 'Escape') setEditing(null); }}
    />
  );
  return (
    <div className="message" tabIndex={-1}>
      {mine ? <div className="mine"><div>{words}</div></div>
        : <div className="said"><Robot face={who?.face} size={28} /><div><div className="who">{who ? firstName(who.name) : 'Someone'}</div><div className="words">{words}</div></div></div>}
      {tools}
      {answers > 0 && <button type="button" className="text thread" onClick={onThread}>{answers} {plural(answers, 'reply', 'replies')}</button>}
      {children}
    </div>
  );
}
