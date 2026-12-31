/** Who the company reached out to, who accepted, and who is next. */
import { daysBetween, longDay, monthName, percent, weekday } from '../../lib/words';
import { ACCEPTED, Key, SENT, Totals } from '../../ui/charts';
import { Bar, Empty, Head, Numbers, Panel, State, Table, View } from '../../ui/panel';
import { outreach } from '../shell/numbers';
import { useDesk } from '../shell/desk';

const day = (d: Date) => { const n = daysBetween(new Date(), d); return n <= 0 ? 'Today' : n === 1 ? 'Tomorrow' : n < 7 ? weekday(d) : longDay(d); };

export function Outreach() {
  const d = useDesk();
  const o = outreach(d.work);
  if (o.month.length + o.planned.length === 0) {
    return (
      <View>
        <Head title="No outreach yet" lead="Keep track of who you write to on LinkedIn, and who says yes." />
        <Empty title="Add the first person" action={<button type="button" className="main" onClick={() => d.show({ is: 'add', what: 'contact' })}>Add a contact</button>}>Teamspace keeps count for each group, so you can see who accepts most often.</Empty>
      </View>
    );
  }
  const [best] = o.groups;
  const worst = o.groups[o.groups.length - 1];
  const today = o.planned.filter((c) => daysBetween(new Date(), c.day) <= 0);
  const title = best && best.accepted > 0 ? `${best.name} accept most often` : 'Nobody has accepted yet';
  const lead = best && worst && best !== worst ? `They accept ${best.part}% of requests. ${worst.name} accept ${worst.part}%.` : `${o.month.length} sent this month.`;
  const n = today.length === 2 ? 'two' : String(today.length);
  return (
    <View>
      <Head title={title} lead={lead}>
        {today.length > 0 && <button type="button" className="main" onClick={() => void d.ask(d.start.workspace.demo ? 'How is LinkedIn going?' : `Write a short LinkedIn note to ${today.map((c) => c.name).join(' and ')}. We plan to write ${today.length === 1 ? 'today' : 'to each of them today'}.`)}>{d.start.workspace.demo ? 'Read' : 'Write'} today’s {n} {today.length === 1 ? 'note' : 'notes'}</button>}
      </Head>
      <Numbers
        all={[
          ['Sent', o.month.length, 'This month'], ['Accepted', o.accepted.length, `${percent(o.accepted.length, o.month.length)}% of sent`],
          ['Pending', o.pending.length, `${o.old} for over two weeks`], ['Planned', o.planned.length, `${today.length} for today`],
        ]}
      />
      <div className="two wide gap">
        <Panel title="Sent and accepted" note="Running total" side={<span className="keys push"><Key colour={SENT}>Sent</Key><Key colour={ACCEPTED}>Accepted</Key></span>}>
          {o.reports.length > 1 ? <Totals all={o.reports} height={170} name={longDay} /> : <p className="mut">The chart starts with your second request in {monthName(new Date())}.</p>}
        </Panel>
        <Panel title="Accepted, by group">
          {o.groups.map((g) => (
            <div key={g.name} className="share"><div><span>{g.name}</span><span className="sm push">{g.accepted} of {g.sent}</span><b>{g.part}%</b></div><Bar part={g.part} size="eight" /></div>
          ))}
        </Panel>
      </div>
      {o.planned.length > 0 && (
        <Panel title="Planned next" note={`${Math.min(4, o.planned.length)} of ${o.planned.length} shown`}>
          <Table
            head={[['Person', '48%'], ['When', '20%'], ['Note', '32%']]}
            rows={o.planned.slice(0, 4).map((c) => [c.org ? `${c.name}, ${c.org}` : c.name, day(c.day), <State key="s" tone={c.note_ready ? 'ready' : 'none'}>{c.note_ready ? 'Ready to read' : d.start.workspace.demo ? 'Being written' : 'Not written'}</State>])}
          />
        </Panel>
      )}
      <p className="foot">You press send on LinkedIn, because it does not allow unapproved tools to do it for you. Teamspace helps with the notes and keeps count.</p>
    </View>
  );
}
