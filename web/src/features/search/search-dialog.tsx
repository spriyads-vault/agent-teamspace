/** Finds anything in the company, or asks Teamspace and shows where it looked. */
import { useEffect, useState } from 'react';
import type { Hit } from '../../api/Hit';
import type { Message } from '../../api/Message';
import type { Run } from '../../api/Run';
import type { RunDetail } from '../../api/RunDetail';
import { api } from '../../lib/client';
import { useGet, useWords } from '../../lib/live';
import { when } from '../../lib/words';
import { Rich } from '../../ui/controls';
import { Close, Dialog } from '../../ui/dialog';
import { Icon } from '../../ui/icon';
import { useDesk } from '../shell/desk';
import { sampleAnswer, SAMPLE_QUESTIONS, sampleHits, type Answer, type Found } from './sample';

const KINDS = ['Emails', 'Documents', 'Code', 'Chat', 'Decisions'] as const;
const IDEAS = ['What did we decide about pricing?', 'What is open in code?', 'What did we promise this week?'];

export function SearchDialog({ words, close }: { words: string; close: () => void }) {
  const d = useDesk();
  const demo = d.start.workspace.demo;
  const [q, setQ] = useState(words);
  const [slow, setSlow] = useState(words);
  const [kind, setKind] = useState<string>('All');
  const [asked, setAsked] = useState('');
  useEffect(() => {
    const t = setTimeout(() => setSlow(q), 180);
    return () => clearTimeout(t);
  }, [q]);
  const { data } = useGet<Hit[]>(!demo && slow.trim().length > 1 ? `/search?q=${encodeURIComponent(slow.trim())}` : null, []);
  const found: Found[] = demo ? sampleHits(q, d) : (data ?? []).map((h) => foundOf(h, d.open, d.openRoom));
  const answer = demo && asked ? sampleAnswer(asked) : null;
  const ask = (text = q) => { if (text.trim()) { setQ(text); setAsked(text.trim()); } };
  const shown = found.filter((f) => kind === 'All' || f.kind === kind).slice(0, answer ? 4 : 8);
  const openIt = (f: () => void) => () => { close(); f(); };
  return (
    <Dialog title="Search" width={760} bare close={close}>
      <form className="searchtop" onSubmit={(e) => { e.preventDefault(); ask(); }}>
        <Icon name="search" size={20} />
        <input data-first aria-label="Search the company" value={q} autoComplete="off" placeholder="Search, or ask a question" onChange={(e) => { setQ(e.target.value); setAsked(''); setKind('All'); }} />
        <button type="submit" className="main">Ask</button><Close close={close} />
      </form>
      {!q && (
        <div className="ideas"><div className="sm">Try asking</div>
          {(demo ? SAMPLE_QUESTIONS : IDEAS).map((i) => <button key={i} type="button" className="line" onClick={() => ask(i)}><Icon name="search" size={16} />{i}</button>)}
        </div>
      )}
      {answer && <Sample key={asked} a={answer} go={openIt} d={d} inChat={openIt(() => void d.ask(asked))} />}
      {asked && !demo && <Asked key={asked} question={asked} close={close} />}
      {found.length > 0 && (
        <div className="hits">
          <div role="group" aria-label="Filter results" className="kinds">
            {['All', ...KINDS].map((k) => [k, k === 'All' ? found.length : found.filter((f) => f.kind === k).length] as const).filter(([, n]) => n > 0).map(([k, n]) => (
              <button key={k} type="button" aria-pressed={kind === k} onClick={() => setKind(k)}>{k} {n}</button>
            ))}
          </div>
          {shown.map((f) => (
            <button key={f.key} type="button" className="line" onClick={openIt(f.open)}><span className="grow"><b>{f.title}</b> <span className="sm">{f.sub}</span></span><span className="sm">{f.kind}</span></button>
          ))}
        </div>
      )}
      {q.trim().length > 1 && found.length === 0 && !asked && (demo || data) && <p className="mut" style={{ margin: 0, padding: 20 }}>Nothing matches “{q}”. Press Ask, and Teamspace looks further.</p>}
    </Dialog>
  );
}

function foundOf(h: Hit, open: ReturnType<typeof useDesk>['open'], openRoom: (id: string) => void): Found {
  const at = when(h.at);
  const base = { key: h.kind + h.id, title: h.kind === 'message' ? h.text.slice(0, 90) : h.title };
  if (h.kind === 'message') return { ...base, kind: 'Chat', sub: `${h.title}, ${at}`, open: () => h.room_id && openRoom(h.room_id) };
  if (h.kind === 'doc') return { ...base, kind: 'Documents', sub: at, open: () => open('page', h.id) };
  if (h.kind === 'decision') return { ...base, kind: 'Decisions', sub: at, open: () => open('decisions') };
  return { ...base, kind: 'Code', sub: at, open: () => open('code') };
}

/** A real question. The answer also stays in the person's own Ask room. */
function Asked({ question, close }: { question: string; close: () => void }) {
  const d = useDesk();
  const room = d.rooms.find((r) => r.kind === 'ask')?.id ?? '';
  const [wrong, setWrong] = useState('');
  const [message] = useState(() => crypto.randomUUID());
  useEffect(() => {
    // The id stays the same, so asking twice posts the question once.
    api<Message>('POST', `/rooms/${room}/messages`, { id: message, body: question, agent: 'teamspace', job: 'research' }).catch((e: unknown) => setWrong(e instanceof Error ? e.message : 'Please try again.'));
  }, [room, question, message]);
  const run = useGet<Run[]>(`/runs?room=${room}`, ['run']).data?.find((r) => r.question === question);
  const { data } = useGet<RunDetail>(run ? `/runs/${run.id}` : null, ['run']);
  const live = !run || ['queued', 'working'].includes(run.status);
  const words = useWords(run?.id ?? '');
  const text = live ? words : (run.answer || run.error);
  return (
    <div className="found">
      <ol>
        {(data?.steps ?? []).map((s) => <li key={s.id} className="in"><Icon name="tick" size={14} weight={2} />{s.title}</li>)}
        {live && !wrong && <li className="in"><span className="spin" />{text ? 'Writing the answer' : 'Looking through the company'}</li>}
      </ol>
      {wrong && <p className="wrong" role="alert">{wrong}</p>}
      {text && <div className="says"><Rich>{text}</Rich></div>}
      {!live && <button type="button" className="quiet" style={{ marginTop: 14 }} onClick={() => { close(); d.openRoom(room); }}>Continue in chat</button>}
    </div>
  );
}

/** The sample company's answers appear step by step, like a real one. */
function Sample({ a, d, go, inChat }: { a: Answer; d: ReturnType<typeof useDesk>; go: (f: () => void) => () => void; inChat: () => void }) {
  const [at, setAt] = useState(0);
  const all = a.steps.length + a.says.length;
  useEffect(() => {
    if (at > all) return;
    const t = setTimeout(() => setAt(at + 1), at < a.steps.length ? 900 : 500);
    return () => clearTimeout(t);
  }, [at, all, a.steps.length]);
  const says = Math.max(0, at - a.steps.length + 1);
  const done = at >= all;
  return (
    <div className="found">
      <ol>
        {a.steps.slice(0, at + 1).map((s, n) => (
          <li key={s} className="in">{n === at ? <span className="spin" /> : <Icon name="tick" size={14} weight={2} />}{s}</li>
        ))}
      </ol>
      <div className="says">{a.says.slice(0, says > 0 && at >= a.steps.length ? says : 0).map(([t, n]) => <span key={t} className="in">{t} <span className="cite">{n}</span></span>)}</div>
      {done && (
        <>
          <div className="citations">
            {a.sources.map(([title, sub, quote, view], n) => (
              <button key={title} type="button" className="panel in" onClick={go(() => d.open(view))}>
                <span><span className="cite">{n + 1}</span><b>{title}</b></span><span className="sm">{sub}</span><span>{quote}</span>
              </button>
            ))}
          </div>
          <button type="button" className="quiet" style={{ marginTop: 14 }} onClick={inChat}>Continue in chat</button>
        </>
      )}
    </div>
  );
}
