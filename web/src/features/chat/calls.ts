/** Who a message can call with @, and which name is being typed. */
import type { Person } from '../../api/Person';
import type { Room } from '../../api/Room';
import type { Start } from '../../api/Start';
import { firstName } from '../../lib/words';

export interface Call { key: string; word: string; label: string; face: number; agent: string | null; person: string | null }

/** Agents that can answer in this room: the room lets them, and they are connected. */
export function agentsIn(room: Room, start: Start): string[] {
  if (room.kind === 'direct') return [];
  if (start.workspace.demo) return room.kind === 'ask' ? [] : room.agents;
  return room.kind === 'ask' ? start.agents : start.agents.filter((a) => room.agents.includes(a));
}

/** Everyone who can be called. Two people with one first name show in full. */
export function callable(people: readonly Person[], agents: readonly string[], everyone: boolean): Call[] {
  const names = people.map((p) => firstName(p.name).toLowerCase());
  return [
    ...people.map((p) => {
      const word = firstName(p.name);
      const shared = names.filter((n) => n === word.toLowerCase()).length > 1;
      return { key: p.id, word, label: shared ? p.name : word, face: p.face, agent: null, person: p.id };
    }),
    ...agents.map((a) => ({ key: a, word: a, label: a, face: 0, agent: a, person: null })),
    ...(everyone ? [{ key: 'everyone', word: 'everyone', label: 'everyone', face: 0, agent: 'teamspace', person: null }] : []),
  ];
}

/** The name being typed right before the cursor, such as "ma" in "ask @ma". */
export function typing(text: string, cursor: number): { from: number; name: string } | null {
  const found = /(?:^|[\s(])@([\p{L}]*)$/u.exec(text.slice(0, cursor));
  const name = found?.[1];
  return name === undefined ? null : { from: cursor - name.length - 1, name: name.toLowerCase() };
}
