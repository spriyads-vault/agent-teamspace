/** The left side: the company, its rooms, its people and you. */
import type { ReactNode } from 'react';
import { firstName, plural } from '../../lib/words';
import { Icon, type IconName } from '../../ui/icon';
import { Logo, Robot } from '../../ui/robot';
import { waitingReviews } from '../review/waiting';
import { useDesk, type ViewName } from './desk';
import { ThemeButton } from './theme-button';

const COMPANY: readonly ViewName[] = ['goal', 'review', 'decisions'];

export function Sidebar({ view, shown }: { view: ViewName; shown: boolean }) {
  const d = useDesk();
  const { person, workspace } = d.start;
  const ask = d.rooms.find((r) => r.kind === 'ask');
  // One thing is marked at a time: a company page, or else the open room.
  const inRoom = !COMPANY.includes(view);
  const working = d.runs.filter((r) => (r.title || !workspace.demo) && ['queued', 'working'].includes(r.status)).length;
  const reviews = waitingReviews(d.work).length;
  const link = (v: ViewName, icon: IconName, name: string, extra: ReactNode = '') => (
    <button type="button" className="it" aria-pressed={view === v} onClick={() => d.open(v)}><Icon name={icon} />{name}<small>{extra}</small></button>
  );
  return (
    <nav className={shown ? 'side show' : 'side'} aria-label="Conversations">
      <div className="brand"><Logo size={24} />{workspace.name}</div>
      {ask && <button type="button" className="it" aria-pressed={inRoom && d.room.id === ask.id} onClick={() => d.openRoom(ask.id)}><Icon name="chat" />Ask Teamspace{ask.unread > 0 && d.room.id !== ask.id && <small>{ask.unread} new</small>}</button>}
      {d.notices.length > 0 && <button type="button" className="it" onClick={() => d.show({ is: 'notices' })}><Icon name="tick" />For you<small>{d.notices.length} new</small></button>}
      <button type="button" className="it" onClick={() => d.show({ is: 'search' })}><Icon name="search" />Search<small>⌘K</small></button>
      <div className="label">Company</div>
      {link('goal', 'goal', 'Goal', workspace.goal_target > 0 ? `${workspace.goal_done} of ${workspace.goal_target}` : '')}
      {link('review', 'review', 'Review', reviews || '')}
      {link('decisions', 'decision', 'Decisions')}
      <div className="rooms">Rooms<button type="button" className="it small push" aria-label="New room" onClick={() => d.show({ is: 'room' })}><Icon name="plus" size={16} /></button></div>
      {d.rooms.filter((r) => r.kind === 'open' || r.kind === 'private').map((r) => (
        <button key={r.id} type="button" className="it" aria-pressed={inRoom && d.room.id === r.id} onClick={() => d.openRoom(r.id)}>
          <Icon name={r.kind === 'open' ? 'room' : 'lock'} /><span className="cut">{r.name}</span>
          <small>{r.unread > 0 && d.room.id !== r.id ? `${r.unread > 99 ? '99+' : r.unread} new` : ''}</small>
        </button>
      ))}
      <div className="label">People</div>
      {d.people.filter((p) => !p.removed && p.id !== person.id).map((p) => {
        const room = d.rooms.find((r) => r.with === p.id);
        const note = room && room.unread > 0 && d.room.id !== room.id ? `${room.unread} new` : p.away ? 'Away' : '';
        return (
          <button key={p.id} type="button" className="it" aria-pressed={inRoom && d.room.with === p.id} onClick={() => void d.openPerson(p.id)}>
            <Robot face={p.face} size={24} /><span className="cut">{firstName(p.name)}</span><small>{note}</small>
          </button>
        );
      })}
      <div className="sidefoot">
        {working > 0 && <button type="button" className="it" onClick={() => d.open('agents')}><span className="live pulse" />{working} {plural(working, 'agent')} working</button>}
        <button type="button" className="it me" onClick={() => d.show({ is: 'profile' })}>
          <Robot face={person.face} size={32} /><span><b style={{ display: 'block' }}>{firstName(person.name)}</b><span className="sm">Edit your profile</span></span>
        </button>
        <div><a href="#/settings/profile" className="it grow"><Icon name="settings" />Settings</a><ThemeButton /></div>
      </div>
    </nav>
  );
}
