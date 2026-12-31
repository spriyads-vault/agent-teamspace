/** What the search window finds in the sample company, where email and call
 *  notes are part of the story and not in the database. */
import type { Desk, ViewName } from '../shell/desk';

export interface Found { key: string; kind: string; title: string; sub: string; open: () => void }
export interface Answer {
  steps: readonly string[];
  /** A sentence, and the number of its source. */
  says: readonly (readonly [string, number])[];
  sources: readonly (readonly [string, string, string, ViewName])[];
}

/** Kind, title, detail, where it opens, and words people may search for. */
const THINGS: readonly (readonly [string, string, string, ViewName, string])[] = [
  ['Emails', 'NDA before Friday’s call', 'Elena Costa, yesterday', 'emails', 'halden nda elena legal'],
  ['Emails', 'December numbers', 'Jonas Weber, today', 'emails', 'jonas fieldstone numbers'],
  ['Emails', 'Still cannot log in', 'Amira Khan, Monday', 'emails', 'login leith amira'],
  ['Documents', 'Halden Tools NDA', 'Three notes from Maya', 'agreements', 'halden nda agreement two years term'],
  ['Documents', 'Halden call notes', '18 December, 32 minutes', 'decisions', 'halden call two years term elena why'],
  ['Documents', 'Pricing research', 'ChatGPT, 8 December', 'decisions', 'price pricing cafe person charge'],
  ['Decisions', 'NDAs last two years', 'You and Maya, 18 December', 'decisions', 'halden nda two years term why'],
  ['Decisions', 'Charge by café, not by person', 'You and Tom, 9 December', 'decisions', 'price pricing charge cafe person why'],
  ['Code', 'Fix login for café accounts', 'Tom, merged last night', 'code', 'login fix amira'],
  ['Code', 'Reminder emails', 'Claude, waiting for review', 'review', 'reminder email booking'],
  ['Chat', 'We agreed two years, not five', 'Maya in Partnerships, today', 'agreements', 'halden nda two years term'],
  ['Chat', 'Login is fixed', 'Tom, this morning', 'code', 'login fix'],
];

const ANSWERS: readonly (readonly [RegExp, string, Answer])[] = [
  [/halden|nda|year|term/, 'why did we choose two years for the Halden NDA?', {
    steps: ['Searched email, documents, chat, code and decisions', 'Read the Halden call notes', 'Checked it against the NDA itself'],
    says: [
      ['You chose two years on the call with Elena on 18 December, because her legal team refuses five.', 1],
      ['You and Maya then saved it as a rule for every NDA.', 2],
      ['The draft still said five until Maya caught it this morning.', 3],
    ],
    sources: [
      ['Halden call notes', 'Documents, 18 December', '“Legal will not sign five. Two is fine for a pilot.”', 'decisions'],
      ['NDAs last two years', 'Decision, you and Maya', 'Covers the pilot and one renewal.', 'decisions'],
      ['We agreed two years, not five', 'Maya in Partnerships, today', 'Note three on the Halden NDA.', 'agreements'],
    ],
  }],
  [/log ?in|amira|leith/, 'what happened with the login problem?', {
    steps: ['Searched email, chat and code', 'Followed the change that fixed it', 'Checked who still needs a reply'],
    says: [
      ['Some cafés could not log in from Monday morning.', 1],
      ['Tom fixed it, and the change went live last night.', 2],
      ['Amira has not been told yet. A reply is ready.', 1],
    ],
    sources: [
      ['Still cannot log in', 'Amira Khan, Monday', '“None of our volunteers can get in.”', 'emails'],
      ['Fix login for café accounts', 'Tom, merged last night', '2 files changed, tests passed.', 'code'],
    ],
  }],
  [/pric|charge|cost/, 'how do we charge, and why?', {
    steps: ['Searched documents, chat and decisions', 'Read the pricing research', 'Looked for work that disagrees'],
    says: [
      ['You charge by café, not by person, so volunteers are free to join.', 1],
      ['The research found that most cafés have more than ten volunteers.', 2],
      ['ChatGPT’s new pricing page goes against this, and it is on hold.', 1],
    ],
    sources: [
      ['Charge by café, not by person', 'Decision, you and Tom, 9 December', 'Volunteers should never cost a café money.', 'decisions'],
      ['Pricing research', 'Documents, 8 December', '9 of 12 cafés have more than ten volunteers.', 'decisions'],
    ],
  }],
];
export const SAMPLE_QUESTIONS = ANSWERS.map(([, q]) => q);
export const sampleAnswer = (q: string) => ANSWERS.find(([words]) => words.test(q.toLowerCase()))?.[2] ?? null;

const SMALL = /^(why|did|the|for|what|how|and|with|our|choose|happened|problem)$/;
const split = (t: string) => t.toLowerCase().split(/[^a-zé]+/);

export function sampleHits(q: string, d: Desk): Found[] {
  const words = split(q).filter((w) => w.length > 2 && !SMALL.test(w));
  return THINGS.filter(([, title, sub, , more]) => {
    const text = split(`${title} ${sub} ${more}`);
    return words.some((w) => text.some((t) => t.startsWith(w)));
  }).map(([kind, title, sub, view]) => ({ key: kind + title, kind, title, sub, open: () => d.open(view) }));
}
