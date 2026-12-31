/** The company's name, who can join, and how new rooms start. */
import { useState } from 'react';
import { api } from '../../lib/client';
import { Field, Switch, Wrong, useWork } from '../../ui/controls';
import { Head, Panel } from '../../ui/panel';
import { useDesk } from '../shell/desk';
import { usePrefs, useSay } from './say';

export function Company() {
  const { workspace, person } = useDesk().start;
  const say = useSay();
  const [name, setName] = useState(workspace.name);
  const { prefs, put } = usePrefs('company');
  const { busy, error, work } = useWork();
  const domain = person.email.split('@')[1] ?? '';
  const address = workspace.demo ? 'mendwell.teamspace.example' : location.host;
  const join = prefs['join'] ?? 'ask';
  return (
    <>
      <Head title="Company" lead={`For everyone in ${workspace.name}. Only owners and admins can change this.`} />
      <div className="stack">
        <Panel title="Details">
          <form className="stack" onSubmit={(e) => { e.preventDefault(); void work(() => api('PUT', '/workspace', { ...workspace, name })).then((ok) => { if (ok) say('Saved'); }); }}>
            <div className="two"><Field label="Name" value={name} maxLength={80} onText={setName} /><Field label="Web address" value={address} readOnly hint={workspace.demo ? 'Old links keep working for 90 days' : 'Set by whoever runs this server'} /></div>
            <Wrong>{error}</Wrong><div><button type="submit" className="main" disabled={busy}>Save changes</button></div>
          </form>
        </Panel>
        <Panel title="Who can join">
          <div style={{ display: 'grid', gap: 4 }}>
            {([['invite', 'Only people we invite'], ['domain', `Anyone with a @${domain} email`], ['ask', 'Anyone can ask, and an admin decides']] as const).map(([id, text]) => (
              <label key={id} htmlFor={`join-${id}`} className="radio">
                <input id={`join-${id}`} type="radio" name="join" checked={join === id} onChange={() => (id === 'domain' ? say('Joining by email address is not ready yet.') : put({ join: id }))} />{text}
              </label>
            ))}
          </div>
        </Panel>
        <Panel title="Rooms"><Switch label="New rooms start private" hint="The person who makes a room can still choose Everyone at that moment" on={prefs['private_rooms'] === true} onChange={(on) => put({ private_rooms: on })} /></Panel>
      </div>
    </>
  );
}
