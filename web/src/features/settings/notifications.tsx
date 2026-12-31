/** What Teamspace tells you about, and where. */
import { Switch } from '../../ui/controls';
import { Head, Panel, Table } from '../../ui/panel';
import { record, usePrefs, useSay } from './say';

const NEWS = [
  ['n1', 'Someone mentions me', 'In a room or on a document'], ['n2', 'An agent needs my yes', 'Before it sends, posts or pays'],
  ['n3', 'Work is ready to review', 'With every claim tested'], ['n4', 'A decision is in danger', 'When an agent goes against one'],
] as const;
const PLACES = [['app', 'in the app'], ['phone', 'on your phone'], ['email', 'by email']] as const;

export function Notifications() {
  const { prefs, put } = usePrefs('mine');
  const say = useSay();
  const news = record(prefs['news']);
  const has = (n: string, place: string) => (Array.isArray(news[n]) ? (news[n] as unknown[]).includes(place) : place === 'app');
  const flip = (n: string, place: string) => {
    if (place === 'phone' && !has(n, place)) return say('Phone notices are not ready yet. Notices in the app and in your browser are.');
    if (place === 'email' && !has(n, place)) return say('Notices by email are not ready yet. Notices in the app and in your browser are.');
    const now = PLACES.map(([p]) => p).filter((p) => has(n, p) !== (p === place));
    if (place === 'app' && now.includes('app') && 'Notification' in window && Notification.permission === 'default') void Notification.requestPermission();
    put({ news: { ...news, [n]: now } });
  };
  return (
    <>
      <Head title="Notifications" lead="Teamspace tells you when something needs you, and stays quiet otherwise." />
      <div className="stack">
        <Panel title="Tell me about">
          <Table
            head={[['What', '52%'], ['App', '16%'], ['Phone', '16%'], ['Email', '16%']]}
            rows={NEWS.map(([id, title, about]) => [
              <div key="t"><div>{title}</div><div className="sm" style={{ fontWeight: 400 }}>{about}</div></div>,
              ...PLACES.map(([p, where]) => <label key={p} className="newsbox"><input type="checkbox" aria-label={`${title}, ${where}`} checked={has(id, p)} onChange={() => flip(id, p)} /></label>),
            ])}
          />
        </Panel>
        <Panel title="Your time">
          <Switch label="Morning brief at 08:00" hint="What needs you today, on working days" on={prefs['brief'] === true} onChange={(brief) => (brief ? say('The morning brief is not ready yet. Ask Teamspace what needs you today.') : put({ brief }))} />
          <Switch label="Quiet from 18:30 to 08:00" hint="Only an agent that is blocked can reach you" on={prefs['quiet'] === true} onChange={(quiet) => put({ quiet })} />
        </Panel>
      </div>
    </>
  );
}
