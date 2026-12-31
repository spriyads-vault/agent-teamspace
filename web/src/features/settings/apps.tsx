/** The services Teamspace reads from, and sends through after a yes. */
import { useState } from 'react';
import type { Connected } from '../../api/Connected';
import type { ConnectionInfo } from '../../api/ConnectionInfo';
import { api, messageOf } from '../../lib/client';
import { useGet } from '../../lib/live';
import { plural } from '../../lib/words';
import { Field, Wrong, useWork } from '../../ui/controls';
import { Dialog } from '../../ui/dialog';
import { Tile, type IconName } from '../../ui/icon';
import { Head, Panel } from '../../ui/panel';
import { useDesk } from '../shell/desk';
import { Row } from './row';
import { useSay } from './say';

/** Its id, name, picture, and what it does. An empty kind is not built yet. */
interface App { id: string; kind: string; name: string; icon: IconName; about: string }
const SAMPLE: App[] = [
  { id: 'github', kind: 'github', name: 'GitHub', icon: 'change', about: 'Reads pull requests and issues. Connected by Tom' },
  { id: 'gmail', kind: 'gmail', name: 'Gmail', icon: 'mail', about: 'Reads your inbox and saves drafts. Only you see your email' },
  { id: 'calendar', kind: '', name: 'Calendar', icon: 'calendar', about: 'Reads event times and names' },
  { id: 'esign', kind: '', name: 'E-signing', icon: 'page', about: 'Sends NDAs after your yes, and tracks signatures' },
  { id: 'linkedin', kind: '', name: 'LinkedIn', icon: 'people', about: 'No connection. Your team marks requests as sent' },
  { id: 'slack', kind: '', name: 'Slack', icon: 'room', about: 'Opens Teamspace links in two channels' },
  { id: 'sheet', kind: '', name: 'Metrics sheet', icon: 'chart', about: 'Reads active cafés and bookings' },
];
const MORE: App[] = [
  { id: 'notion', kind: '', name: 'Notion', icon: 'page', about: 'Find pages in search' },
  { id: 'linear', kind: '', name: 'Linear', icon: 'change', about: 'Show tasks next to code' },
  { id: 'stripe', kind: '', name: 'Stripe', icon: 'chart', about: 'Show revenue on Today, read only' },
];
const REAL: App[] = [
  { id: 'github', kind: 'github', name: 'GitHub', icon: 'change', about: 'Reads pull requests and issues. Posts after your yes' },
  { id: 'gitlab', kind: 'gitlab', name: 'GitLab', icon: 'change', about: 'Reads merge requests and issues. Posts after your yes' },
  { id: 'gmail', kind: 'gmail', name: 'Gmail', icon: 'mail', about: 'Reads your inbox and sends after your yes. Only you see your email' },
  { id: 'email', kind: 'email', name: 'Other email', icon: 'mail', about: 'Sends through your mail server, after your yes' },
];

export function Apps() {
  const { start } = useDesk();
  const say = useSay();
  const { demo } = start.workspace;
  const admin = start.person.role !== 'member';
  const saved = useGet<ConnectionInfo[]>(admin ? '/connections' : null, ['people']).data ?? [];
  const [open, setOpen] = useState<App | null>(null);
  const [made, setMade] = useState<Connected | null>(null);
  const has = (a: App) => demo || start.connected.includes(a.kind) || saved.some((c) => c.kind === a.kind);
  const on = demo ? SAMPLE : REAL.filter(has);
  const off = demo ? MORE : [...REAL.filter((a) => !has(a)), ...MORE];
  const press = (a: App) => () => {
    if (demo) return say('This is a sample company. Create your own to connect real apps.');
    if (!a.kind) return say(`${a.name} is not ready yet. Its branch on GitHub is a good place to start.`);
    if (!admin && a.kind !== 'gmail') return say('Only owners and admins can connect this. Gmail is your own, so you can.');
    setOpen(a);
  };
  return (
    <>
      <Head title="Connected apps" lead="Teamspace starts with read access only. You choose what it may change." />
      <div className="stack">
        {on.length > 0 && <Panel title="Connected" note={`${on.length} ${plural(on.length, 'app')}`}>{on.map((a, n) => <Row key={a.id} icon={<Tile name={a.icon} />} title={a.name} about={a.about} last={n === on.length - 1}><button type="button" className="quiet" onClick={press(a)}>Manage</button></Row>)}</Panel>}
        <Panel title={on.length ? 'Add another' : 'Connect your first app'}>{off.map((a, n) => <Row key={a.id} icon={<Tile name={a.icon} />} title={a.name} about={a.about} last={n === off.length - 1}><button type="button" className="quiet" onClick={press(a)}>Connect</button></Row>)}</Panel>
      </div>
      {open && <ConnectDialog app={open} has={has(open)} settings={saved.find((c) => c.kind === open.kind)?.settings} close={() => setOpen(null)} onMade={(m) => { setOpen(null); if (m.hook_url) setMade(m); else say('Connected'); }} />}
      {made && (
        <Dialog title="One last step" width={560} close={() => setMade(null)}>
          <p style={{ marginTop: 0 }}>Add a webhook with these two values, so news reaches Teamspace. The secret is shown only now.</p>
          <div className="stack"><Field label="Address" readOnly value={made.hook_url ?? ''} onFocus={(e) => e.target.select()} />{made.hook_secret && <Field label="Secret" readOnly value={made.hook_secret} onFocus={(e) => e.target.select()} />}</div>
          <p className="sm">On GitHub: Settings, Webhooks, Add webhook. Choose JSON, then “Issues” and “Pull requests”. On GitLab: Settings, Webhooks, then “Issues events” and “Merge request events”.</p>
          <button type="button" className="main tall" onClick={() => setMade(null)}>Done</button>
        </Dialog>
      )}
    </>
  );
}

const text = (v: unknown) => (typeof v === 'string' || typeof v === 'number' ? String(v) : '');
function ConnectDialog({ app, has, settings, close, onMade }: { app: App; has: boolean; settings: Record<string, unknown> | undefined; close: () => void; onMade: (m: Connected) => void }) {
  const say = useSay();
  const [f, setF] = useState({ key: '', base: text(settings?.['base']), host: text(settings?.['host']), port: text(settings?.['port']) || '587', user: text(settings?.['user']), from: text(settings?.['from']) });
  const { busy, error, work } = useWork();
  const set = (k: keyof typeof f) => (v: string) => setF({ ...f, [k]: v });
  const save = () => work(async () => {
    if (app.kind === 'gmail') {
      await api('PUT', '/mailbox', { address: f.user, password: f.key });
      return onMade({ hook_url: null, hook_secret: null });
    }
    const made = await api<Connected>('PUT', `/connections/${app.kind}`, {
      key: f.key, base: f.base || null, host: f.host || null, port: f.port ? Number(f.port) : null, user: f.user || null, from: f.from || null, model: null, price: null,
    });
    onMade(made);
  });
  return (
    <Dialog title={app.name} width={480} close={close}>
      <form className="stack" onSubmit={(e) => { e.preventDefault(); void save(); }}>
        {app.kind === 'gmail' && (
          <>
            <p style={{ margin: 0 }}>Gmail needs an app password. Turn on 2-Step Verification for your Google account, then make one at <a href="https://myaccount.google.com/apppasswords" target="_blank" rel="noopener noreferrer">myaccount.google.com/apppasswords</a>.</p>
            <Field label="Your Gmail address" type="email" value={f.user} autoComplete="off" onText={set('user')} />
            <Field label="App password" type="password" value={f.key} autoComplete="off" onText={set('key')} hint="16 letters. It is not your Google password, and you can end it at any time." />
          </>
        )}
        {app.kind === 'email' && (
          <>
            <div className="two"><Field label="Mail server" value={f.host} placeholder="smtp.example.com" onText={set('host')} /><Field label="Port" type="number" value={f.port} onText={set('port')} /></div>
            <div className="two"><Field label="User name" value={f.user} autoComplete="off" onText={set('user')} /><Field label="Password" type="password" value={f.key} autoComplete="off" onText={set('key')} /></div>
            <Field label="Send from" type="email" value={f.from} placeholder="you@company.com" onText={set('from')} />
          </>
        )}
        {(app.kind === 'github' || app.kind === 'gitlab') && (
          <>
            <Field label="Access token" type="password" value={f.key} autoComplete="off" onText={set('key')} hint={app.kind === 'github' ? 'A fine-grained token with read and write access to Issues, for the repositories you choose.' : 'A project access token with the “api” scope.'} />
            <Field label={<>Address <span className="mut" style={{ fontWeight: 400 }}>Only for your own server</span></>} value={f.base} placeholder={app.kind === 'github' ? 'https://api.github.com' : 'https://gitlab.com'} onText={set('base')} />
          </>
        )}
        <Wrong>{error}</Wrong>
        <div className="dialogend" style={{ marginTop: 0 }}>
          <button type="submit" className="main tall" disabled={busy}>{has ? 'Save' : 'Connect'}</button>
          {has && <button type="button" className="quiet tall" disabled={busy} onClick={() => void api('DELETE', app.kind === 'gmail' ? '/mailbox' : `/connections/${app.kind}`).then(() => { close(); say('Disconnected'); }, (e: unknown) => say(messageOf(e)))}>Disconnect</button>}
        </div>
      </form>
    </Dialog>
  );
}
