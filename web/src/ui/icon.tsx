/** Every icon in the app, drawn on a 20 by 20 grid. */

const PATHS = {
  agent: 'M4 7.500h12v8.500H4zM10 7.500v-3M7.500 11v1M12.500 11v1',
  back: 'M12 4.500L6.500 10l5.500 5.500',
  bell: 'M5.500 14V9a4.500 4.500 0 019 0v5M4 14h12M8.500 16.500h3',
  calendar: 'M4 5h12v11H4zM4 8.500h12M7.500 3.500V6M12.500 3.500V6',
  card: 'M3 5.500h14v9.500H3zM3 8.500h14',
  change: 'M6 7.500v6M6 7.500a2 2 0 100-4 2 2 0 000 4zM6 17.500a2 2 0 100-4 2 2 0 000 4zM14 13.500a2 2 0 110 4 2 2 0 010-4zM14 13.500V8c0-1.500-1-2.500-2.500-2.500H10',
  chart: 'M4 16h12M6 13.500V10M10 13.500V5M14 13.500V8',
  chat: 'M4 5h12v8.500H9.500L6 16.500v-3H4z',
  close: 'M5 5l10 10M15 5L5 15',
  decision: 'M6 3.500h8v13l-4-3-4 3z',
  goal: 'M10 17a7 7 0 100-14 7 7 0 000 14zM10 13a3 3 0 100-6 3 3 0 000 6z',
  link: 'M8 12l4-4M9 5.500l1.500-1.500a3.200 3.200 0 014.500 4.500L13.500 10M11 14.500L9.500 16A3.200 3.200 0 015 11.500L6.500 10',
  lock: 'M5.500 9h9v7.500h-9zM7.500 9V6.500a2.500 2.500 0 015 0V9',
  mail: 'M3 5.500h14v9.500H3zM3.500 6l6.500 5 6.500-5',
  menu: 'M3.500 6h13M3.500 10h13M3.500 14h13',
  moon: 'M16 11.700A6.500 6.500 0 118.300 4 5.200 5.200 0 0016 11.700z',
  page: 'M5.500 3H12l3 3v11H5.500zM8 9.500h4.500M8 12.500h4.500',
  people: 'M8 9a2.500 2.500 0 100-5 2.500 2.500 0 000 5zM3.500 16c0-5 9-5 9 0M13 4.500a2.300 2.300 0 010 4.300M14 11.500c1.600.4 2.500 1.800 2.500 4',
  plus: 'M10 4v12M4 10h12',
  review: 'M10 3l6 2.500v4c0 4-2.700 6.300-6 7.500-3.300-1.200-6-3.500-6-7.500v-4zM7.500 10l1.800 1.800 3.400-3.600',
  room: 'M7.500 3.500l-1.500 13M14 3.500l-1.500 13M4 7.500h12.500M3.500 12.500H16',
  search: 'M9 15A6 6 0 109 3a6 6 0 000 12zM13.500 13.500L17 17',
  settings: 'M3.500 6h7M14.500 6h2M12.500 8a2 2 0 100-4 2 2 0 000 4zM3.500 14h2M9.500 14h7M7.500 16a2 2 0 100-4 2 2 0 000 4z',
  sun: 'M10 13.200a3.200 3.200 0 100-6.400 3.200 3.200 0 000 6.400zM10 2.500v1.500M10 16v1.500M2.500 10H4M16 10h1.500M4.700 4.700l1 1M14.300 14.300l1 1M15.300 4.700l-1 1M5.700 14.300l-1 1',
  tick: 'M4.500 10.500l3.500 3.500 7.500-8',
  up: 'M10 16V4.500M5 9.500l5-5 5 5',
} as const;
export type IconName = keyof typeof PATHS;

export const Icon = ({ name, size = 18, weight = 1.5 }: { name: IconName; size?: number; weight?: number }) => (
  <svg
    className="icon" aria-hidden="true" width={size} height={size} viewBox="0 0 20 20" fill="none"
    stroke="currentColor" strokeWidth={weight} strokeLinecap="round" strokeLinejoin="round"
  >
    <path d={PATHS[name]} />
  </svg>
);

/** An icon on a small grey square, for the start of a row. */
export const Tile = ({ name }: { name: IconName }) => (
  <span className="tile" aria-hidden="true"><Icon name={name} size={17} /></span>
);
