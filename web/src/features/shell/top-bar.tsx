/** The bar at the top: the company, its pages, search, and you. */
import { useEffect, useRef } from 'react';
import { api } from '../../lib/client';
import { go } from '../../lib/route';
import { setTheme, useDark } from '../../lib/theme';
import { firstName } from '../../lib/words';
import { Icon } from '../../ui/icon';
import { Menu } from '../../ui/menu';
import { Logo, Robot } from '../../ui/robot';
import { waitingReviews } from '../review/waiting';
import { useDesk, type ViewName } from './desk';

const PAGES: readonly (readonly [ViewName, string])[] = [['today', 'Today'], ['rooms', 'Rooms'], ['emails', 'Emails'], ['agreements', 'Agreements'], ['code', 'Code'], ['agents', 'Agents']];
const MORE: readonly (readonly [ViewName, string])[] = [['goal', 'Goal'], ['review', 'Review'], ['decisions', 'Decisions'], ['outreach', 'Outreach']];

export function TopBar({ view, asking, onAsk }: { view: ViewName; asking: boolean; onAsk: () => void }) {
  const d = useDesk();
  const dark = useDark();
  const { person, workspace } = d.start;
  const shown = view === 'page' ? 'agreements' : view;
  const unread = d.rooms.filter((r) => r.unread > 0 && !(r.id === d.room.id && (asking || view === 'rooms'))).length;
  const reviews = waitingReviews(d.work).length;
  // On a phone the open page may be outside the part of the row that shows.
  const tabs = useRef<HTMLElement>(null);
  useEffect(() => { tabs.current?.querySelector('[aria-current]')?.scrollIntoView({ block: 'nearest', inline: 'center' }); }, [shown]);
  const here = MORE.find(([v]) => v === shown);
  return (
    <header className="topbar">
      <button type="button" className="brand" aria-label={`${workspace.name}, go to Today`} onClick={() => d.open('today')}><Logo size={28} /><span className="cut">{workspace.name}</span></button>
      <nav ref={tabs} className="tabs" aria-label="Pages">
        {PAGES.map(([v, name]) => (
          <button key={v} type="button" aria-current={shown === v ? 'page' : undefined} onClick={() => d.open(v)}>{name}{v === 'rooms' && unread > 0 && <small>{unread}<span className="hidden"> with new messages</span></small>}</button>
        ))}
      </nav>
      <Menu className={here ? 'more here' : 'more'} label={<>{here ? here[1] : 'More'}{!here && reviews > 0 && <small>{reviews}</small>}<Icon name="down" size={15} /></>} name={here ? `More pages, ${here[1]} is open` : 'More pages'}>
        {(close) => MORE.map(([v, name]) => <button key={v} type="button" role="menuitem" className="it" onClick={() => { close(); d.open(v); }}>{name}{v === 'review' && reviews > 0 && <small>{reviews}</small>}</button>)}
      </Menu>
      <div className="topend">
        {d.notices.length > 0 && <button type="button" className="foryou" onClick={() => d.show({ is: 'notices' })}>For you <b>{d.notices.length} new</b></button>}
        <button type="button" className="round" aria-label="Search" title="Search, ⌘K" onClick={() => d.show({ is: 'search' })}><Icon name="search" size={20} /></button>
        <Menu className="round" name="Your menu" label={<Robot face={person.face} size={32} />}>
          {(close) => (
            <>
              <div className="whoami"><b>{firstName(person.name)}</b><span className="sm cut">{person.email}</span></div>
              <button type="button" role="menuitem" className="it" onClick={() => { close(); d.show({ is: 'profile' }); }}>Edit your profile</button>
              <button type="button" role="menuitem" className="it" onClick={() => go('settings/profile')}>Settings</button>
              <button type="button" role="menuitem" className="it" onClick={() => { close(); setTheme(dark ? 'light' : 'dark'); }}>{dark ? 'Use light mode' : 'Use dark mode'}</button>
              <button type="button" role="menuitem" className="it" onClick={() => void api('POST', '/logout', {}).then(() => { go('login'); location.reload(); })}>Log out</button>
            </>
          )}
        </Menu>
        {view !== 'rooms' && <button type="button" className="main askbutton" aria-expanded={asking} onClick={onAsk}>Ask an agent</button>}
      </div>
    </header>
  );
}
