/** A conversation: messages, answers and the box to write in. */
import { useEffect, useLayoutEffect, useRef, useState, type RefObject } from 'react';
import type { Message } from '../../api/Message';
import type { Room } from '../../api/Room';
import type { Run } from '../../api/Run';
import { api } from '../../lib/client';
import { useGet, useOnline } from '../../lib/live';
import { firstName, list, plural } from '../../lib/words';
import { Wrong, useWork } from '../../ui/controls';
import { Icon } from '../../ui/icon';
import { Robot, agentName } from '../../ui/robot';
import { useDesk, type Desk } from '../shell/desk';
import { lookAt, markRead } from '../shell/notices';
import { AgentSays } from './agent-says';
import { agentsIn } from './calls';
import { Composer } from './composer';
import { PAGE, merge, remove, replace, type Log } from './log';
import { Turn } from './turn';

/** `start` is a thread to open at once, from a notice. `close` is there when it
 *  stands beside the work. */
export function Chat({ room, start, close }: { room: Room; start: string | null; close: (() => void) | null }) {
  const d = useDesk();
  const me = d.start.person;
  const online = useOnline();
  const { data: newest, error } = useGet<Message[]>(`/rooms/${room.id}/messages`, ['message']);
  const { data: runs } = useGet<Run[]>(`/runs?room=${room.id}`, ['run']);
  const { data: members } = useGet<string[]>(room.kind === 'private' ? `/rooms/${room.id}/members` : null, ['rooms']);
  const [log, setLog] = useState<Log>({ all: [], from: null, noMore: false });
  if (newest && newest !== log.from) setLog(merge(log, newest));
  /** The thread that is open, and that the next message joins. */
  const [thread, setThread] = useState<string | null>(start);
  const { data: threaded } = useGet<Message[]>(thread ? `/messages/${thread}/thread` : null, ['message']);
  const [threadRoot, ...answers] = threaded ?? [];
  const more = useWork();
  const box = useRef<HTMLDivElement>(null);
  const near = useRef(true);
  // A room opens at its newest words, except the very first screen, where a
  // short conversation reads from the top.
  const toEnd = () => { if (near.current && box.current) box.current.scrollTop = box.current.scrollHeight; };

  const answered = new Set(log.all.map((m) => m.run_id));
  // Long tasks have a title. They are shown under Agents, not here.
  const active = (runs ?? []).filter((r) => !r.title && ['queued', 'working'].includes(r.status) && !answered.has(r.id)).reverse();
  useLayoutEffect(toEnd, [log.all.length, active.length]);

  const last = log.all[log.all.length - 1]?.seq;
  // A message is read when a person can see it, so not in a tab in the
  // background.
  const seen = useSeen(box);
  useEffect(() => {
    if (seen && last !== undefined && room.joined) void api('POST', `/rooms/${room.id}/read`, { seq: last }).catch(() => undefined);
  }, [seen, last, room.id, room.joined]);
  const here = `room/${room.id}`;
  const links = [here, ...(thread ? [`${here}/${thread}`] : [])].join(' ');
  useEffect(() => lookAt(seen ? links.split(' ') : []), [seen, links]);
  const unread = d.notices.filter((n) => links.split(' ').includes(n.link)).map((n) => n.link).join(' ');
  useEffect(() => { if (seen && unread) new Set(unread.split(' ')).forEach(markRead); }, [seen, unread]);

  const other = d.people.find((p) => p.id === room.with);
  const inside = d.people.filter((p) => p.id !== me.id && !p.removed && (room.kind === 'open' || members?.includes(p.id)));
  const about = room.kind === 'ask' ? 'Only you can see this'
    : other ? [other.title, other.away && `away ${other.away}`].filter(Boolean).join(', ')
      : room.kind === 'open' ? `Everyone in ${d.start.workspace.name}`
        : `You, ${list([...inside.map((p) => firstName(p.name)), ...(d.start.workspace.demo ? room.agents : agentsIn(room, d.start)).map(agentName)])}`;
  const loadOlder = () => more.work(async () => {
    const page = await api<Message[]>('GET', `/rooms/${room.id}/messages?before=${log.all[0]?.seq ?? 0}`);
    near.current = false;
    setLog((l) => ({ ...l, all: [...page, ...l.all], noMore: page.length < PAGE }));
  });
  const edited = (m: Message) => setLog((l) => replace(l, m));
  const deleted = (m: Message) => setLog((l) => remove(l, m));
  const turn = (m: Message) => (
    <Turn key={m.id} m={m} answers={thread === m.id ? answers : null} runs={runs ?? []} onThread={(open) => setThread(open ? m.id : null)} onEdit={edited} onDelete={deleted} onGrow={toEnd} />
  );
  // A thread that began before the oldest message here shows at the end.
  const away = threadRoot && !log.all.some((m) => m.id === threadRoot.id) ? threadRoot : null;

  return (
    <section className={close ? 'chat beside' : 'chat'} aria-label="Chat">
      <header>
        <h2>{other ? firstName(other.name) : room.name}</h2><p className="cut">{online ? about : 'You are offline. Trying again…'}</p>
        {(room.kind === 'private' || room.kind === 'open') && (
          <button type="button" className="inroom" aria-label="People in this room" onClick={() => d.show({ is: 'room', room })}>
            {inside.slice(0, 4).map((p) => <Robot key={p.id} face={p.face} size={22} />)}<Icon name="plus" size={15} />
          </button>
        )}
        {close && <button type="button" className="round" aria-label="Close chat" onClick={close}><Icon name="close" size={18} /></button>}
      </header>
      <div ref={box} className="log thin" role="log" aria-live="off" onScroll={(e) => { const t = e.currentTarget; near.current = t.scrollHeight - t.scrollTop - t.clientHeight < 80; }}>
        <Wrong>{error ?? more.error}</Wrong>
        {log.all.length >= PAGE && !log.noMore && <div><button type="button" className="quiet" disabled={more.busy} onClick={() => void loadOlder()}>Show older messages</button></div>}
        {newest?.length === 0 && active.length === 0 && <Hello room={room} />}
        {log.all.map(turn)}
        {away && <div className="sm">From earlier in this room</div>}
        {away && turn(away)}
        {active.map((r) => <AgentSays key={r.id} agent={r.agent} run={r} onGrow={toEnd} />)}
      </div>
      <div role="status" className="hidden">{active[0] ? `${agentName(active[0].agent)} is answering` : news(log.all[log.all.length - 1], d, me.id)}</div>
      <Composer key={thread} room={room} thread={thread ? (log.all.find((m) => m.id === thread) ?? threadRoot) : undefined} endThread={() => setThread(null)} people={inside} name={other ? firstName(other.name) : room.name} running={active.find((r) => r.asked_by === me.id)} onSent={() => { near.current = true; }} />
    </section>
  );
}

/** What a screen reader says when a message arrives: that one, not the whole room. */
function news(m: Message | undefined, d: Desk, me: string): string {
  if (!m || m.person_id === me || m.deleted) return '';
  const who = m.agent ? agentName(m.agent) : firstName(d.people.find((p) => p.id === m.person_id)?.name ?? 'Someone');
  const more = m.replies > 0 ? `. ${m.replies} ${plural(m.replies, 'reply', 'replies')}` : '';
  return `${who}: ${m.body.slice(0, 300)}${more}`;
}

/** Is this part of the page in front of the person right now? */
function useSeen(box: RefObject<HTMLElement | null>): boolean {
  const [seen, setSeen] = useState(false);
  useEffect(() => {
    // An element that is not shown has no place on the page.
    const look = () => setSeen(document.visibilityState === 'visible' && (box.current?.getClientRects().length ?? 0) > 0);
    look();
    document.addEventListener('visibilitychange', look);
    addEventListener('resize', look);
    return () => { document.removeEventListener('visibilitychange', look); removeEventListener('resize', look); };
  }, [box]);
  return seen;
}

function Hello({ room }: { room: Room }) {
  const d = useDesk();
  if (room.kind !== 'ask') return <div className="sm" style={{ textAlign: 'center' }}>Nothing here yet. Write the first message.</div>;
  return (
    <div>
      <h2>Hello {firstName(d.start.person.name)}. What needs doing?</h2>
      <p className="mut" style={{ margin: '6px 0 0' }}>Ask about the company, or give an agent a task. Anything that leaves the company waits for your yes.</p>
      {d.start.agents.length === 0 && <p className="sm">No AI model is connected, so Teamspace can only search for now. <a href="#/settings/agents">Connect one</a></p>}
      <div className="chips">{['What needs my attention today?', 'What did we decide so far?'].map((q) => <button key={q} type="button" className="quiet" onClick={() => void d.ask(q)}>{q}</button>)}</div>
    </div>
  );
}
