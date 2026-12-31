/** Adds something by hand. People open it with the plus button in the chat. */
import { useState } from 'react';
import type { Doc } from '../../api/Doc';
import type { Work } from '../../api/Work';
import { api } from '../../lib/client';
import { today } from '../../lib/words';
import { Area, Field, Wrong, useWork } from '../../ui/controls';
import { Dialog } from '../../ui/dialog';
import { addWork, useDesk, type AddKind } from './desk';

type Values = Record<string, string>;
interface Form { title: string; fields: readonly (readonly [string, string, string?])[]; button: string }

const FORMS: Record<AddKind, Form> = {
  agreement: { title: 'Add an agreement', fields: [['company', 'Company'], ['covers', 'What it covers'], ['due', 'When it is needed', 'Before Friday']], button: 'Write it' },
  contact: { title: 'Add a contact', fields: [['name', 'Name'], ['org', 'Organisation'], ['group', 'Group', 'Café leads'], ['on', 'Day', 'date']], button: 'Add' },
  goal: { title: 'Your goal', fields: [['goal', 'The goal in one line', '40 active cafés by 31 January'], ['unit', 'What you count', 'cafés'], ['done', 'Where you are now', 'number'], ['target', 'Where you want to be', 'number'], ['by', 'By which day', 'date']], button: 'Save' },
  blocker: { title: 'What holds you back', fields: [['title', 'In one line'], ['detail', 'A little more']], button: 'Add' },
  move: { title: 'Add a move', fields: [['title', 'What to do'], ['why', 'Why it helps']], button: 'Add' },
  parked: { title: 'Park an idea', fields: [['title', 'The idea']], button: 'Park it' },
  decision: { title: 'Save a decision', fields: [['body', 'What you decided'], ['why', 'Why']], button: 'Save' },
  page: { title: 'New page', fields: [['title', 'Title']], button: 'Create' },
  draft: { title: 'Write an email', fields: [['to', 'To'], ['subject', 'Subject'], ['text', 'Message', 'long']], button: 'Save as a draft' },
};

export function AddDialog({ what, close }: { what: AddKind; close: () => void }) {
  const d = useDesk();
  const w = d.start.workspace;
  const [v, setV] = useState<Values>(what === 'goal'
    ? { goal: w.goal, unit: w.goal_unit, done: String(w.goal_done), target: String(w.goal_target || ''), by: w.goal_by ?? '' }
    : { on: today() });
  const { busy, error, setError, work } = useWork();
  const form = FORMS[what];
  const at = (k: string) => (v[k] ?? '').trim();
  const put = async (record: Work, then: () => void) => { await addWork(record); then(); };
  const newPage = (agreement: boolean, title: string) => api<Doc>('POST', '/docs', { title, agreement });

  const save = async () => {
    switch (what) {
      case 'agreement': {
        const doc = await newPage(true, `${at('company')} NDA`);
        return put({ kind: 'agreement', company: at('company'), covers: at('covers'), stage: 'draft', news: 'Version 1, not sent yet', detail: '', due: at('due'), signed_on: null, doc: doc.id, checker: null, notes: [], changes: '' }, () => d.open('page', doc.id));
      }
      case 'contact':
        return put({ kind: 'contact', name: at('name'), org: at('org'), group: at('group') || 'Everyone', stage: 'planned', on: at('on'), accepted_on: null, note_ready: false }, () => d.open('outreach'));
      case 'goal': {
        await api('PUT', '/workspace', { ...w, goal: at('goal'), goal_unit: at('unit'), goal_done: Number(at('done') || 0), goal_target: Number(at('target') || 0), goal_by: at('by') || null });
        return put({ kind: 'point', on: today(), value: Number(at('done') || 0) }, () => d.open('goal'));
      }
      case 'blocker': return put({ kind: 'blocker', title: at('title'), detail: at('detail') }, () => d.open('goal'));
      case 'move': return put({ kind: 'move', title: at('title'), why: at('why'), agent: 'teamspace', approved: false, news: 'Approved' }, () => d.open('goal'));
      case 'parked': return put({ kind: 'parked', title: at('title') }, () => d.open('goal'));
      case 'decision': await api('POST', '/decisions', { body: at('body'), why: at('why') }); return d.open('decisions');
      case 'page': return d.open('page', (await newPage(false, at('title'))).id);
      case 'draft': await api('POST', '/actions', { kind: 'email', text: { target: at('to'), subject: at('subject'), body: at('text') } }); return d.open('emails');
    }
  };
  const first = form.fields[0]?.[0] ?? '';
  return (
    <Dialog title={form.title} width={520} close={close}>
      <form
        className="stack"
        onSubmit={(e) => {
          e.preventDefault();
          if (!at(first)) return setError('Please fill in the first line.');
          void work(save).then((ok) => { if (ok) close(); });
        }}
      >
        {form.fields.map(([key, label, kind]) => {
          const type = kind === 'date' || kind === 'number' ? kind : 'text';
          if (kind === 'long') return <Area key={key} label={label} rows={7} value={v[key] ?? ''} onText={(t) => setV({ ...v, [key]: t })} />;
          return <Field key={key} label={label} type={type} value={v[key] ?? ''} placeholder={type === 'text' ? kind : undefined} autoComplete="off" onText={(t) => setV({ ...v, [key]: t })} />;
        })}
        <Wrong>{error}</Wrong>
        <div className="dialogend" style={{ marginTop: 2 }}>
          <button type="submit" className="main tall" disabled={busy}>{form.button}</button>
          <button type="button" className="quiet tall" onClick={close}>Cancel</button>
        </div>
      </form>
    </Dialog>
  );
}
