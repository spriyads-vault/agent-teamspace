/** Every conversation: Ask Teamspace, the rooms and the people. */
import { firstName } from '../../lib/words';
import { Icon } from '../../ui/icon';
import { Robot } from '../../ui/robot';
import { useDesk } from '../shell/desk';

export function RoomList() {
  const d = useDesk();
  const ask = d.rooms.find((r) => r.kind === 'ask');
  const fresh = (n: number) => `${n > 99 ? '99+' : n} new`;
  return (
    <nav className="roomlist thin" aria-label="Conversations">
      {ask && <button type="button" className="it" aria-pressed={d.room.id === ask.id} onClick={() => d.openRoom(ask.id)}><Icon name="chat" />Ask Teamspace{ask.unread > 0 && d.room.id !== ask.id && <small>{fresh(ask.unread)}</small>}</button>}
      <div className="rooms">Rooms<button type="button" className="it small push" aria-label="New room" onClick={() => d.show({ is: 'room' })}><Icon name="plus" size={18} /></button></div>
      {d.rooms.filter((r) => r.kind === 'open' || r.kind === 'private').map((r) => (
        <button key={r.id} type="button" className="it" aria-pressed={d.room.id === r.id} onClick={() => d.openRoom(r.id)}>
          <Icon name={r.kind === 'open' ? 'room' : 'lock'} /><span className="cut">{r.name}</span>
          <small>{r.unread > 0 && d.room.id !== r.id ? fresh(r.unread) : ''}</small>
        </button>
      ))}
      <div className="label">People</div>
      {d.people.filter((p) => !p.removed && p.id !== d.start.person.id).map((p) => {
        const room = d.rooms.find((r) => r.with === p.id);
        const note = room && room.unread > 0 && d.room.id !== room.id ? fresh(room.unread) : p.away ? 'Away' : '';
        return (
          <button key={p.id} type="button" className="it" aria-pressed={d.room.with === p.id} onClick={() => void d.openPerson(p.id)}>
            <Robot face={p.face} size={26} /><span className="cut">{firstName(p.name)}</span><small>{note}</small>
          </button>
        );
      })}
    </nav>
  );
}
