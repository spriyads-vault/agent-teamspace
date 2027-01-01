/** Small cards under an answer. Each shows its thing as it is now, and opens it. */
import type { ReactNode } from 'react';
import type { Card } from '../../api/Card';
import type { Record as WorkRecord } from '../../api/Record';
import { firstName, longDay, plural, when, youFor } from '../../lib/words';
import { Tile } from '../../ui/icon';
import { Bar } from '../../ui/panel';
import { agentName } from '../../ui/robot';
import { progress } from '../agents/progress';
import { code, compared, outreach } from '../shell/numbers';
import { dueOf, ofKind, useDesk } from '../shell/desk';

export type CardType = 'emails' | 'documents' | 'code' | 'other';

/** Which tab of an answer a card belongs to. */
export function typeOf(c: Card, work: readonly WorkRecord[]): CardType {
  if (c.kind === 'item' || c.kind === 'code') return 'code';
  if (c.kind === 'draft') return 'emails';
  if (c.kind === 'page') return 'documents';
  const kind = work.find((r) => r.id === c.id)?.work.kind;
  return kind === 'mail' ? 'emails' : kind === 'agreement' ? 'documents' : 'other';
}

const Row = ({ icon, title, sub, children, open }: { icon: ReactNode; title: string; sub: string; children?: ReactNode; open: () => void }) => (
  <button type="button" className="card panel in" onClick={open}>
    {icon}<span><b>{title}</b><span className="sm">{sub}</span>{children}</span><span>Open</span>
  </button>
);
const Leaf = () => <span className="leaf" aria-hidden="true"><i /><i /><i /><i /><i /></span>;
const Bars = ({ all }: { all: readonly number[] }) => <span className="minibars" aria-hidden="true">{all.map((h, i) => <i key={i} style={{ height: Math.min(40, Math.max(2, h)) }} />)}</span>;

export function CardView({ card }: { card: Card }) {
  const d = useDesk();
  const { workspace, person } = d.start;
  switch (card.kind) {
    case 'work': {
      const r = d.work.find((x) => x.id === card.id);
      if (!r) return null;
      const w = r.work;
      if (w.kind === 'mail') return <MailCard id={r.id} />;
      if (w.kind === 'agreement') {
        return <Row icon={<Leaf />} title={`${w.company} NDA`} sub={w.detail || w.news} open={() => (w.stage === 'draft' && w.doc ? d.open('page', w.doc) : d.open('agreements'))} />;
      }
      if (w.kind === 'review') {
        const good = w.claims.filter((c) => c.proven).length;
        const all = w.claims.length;
        const sub = w.state === 'live' ? 'Approved and live' : w.state === 'fixing' ? `${agentName(w.by)} is fixing it` : good === all ? `All ${all} claims proven` : `${good} of ${all} claims proven`;
        return <Row icon={<Tile name="review" />} title={w.title} sub={sub} open={() => d.open('review')} />;
      }
      return null;
    }
    case 'page': {
      const p = d.docs.find((x) => x.id === card.id);
      return p ? <Row icon={<Leaf />} title={p.title} sub={`Version ${p.version}${p.private ? ', only you can see it' : ''}`} open={() => d.open('page', p.id)} /> : null;
    }
    case 'draft': {
      const a = d.drafts.find((x) => x.id === card.id);
      const state = a?.status === 'waiting' ? 'waits for your yes' : a?.status === 'asked' ? 'waits for an admin' : (a?.status ?? '');
      return a ? <Row icon={<Tile name="mail" />} title={a.subject || a.target} sub={`To ${a.target}, ${state}`} open={() => d.open('emails', a.id)} /> : null;
    }
    case 'item': {
      const i = d.items.find((x) => x.title === card.id || `${x.source}:${x.repo}#${x.number}` === card.id);
      if (!i) return null;
      const sub = [i.author, i.checks, i.waits_for.charAt(0).toLowerCase() + i.waits_for.slice(1)].filter(Boolean).join(', ');
      return <Row icon={<Tile name="change" />} title={i.title} sub={sub} open={() => d.open('code')} />;
    }
    case 'code': {
      const c = code(d.items);
      return <Row icon={<Bars all={c.week.map((x) => x.merged * 7)} />} title={`${c.merged} merged in seven days`} sub={compared(c.more, 'the week before')} open={() => d.open('code')} />;
    }
    case 'outreach': {
      const o = outreach(d.work);
      const steps = o.reports.slice(1).map((r, i) => r.accepted - (o.reports[i]?.accepted ?? 0));
      return <Row icon={<Bars all={steps.map((n) => n * 13)} />} title={`${o.accepted.length} accepted this month`} sub={`${o.month.length} sent, ${o.pending.length} pending`} open={() => d.open('outreach')} />;
    }
    case 'run': {
      const r = d.runs.find((x) => x.id === card.id);
      if (!r) return null;
      return <RunCard id={r.id} agent={r.agent} title={r.title} />;
    }
    case 'goal': {
      const moves = ofKind(d.work, 'move').filter((m) => !m.work.approved).length;
      return <Row icon={<Tile name="goal" />} title={`${workspace.goal_done} of ${workspace.goal_target} active ${workspace.goal_unit}`} sub={`${moves} ${plural(moves, 'move')} ready for you`} open={() => d.open('goal')} />;
    }
    case 'decision': {
      const x = d.decisions.find((y) => y.id === card.id || y.body === card.id);
      if (!x) return null;
      const clash = ofKind(d.work, 'conflict').find((c) => c.work.decision === x.body && c.work.state === 'open');
      const sub = clash ? `${agentName(clash.work.agent)} went against this today`
        : `Decided on ${longDay(new Date(x.created_at))}, by ${youFor(x.decided_by, person.name).replace(/^You/, 'you')}`;
      return <Row icon={<Tile name="decision" />} title={x.body} sub={sub} open={() => d.open('decisions')} />;
    }
    default: return null;
  }
}

function RunCard({ id, agent, title }: { id: string; agent: string; title: string }) {
  const d = useDesk();
  const at = progress(d, id);
  return <Row icon={<Tile name="agent" />} title={title} sub={`${agentName(agent)}, step ${at} of 5`} open={() => d.open('agents')}><Bar part={at * 20} size="four" /></Row>;
}

function MailCard({ id }: { id: string }) {
  const d = useDesk();
  const r = d.work.find((x) => x.id === id);
  if (r?.work.kind !== 'mail') return null;
  const m = r.work;
  return (
    <div className="mailcard panel in">
      <div>
        <span className="initials" aria-hidden="true">{initials(m.name)}</span>
        <div className="grow">
          <div className="from"><b className="cut">{m.name}</b><span className="cut">{m.org}</span><span className="sm">{when(r.created_at)}</span></div>
          <div className="med">{m.subject}</div>
          <div className="sm" style={{ lineHeight: 1.4 }}>{m.preview}</div>
        </div>
      </div>
      <div className="actions">
        <button type="button" className="quiet low" onClick={() => d.open('emails', id)}>Open</button>
        {m.reply && !m.sent && <button type="button" className="quiet low" onClick={() => void d.ask(`Draft a reply to ${firstName(m.name)}`)}>Draft reply</button>}
        <span>{m.sent ? 'Replied' : dueOf(m)}</span>
      </div>
    </div>
  );
}
export const initials = (name: string) => name.split(' ').map((w) => w[0] ?? '').join('').slice(0, 2).toUpperCase();
