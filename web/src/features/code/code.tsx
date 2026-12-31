/** What is happening in code, from GitHub and GitLab. */
import { useState } from 'react';
import type { Item } from '../../api/Item';
import type { Direct } from '../../api/Direct';
import { api, messageOf } from '../../lib/client';
import { firstName, inWords, capital, plural, weekday, when, longDay } from '../../lib/words';
import { Columns } from '../../ui/charts';
import { Segments } from '../../ui/controls';
import { Empty, Head, Numbers, Panel, State, Table, View } from '../../ui/panel';
import { Logo } from '../../ui/robot';
import { code, compared, mergedByDay, shortWeekday, sum } from '../shell/numbers';
import { ofKind, saveWork, useDesk } from '../shell/desk';

const tone = (i: Item) => {
  const w = i.waits_for;
  if (/^(Needs|Nobody)/.test(w)) return 'wait';
  if (/running|is on it|^Waiting/.test(w)) return 'busy';
  return /^(Ready|Fixed|Closed)/.test(w) ? 'ready' : 'none';
};
const Name = ({ i }: { i: Item }) => (i.url ? <a href={i.url} target="_blank" rel="noopener noreferrer" style={{ textDecoration: 'none' }}>{i.title}</a> : <>{i.title}</>);

export function Code() {
  const d = useDesk();
  const [range, setRange] = useState<'7' | '30'>('7');
  if (d.items.length === 0) {
    return (
      <View>
        <Head title="No code yet" lead="Changes and issues from GitHub and GitLab come here by themselves." />
        <Empty title="Connect GitHub or GitLab" action={<a className="main link" href="#/settings/apps">Open connected apps</a>}>It takes about two minutes. Teamspace reads titles, authors and who has to act next.</Empty>
      </View>
    );
  }
  const c = code(d.items);
  const days = mergedByDay(d.items, Number(range));
  const n = c.needReviewer.length;
  const authors = [...new Set(c.needReviewer.map((i) => i.author))];
  const title = n > 0 ? `${capital(inWords(n))} ${plural(n, 'change is', 'changes are')} waiting for a reviewer` : 'No change is stuck';
  const lead = n > 1 && authors.length === 1 ? `${authors[0]} wrote both and is also the only reviewer.` : n > 0 ? 'Someone who did not write it should look at it.' : `${c.open.length} open, ${c.merged} merged this week.`;
  const first = days[0]?.day;
  const last = days[days.length - 1]?.day;
  const urgent = [...c.issues].sort((a, b) => order(a) - order(b)).slice(0, 3);
  return (
    <View>
      <Head title={title} lead={lead}>
        <Segments label="Period" value={range} onPick={setRange} options={[['7', '7 days'], ['30', '30 days']]} />
      </Head>
      <Numbers
        all={[
          ['Merged', sum(days), range === '7' ? compared(c.more, 'last week') : `About ${Math.round(sum(days) / 30)} a day`],
          ['Open now', c.open.length, `${n} ${plural(n, 'needs', 'need')} a reviewer`],
          ['Issues closed', c.closed, 'Last 7 days'], ['Issues opened', c.opened, 'Last 7 days'],
        ]}
      />
      <div className="gap" style={{ marginBottom: 0 }}>
        <Panel title="Pull requests merged per day" note={first && last ? `${first.getMonth() === last.getMonth() ? first.getDate() : longDay(first)} to ${longDay(last)}` : ''}>
          <Columns
            label="Pull requests merged per day" height={190} gap={range === '7' ? 18 : 4}
            all={days.map((x) => ({
              value: x.merged, tip: `${shortWeekday(x.day)} ${longDay(x.day)}`, note: `${x.merged} merged`,
              label: range === '7' ? `${shortWeekday(x.day)} ${x.day.getDate()}` : (x.day.getDate() - 1) % 7 === 0 ? String(x.day.getDate()) : '',
            }))}
          />
        </Panel>
      </div>
      <Suggested />
      {c.open.length > 0 && (
        <div className="gap" style={{ marginBottom: 0 }}><Panel title="Open pull requests">
          <Table head={[['Change', '48%'], ['By', '18%'], ['State', '34%']]} rows={c.open.map((i) => [<Name key="n" i={i} />, i.author, <State key="s" tone={tone(i)}>{i.waits_for || 'Open'}</State>])} />
        </Panel></div>
      )}
      {urgent.length > 0 && (
        <div className="gap"><Panel title="Issues to look at first">
          <Table head={[['Issue', '48%'], ['Reported', '18%'], ['State', '34%']]} rows={urgent.map((i) => [<Name key="n" i={i} />, dayWord(i.created_at), <State key="s" tone={tone(i)}>{i.waits_for || 'Open'}</State>])} />
        </Panel></div>
      )}
    </View>
  );
}
/** Open issues that nobody has come first. */
const order = (i: Item) => (i.state === 'open' ? (i.waits_for.startsWith('Nobody') ? 0 : 1) : i.waits_for === 'Fixed last night' ? 2 : 3);
function dayWord(iso: string | null) {
  if (!iso) return '';
  const at = new Date(iso);
  const text = when(iso);
  if (text.includes(':')) return 'Today';
  return text === 'Yesterday' ? weekday(at) : text;
}

function Suggested() {
  const d = useDesk();
  const tip = ofKind(d.work, 'tip')[0];
  if (!tip) return null;
  const w = tip.work;
  const who = d.people.find((p) => p.id === w.person);
  const ask = async () => {
    try {
      const { room } = await api<Direct>('POST', `/people/${w.person}/room`, {});
      await api('POST', `/rooms/${room}/messages`, { id: crypto.randomUUID(), body: w.message, agent: null, job: null });
      await saveWork(tip, { ...w, done: true });
      d.say(`${firstName(who?.name ?? '')} has been asked to review it.`);
    } catch (e) {
      d.say(messageOf(e));
    }
  };
  return (
    <div className="softbar gap" style={{ marginBottom: 0 }}>
      <Logo size={24} /><p><b>Suggested:</b> {w.text}</p>
      <button type="button" className="main" disabled={w.done} style={{ opacity: 1 }} onClick={() => void ask()}>{w.done ? `${firstName(who?.name ?? '')} asked` : w.button}</button>
    </div>
  );
}
