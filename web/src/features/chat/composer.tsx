/** The box people write in. Enter sends, and Shift with Enter starts a new line. */
import { useEffect, useId, useRef, useState, type KeyboardEvent } from 'react';
import type { Message } from '../../api/Message';
import type { Person } from '../../api/Person';
import type { Room } from '../../api/Room';
import type { Run } from '../../api/Run';
import { api } from '../../lib/client';
import { useKept } from '../../lib/kept';
import { mentioned, plural } from '../../lib/words';
import { Wrong, useWork } from '../../ui/controls';
import { Icon } from '../../ui/icon';
import { Robot, agentName } from '../../ui/robot';
import { useDesk, type AddKind } from '../shell/desk';
import { agentsIn, callable, typing } from './calls';

const EVERY_AGENT = ['claude', 'chatgpt', 'grok', 'local'];

const ADD: readonly (readonly [AddKind, string])[] = [
  ['draft', 'Write an email'], ['page', 'New page'], ['agreement', 'Add an agreement'], ['contact', 'Add a contact'],
  ['decision', 'Save a decision'], ['goal', 'Set your goal'], ['move', 'Add a move'], ['blocker', 'What holds you back'], ['parked', 'Park an idea'],
];

interface Props {
  room: Room;
  name: string;
  /** Who can be called with @. */
  people: readonly Person[];
  thread: Message | undefined;
  endThread: () => void;
  running: Run | undefined;
  onSent: () => void;
}

export function Composer({ room, name, people, thread, endThread, running, onSent }: Props) {
  const d = useDesk();
  const { start } = d;
  const [text, setText] = useKept(`message ${room.id}`, '');
  const [menu, setMenu] = useState(false);
  // Trying the same message again reuses its id, so it cannot post twice. A
  // changed message is a new one.
  const agents = agentsIn(room, start);
  /** People picked from the list, for when two share a first name. */
  const picked = useRef<string[]>([]);
  const tried = useRef({ id: '', what: '' });
  const { busy, error, work } = useWork();
  const plus = useRef<HTMLButtonElement>(null);
  const list = useRef<HTMLDivElement>(null);
  useEffect(() => { if (menu) list.current?.querySelector('button')?.focus(); }, [menu]);
  const apps = start.workspace.plan ? appsOf(start.workspace.plan) : start.connected.length;

  const send = async () => {
    const body = text.trim();
    if (!body) return;
    if (tried.current.what !== `${thread?.id ?? ''} ${body}`) tried.current = { id: crypto.randomUUID(), what: `${thread?.id ?? ''} ${body}` };
    const answering = room.kind === 'direct' ? [] : ['teamspace', ...agents];
    const agent = mentioned(text, answering) ?? (room.kind === 'ask' ? 'teamspace' : null);
    // Nobody should wait for an answer that will not come.
    const silent = agent ? null : mentioned(text, EVERY_AGENT);
    const ok = await work(() => api('POST', `/rooms/${room.id}/messages`, { id: tried.current.id, body, agent, job: 'general', parent: thread?.id ?? null, mentions: picked.current }));
    if (ok) {
      tried.current = { id: '', what: '' };
      picked.current = [];
      if (silent) d.say(room.kind === 'direct' ? 'Agents do not read direct messages, so nobody answers. Ask in a room, or in Ask Teamspace.' : `${agentName(silent)} is not ${start.agents.includes(silent) ? 'in this room' : 'connected yet'}, so it does not answer.`);
      // Words typed while it was sending belong to the next message.
      setText((now) => (now.trim() === body ? '' : now));
      onSent();
    }
  };
  const listId = useId();
  const box = useRef<HTMLTextAreaElement>(null);
  const [cursor, setCursor] = useState(0);
  const [at, setAt] = useState(0);
  /** The text for which the person closed the list with Escape. */
  const [closed, setClosed] = useState<string | null>(null);
  const now = room.kind === 'direct' || closed === text ? null : typing(text, cursor);
  const offered = now ? callable(people, agents, room.kind !== 'ask').filter((k) => k.label.toLowerCase().startsWith(now.name)).slice(0, 6) : [];
  const chosen = Math.min(at, offered.length - 1);
  const call = (n: number) => {
    const k = offered[n];
    if (!k || !now) return;
    if (k.person) picked.current = [...picked.current, k.person];
    const end = now.from + k.word.length + 2;
    setText(`${text.slice(0, now.from)}@${k.word} ${text.slice(cursor).replace(/^ /, '')}`);
    setCursor(end);
    requestAnimationFrame(() => { box.current?.focus(); box.current?.setSelectionRange(end, end); });
  };
  const key = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    if (e.nativeEvent.isComposing) return;
    if (offered.length > 0) {
      const step = e.key === 'ArrowDown' ? 1 : e.key === 'ArrowUp' ? -1 : 0;
      if (step) { e.preventDefault(); setAt((chosen + step + offered.length) % offered.length); return; }
      if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); call(chosen); return; }
      if (e.key === 'Escape') { e.preventDefault(); setClosed(text); return; }
    }
    if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); void send(); }
  };
  const hint = thread ? 'Reply in this thread' : room.kind === 'ask' ? 'Ask anything about the company' : room.kind === 'direct' ? `Message ${name}` : 'Message the room, or @ an agent';
  return (
    <form className="composer" onSubmit={(e) => { e.preventDefault(); void send(); }}>
      <Wrong>{error}</Wrong>
      {thread && <div className="inthread"><span className="cut grow">Replying to “{thread.body}”</span><button type="button" className="text" onClick={endThread}>Close thread</button></div>}
      <div className="box">
        {offered.length > 0 && (
          <div id={listId} className="names in" role="listbox" aria-label="People and agents">
            {offered.map((k, n) => <button key={k.key} id={`${listId}-${n}`} type="button" role="option" tabIndex={-1} aria-selected={n === chosen} className="it" onClick={() => call(n)}><Robot face={k.face} agent={k.agent} size={20} />{k.agent && k.agent !== 'teamspace' ? agentName(k.agent) : k.label}</button>)}
          </div>
        )}
        <textarea
          ref={box} aria-label="Message" aria-autocomplete="list" aria-controls={offered.length > 0 ? listId : undefined} aria-activedescendant={offered.length > 0 ? `${listId}-${chosen}` : undefined} rows={2} value={text} maxLength={20000} placeholder={hint} onKeyDown={key}
          onChange={(e) => { setText(e.target.value); setCursor(e.target.selectionStart); setAt(0); }} onSelect={(e) => setCursor(e.currentTarget.selectionStart)}
        />
        <div>
          <button ref={plus} type="button" className="it add" aria-label="Add something" aria-expanded={menu} onClick={() => setMenu(!menu)}><Icon name="plus" /></button>
          <span>{apps} {plural(apps, 'app')} connected</span>
          {menu && (
            <div ref={list} className="menu in" role="menu" tabIndex={-1} onKeyDown={(e) => {
              const all = [...e.currentTarget.querySelectorAll('button')];
              const here = all.indexOf(document.activeElement as HTMLButtonElement);
              const step = e.key === 'ArrowDown' ? 1 : e.key === 'ArrowUp' ? -1 : 0;
              if (step) { e.preventDefault(); all[(here + step + all.length) % all.length]?.focus(); }
              if (e.key === 'Escape') { setMenu(false); plus.current?.focus(); }
            }}>
              {ADD.map(([what, label]) => <button key={what} type="button" role="menuitem" className="it" onClick={() => { setMenu(false); d.show({ is: 'add', what }); }}>{label}</button>)}
            </div>
          )}
          {running
            ? <button type="button" className="send" aria-label="Stop" onClick={() => void work(() => api('POST', `/runs/${running.id}/stop`, {}))}><i /></button>
            : <button type="submit" className="send" aria-label="Send message" disabled={busy}><Icon name="up" size={17} weight={2} /></button>}
        </div>
      </div>
    </form>
  );
}

/** A hosted edition lists its apps with the plan. */
const appsOf = (plan: Record<string, unknown>) => (Array.isArray(plan['apps']) ? plan['apps'].length : 0);
