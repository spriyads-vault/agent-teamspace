/** A quick way to change your robot. Settings has the rest. */
import { useState } from 'react';
import { api } from '../../lib/client';
import { Field, RobotPicker, Wrong, surprise, useWork } from '../../ui/controls';
import { Dialog } from '../../ui/dialog';
import { Robot } from '../../ui/robot';
import { useDesk } from '../shell/desk';

export function ProfileDialog({ close }: { close: () => void }) {
  const d = useDesk();
  const { person, mine } = d.start;
  const [name, setName] = useState(person.name);
  const [face, setFace] = useState(person.face);
  const { busy, error, work } = useWork();
  const save = async () => {
    if (name === person.name && face === person.face) return close();
    if (await work(() => api('PUT', '/me', { name, face, title: person.title, writing: mine.writing }))) close();
  };
  return (
    <Dialog title="Your profile" width={520} close={close}>
      <div className="inline" style={{ gap: 20 }}>
        <Robot face={face} size={104} />
        <div style={{ flex: '1 1 200px' }}>
          <Field label="Name" value={name} maxLength={80} onText={setName} style={{ height: 40 }} />
          <div className="inline" style={{ gap: 8, marginTop: 10 }}>
            <button type="button" className="quiet" onClick={surprise(setFace)}>Surprise me</button>
            <button type="button" className="quiet" onClick={() => d.say('Photos are not ready yet. Your robot is.')}>Use a photo</button>
          </div>
        </div>
      </div>
      <RobotPicker face={face} onPick={setFace} size={42} titles="heading" />
      <Wrong>{error}</Wrong>
      <button type="button" className="main tall" style={{ marginTop: 22 }} disabled={busy} onClick={() => void save()}>Done</button>
    </Dialog>
  );
}
