/** What every screen shares: the company's data, and ways to move around. */
import { createContext, useContext } from 'react';
import type { Action } from '../../api/Action';
import type { Decision } from '../../api/Decision';
import type { Doc } from '../../api/Doc';
import type { Item } from '../../api/Item';
import type { Notice } from '../../api/Notice';
import type { Person } from '../../api/Person';
import type { Record as WorkRecord } from '../../api/Record';
import type { Room } from '../../api/Room';
import type { Run } from '../../api/Run';
import type { Start } from '../../api/Start';
import type { Work } from '../../api/Work';
import { api } from '../../lib/client';
import { dueWord } from '../../lib/words';

export type ViewName =
  | 'today' | 'rooms' | 'goal' | 'review' | 'decisions' | 'emails' | 'agreements' | 'page' | 'code' | 'outreach' | 'agents';
export type DialogName =
  | { is: 'search'; words?: string } | { is: 'room'; room?: Room } | { is: 'profile' } | { is: 'notices' } | { is: 'add'; what: AddKind };
export type AddKind = 'agreement' | 'contact' | 'goal' | 'blocker' | 'move' | 'parked' | 'decision' | 'page' | 'draft';

export interface Desk {
  start: Start;
  people: Person[];
  rooms: Room[];
  work: WorkRecord[];
  items: Item[];
  docs: Doc[];
  decisions: Decision[];
  runs: Run[];
  drafts: Action[];
  /** What is meant for this person and not read yet. */
  notices: readonly Notice[];
  room: Room;
  open: (view: ViewName, id?: string) => void;
  /** Opens a room, and a thread in it. */
  openRoom: (id: string, thread?: string) => void;
  openPerson: (id: string) => Promise<void>;
  /** Asks Teamspace. Without a room, in the person's own private one. */
  ask: (text: string, room?: string) => Promise<void>;
  /** Shows a short message in the corner. */
  say: (text: string) => void;
  show: (d: DialogName | null) => void;
}

export const DeskContext = createContext<Desk | null>(null);

export function useDesk(): Desk {
  const d = useContext(DeskContext);
  if (!d) throw new Error('This part of the page needs the desk around it.');
  return d;
}

export type Kind = Work['kind'];
export type Of<K extends Kind> = Extract<Work, { kind: K }>;
/** The records of one kind, with their ids. */
export const ofKind = <K extends Kind>(all: readonly WorkRecord[], kind: K) =>
  all.filter((r): r is WorkRecord & { work: Of<K> } => r.work.kind === kind);

/** Saves a changed copy of a record. If someone else changed it since, the
 *  server says so instead of undoing their work. */
export const saveWork = (r: WorkRecord, work: Work) => api<WorkRecord>('PUT', `/work/${r.id}?seen=${encodeURIComponent(r.updated_at)}`, work);
export const addWork = (work: Work) => api<WorkRecord>('POST', '/work', work);

/** When an email is due, in words. */
export const dueOf = (w: Of<'mail'>) => (w.due_on ? dueWord(w.due_on) : w.due);

/** A draft that still needs its owner. */
export const isWaiting = (a: Action) => ['waiting', 'failed', 'unsure'].includes(a.status);
/** Somebody else's draft, which asks you for the second yes. */
export const asksMe = (d: Desk, a: Action) => a.status === 'asked' && a.owner_id !== d.start.person.id;
