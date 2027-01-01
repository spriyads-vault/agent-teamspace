/** Who did what, people and agents alike. */
import { useState } from 'react';
import type { Activity } from '../../api/Activity';
import { api, messageOf } from '../../lib/client';
import { useGet } from '../../lib/live';
import { download } from '../../lib/save';
import { firstName, whenLong } from '../../lib/words';
import { Segments } from '../../ui/controls';
import { Empty, Head } from '../../ui/panel';
import { Logo, Robot, agentName } from '../../ui/robot';
import { useDesk } from '../shell/desk';
import { useSay } from './say';

/** The server sends this many lines at a time. */
const PAGE = 100;
const SHOW = [['', 'All'], ['?kind=people', 'People'], ['?kind=agents', 'Agents'], ['?kind=security', 'Security'], ['?outcome=blocked', 'Blocked']] as const;

export function ActivityLog() {
  const d = useDesk();
  const say = useSay();
  const [show, setShow] = useState<string>('');
  // Lines never change, so older ones are loaded once and kept.
  const [older, setOlder] = useState<Activity[]>([]);
  const [end, setEnd] = useState(false);
  const { data, error } = useGet<Activity[]>(`/activity${show}`, ['people', 'run', 'actions']);
  const newest = data ?? [];
  const oldest = newest.at(-1)?.id ?? 0;
  const all = [...newest, ...older.filter((a) => a.id < oldest)];
  const pick = (to: string) => { setShow(to); setOlder([]); setEnd(false); };
  const more = async () => {
    const last = all.at(-1);
    if (!last) return;
    try {
      const next = await api<Activity[]>('GET', `/activity${show ? `${show}&` : '?'}before=${last.id}`);
      setOlder([...all, ...next]);
      setEnd(next.length < PAGE);
    } catch (e) {
      say(messageOf(e));
    }
  };
  const save = () => download('/activity/export', 'activity.csv').then(() => say('The whole log is saved as activity.csv.'), (e: unknown) => say(messageOf(e)));
  return (
    <>
      <Head title="Activity log" lead="Who did what, people and agents alike. Nobody can change a line, and each one stays for a year."><button type="button" className="quiet" onClick={() => void save()}>Download</button></Head>
      <div className="stack">
        <div><Segments label="Show" className="fit wrap" value={show} onPick={pick} options={SHOW} /></div>
        {error && <Empty title="Only for owners and admins">{error}</Empty>}
        {data && all.length === 0 && <Empty title="Nothing here">{show.includes('blocked') ? 'No rule has stopped an agent.' : 'Nothing like this happened yet.'}</Empty>}
        {all.length > 0 && <section className="panel flush">{all.map((a) => <Line key={a.id} a={a} who={d.people.find((p) => p.id === a.person_id)} />)}</section>}
        {!end && (older.length > 0 || newest.length === PAGE) && <div><button type="button" className="quiet" onClick={() => void more()}>Show older</button></div>}
      </div>
    </>
  );
}

function Line({ a, who }: { a: Activity; who: { name: string; face: number } | undefined }) {
  const name = firstName(who?.name ?? 'Teamspace');
  return (
    <div className="did">
      {a.agent ? <Robot agent={a.agent} size={30} /> : who ? <Robot face={who.face} size={30} /> : <Logo size={30} />}
      <div className="grow"><b>{a.agent ? agentName(a.agent) : name}</b> {a.what}{a.agent && who ? `, for ${name}` : ''}</div>
      {a.outcome !== 'done' && <span className="outcome">{a.outcome === 'blocked' ? 'Blocked' : 'Did not work'}</span>}
      <span className="sm">{whenLong(a.created_at)}</span>
    </div>
  );
}
