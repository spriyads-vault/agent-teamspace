/** Taking your data with you, and what agents may see. */
import { useState } from 'react';
import { api, messageOf } from '../../lib/client';
import { Field, Segments, Switch } from '../../ui/controls';
import { Dialog } from '../../ui/dialog';
import { Head, Panel } from '../../ui/panel';
import { useDesk } from '../shell/desk';
import { useSay } from './say';

export function DataPrivacy() {
  const d = useDesk();
  const { name } = d.start.workspace;
  const say = useSay();
  const [open, setOpen] = useState(false);
  const [typed, setTyped] = useState('');
  const save = async () => {
    say('Collecting everything. This can take a minute.');
    try {
      const all = await api('GET', '/export');
      const link = document.createElement('a');
      link.href = URL.createObjectURL(new Blob([JSON.stringify(all, null, 2)], { type: 'application/json' }));
      link.download = `${name.toLowerCase().replace(/[^a-z0-9]+/g, '-')}.json`;
      link.click();
      URL.revokeObjectURL(link.href);
      say('Your export is saved.');
    } catch (e) {
      say(messageOf(e));
    }
  };
  return (
    <>
      <Head title="Data and privacy" lead="It is your data. Take it with you or delete it at any time." />
      <div className="stack">
        <Panel title="How long we keep messages" note="Decisions and documents always stay">
          <Segments label="Keep messages" className="fit" value="forever" onPick={(v) => { if (v !== 'forever') say('Deleting old messages by itself is not ready yet, so Teamspace keeps everything.'); }} options={[['forever', 'Forever'], ['year', '1 year'], ['quarter', '90 days']]} />
        </Panel>
        <Panel title="Take everything with you">
          <div className="inline"><p style={{ flex: '1 1 280px' }}>Rooms, documents with every version, decisions and files, in open formats.{d.start.workspace.demo && ' You can load it into your own Teamspace server.'}</p><button type="button" className="quiet" onClick={() => void save()}>Export everything</button></div>
        </Panel>
        <Panel title="What agents may see">
          <Switch label="Keep email private to each person" hint="Admins cannot read or search anyone else’s inbox" on onChange={() => say('Email is always private in Teamspace. That cannot be turned off.')} />
          <Switch label="Ask before an agent opens a private room" hint={d.start.workspace.demo ? 'Someone in that room says yes or no' : 'It opens only for someone who is in that room and asks'} on onChange={() => say('An agent only ever reads what the person who asks can read. That cannot be turned off.')} />
        </Panel>
        <section className="danger"><div><h2>Delete {name}</h2><p className="sm">{d.start.workspace.demo ? 'Removes everything for everyone after 14 days. Only an owner can do this.' : 'Removes everything for everyone. Only whoever runs this server can do this.'}</p></div><button type="button" className="quiet" onClick={() => setOpen(true)}>Delete company</button></section>
      </div>
      {open && (
        <Dialog title={`Delete ${name}?`} width={460} close={() => setOpen(false)}>
          <p style={{ margin: '0 0 14px', fontSize: 15 }}>Every room, document, decision and file goes, for all {d.people.filter((p) => !p.removed).length} people.{d.start.workspace.demo && ' You have 14 days to change your mind.'}</p>
          <Field label={`Type ${name} to confirm`} autoComplete="off" value={typed} onText={setTyped} />
          <div className="dialogend" style={{ gap: 8 }}>
            <button type="button" className="main tall delete" disabled={typed !== name} onClick={() => { setOpen(false); say('Whoever runs this server can delete the company. It is one command: teamspace delete-company.'); }}>Delete {name}</button>
            <button type="button" className="quiet tall" onClick={() => setOpen(false)}>Keep it</button>
          </div>
        </Dialog>
      )}
    </>
  );
}
