/** Finds what waits for this person, most urgent first. */
import { capital, firstName } from '../../lib/words';
import type { Record as WorkRecord } from '../../api/Record';
import type { IconName } from '../../ui/icon';
import { agreements, code } from '../shell/numbers';
import { asksMe, dueOf, isWaiting, ofKind, type Desk, type Of } from '../shell/desk';

export interface Need { key: string; icon: IconName; title: string; why: string; due: string; button: string; open: () => void; mail?: WorkRecord & { work: Of<'mail'> } }

export function needs(d: Desk): Need[] {
  const mails: Need[] = ofKind(d.work, 'mail').filter((r) => !r.work.sent && /^(Due|Overdue)/.test(dueOf(r.work))).map((r) => ({
    key: r.id, icon: 'mail', title: r.work.task || `Answer ${firstName(r.work.name)}`, why: r.work.reply ? 'A reply is ready to read' : r.work.why,
    due: capital(dueOf(r.work).replace(/^Due /, '')), button: r.work.reply ? 'Read reply' : 'Open', open: () => d.open('emails', r.id), mail: r,
  }));
  const drafts: Need[] = d.drafts.filter(isWaiting).map((a) => ({
    key: a.id, icon: a.kind === 'email' ? 'mail' : 'change', title: a.subject || `Send to ${a.target}`,
    why: a.status === 'waiting' ? 'It waits for your yes before it leaves' : a.result || 'It did not go out', due: a.status === 'waiting' ? '' : 'Failed', button: 'Read it', open: () => d.open('emails', a.id),
  }));
  const asked: Need[] = d.drafts.filter((a) => asksMe(d, a)).map((a) => ({
    key: a.id, icon: a.kind === 'email' ? 'mail' : 'change', title: a.subject || `Send to ${a.target}`,
    why: `${firstName(d.people.find((p) => p.id === a.owner_id)?.name ?? 'A colleague')} needs your yes before it leaves`, due: '', button: 'Read it', open: () => d.open('emails', a.id),
  }));
  const ndas: Need[] = agreements(d.work).ours.map((r) => ({
    key: r.id, icon: 'page', title: `Finish the ${firstName(r.work.company)} NDA`, why: r.work.news, due: r.work.due || 'No date', button: 'Open NDA',
    open: () => (r.work.doc ? d.open('page', r.work.doc) : d.open('agreements')),
  }));
  const tips = ofKind(d.work, 'tip').filter((r) => !r.work.done);
  const changes: Need[] = tips.length > 0
    ? tips.map((r) => ({ key: r.id, icon: 'change', title: r.work.task, why: r.work.why, due: 'No date', button: 'See change', open: () => d.open('code') }))
    : code(d.items).needReviewer.slice(0, 1).map((i) => ({ key: i.title, icon: 'change', title: `Pick a reviewer for “${i.title}”`, why: `${i.author} opened it`, due: 'No date', button: 'See change', open: () => d.open('code') }));
  return [...mails, ...asked, ...drafts, ...ndas, ...changes];
}
