/** Who is in the company, who is invited and who asked to join. */
import { useEffect, useState } from 'react';
import type { InviteMade } from '../../api/InviteMade';
import type { OpenInvite } from '../../api/OpenInvite';
import type { Person } from '../../api/Person';
import type { Request } from '../../api/Request';
import { api, messageOf } from '../../lib/client';
import { useGet } from '../../lib/live';
import { ago, capital, firstName, when } from '../../lib/words';
import { Area, Choice, Segments, useWork } from '../../ui/controls';
import { Dialog } from '../../ui/dialog';
import { Head } from '../../ui/panel';
import { Robot, faceOf } from '../../ui/robot';
import { useDesk } from '../shell/desk';
import { Row } from './row';
import { useSay } from './say';

type Tab = 'all' | 'invited' | 'requests';
const dayWord = (iso: string) => { const t = when(iso); return t.includes(':') ? 'today' : t === 'Yesterday' ? 'yesterday' : `on ${t}`; };
/** A robot for someone who has not picked one. The same address always gets the same one. */
const guest = (email: string) => Array.from(email).reduce((n, c) => (n * 31 + (c.codePointAt(0) ?? 0)) % 216, 7);
const GUESTS: Record<string, number> = { 'jo@mendwell.example': faceOf({ shape: 2, expression: 5, colour: 3 }), 'chris@mendwell.example': faceOf({ shape: 1, expression: 4, colour: 2 }) };

export function People() {
  const d = useDesk();
  const say = useSay();
  const me = d.start.person;
  const admin = me.role !== 'member';
  const people = d.people.filter((p) => !p.removed);
  const invites = useGet<OpenInvite[]>(admin ? '/invites' : null, ['people']).data ?? [];
  const requests = useGet<Request[]>(admin ? '/requests' : null, ['people']).data ?? [];
  const [tab, setTab] = useState<Tab>('all');
  const [inviting, setInviting] = useState(false);
  const [shown, setShown] = useState<Person | null>(null);
  const [links, setLinks] = useState<string[]>([]);
  const run = (f: Promise<unknown>, word: string) => void f.then(() => say(word), (e: unknown) => say(messageOf(e)));
  const invite = async (email: string, role: string) => {
    const made = await api<InviteMade>('POST', '/invites', { email, role });
    if (!made.emailed) setLinks((l) => [...l, `${email}: ${made.link}`]);
  };
  const name = (id: string | null) => (id === me.id ? 'you' : firstName(d.people.find((p) => p.id === id)?.name ?? 'someone'));
  const roles = (p: Person) => (me.role === 'owner' || p.role !== 'owner' ? ['owner', 'admin', 'member'].filter((r) => r !== 'owner' || me.role === 'owner') : [p.role]);
  return (
    <>
      <Head title="People" lead={`${people.length} ${people.length === 1 ? 'person' : 'people'} in ${d.start.workspace.name}. Click a name to see their profile.`}>
        {admin && <button type="button" className="main" onClick={() => setInviting(true)}>Invite people</button>}
      </Head>
      <div className="stack">
        {admin && (
          <Segments
            label="Show" className="fit peopletabs" value={tab} onPick={setTab}
            options={[['all', <>In {d.start.workspace.name} <span>{people.length}</span></>], ['invited', <>Invited <span>{invites.length}</span></>], ['requests', <>Requests <span>{requests.length}</span></>]]}
          />
        )}
        {links.length > 0 && <section className="panel"><h2>Send these links yourself</h2><p className="sm">This server cannot send email yet. Each link works once, for 7 days.</p>{links.map((l) => <div key={l} className="field" style={{ marginTop: 8 }}><input readOnly aria-label="Invite link" value={l} onFocus={(e) => e.target.select()} /></div>)}</section>}
        {tab === 'all' && (
          <section className="panel people">
            <table>
              <thead><tr>{([['Name', '50%'], ['Role', '24%'], ['Last here', '26%']] as const).map(([h, w]) => <th key={h} scope="col" style={{ width: w }}>{h}</th>)}</tr></thead>
              <tbody>
                {people.map((p) => (
                  <tr key={p.id}>
                    <th scope="row"><button type="button" className="name" onClick={() => setShown(p)}><Robot face={p.face} size={36} /><span><b>{p.name}</b><span className="sm email">{p.email}</span></span></button></th>
                    <td>{p.id === me.id || !admin ? capital(p.role) : (
                      <select aria-label={`Role for ${p.name}`} value={p.role} onChange={(e) => run(api('PUT', `/people/${p.id}/role`, { role: e.target.value }), `${firstName(p.name)} is now ${e.target.value}`)}>
                        {roles(p).map((r) => <option key={r} value={r}>{capital(r)}</option>)}
                      </select>
                    )}</td>
                    <td className="mut">{ago(p.seen_at)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </section>
        )}
        {tab === 'invited' && (
          <section className="panel flush">
            {invites.length === 0 && <p className="mut" style={{ margin: 0, padding: '14px 0' }}>Nobody is waiting to accept.</p>}
            {invites.map((i) => (
              <Row key={i.email} title={i.email} about={`Invited ${dayWord(i.created_at)} by ${name(i.created_by)}`}>
                <button type="button" className="quiet" onClick={() => run(invite(i.email, i.role), 'Invite sent again')}>Send again</button>
                <button type="button" className="quiet" onClick={() => run(api('POST', '/invites/cancel', { email: i.email }), 'Invite cancelled')}>Cancel invite</button>
              </Row>
            ))}
          </section>
        )}
        {tab === 'requests' && (
          <section className="panel flush">
            {requests.map((r) => (
              <Row key={r.id} icon={<Robot face={GUESTS[r.email] ?? guest(r.email)} size={36} />} title={r.name || r.email} about={`${r.name ? `${r.email}, ` : ''}${r.name ? 'asked' : 'Asked'} ${d.start.workspace.demo && dayWord(r.created_at) === 'today' ? 'this morning' : dayWord(r.created_at)}`}>
                <button type="button" className="main" onClick={() => run(api<InviteMade>('POST', `/requests/${r.id}/approve`, {}).then((m) => { if (!m.emailed) setLinks((l) => [...l, `${r.email}: ${m.link}`]); }), `${firstName(r.name || r.email)} can join now`)}>Approve</button>
                <button type="button" className="quiet" onClick={() => run(api('DELETE', `/requests/${r.id}`), 'Request declined')}>Decline</button>
              </Row>
            ))}
            {requests.length === 0 && <p className="mut" style={{ margin: 0, padding: '14px 0' }}>No one is waiting. People who ask to join appear here.</p>}
          </section>
        )}
      </div>
      {inviting && <InviteDialog invite={invite} close={() => setInviting(false)} done={(n) => { setInviting(false); setTab('invited'); say(n === 1 ? 'Invite sent' : `${n} invites sent`); }} />}
      {shown && <Member p={shown} close={() => setShown(null)} />}
    </>
  );
}

const JOIN = [['admin', 'Admin', 'Can change settings, people and billing'], ['member', 'Member', 'Can use every open room and agent'], ['guest', 'Guest', 'Sees only the rooms you pick']] as const;
function InviteDialog({ invite, close, done }: { invite: (email: string, role: string) => Promise<void>; close: () => void; done: (n: number) => void }) {
  const { start, people } = useDesk();
  const [text, setText] = useState('');
  const [role, setRole] = useState<string>('member');
  const { busy, error, setError, work } = useWork();
  const seats = start.workspace.plan ? 10 - people.filter((p) => !p.removed).length : null;
  const send = () => {
    const all = text.split(/[\s,]+/).filter(Boolean);
    if (all.length === 0 || !all.every((e) => /^\S+@\S+\.\S+$/.test(e))) return setError('Enter email addresses, with a comma between them.');
    if (role === 'guest') return setError('Guests are not ready yet. Invite them as a member, and use private rooms for the rest.');
    void work(async () => { for (const e of all) await invite(e, role); }).then((ok) => { if (ok) done(all.length); });
  };
  return (
    <Dialog title="Invite people" width={520} close={close}>
      <form onSubmit={(e) => { e.preventDefault(); send(); }}>
        <Area label="Email addresses" rows={3} style={{ resize: 'none' }} value={text} placeholder="nadia@company.com, sam@company.com" problem={error} onText={(t) => { setText(t); setError(null); }} />
        <h3 style={{ marginTop: 18 }}>They join as</h3>
        <div style={{ display: 'grid', gap: 8 }}>{JOIN.map(([id, name, about]) => <Choice key={id} name="role" on={role === id} onPick={() => setRole(id)} title={name} hint={about} />)}</div>
        <div className="dialogend"><button type="submit" className="main tall" disabled={busy}>Send invites</button>{seats !== null && <span className="sm">{seats} places left on your plan</span>}</div>
      </form>
    </Dialog>
  );
}

function Member({ p, close }: { p: Person; close: () => void }) {
  const d = useDesk();
  const say = useSay();
  const [sure, setSure] = useState(false);
  const me = d.start.person;
  const shared = d.rooms.filter((r) => r.kind === 'open' || r.kind === 'private');
  const rooms = useRooms(shared.filter((r) => r.kind === 'private').map((r) => r.id), p.id);
  const names = shared.filter((r) => r.kind === 'open' || rooms.includes(r.id)).map((r) => r.name).join(', ');
  const can = me.role !== 'member' && p.id !== me.id && (p.role !== 'owner' || me.role === 'owner');
  return (
    <Dialog title="Profile" width={480} close={close}>
      <div className="inline" style={{ gap: 18 }}><Robot face={p.face} size={96} /><div style={{ flex: '1 1 200px' }}><div style={{ fontSize: 20, fontWeight: 600 }}>{p.name}</div><div>{p.title}</div><div className="sm">{p.email}</div></div></div>
      {p.about && <p style={{ margin: '18px 0 0', fontSize: 15 }}>{p.about}</p>}
      <dl className="facts"><dt>Role</dt><dd>{capital(p.role)}</dd><dt>Last here</dt><dd>{ago(p.seen_at)}</dd><dt>Rooms you share</dt><dd>{names}</dd></dl>
      <div className="inline" style={{ gap: 8, marginTop: 18 }}>
        {p.id === me.id ? <a href="#/settings/profile" className="main tall link" onClick={close}>Edit your profile</a> : <a href="#/today" className="main tall link" onClick={() => void d.openPerson(p.id)}>Send a message</a>}
        {can && !sure && <button type="button" className="quiet tall" style={{ color: 'var(--err)' }} onClick={() => setSure(true)}>Remove from {d.start.workspace.name}</button>}
        {can && sure && <button type="button" className="main tall delete" onClick={() => void api('DELETE', `/people/${p.id}`).then(() => { say(`${firstName(p.name)} is removed`); close(); }, (e: unknown) => say(messageOf(e)))}>Yes, remove {firstName(p.name)}</button>}
      </div>
    </Dialog>
  );
}
/** Which of these private rooms this person is in. */
function useRooms(ids: string[], person: string): string[] {
  const [shared, setShared] = useState<string[]>([]);
  const key = ids.join();
  useEffect(() => {
    let gone = false;
    const look = async () => {
      const all = await Promise.all(key.split(',').filter(Boolean).map(async (id) => ((await api<string[]>('GET', `/rooms/${id}/members`)).includes(person) ? [id] : [])));
      if (!gone) setShared(all.flat());
    };
    void look().catch(() => undefined);
    return () => { gone = true; };
  }, [key, person]);
  return shared;
}
