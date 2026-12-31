/** Everyone has a robot instead of a photo. A person picks its shape, expression and colour. */

const SHAPES = [
  'M16 1C27.500 1 31 4.500 31 16S27.500 31 16 31 1 27.500 1 16 4.500 1 16 1z',
  'M16 1C25 1 31 7 31 16v9a6 6 0 01-6 6H7a6 6 0 01-6-6v-9C1 7 7 1 16 1z',
  'M16 1a15 15 0 010 30 15 15 0 010-30z',
  'M10.500 1h11a4 4 0 012.800 1.200l5.500 5.500A4 4 0 0131 10.500v11a4 4 0 01-1.200 2.800l-5.500 5.500A4 4 0 0121.500 31h-11a4 4 0 01-2.800-1.200l-5.500-5.500A4 4 0 011 21.500v-11a4 4 0 011.200-2.800l5.500-5.500A4 4 0 0110.500 1z',
  'M13 1h14a4 4 0 014 4v14a12 12 0 01-12 12H5a4 4 0 01-4-4V13A12 12 0 0113 1z',
  'M7 1h18a6 6 0 016 6v9c0 9-6 15-15 15S1 25 1 16V7a6 6 0 016-6z',
];
const EXPRESSIONS: [string, number][] = [
  ['M13.500 13v5M20.500 13v5', 3],
  ['M12 16h.01M20 16h.01', 4.6],
  ['M9.500 16.500h4M18.500 16.500h4', 3],
  ['M12.500 13v5M18.500 16h4', 3],
  ['M11.500 13l1.500 4.500M20.500 13l1.500 4.500', 3],
  ['M10.500 15.500h11', 4.4],
];
export const COLOURS = ['#257de1', '#2a5690', '#5c6f88', '#6f9fd8', '#8494a7', '#3e5c85'];
const COUNT = 6;

/** The three choices, saved as one number: shape + 6 × expression + 36 × colour. */
export interface Look { shape: number; expression: number; colour: number }
export const lookOf = (face: number): Look => ({
  shape: face % COUNT, expression: Math.floor(face / COUNT) % COUNT, colour: Math.floor(face / 36) % COUNT,
});
export const faceOf = (l: Look) => l.shape + COUNT * l.expression + 36 * l.colour;
export const anyFace = () => Math.floor(Math.random() * 216);

const AGENTS: Record<string, [number, number]> = { claude: [0, 4], chatgpt: [1, 2], grok: [3, 5], local: [2, 0] };
const NAMES: Record<string, string> = {
  teamspace: 'Teamspace', claude: 'Claude', chatgpt: 'ChatGPT', grok: 'Grok', local: 'Your own model',
};
export const agentName = (a: string) => NAMES[a] ?? a;

/** A person's robot. Pass `agent` instead to draw an AI agent. */
export function Robot({ face = 0, agent, size = 24 }: { face?: number | undefined; agent?: string | null | undefined; size?: number }) {
  if (agent === 'teamspace') return <Logo size={size} />;
  const l = lookOf(face);
  const [shape, expression] = agent ? (AGENTS[agent] ?? [0, 0]) : [l.shape, l.expression];
  const [eyes, width] = EXPRESSIONS[expression] ?? ['', 0];
  return (
    <svg className={agent ? 'robot agent' : 'robot'} aria-hidden="true" width={size} height={size} viewBox="0 0 32 32">
      <path d={SHAPES[shape]} fill={agent ? undefined : COLOURS[l.colour]} />
      <path d={eyes} strokeWidth={width} />
    </svg>
  );
}

export const Logo = ({ size = 24 }: { size?: number }) => {
  const inside = Math.round(size * 0.56);
  return (
    <span className="logo" aria-hidden="true" style={{ width: size, height: size, borderRadius: Math.floor(size / 3) }}>
      <svg width={inside} height={inside} viewBox="0 0 16 16">
        <rect x="1" y="2" width="14" height="4" rx="1.5" />
        <path d="M4 8.5v5M12 8.5v5" />
      </svg>
    </span>
  );
};
