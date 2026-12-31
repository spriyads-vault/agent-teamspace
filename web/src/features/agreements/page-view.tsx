/** One page or agreement, with its versions and what to do next. */
import { useState } from 'react';
import type { Doc } from '../../api/Doc';
import type { Record as WorkRecord } from '../../api/Record';
import type { Version } from '../../api/Version';
import { api, messageOf } from '../../lib/client';
import { useKept } from '../../lib/kept';
import { useGet } from '../../lib/live';
import { useRoute } from '../../lib/route';
import { capital, firstName, inWords, plural, today } from '../../lib/words';
import { Rich, Segments, Wrong, useWork } from '../../ui/controls';
import { Icon } from '../../ui/icon';
import { Empty, View } from '../../ui/panel';
import { Logo, Robot, agentName } from '../../ui/robot';
import { ofKind, saveWork, useDesk, type Of } from '../shell/desk';
import { Paper, startsWithTerms } from './paper';

const SAMPLE_NOTES = ['It is too cramped to read. Give each clause room.', 'Put the names and key terms at the top.', 'We agreed two years, not five.'];
type Agreement = WorkRecord & { work: Of<'agreement'> };

export function PageView() {
  const d = useDesk();
  const [, id = ''] = useRoute();
  const { data: doc, error } = useGet<Doc>(`/docs/${id}`, ['docs']);
  const [chosen, setChosen] = useState<number | null>(null);
  const version = chosen ?? doc?.version ?? 0;
  const old = useGet<Version>(doc && version !== doc.version ? `/docs/${id}/versions/${version}` : null, []).data;
  const agreement = ofKind(d.work, 'agreement').find((a) => a.work.doc === id);
  const [editing, setEditing] = useState(false);
  if (error) return <View><Empty title="This page is not here">{error}</Empty></View>;
  if (!doc) return <View><p className="mut" aria-busy="true">Opening…</p></View>;
  const first = Math.max(doc.first_version, doc.version - 1);
  // The first version of the sample is the one that was sent for comments.
  const versions = first < doc.version ? [first, doc.version].filter((v) => v > 1 || !d.start.workspace.demo) : [doc.version];
  const body = version === doc.version ? doc.body : (old?.body ?? '');
  const newest = version === doc.version;
  // The words must not change once the other side has them.
  const canEdit = !agreement || (agreement.work.stage === 'draft' && !d.start.workspace.demo);
  return (
    <View className="paperview">
      <div className="doctop">
        <button type="button" className="quiet square" aria-label="Back to agreements" onClick={() => d.open('agreements')}><Icon name="back" size={16} /></button>
        <h1>{doc.title}</h1>
        <Segments label="Version" value={String(version)} onPick={(v) => { setChosen(Number(v)); setEditing(false); }} options={versions.map((v) => [String(v), `Version ${v}`] as const)} />
        <div className="push"><span className="inline" style={{ gap: 8 }}>
          {canEdit && <PageButtons doc={doc} editing={editing} edit={() => setEditing(!editing)} />}
          {agreement && !editing && <NextStep a={agreement} doc={doc} />}
        </span></div>
      </div>
      {agreement && agreement.work.notes.length > 0 && <Notes a={agreement} />}
      {agreement && agreement.work.changes && newest && (
        <div className="remarks panel"><Logo size={24} /><div><b>{agreement.work.changes}</b><div className="mut">{body.includes('==') ? 'New wording is marked in blue.' : 'Read it once more before you send it.'} Have a lawyer check it before you rely on it.</div></div></div>
      )}
      {doc.read_outside && <div className="remarks panel"><Logo size={24} /><div><b>An agent wrote this after reading text from outside</b><div className="mut">Check it before you share it.</div></div></div>}
      <div className="desk">
        {editing && newest ? <Editor doc={doc} done={() => setEditing(false)} />
          : doc.kind === 'agreement' && !body ? <article className="paper"><p className="mut" style={{ margin: 0 }}>This agreement is empty. Press Edit to write it or paste your own, or ask an agent to write it.</p></article>
          : doc.kind === 'agreement' && (d.start.workspace.demo || startsWithTerms(body)) ? <Paper company={d.start.workspace.name} title={doc.title} body={body} />
            : <article className="paper"><h3 style={{ marginTop: 0 }}>{doc.title}</h3>{body ? <Rich>{body}</Rich> : <p className="mut">This page is empty. Press Edit to write on it.</p>}</article>}
      </div>
    </View>
  );
}

function PageButtons({ doc, editing, edit }: { doc: Doc; editing: boolean; edit: () => void }) {
  const { busy, error, work } = useWork();
  return (
    <span className="inline" style={{ gap: 8 }}>
      <Wrong>{error}</Wrong>
      {doc.private && <button type="button" className="quiet" disabled={busy} onClick={() => void work(() => api('POST', `/docs/${doc.id}/share`, {}))}>Share with everyone</button>}
      <button type="button" className="quiet" onClick={edit}>{editing ? 'Stop editing' : 'Edit'}</button>
    </span>
  );
}

function Editor({ doc, done }: { doc: Doc; done: () => void }) {
  // The version this text began with. If a colleague saves meanwhile, the
  // server refuses this one, so nobody's words are lost.
  const [from] = useState(doc);
  const newer = doc.version !== from.version;
  const [text, setText] = useKept(`page ${doc.id} ${from.version}`, from.body);
  const { busy, error, work } = useWork();
  const save = () => work(() => api('PUT', `/docs/${doc.id}`, { version: from.version, title: from.title, body: text })).then((ok) => { if (ok) done(); });
  return (
    <div className="paper">
      <textarea className="pageedit" aria-label="Page text" value={text} onChange={(e) => setText(e.target.value)} />
      <Wrong>{newer ? `${doc.updated_by} saved a new version while you were writing. Copy your text, then stop editing to see theirs.` : error}</Wrong>
      <div className="dialogend"><button type="button" className="main" disabled={busy || newer} onClick={() => void save()}>Save</button><span className="sm">Earlier versions are kept</span></div>
    </div>
  );
}

function Notes({ a }: { a: Agreement }) {
  const d = useDesk();
  const { notes, checker } = a.work;
  const who = d.people.find((p) => firstName(p.name) === checker);
  return (
    <div className="remarks panel">
      <Robot face={who?.face} size={30} />
      <div><b>{checker ?? 'Someone'} left {inWords(notes.length)} {plural(notes.length, 'note')}</b><ol>{notes.map((n) => <li key={n}>{n}</li>)}</ol></div>
    </div>
  );
}

/** The one button that moves an agreement forward. */
function NextStep({ a, doc }: { a: Agreement; doc: Doc }) {
  const d = useDesk();
  const { demo } = d.start.workspace;
  const [asking, setAsking] = useState(false);
  const w = a.work;
  const save = (work: Of<'agreement'>, then = '', from: WorkRecord = a) => saveWork(from, work).then((now) => { if (then) d.say(then); return now; }, (e: unknown) => { d.say(messageOf(e)); return from; });
  const others = d.people.filter((p) => !p.removed && p.id !== d.start.person.id);
  const [note, setNote] = useState('');
  const noted = note.split(';').map((n) => n.trim()).filter(Boolean);
  const redrafting = d.runs.find((r) => ['queued', 'working'].includes(r.status) && r.question.includes('redraft it'));

  if (w.stage === 'sent' || w.stage === 'opened') return <span className="inline" style={{ gap: 10 }}><b style={{ color: 'var(--link)' }}>Sent to {w.detail || w.company}</b><button type="button" className="quiet" onClick={() => void save({ ...w, stage: 'signed', signed_on: today(), news: 'Signed' }, `${w.company} is signed.`)}>Mark as signed</button></span>;
  if (w.stage === 'signed') return <b style={{ color: 'var(--link)' }}>Signed</b>;
  if (redrafting) return <span className="shine">{agentName(redrafting.agent)} is redrafting</span>;
  if (w.notes.length > 0) {
    // In the sample company this happens in the room where they talk about it.
    // An agent may change a page that everyone sees only in a room that everyone sees.
    const kind = demo ? 'private' : 'open';
    const room = d.rooms.find((r) => r.kind === kind && r.agents.some((g) => demo || d.start.agents.includes(g)));
    if (!room && !demo) return <span className="mut">Press Edit to make the changes</span>;
    const agent = agentName(room?.agents.find((g) => demo || d.start.agents.includes(g)) ?? 'teamspace');
    return <button type="button" className="main" onClick={() => void d.ask(`${agent}, redraft it with ${w.checker ?? 'my'}’s notes.${demo ? '' : ` The page is “${doc.title}”. The notes: ${w.notes.join('; ')}`}`, room?.id)}>Redraft with {demo ? 'her' : 'the'} notes</button>;
  }
  // Teamspace cannot send agreements yet, so a real company is told the truth.
  const markSent = <button type="button" className="main" onClick={() => void save({ ...w, stage: 'sent', news: 'Sent today', detail: '' }, `Marked as sent to ${w.company}. Teamspace keeps it on the list until it is signed.`)}>{demo ? 'Send for signature' : 'Mark as sent'}</button>;
  if (!demo && !doc.body.trim()) return null;
  if (w.changes && (demo || w.checker)) return markSent;
  if (w.checker === d.start.person.name.split(' ')[0]) {
    return (
      <span className="inline" style={{ gap: 6 }}>
        <input aria-label="Your notes, with ; between them" className="quiet" value={note} placeholder="Your notes, with ; between them" onChange={(e) => setNote(e.target.value)} />
        <button type="button" className="main" disabled={noted.length === 0} onClick={() => void save({ ...w, notes: noted, news: `${capital(inWords(noted.length))} ${plural(noted.length, 'note')} from ${w.checker ?? ''}` })}>Leave a note</button>
      </span>
    );
  }
  if (w.checker) return <span className="mut">{w.checker} is reading it</span>;
  const first = others[0];
  if (!first) return markSent;
  const askTo = async (name: string, id: string) => {
    setAsking(false);
    // A page is private until it is shared, and nobody can check what they cannot open.
    if (doc.private) {
      try { await api('POST', `/docs/${doc.id}/share`, {}); } catch (e) { return d.say(messageOf(e)); }
      d.say('Everyone in the company can read it now.');
    }
    const now = await save({ ...w, changes: demo ? w.changes : '', checker: firstName(name), news: `${firstName(name)} is reading it` });
    if (demo) {
      // In the sample company, Maya has read it a moment later.
      setTimeout(() => void save({ ...w, checker: firstName(name), news: 'Version 2, three notes from Maya', notes: SAMPLE_NOTES }, 'Maya left three notes on the Halden NDA.', now), 1800);
      return;
    }
    await d.openPerson(id);
  };
  if (asking) return <span className="inline" style={{ gap: 6 }}>{others.slice(0, 5).map((p) => <button key={p.id} type="button" className="quiet" onClick={() => void askTo(p.name, p.id)}>{firstName(p.name)}</button>)}</span>;
  const ask = <button type="button" className={demo ? 'main' : 'quiet'} onClick={() => (others.length === 1 || d.start.workspace.demo ? void askTo(first.name, first.id) : setAsking(true))}>{others.length === 1 || demo ? `Ask ${firstName(first.name)} to check` : 'Ask someone to check'}</button>;
  return demo ? ask : <span className="inline" style={{ gap: 8 }}>{ask}{markSent}</span>;
}
