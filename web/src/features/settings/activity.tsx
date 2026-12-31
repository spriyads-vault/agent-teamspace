/** Who did what, people and agents alike. */
import { useState } from 'react';
import type { Activity } from '../../api/Activity';
import { useGet } from '../../lib/live';
import { firstName, whenLong } from '../../lib/words';
import { Segments } from '../../ui/controls';
import { Empty, Head } from '../../ui/panel';
import { Logo, Robot, agentName } from '../../ui/robot';
import { useDesk } from '../shell/desk';

export function ActivityLog() {
  const d = useDesk();
  const { data, error } = useGet<Activity[]>('/activity', ['people', 'run', 'actions']);
  const [kind, setKind] = useState('all');
  const all = (data ?? []).filter((a) => kind === 'all' || a.kind === kind);
  const who = (a: Activity) => d.people.find((p) => p.id === a.person_id);
  const name = (a: Activity) => (a.agent ? agentName(a.agent) : firstName(who(a)?.name ?? 'Teamspace'));
  const save = () => {
    const rows = [['When', 'Who', 'What'], ...all.map((a) => [a.created_at, name(a), a.what])];
    // A cell that starts with one of these could run as a formula in a spreadsheet.
    const cell = (t: string) => `"${(/^[=+\-@\t\r]/.test(t) ? `'${t}` : t).replaceAll('"', '""')}"`;
    const link = document.createElement('a');
    link.href = URL.createObjectURL(new Blob([rows.map((r) => r.map(cell).join(',')).join('\n')], { type: 'text/csv' }));
    link.download = 'activity.csv';
    link.click();
    URL.revokeObjectURL(link.href);
  };
  return (
    <>
      <Head title="Activity log" lead="Who did what, people and agents alike. Kept for one year."><button type="button" className="quiet" onClick={save}>Download</button></Head>
      <div className="stack">
        <div><Segments label="Show" className="fit" value={kind} onPick={setKind} options={[['all', 'All'], ['people', 'People'], ['agents', 'Agents'], ['security', 'Security']]} /></div>
        {error && <Empty title="Only for owners and admins">{error}</Empty>}
        {all.length > 0 && (
          <section className="panel flush">
            {all.map((a) => <div key={a.id} className="did">{a.agent ? <Robot agent={a.agent} size={30} /> : who(a) ? <Robot face={who(a)?.face} size={30} /> : <Logo size={30} />}<div className="grow"><b>{name(a)}</b> {a.what}</div><span className="sm">{whenLong(a.created_at)}</span></div>)}
          </section>
        )}
      </div>
    </>
  );
}
