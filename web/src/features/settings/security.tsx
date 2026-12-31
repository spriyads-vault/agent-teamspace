/** Your password, and the places where you are logged in. */
import { useState } from 'react';
import type { Devices } from '../../api/Devices';
import { api, messageOf } from '../../lib/client';
import { useGet } from '../../lib/live';
import { ago, longDay } from '../../lib/words';
import { Field, Switch, Wrong, useWork } from '../../ui/controls';
import { Head, Panel } from '../../ui/panel';
import { useDesk } from '../shell/desk';
import { Row } from './row';
import { useSay, words } from './say';

export function Security() {
  const d = useDesk();
  const say = useSay();
  const { data } = useGet<Devices>('/devices', ['people']);
  const [open, setOpen] = useState(false);
  const [now, setNow] = useState('');
  const [next, setNext] = useState('');
  const { busy, error, work } = useWork();
  const mine = d.start.mine.prefs;
  const passkey = words(mine['passkey']);
  const codes = Number(mine['codes'] ?? 0);
  const out = (path: string, word: string) => void api('DELETE', `/devices/${path}`).then(() => say(word), (e: unknown) => say(messageOf(e)));
  const [gone, setGone] = useState<string[]>([]);
  const devices = (data?.devices ?? []).filter((x) => !gone.includes(x.id));
  return (
    <>
      <Head title="Security" lead="Keep your account yours." />
      <div className="stack">
        <Panel title="Logging in">
          <Row title="Password" about={data ? `Last changed on ${longDay(new Date(data.password_changed))}` : ''}><button type="button" className="quiet" onClick={() => setOpen(!open)}>{open ? 'Cancel' : 'Change'}</button></Row>
          {open && (
            <form
              className="in" style={{ display: 'grid', gap: 12, padding: '14px 0', borderBottom: '1px solid var(--ln)' }}
              onSubmit={(e) => { e.preventDefault(); void work(() => api('POST', '/me/password', { current: now, new: next })).then((ok) => { if (ok) { setOpen(false); setNow(''); setNext(''); say('Password changed. Other devices are logged out.'); } }); }}
            >
              <div className="two"><Field label="Current password" type="password" autoComplete="current-password" value={now} onText={setNow} /><Field label="New password" type="password" autoComplete="new-password" value={next} onText={setNext} /></div>
              <Wrong>{error}</Wrong><div><button type="submit" className="main" disabled={busy}>Change password</button></div>
            </form>
          )}
          <Switch label="Two-step log in" hint="A code from your authenticator app, each time you use a new device" on={mine['two'] === true} onChange={() => say('Two-step log in is not ready yet. A long password is your best protection for now.')} />
          <Row title="Passkey" about={passkey || 'You have none yet'}><button type="button" className="quiet" onClick={() => say('Passkeys are not ready yet.')}>{passkey ? 'Add another' : 'Add one'}</button></Row>
          <Row title="Recovery codes" about={codes ? `${codes} of 10 left. Keep them somewhere safe` : 'They come with two-step log in'} last><button type="button" className="quiet" onClick={() => say('Recovery codes come with two-step log in, which is not ready yet.')}>Make new codes</button></Row>
        </Panel>
        <Panel title="Where you are logged in">
          {devices.map((x) => (
            <Row key={x.id} title={x.device} about={[x.place, x.this_one ? 'this device' : ago(x.seen_at)].filter(Boolean).join(', ').replace(/^t/, 'T')}>
              {!x.this_one && <button type="button" className="quiet" onClick={() => { setGone([...gone, x.id]); out(x.id, 'Logged out'); }}>Log out</button>}
            </Row>
          ))}
          {devices.length > 1 && <div style={{ paddingTop: 12 }}><button type="button" className="quiet" onClick={() => { setGone(devices.filter((x) => !x.this_one).map((x) => x.id)); out('others', 'Logged out everywhere else'); }}>Log out everywhere else</button></div>}
        </Panel>
      </div>
    </>
  );
}
