/** The plan and its receipts. On your own server Teamspace is free, so this page
 *  says that. A hosted edition fills in the rest. */
import { useState } from 'react';
import { Field, Segments } from '../../ui/controls';
import { Dialog } from '../../ui/dialog';
import { Bar, Head, Panel, Table } from '../../ui/panel';
import { useDesk } from '../shell/desk';
import { useSay, words } from './say';

const NOT_YET = 'Teamspace is free on your own server. Paid plans are not open yet.';
export function Billing() {
  const d = useDesk();
  const say = useSay();
  const plan = d.start.workspace.plan;
  const [open, setOpen] = useState(false);
  const people = d.people.filter((p) => !p.removed).length;
  if (!plan) {
    return (
      <>
        <Head title="Billing" lead="You run Teamspace on your own server, so there is nothing to pay us." />
        <div className="stack">
          <Panel title="Self-hosted plan" note="Free"><div style={{ display: 'flex' }}><span className="grow">People</span><b>{people}, with no limit</b></div><div style={{ marginTop: 16 }}><button type="button" className="quiet" onClick={() => setOpen(true)}>Compare plans</button></div></Panel>
          <p className="sm" style={{ margin: '0 2px' }}>You pay the AI companies directly, and you can see it under Usage.</p>
        </div>
        {open && <Plans now="Self-hosted" close={() => setOpen(false)} />}
      </>
    );
  }
  const at = (k: string) => words(plan[k]);
  const bills = Array.isArray(plan['bills']) ? (plan['bills'] as [string, string][]) : [];
  const no = () => say(NOT_YET);
  return (
    <>
      <Head title="Billing" lead={`You are on ${at('name')}. The next payment is on ${at('next')}.`} />
      <div className="stack">
        <div className="two">
          <Panel title={`${at('name')} plan`} note="£39 a month">
            <div style={{ display: 'flex' }}><span className="grow">People</span><b>{people} of 10</b></div><Bar part={people * 10} style={{ margin: '8px 0 16px' }} /><button type="button" className="quiet" onClick={() => setOpen(true)}>Change plan</button>
          </Panel>
          <Panel title="Payment card"><div className="med">{at('card')}</div><div className="sm" style={{ marginBottom: 26 }}>{at('expires')}</div><button type="button" className="quiet" onClick={no}>Change card</button></Panel>
        </div>
        <Panel title="Bill to">
          <div className="stack">
            <div className="two"><Field label="Company name" readOnly value={at('company')} /><Field label="Send receipts to" readOnly value={at('receipts')} /></div>
            <div className="two"><Field label="Address" readOnly value={at('address')} /><Field label="VAT number" readOnly value={at('vat') || 'Not added'} /></div>
            <div><button type="button" className="quiet" onClick={no}>Edit details</button></div>
          </div>
        </Panel>
        <Panel title="Receipts"><Table head={[['Date', '44%'], ['Amount', '28%'], ['Receipt', '28%']]} rows={bills.map(([day, amount]) => [day, amount, <button key="d" type="button" className="text" style={{ fontSize: 14 }} onClick={no}>Download</button>])} /></Panel>
        <div className="inline" style={{ padding: '0 2px' }}><p className="sm" style={{ flex: '1 1 300px' }}>Agent spending is separate. You pay the AI companies directly, and you can see it under Usage.</p><button type="button" className="quiet" onClick={no}>Cancel plan</button></div>
      </div>
      {open && <Plans now={at('name')} close={() => setOpen(false)} />}
    </>
  );
}

const PLANS = [
  ['Self-hosted', 0, 0, 'Any number of people', ['Every feature', 'You run and update it', 'Help from the community']],
  ['Team', 39, 390, 'Up to 10 people', ['Every feature', '50 GB of files', 'Email support']],
  ['Business', 99, 990, 'Up to 40 people', ['Company log in', '500 GB of files', 'Reply within one day']],
] as const;
function Plans({ now, close }: { now: string; close: () => void }) {
  const say = useSay();
  const [cycle, setCycle] = useState<'month' | 'year'>('month');
  return (
    <Dialog title="Change plan" width={800} close={close}>
      <div style={{ marginBottom: 14 }}><Segments label="Pay" className="fit" value={cycle} onPick={setCycle} options={[['month', 'Monthly'], ['year', 'Yearly, two months free']]} /></div>
      <div className="three" style={{ gap: 12 }}>
        {PLANS.map(([name, month, year, who, has]) => (
          <div key={name} className={name === now ? 'plan on' : 'plan'}>
            <div style={{ fontSize: 16, fontWeight: 600 }}>{name}</div>
            <div style={{ margin: '6px 0 2px' }}><span style={{ fontSize: 26, letterSpacing: '-0.02em', fontWeight: 600 }}>{month ? `£${cycle === 'year' ? year : month}` : 'Free'}</span> <span className="sm">{month ? (cycle === 'year' ? 'a year' : 'a month') : 'on your own server'}</span></div>
            <div className="sm">{who}</div><ul>{has.map((h) => <li key={h}>{h}</li>)}</ul>
            {name === now ? <span className="now mut" style={{ fontWeight: 600 }}>Your plan now</span>
              : month ? <button type="button" className="main" onClick={() => { close(); say(NOT_YET); }}>Choose {name}</button>
                : <button type="button" className="quiet" onClick={() => window.open('https://github.com/spriyads-vault/agent-teamspace/blob/main/docs/self-hosting.md', '_blank', 'noopener')}>Read the guide</button>}
          </div>
        ))}
      </div>
      <p className="sm" style={{ margin: '16px 0 0' }}>One price for the company, not for each person. Changing today adjusts your next bill.</p>
    </Dialog>
  );
}
