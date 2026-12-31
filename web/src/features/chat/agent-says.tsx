/** An agent's answer: how it got there, what it says, and what it points to. */
import { useEffect, useLayoutEffect, useState } from 'react';
import type { Card } from '../../api/Card';
import type { Run } from '../../api/Run';
import type { RunDetail } from '../../api/RunDetail';
import { dropWords, useGet, useWords } from '../../lib/live';
import { plural, seconds } from '../../lib/words';
import { Rich, Segments } from '../../ui/controls';
import { Icon } from '../../ui/icon';
import { Robot } from '../../ui/robot';
import { useDesk } from '../shell/desk';
import { CardView, typeOf, type CardType } from './cards';

const TABS: readonly (readonly [CardType, string])[] = [['emails', 'Emails'], ['documents', 'Documents'], ['code', 'Code']];

export function AgentSays({ agent, run, text, onGrow }: { agent: string; run: Run | undefined; text?: string; onGrow: () => void }) {
  const d = useDesk();
  const live = run !== undefined && ['queued', 'working'].includes(run.status);
  const streamed = useWords(run?.id ?? '');
  const words = text ?? streamed;
  // Open while it works, closed once it answers, unless the person chose.
  const [chosen, setChosen] = useState<boolean | null>(null);
  const [tab, setTab] = useState<'all' | CardType>('all');
  const open = chosen ?? (live && !words);
  const { data } = useGet<RunDetail>(run && (open || live) ? `/runs/${run.id}` : null, ['run']);
  const steps = data?.steps ?? [];
  useLayoutEffect(onGrow, [words, steps.length, open, onGrow]);
  // The id, not the run: a run is loaded again while its words still arrive.
  const id = run?.id;
  useEffect(() => () => { if (id) dropWords(id); }, [id]);

  const thinking = live && !words && steps.length === 0;
  const head = !run ? 'Answered' : live && !words ? (thinking ? 'Thinking' : 'Gathering information')
    : live ? 'Writing' : run.status === 'stopped' ? 'Stopped' : `Thought for ${took(run)}`;
  const cards = run?.cards ?? [];
  const type = (c: Card) => typeOf(c, d.work);
  const types = new Set(cards.map(type));
  const tabs = cards.length > 2 && types.size > 1;
  const count = (t: CardType) => cards.filter((c) => type(c) === t).length;
  return (
    <div className="agentsays">
      <Robot agent={agent} size={26} />
      <div>
        <button type="button" className="fold" aria-expanded={open} onClick={() => setChosen(!open)}>
          <span className={live && !words ? 'shine' : ''}>{head}</span>
          {live && !words && <span className="dots" aria-hidden="true"><i /><i /><i /></span>}
          <svg aria-hidden="true" width="14" height="14" viewBox="0 0 14 14"><path d="M3.5 5.5L7 9l3.5-3.5" /></svg>
        </button>
        {thinking && run.think && <div className="in sm">{run.think}</div>}
        {open && steps.length > 0 && <StepList detail={data} busy={live && !words} />}
        {open && data && !live && steps.length === 0 && <div className="sm">It answered directly. No search was needed.</div>}
        {words && (live
          ? <div className="answer">{words}<span className="caret pulse" aria-hidden="true" /></div>
          : <Rich>{words}</Rich>)}
        {!live && tabs && (
          <Segments
            label="Show" className="fit in answertabs" value={tab} onPick={setTab}
            options={[['all', <>All <span>{cards.length}</span></>], ...TABS.map(([t, name]) => [t, <>{name} <span>{count(t)}</span></>] as const)]}
          />
        )}
        {!live && cards.length > 0 && <div className="cards">{cards.filter((c) => tab === 'all' || type(c) === tab).map((c) => <CardView key={c.kind + c.id} card={c} />)}</div>}
        {!live && run && run.chips.length > 0 && (
          <div className="chips in">{run.chips.map((q) => <button key={q} type="button" className="quiet" onClick={() => void d.ask(q)}>{q}</button>)}</div>
        )}
      </div>
    </div>
  );
}

function took(run: Run) {
  const s = seconds(run.created_at, run.finished_at ?? run.created_at);
  return s < 60 ? `${s} ${plural(s, 'second')}` : `${Math.round(s / 60)} ${plural(Math.round(s / 60), 'minute')}`;
}

/** What it did so far. While it works, the last step is still going on. */
function StepList({ detail, busy }: { detail: RunDetail | undefined; busy: boolean }) {
  const steps = detail?.steps ?? [];
  return (
    <ol className="steps">
      {steps.map((s, n) => {
        const now = busy && n === steps.length - 1;
        return (
          <li key={s.id} className="in">
            <span aria-hidden="true">{now ? <span className="spin" /> : <span className="tick"><Icon name="tick" size={10} weight={2.6} /></span>}</span>
            <div>
              <div className={now ? 'shine' : 'med'}>{s.title}</div>
              <div className="sm">{now ? '' : s.detail}</div>
              <div className="sources">{s.sources.map((q) => <span key={q.name} className="in"><b>{q.name}</b> {q.count}</span>)}</div>
            </div>
          </li>
        );
      })}
    </ol>
  );
}
