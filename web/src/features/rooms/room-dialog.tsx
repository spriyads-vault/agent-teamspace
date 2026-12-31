/** Makes a room, or changes one: its name, its people and its agents. */
import { useState } from 'react';
import type { Made } from '../../api/Made';
import type { Room } from '../../api/Room';
import { api } from '../../lib/client';
import { useGet } from '../../lib/live';
import { firstName } from '../../lib/words';
import { Choice, Field, Segments, useWork } from '../../ui/controls';
import { Dialog } from '../../ui/dialog';
import { Icon } from '../../ui/icon';
import { Robot, agentName } from '../../ui/robot';
import { useDesk } from '../shell/desk';

const KNOWN = ['claude', 'chatgpt', 'grok'] as const;

export function RoomDialog({ room, close }: { room?: Room | undefined; close: () => void }) {
  const members = useGet<string[]>(room ? `/rooms/${room.id}/members` : null, ['rooms']).data;
  // The boxes start from who is in the room, so wait until that is known.
  if (room && !members) return null;
  return <Form room={room} inside={members ?? []} close={close} />;
}

function Form({ room, inside, close }: { room: Room | undefined; inside: string[]; close: () => void }) {
  const d = useDesk();
  const everyone = d.people.filter((p) => !p.removed);
  const others = everyone.filter((p) => p.id !== d.start.person.id);
  const [name, setName] = useState(room?.name ?? '');
  const [open, setOpen] = useState(room ? room.kind === 'open' : d.start.workspace.prefs['private_rooms'] !== true);
  const [people, setPeople] = useState(new Set(inside));
  const { demo } = d.start.workspace;
  const [agents, setAgents] = useState(new Set(room ? room.agents : demo || d.start.agents.length === 0 ? ['claude'] : d.start.agents));
  // Everyone inside may add people. The rest is for whoever manages the room.
  const may = !room || room.manage;
  const [hear, setHear] = useState(room?.notify ?? 'mentions');
  const { busy, error, setError, work } = useWork();
  const flip = (set: Set<string>, id: string) => { const n = new Set(set); if (!n.delete(id)) n.add(id); return n; };

  const save = async () => {
    if (!name.trim()) return setError('Give the room a name.');
    if (!open && ![...people].some((p) => p !== d.start.person.id)) return setError('Pick at least one person, or let everyone in.');
    const body = { name, private: !open, people: open ? [] : [...people], agents: [...agents], remove: inside.filter((p) => !people.has(p)) };
    const ok = await work(async () => {
      if (room && may) await api('PUT', `/rooms/${room.id}`, body);
      else if (room) for (const person of [...people].filter((p) => !inside.includes(p))) await api('POST', `/rooms/${room.id}/members`, { person });
      else d.openRoom((await api<Made>('POST', '/rooms', body)).id);
    });
    if (ok) close();
  };
  return (
    <Dialog title={room ? 'Change this room' : 'New room'} width={600} close={close}>
      <form onSubmit={(e) => { e.preventDefault(); void save(); }}>
        <Field label="Name" value={name} readOnly={!may} maxLength={80} autoComplete="off" placeholder="For example, Spring launch" onText={(t) => { setName(t); setError(null); }} />
        <h3>Who can see it</h3>
        <div className="two" style={{ gap: 10 }}>
          <Choice name="access" on={open} onPick={() => { if (!room) setOpen(true); }} icon={<Icon name="people" size={20} />} title="Everyone" hint={`All ${everyone.length} people, and anyone who joins later`} />
          <Choice name="access" on={!open} onPick={() => { if (!room) setOpen(false); }} icon={<Icon name="lock" size={20} />} title="Only people I pick" hint="Nobody else can find or read it" />
        </div>
        {room && <p className="sm" style={{ margin: '8px 0 0' }}>A room stays open or private for good, so nobody’s words change hands later.</p>}
        {!open && (
          <div className="picks in">
            {others.map((p) => <Pick key={p.id} id={`p-${p.id}`} robot={<Robot face={p.face} size={30} />} name={firstName(p.name)} about={p.title || p.email} on={people.has(p.id)} flip={() => { if (may || !inside.includes(p.id)) setPeople(flip(people, p.id)); }} />)}
          </div>
        )}
        <h3 style={{ marginBottom: 4 }}>Agents in this room</h3>
        <p className="sm">An agent here reads only what this room can see.</p>
        <div className="picks agents">
          {[...KNOWN, ...(d.start.agents.includes('local') ? ['local'] : [])].map((a) => <Pick key={a} id={`a-${a}`} robot={<Robot agent={a} size={30} />} name={agentName(a)} about={demo || d.start.agents.length === 0 || d.start.agents.includes(a) ? 'Agent' : 'Not connected yet'} on={agents.has(a)} flip={() => { if (may) setAgents(flip(agents, a)); }} />)}
        </div>
        {room?.joined && (
          <>
            <h3>Tell me about</h3>
            <Segments label="Tell me about" className="fit" value={hear} onPick={(v) => { setHear(v); void work(() => api('PUT', `/rooms/${room.id}/notify`, { notify: v })); }} options={[['all', 'Every message'], ['mentions', 'My name'], ['mute', 'Nothing']]} />
          </>
        )}
        <div className="dialogend">
          <button type="submit" className="main tall" disabled={busy}>{room ? 'Save changes' : 'Create room'}</button>
          <button type="button" className="quiet tall" onClick={close}>Cancel</button>
          {room && !room.joined && <button type="button" className="quiet tall push" onClick={() => void work(() => api('POST', `/rooms/${room.id}/members`, { person: d.start.person.id })).then((ok) => { if (ok) close(); })}>Join room</button>}
          {room?.joined && <button type="button" className="quiet tall push" onClick={() => void work(() => api('DELETE', `/rooms/${room.id}/members/${d.start.person.id}`)).then((ok) => { if (ok) { close(); d.open('today'); } })}>Leave room</button>}
          <span role="alert" className="wrong">{error}</span>
        </div>
      </form>
    </Dialog>
  );
}

const Pick = ({ id, robot, name, about, on, flip }: { id: string; robot: React.ReactNode; name: string; about: string; on: boolean; flip: () => void }) => (
  <label htmlFor={id} className="person">{robot}<span><b>{name}</b><span className="sm">{about}</span></span><input id={id} type="checkbox" checked={on} onChange={flip} /></label>
);
