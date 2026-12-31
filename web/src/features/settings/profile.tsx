/** Your name, your robot and how agents should write for you. */
import { useState } from 'react';
import { api } from '../../lib/client';
import { Area, Field, RobotPicker, Wrong, surprise, useWork } from '../../ui/controls';
import { Head, Panel } from '../../ui/panel';
import { Robot } from '../../ui/robot';
import { useDesk } from '../shell/desk';
import { useSay } from './say';

export function Profile() {
  const d = useDesk();
  const { person, mine, workspace } = d.start;
  const say = useSay();
  const [f, setF] = useState({ name: person.name, title: person.title, writing: mine.writing });
  const [face, setFace] = useState(person.face);
  const { busy, error, work } = useWork();
  const save = (n: number, text = f) => work(() => api('PUT', '/me', { ...text, face: n })).then((ok) => { if (ok) say('Saved'); });
  const pick = (n: number) => { setFace(n); void save(n, { name: person.name, title: person.title, writing: mine.writing }); };
  const owners = d.people.filter((p) => p.role === 'owner' && !p.removed).length;
  const only = person.role === 'owner' && owners === 1;
  const zone = Intl.DateTimeFormat().resolvedOptions().timeZone.split('/').pop()?.replaceAll('_', ' ') ?? '';
  return (
    <>
      <Head title="Your profile" lead="This is what your team sees." />
      <div className="stack">
        <Panel title="Your avatar">
          <div className="robotrow">
            <Robot face={face} size={128} />
            <div>
              <RobotPicker face={face} onPick={pick} size={40} />
              <div style={{ display: 'flex', gap: 8 }}><button type="button" className="quiet" onClick={surprise(pick)}>Surprise me</button><button type="button" className="quiet" onClick={() => say('Photos are not ready yet. Your robot is.')}>Use a photo</button></div>
            </div>
          </div>
        </Panel>
        <Panel title="About you">
          <form className="stack" onSubmit={(e) => { e.preventDefault(); void save(face); }}>
            <div className="two"><Field label="Name" value={f.name} maxLength={80} onText={(name) => setF({ ...f, name })} /><Field label="What you do" value={f.title} maxLength={80} onText={(title) => setF({ ...f, title })} /></div>
            <div className="two"><Field label="Email" type="email" value={person.email} readOnly hint="To change it, ask an admin to invite the new address" /><Field label="Time zone" value={zone} readOnly hint="Follows your computer" /></div>
            <Area label="How agents should write for you" rows={3} maxLength={1000} value={f.writing} onText={(writing) => setF({ ...f, writing })} hint="Used when an agent drafts an email or a document as you." />
            <Wrong>{error}</Wrong>
            <div><button type="submit" className="main" disabled={busy}>Save changes</button></div>
          </form>
        </Panel>
        <Panel title={`Leave ${workspace.name}`}>
          <div className="inline">
            <p className="mut">{only ? 'You are the only owner. Make someone else an owner before you leave.' : 'Ask an owner or admin to remove you. Your messages stay with the company.'}</p>
            {only && <a href="#/settings/people" className="quiet link">Choose an owner</a>}
          </div>
        </Panel>
      </div>
    </>
  );
}
