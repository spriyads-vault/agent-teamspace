/** The boxes, tables and bars that every work screen is built from. */
import type { CSSProperties, ReactNode } from 'react';

export const View = ({ children, className = '' }: { children: ReactNode; className?: string }) => <div className={`view ${className}`}>{children}</div>;

export const Head = ({ title, lead, children }: { title: ReactNode; lead: ReactNode; children?: ReactNode }) => (
  <div className="head"><div><h1>{title}</h1><p>{lead}</p></div>{children}</div>
);

export const Panel = ({ title, note, side, children, className = '' }: { title: string; note?: ReactNode; side?: ReactNode; children: ReactNode; className?: string }) => (
  <section className={`panel ${className}`}>
    <header><h2>{title}</h2><span className="sm">{note}</span>{side}</header>
    {children}
  </section>
);

/** Four big numbers in a row: what it is, the number, and one line about it. */
export const Numbers = ({ all }: { all: readonly (readonly [string, ReactNode, ReactNode])[] }) => (
  <div className="numbers panel">
    {all.map(([what, n, about]) => <div key={what}><div>{what}</div><strong>{n}</strong><div>{about}</div></div>)}
  </div>
);

export const SeeAll = ({ children, onClick }: { children: ReactNode; onClick: () => void }) => (
  <button type="button" className="quiet low bare seeall" onClick={onClick}>{children}</button>
);

export const Table = ({ head, rows }: { head: readonly (readonly [string, string])[]; rows: readonly (readonly ReactNode[])[] }) => (
  <table>
    <thead><tr>{head.map(([name, width]) => <th key={name} scope="col" style={{ width }}>{name}</th>)}</tr></thead>
    <tbody>
      {rows.map((cells, n) => (
        <tr key={n}>{cells.map((c, i) => (i === 0 ? <th key={i} scope="row">{c}</th> : <td key={i}>{c}</td>))}</tr>
      ))}
    </tbody>
  </table>
);

/** A dot and a word. The colour says if someone is waited for. */
export const State = ({ tone, children }: { tone: 'wait' | 'busy' | 'ready' | 'none'; children: ReactNode }) => <span className={`state ${tone}`}>{children}</span>;

export const Steps = ({ at, of = 5, label }: { at: number; of?: 4 | 5; label?: string }) => (
  <div className={of === 4 ? 'stepbar of4' : 'stepbar'} role="img" aria-label={label ?? `Step ${at} of ${of}`}>
    {Array.from({ length: of }, (_, i) => <span key={i} className={i < at ? 'on' : ''} />)}
  </div>
);

export const Bar = ({ part, size = '', style }: { part: number; size?: '' | 'eight' | 'four'; style?: CSSProperties }) => (
  <span className={`barline ${size}`} aria-hidden="true" style={{ display: 'block', ...style }}><span style={{ width: `${Math.min(100, Math.max(0, part))}%` }} /></span>
);

/** What a screen says before there is anything on it. */
export const Empty = ({ title, children, action }: { title: string; children: ReactNode; action?: ReactNode }) => (
  <div className="panel empty"><h2>{title}</h2><p>{children}</p>{action}</div>
);
