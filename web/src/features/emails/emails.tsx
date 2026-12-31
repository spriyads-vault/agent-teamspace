/** Email that needs an answer, and drafts that wait for a yes. */
import { useEffect, useState } from 'react';
import type { Action } from '../../api/Action';
import type { Record as WorkRecord } from '../../api/Record';
import { api, messageOf } from '../../lib/client';
import { useKept } from '../../lib/kept';
import { useRoute } from '../../lib/route';
import { when } from '../../lib/words';
import { useWork } from '../../ui/controls';
import { Icon } from '../../ui/icon';
import { Empty, Head, View } from '../../ui/panel';
import { Logo } from '../../ui/robot';
import { initials } from '../chat/cards';
import { markRead } from '../shell/notices';
import { isWaiting, dueOf, ofKind, saveWork, useDesk, type Of } from '../shell/desk';

type Mail = WorkRecord & { work: Of<'mail'> };
const SHOWN = ['waiting', 'approved', 'sending', 'failed', 'unsure'];

export function Emails() {
  const d = useDesk();
  const [, id] = useRoute();
  const mails = ofKind(d.work, 'mail').sort((a, b) => b.created_at.localeCompare(a.created_at)).sort((a, b) => rank(a) - rank(b));
  const drafts = d.drafts.filter((a) => SHOWN.includes(a.status) || a.id === id);
  const link = id ? `emails/${id}` : '';
  useEffect(() => { if (link) markRead(link); }, [link]);
  if (mails.length + drafts.length === 0) {
    return (
      <View>
        <Head title="No email needs you" lead="Email that needs an answer comes here, with a reply ready to read." />
        <Empty title="Nothing to answer" action={<button type="button" className="main" onClick={() => d.show({ is: 'add', what: 'draft' })}>Write an email</button>}>
          Connect Gmail in Settings, or ask Teamspace to draft something. Nothing is sent until you press send.
        </Empty>
      </View>
    );
  }
  const mail = mails.find((m) => m.id === id);
  const draft = drafts.find((a) => a.id === id);
  const shownMail = mail ?? (draft ? undefined : mails[0]);
  const shownDraft = draft ?? (shownMail ? undefined : drafts[0]);
  return (
    <div className="split">
      <div className="mails thin">
        <h2>Act on these</h2>
        <p>{d.start.workspace.demo ? `${mails.length + drafts.length} of 214 since yesterday` : `${mails.length + drafts.length} to read, newest first`}</p>
        {drafts.map((a) => (
          <button key={a.id} type="button" aria-pressed={a.id === shownDraft?.id} onClick={() => d.open('emails', a.id)}>
            <span><b className="cut">{a.target}</b><span className="sm">{when(a.created_at)}</span></span><span>{a.subject || a.kind.replace('_', ' ')}</span><span className="sm">{stateOf(a)}</span>
          </button>
        ))}
        {mails.map((m) => (
          <button key={m.id} type="button" aria-pressed={m.id === shownMail?.id} onClick={() => d.open('emails', m.id)}>
            <span><b>{m.work.name}</b><span className="sm">{when(m.created_at)}</span></span><span>{m.work.subject}</span><span className="sm">{m.work.sent ? 'Replied' : dueOf(m.work)}</span>
          </button>
        ))}
      </div>
      {shownMail && <MailReader key={shownMail.id} m={shownMail} />}
      {shownDraft && <DraftReader key={shownDraft.id} a={shownDraft} />}
    </div>
  );
}
/** Mail with a date comes first, then the newest. */
const rank = (m: Mail) => (m.work.sent ? 1 : 0);
const stateOf = (a: Action) => ({ waiting: 'Waits for your yes', approved: 'Sending soon', sending: 'Sending', sent: 'Sent', failed: 'Did not go out', unsure: 'May have gone out', rejected: 'Thrown away' })[a.status] ?? a.status;
const rowsFor = (text: string) => text.split('\n').reduce((n, l) => n + Math.max(1, Math.ceil(l.length / 60)), 0);

function MailReader({ m }: { m: Mail }) {
  const d = useDesk();
  const w = m.work;
  const [body, setBody] = useKept(`reply ${m.id}`, w.reply?.base ?? '');
  const { busy, error, work } = useWork();
  const demo = d.start.workspace.demo;
  const send = () => work(async () => {
    await api('POST', `/work/${m.id}/send`, { body });
  });
  const reply = w.reply;
  return (
    <article className="reader thin">
      <h1>{w.subject}</h1>
      <div className="sender">
        <span className="initials" aria-hidden="true">{initials(w.name)}</span>
        <div className="grow"><b style={{ display: 'block' }}>{w.name}</b><div className="sm">{!demo ? `${w.address}, to you` : w.org ? `${w.org}, to you` : w.address}</div></div>
        <span className="sm">{when(m.created_at)}</span>
      </div>
      <div className="because"><Logo size={20} /><span><b>Why it is here:</b> {w.why}</span></div>
      <div className="letter">{w.body.split('\n\n').map((p, n) => <p key={n}>{p}</p>)}</div>
      {w.sent && (
        <div className="sent"><Icon name="tick" weight={2} />Reply sent
          {demo && <button type="button" className="quiet" onClick={() => void saveWork(m, { ...w, sent: false }).catch((e: unknown) => d.say(messageOf(e)))}>Undo</button>}
        </div>
      )}
      {!w.sent && w.doc && <button type="button" className="main" style={{ marginTop: 24 }} onClick={() => d.open('page', w.doc ?? '')}>Open the NDA</button>}
      {!w.sent && !w.doc && (
        <div className="reply box">
          <div>
            <label htmlFor="reply">{reply ? 'Prepared reply' : 'Your reply'}</label>
            {reply && (
              <>
                <button type="button" className="quiet low" onClick={() => setBody(reply.short)}>Shorter</button>
                <button type="button" className="quiet low" onClick={() => setBody(reply.warm)}>Warmer</button>
                <button type="button" className="quiet low" onClick={() => setBody(reply.base)}>Start again</button>
              </>
            )}
          </div>
          <textarea id="reply" rows={Math.max(4, rowsFor(body))} value={body} onChange={(e) => setBody(e.target.value)} />
          <div><button type="button" className="main" disabled={busy || !body.trim()} onClick={() => void send()}>Send reply</button><span className="sm">{error ? <span className="wrong" role="alert">{error}</span> : demo || !reply ? 'Nothing is sent until you press send' : 'An agent wrote this from the email above. Check every fact first.'}</span></div>
        </div>
      )}
    </article>
  );
}

/** Something an agent wrote, or you did, that has not left yet. */
function DraftReader({ a }: { a: Action }) {
  const d = useDesk();
  const [text, setText] = useState({ target: a.target, subject: a.subject, body: a.body });
  const { busy, error, work } = useWork();
  const waiting = isWaiting(a);
  const changed = text.target !== a.target || text.subject !== a.subject || text.body !== a.body;
  const approve = () => work(async () => {
    // The words on the screen are saved first, and the yes covers exactly those.
    if (changed) await api('PUT', `/actions/${a.id}`, text);
    await api('POST', `/actions/${a.id}/approve`, text);
  });
  const post = (path: string) => () => void work(() => api('POST', `/actions/${a.id}/${path}`, {}));
  const isEmail = a.kind === 'email';
  return (
    <article className="reader thin">
      <h1>{a.subject || `A ${a.kind.replace('_', ' ')}`}</h1>
      <div className="sender">
        <span className="initials" aria-hidden="true"><Icon name={isEmail ? 'mail' : 'change'} size={17} /></span>
        <div className="grow"><b style={{ display: 'block' }}>To {a.target}</b><div className="sm">{stateOf(a)}</div></div>
        <span className="sm">{when(a.created_at)}</span>
      </div>
      <div className="because"><Logo size={20} /><span><b>Why it is here:</b> {a.result || (a.run_id ? 'An agent wrote it for you. It leaves only with your yes.' : 'You wrote it. It leaves only with your yes.')}{a.read_outside && ' The agent read text from outside the company first, so check the address and every fact.'}</span></div>
      {a.check_note && <div className="because"><Logo size={20} /><span><b>Second look:</b> {a.check_note}</span></div>}
      {waiting ? (
        <div className="reply box">
          <div>
            <label htmlFor="draft">{isEmail ? 'Prepared email' : 'Prepared text'}</label>
            <button type="button" className="quiet low" disabled={busy} onClick={post('check')}>Check it again</button>
            <button type="button" className="quiet low" disabled={busy} onClick={post('reject')}>Throw away</button>
          </div>
          <div className="field" style={{ padding: '12px 16px 0' }}>
            <label htmlFor="draft-to">To</label><input id="draft-to" value={text.target} onChange={(e) => setText({ ...text, target: e.target.value })} />
          </div>
          <div className="field" style={{ padding: '12px 16px 0' }}>
            <label htmlFor="draft-subject">Subject</label><input id="draft-subject" value={text.subject} onChange={(e) => setText({ ...text, subject: e.target.value })} />
          </div>
          <textarea id="draft" rows={Math.max(6, rowsFor(text.body))} value={text.body} onChange={(e) => setText({ ...text, body: e.target.value })} />
          <div><button type="button" className="main" disabled={busy} onClick={() => void approve()}>Approve and send</button><span className="sm">{error ? <span className="wrong" role="alert">{error}</span> : 'Nothing is sent until you press send'}</span></div>
        </div>
      ) : <div className="letter">{a.body.split('\n\n').map((p, n) => <p key={n}>{p}</p>)}</div>}
      {!waiting && <p className="foot"><button type="button" className="text" onClick={() => d.open('today')}>Back to Today</button></p>}
    </article>
  );
}
