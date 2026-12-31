/** Every agreement in one place: who has it now, and what is signed. */
import { capital, dayOf, inWords, longDay, plural } from '../../lib/words';
import { Key } from '../../ui/charts';
import { Empty, Head, Panel, Steps, Table, View } from '../../ui/panel';
import { agreements } from '../shell/numbers';
import { useDesk } from '../shell/desk';

const STAGE = { draft: [1, 'Draft'], sent: [2, 'Sent'], opened: [3, 'Opened'], signed: [4, 'Signed'] } as const;

export function Agreements() {
  const d = useDesk();
  const { all, ours, theirs, signed } = agreements(d.work);
  const pages = d.docs.filter((p) => p.kind === 'page' || !all.some((a) => a.work.doc === p.id));
  const pagePanel = pages.length > 0 && (
    <div className="gap"><Panel title="Pages">
      <Table head={[['Page', '60%'], ['Who can see it', '40%']]} rows={pages.map((p) => [<button key="p" type="button" className="name med" onClick={() => d.open('page', p.id)}>{p.title}</button>, p.private ? 'Only you' : 'Everyone'])} />
    </Panel></div>
  );
  if (all.length === 0) {
    return (
      <View>
        <Head title="No agreements yet" lead="NDAs and contracts, from the first draft to the signature." />
        <Empty title="Start with one" action={<button type="button" className="main" onClick={() => d.show({ is: 'add', what: 'agreement' })}>Add an agreement</button>}>Write it here, ask a teammate to check it, and see where each one is.</Empty>
        {pagePanel}
      </View>
    );
  }
  const next = ours[0];
  const us = next ? `${next.work.company.split(' ')[0] ?? ''} is waiting for you.` : 'None is waiting for you.';
  const them = theirs.length ? ` ${capital(inWords(theirs.length))} ${plural(theirs.length, 'is', 'are')} with the other side.` : '';
  return (
    <View>
      <Head title={`${signed.length} of ${all.length} NDAs are signed`} lead={us + them}>
        {next?.work.doc && <button type="button" className="main" onClick={() => d.open('page', next.work.doc ?? '')}>Open {next.work.company.split(' ')[0]} NDA</button>}
      </Head>
      <Panel title="Where they are">
        <div className="stages">
          {([[ours.length, 'us'], [theirs.length, 'them'], [signed.length, 'done']] as const).filter(([n]) => n > 0).map(([n, c]) => <span key={c} className={c} style={{ flex: n }}>{n}</span>)}
        </div>
        <div className="keys" style={{ flexWrap: 'wrap', gap: '6px 18px', marginTop: 10 }}><Key colour="var(--s2)">With us</Key><Key colour="var(--s3)">With the other side</Key><Key colour="var(--acc)">Signed</Key></div>
      </Panel>
      {ours.length + theirs.length > 0 && (
        <div className="gap"><Panel title="Open agreements">
          <Table
            head={[['Company', '38%'], ['Progress', '34%'], ['Last change', '28%']]}
            rows={[...ours, ...theirs].map((a) => {
              const [at, name] = STAGE[a.work.stage];
              return [a.work.company, <div key="s"><Steps at={at} of={4} label={name} /><div className="sm" style={{ marginTop: 4 }}>{name}</div></div>, a.work.news];
            })}
          />
        </Panel></div>
      )}
      {signed.length > 0 && (
        <Panel title="Signed">
          <Table head={[['Company', '38%'], ['Signed on', '34%'], ['Covers', '28%']]} rows={signed.map((a) => [a.work.company, a.work.signed_on ? longDay(dayOf(a.work.signed_on)) : '', a.work.covers])} />
        </Panel>
      )}
      {pagePanel}
    </View>
  );
}
