/** The page after log in: the sidebar, the chat and the work beside it. */
import { useCallback, useEffect, useMemo, useState, type ReactNode } from 'react';
import type { Action } from '../../api/Action';
import type { Decision } from '../../api/Decision';
import type { Direct } from '../../api/Direct';
import type { Doc } from '../../api/Doc';
import type { Item } from '../../api/Item';
import type { Person } from '../../api/Person';
import type { Record as WorkRecord } from '../../api/Record';
import type { Room } from '../../api/Room';
import type { Run } from '../../api/Run';
import type { Start } from '../../api/Start';
import { api, messageOf } from '../../lib/client';
import { useGet } from '../../lib/live';
import { go, useRoute } from '../../lib/route';
import { Icon } from '../../ui/icon';
import { Logo } from '../../ui/robot';
import { Agents } from '../agents/agents';
import { Agreements } from '../agreements/agreements';
import { PageView } from '../agreements/page-view';
import { Chat } from '../chat/chat';
import { Code } from '../code/code';
import { Decisions } from '../decisions/decisions';
import { Emails } from '../emails/emails';
import { Goal } from '../goal/goal';
import { Outreach } from '../outreach/outreach';
import { ProfileDialog } from '../profile/profile-dialog';
import { Review } from '../review/review';
import { RoomDialog } from '../rooms/room-dialog';
import { SearchDialog } from '../search/search-dialog';
import { Settings } from '../settings/settings';
import { Today } from '../today/today';
import { AddDialog } from './add-dialog';
import { DeskContext, ofKind, type Desk, type DialogName, type ViewName } from './desk';
import { markRead, useNotices } from './notices';
import { NoticesDialog } from './notices-dialog';
import { Sidebar } from './sidebar';

const TABS: readonly (readonly [ViewName, string, boolean])[] = [
  ['today', 'Today', false], ['goal', 'Goal', true], ['review', 'Review', true], ['decisions', 'Decisions', true],
  ['emails', 'Emails', false], ['agreements', 'Agreements', false], ['code', 'Code', false], ['outreach', 'Outreach', false], ['agents', 'Agents', false],
];
const VIEWS: Record<ViewName, () => ReactNode> = {
  today: () => <Today />, goal: () => <Goal />, review: () => <Review />, decisions: () => <Decisions />, emails: () => <Emails />,
  agreements: () => <Agreements />, page: () => <PageView />, code: () => <Code />, outreach: () => <Outreach />, agents: () => <Agents />,
};
const isView = (v: string | undefined): v is ViewName => v !== undefined && v in VIEWS;

export function Shell({ start }: { start: Start }) {
  const route = useRoute();
  const people = useGet<Person[]>('/people', ['people']).data;
  const rooms = useGet<Room[]>('/rooms', ['rooms', 'message', 'notices']).data;
  const work = useGet<WorkRecord[]>('/work', ['work']).data;
  const items = useGet<Item[]>('/items', ['items']).data;
  const docs = useGet<Doc[]>('/docs', ['docs']).data;
  const decisions = useGet<Decision[]>('/decisions', ['decisions']).data;
  const runs = useGet<Run[]>('/runs', ['run']).data;
  const drafts = useGet<Action[]>('/actions', ['actions']).data;
  const [roomId, setRoomId] = useState<string | null>(null);
  /** A thread to open, and a number that grows, so the same one opens twice. */
  const [thread, setThread] = useState<{ room: string; id: string; n: number } | null>(null);
  const [pane, setPane] = useState<'chat' | 'work'>('work');
  const [menu, setMenu] = useState(false);
  const [dialog, setDialog] = useState<DialogName | null>(null);
  const [toast, setToast] = useState('');
  // A message leaves by itself, so it never covers a button for long.
  useEffect(() => {
    if (!toast) return;
    const t = setTimeout(() => setToast(''), 7000);
    return () => clearTimeout(t);
  }, [toast]);

  const open = useCallback((view: ViewName, id?: string) => {
    go(id ? `${view}/${encodeURIComponent(id)}` : view);
    setPane('work');
    setMenu(false);
    setToast('');
  }, []);
  const openRoom = useCallback((id: string, to?: string) => {
    setRoomId(id);
    setThread((t) => (to ? { room: id, id: to, n: (t?.n ?? 0) + 1 } : null));
    setPane('chat');
    setMenu(false);
  }, []);

  const follow = useCallback((link: string) => {
    const [where, id, to] = link.split('/');
    if (where === 'room' && id) openRoom(id, to);
    else if (isView(where)) open(where, id);
  }, [open, openRoom]);
  const { all: notices, unread } = useNotices(start.mine.prefs, setToast, follow);
  // Opening a page is reading what was said about it.
  const page = route.join('/');
  const stale = unread.some((n) => n.link === page);
  useEffect(() => { if (stale) markRead(page); }, [stale, page]);

  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        setDialog({ is: 'search' });
      }
    };
    addEventListener('keydown', key);
    return () => removeEventListener('keydown', key);
  }, []);

  const mine = rooms?.find((r) => r.kind === 'ask');
  const room = rooms?.find((r) => r.id === roomId) ?? mine;

  // Says so when an agent finished a new version of an agreement.
  const ready = work ? ofKind(work, 'agreement').filter((a) => a.work.changes && a.work.stage === 'draft').map((a) => `${a.id} ${a.work.news}`).join() : null;
  const [known, setKnown] = useState<string | null>(null);
  if (ready !== null && ready !== known) {
    setKnown(ready);
    if (known !== null && ready) setToast(`${ofKind(work ?? [], 'agreement').find((a) => a.work.changes)?.work.news.split(',')[0] ?? 'A new version'} is ready.${start.workspace.demo ? ` Everyone in ${room?.name ?? 'the room'} has been told.` : ''}`);
  }

  const desk = useMemo<Desk | null>(() => {
    if (!people || !rooms || !work || !items || !docs || !decisions || !runs || !drafts || !room || !mine) return null;
    return {
      start, people, rooms, work, items, docs, decisions, runs, drafts, notices: unread, room, open, openRoom,
      openPerson: async (id) => {
        const old = rooms.find((r) => r.with === id);
        if (old) return openRoom(old.id);
        try {
          openRoom((await api<Direct>('POST', `/people/${id}/room`, {})).room);
        } catch (e) {
          setToast(messageOf(e));
        }
      },
      ask: async (text, where) => {
        const to = where ?? mine.id;
        setRoomId(to);
        setThread(null);
        try {
          await api('POST', `/rooms/${to}/messages`, { id: crypto.randomUUID(), body: text, agent: 'teamspace', job: 'general' });
        } catch (e) {
          setToast(messageOf(e));
        }
      },
      say: setToast,
      show: (d) => { setDialog(d); setMenu(false); },
    };
  }, [start, people, rooms, work, items, docs, decisions, runs, drafts, unread, room, mine, open, openRoom]);

  if (!desk) return <div className="middle" aria-busy="true"><Logo size={40} /></div>;
  if (route[0] === 'settings') return <DeskContext value={desk}><Settings page={route[1]} /></DeskContext>;

  const opened = thread?.room === desk.room.id ? thread : { id: null, n: 0 };
  const view = isView(route[0]) ? route[0] : 'today';
  const shown = view === 'page' ? 'agreements' : view;
  return (
    <DeskContext value={desk}>
      <div className="shell">
        <div className="phonebar">
          <span>
            <button type="button" aria-expanded={menu} aria-label="Rooms and people" onClick={() => setMenu(!menu)}><Icon name="menu" size={22} /></button>
            <Logo size={28} />
            <button type="button" aria-label="Search" onClick={() => desk.show({ is: 'search' })}><Icon name="search" size={20} /></button>
          </span>
          <div role="group" aria-label="Switch view" className="segments">
            <button type="button" aria-pressed={pane === 'chat'} onClick={() => setPane('chat')}>Chat</button>
            <button type="button" aria-pressed={pane === 'work'} onClick={() => setPane('work')}>Work</button>
          </div>
        </div>
        <Sidebar view={view} shown={menu} />
        <Chat key={`${desk.room.id} ${opened.n}`} room={desk.room} hidden={pane !== 'chat'} start={opened.id} />
        <main className={pane === 'work' ? 'work' : 'work off'} aria-label="Work">
          <div role="group" aria-label="Views" className="tabs">
            {TABS.map(([v, name, phone]) => (
              <button key={v} type="button" className={phone ? 'onlyphone' : ''} aria-pressed={shown === v} onClick={() => open(v)}>{name}</button>
            ))}
          </div>
          <div key={route.join('/')} className="stage thin">{VIEWS[view]()}</div>
        </main>
        {toast && <Toast text={toast} close={() => setToast('')} />}
        {dialog?.is === 'search' && <SearchDialog words={dialog.words ?? ''} close={() => setDialog(null)} />}
        {dialog?.is === 'room' && <RoomDialog room={dialog.room} close={() => setDialog(null)} />}
        {dialog?.is === 'notices' && <NoticesDialog all={notices} open={follow} close={() => setDialog(null)} />}
        {dialog?.is === 'profile' && <ProfileDialog close={() => setDialog(null)} />}
        {dialog?.is === 'add' && <AddDialog what={dialog.what} close={() => setDialog(null)} />}
      </div>
    </DeskContext>
  );
}

export const Toast = ({ text, close }: { text: string; close: () => void }) => (
  <div role="status" className="toast"><span className="grow">{text}</span><button type="button" onClick={close}>Close</button></div>
);
