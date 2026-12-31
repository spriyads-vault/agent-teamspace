/** Charts, drawn with plain boxes and lines. Point at one to read its numbers. */
import { Fragment, type ReactNode } from 'react';

const Grid = ({ ticks, low = 0, zero = true, unit = '' }: { ticks: readonly number[]; low?: number; zero?: boolean; unit?: string }) => {
  const top = Math.max(...ticks);
  return ticks.map((t) => (
    <div key={t} aria-hidden="true" className={zero && t === 0 ? 'grid zero' : 'grid'} style={{ bottom: `${((t - low) / (top - low)) * 100}%` }}><span>{unit}{t}</span></div>
  ));
};

/** Round steps for an axis that must hold `most`. */
export function ticksFor(most: number, steps = 3): number[] {
  const rough = Math.max(1, most / steps);
  const size = 10 ** Math.floor(Math.log10(rough));
  const step = Math.ceil([1, 1.5, 2, 3, 5, 10].map((m) => m * size).find((s) => s >= rough) ?? rough);
  return Array.from({ length: steps + 1 }, (_, i) => i * step);
}

export interface Column { value: number; label: string; tip: string; note: string }
export function Columns({ all, height, gap = 14, label }: { all: readonly Column[]; height: number; gap?: number; label: string }) {
  const ticks = ticksFor(Math.max(6, ...all.map((c) => c.value)));
  const top = Math.max(...ticks);
  return (
    <div className="chart" role="img" aria-label={`${label}: ${all.map((c) => `${c.tip} ${c.value}`).join('; ')}`}>
      <div className="plot" style={{ height }}>
        <Grid ticks={ticks} />
        <div className="cols" style={{ gap }}>
          {all.map((c) => (
            <div key={c.tip} className="col"><span className="bar" style={{ height: `${(c.value / top) * 100}%` }}><span className="tip">{c.tip}<b>{c.note}</b></span></span></div>
          ))}
        </div>
      </div>
      <div className="labels" style={{ gap }}>{all.map((c) => <span key={c.tip}>{c.label}</span>)}</div>
    </div>
  );
}

const line = (points: readonly (readonly [number, number])[]) => points.map(([x, y], i) => `${i ? 'L' : 'M'}${x.toFixed(2)} ${y.toFixed(2)}`).join(' ');

const Point = ({ x, y, colour }: { x: number; y: number; colour: string }) => (
  <span aria-hidden="true" className="point" style={{ left: `calc(${x}% - 5px)`, bottom: `calc(${y}% - 5px)`, background: colour }} />
);

export interface Report { day: Date; sent: number; accepted: number }
/** Two running totals over one month. */
export function Totals({ all, height, name }: { all: readonly Report[]; height: number; name: (d: Date) => string }) {
  const last = all[all.length - 1];
  const first = all[0];
  if (!first || !last) return null;
  const span = Math.max(1, last.day.getTime() - first.day.getTime());
  const ticks = ticksFor(last.sent);
  const top = Math.max(...ticks);
  const xs = all.map((r) => ((r.day.getTime() - first.day.getTime()) / span) * 100);
  const path = (of: (r: Report) => number) => line(all.map((r, i) => [xs[i] ?? 0, 100 - (of(r) / top) * 100]));
  const middle = new Date((first.day.getTime() + last.day.getTime()) / 2);
  return (
    <div className="chart" role="img" style={{ paddingRight: 32 }} aria-label={`LinkedIn requests. Sent rose to ${last.sent} and accepted rose to ${last.accepted}.`}>
      <div className="plot" style={{ height }}>
        <Grid ticks={ticks} />
        <svg aria-hidden="true" viewBox="0 0 100 100" preserveAspectRatio="none">
          <path d={`${path((r) => r.sent)} L100 100 L0 100 Z`} style={{ fill: 'var(--acc)', opacity: 0.08 }} />
          <path d={path((r) => r.sent)} stroke="var(--acc)" />
          <path d={path((r) => r.accepted)} stroke="var(--s2)" />
        </svg>
        {([[last.sent, 'var(--acc)'], [last.accepted, 'var(--s2)']] as const).map(([v, c]) => (
          <Fragment key={c}>
            <Point x={100} y={(v / top) * 100} colour={c} />
            <b className="tag" style={{ left: 'calc(100% + 9px)', bottom: `calc(${(v / top) * 100}% - 9px)` }}>{v}</b>
          </Fragment>
        ))}
        {all.map((r, i) => {
          const from = i ? ((xs[i - 1] ?? 0) + (xs[i] ?? 0)) / 2 : 0;
          const to = i < all.length - 1 ? ((xs[i] ?? 0) + (xs[i + 1] ?? 0)) / 2 : 100;
          return (
            <div key={r.day.getTime()} className="zone" style={{ left: `${from}%`, width: `${to - from}%` }}>
              <span className={`tip top ${i < 2 ? 'left' : i > all.length - 3 ? 'right' : ''}`}>{name(r.day)}<b>{r.sent} sent, {r.accepted} accepted</b></span>
            </div>
          );
        })}
      </div>
      <div className="ends">{[first.day, middle, last.day].map((d) => <span key={d.getTime()}>{shortDay(d)}</span>)}</div>
    </div>
  );
}
export const shortDay = (d: Date) => `${d.getDate()} ${d.toLocaleDateString('en-GB', { month: 'short' })}`;

/** Where the goal stands, and a dashed line for the pace it needs. */
export function Pace({ points, target, by, unit, name }: { points: readonly { day: Date; value: number }[]; target: number; by: Date; unit: string; name: (d: Date) => string }) {
  const first = points[0];
  const last = points[points.length - 1];
  if (!first || !last) return null;
  const lowest = Math.min(...points.map((p) => p.value));
  const step = Math.max(1, Math.ceil((target - lowest) / 2.2 / 3) * 3);
  const low = Math.floor((lowest - 1) / step) * step;
  const ticks = [0, 1, 2, 3].map((i) => low + i * step);
  const top = low + 3 * step;
  const span = Math.max(1, by.getTime() - first.day.getTime());
  const x = (d: Date) => ((d.getTime() - first.day.getTime()) / span) * 100;
  const y = (v: number) => ((v - low) / (top - low)) * 100;
  return (
    <div className="chart" role="img" style={{ paddingRight: 6 }} aria-label={`${unit} went from ${first.value} on ${name(first.day)} to ${last.value} on ${name(last.day)}. The goal is ${target} by ${name(by)}.`}>
      <div className="plot" style={{ height: 170 }}>
        <Grid ticks={ticks} low={low} zero={false} />
        <svg aria-hidden="true" viewBox="0 0 100 100" preserveAspectRatio="none">
          <path d={line([[x(last.day), 100 - y(last.value)], [100, 100 - y(target)]])} stroke="var(--mut)" style={{ strokeWidth: 1.5, strokeDasharray: '6 4' }} />
          <path d={line(points.map((p) => [x(p.day), 100 - y(p.value)]))} stroke="var(--acc)" />
        </svg>
        <Point x={x(last.day)} y={y(last.value)} colour="var(--acc)" />
        <Point x={100} y={y(target)} colour="var(--mut)" />
        <b className="tag" style={{ left: `${x(last.day)}%`, bottom: `calc(${y(last.value)}% + 8px)`, transform: 'translateX(-70%)', lineHeight: 'inherit' }}>{last.value} now</b>
        <b className="tag" style={{ right: 0, bottom: `calc(${y(target)}% + 9px)`, lineHeight: 'inherit' }}>Goal {target}</b>
        {points.map((p) => (
          <div key={p.day.getTime()} className="zone" style={{ left: `${Math.max(0, x(p.day) - 5)}%`, width: '10%' }}>
            <span className="tip left" style={{ bottom: `${Math.min(70, y(p.value) + 8)}%` }}>{name(p.day)}<b>{p.value} {unit}</b></span>
          </div>
        ))}
      </div>
      <div className="ends">{[first.day, last.day, by].map((d) => <span key={d.getTime()}>{shortDay(d)}</span>)}</div>
    </div>
  );
}

export interface SpendDay { tip: string; total: string; parts: readonly { name: string; value: number; text: string; colour: string }[] }
/** Spending for each day of a month, one colour for each agent. */
export function Spending({ days, ends, label }: { days: readonly SpendDay[]; ends: readonly string[]; label: string }) {
  const most = Math.max(1, ...days.map((d) => d.parts.reduce((n, p) => n + p.value, 0)));
  const ticks = ticksFor(most, 2);
  const top = Math.max(...ticks);
  return (
    <div className="chart spend" role="img" aria-label={label}>
      <div className="plot" style={{ height: 180 }}>
        <Grid ticks={ticks} unit="£" />
        <div className="cols">
          {days.map((d, i) => {
            const total = d.parts.reduce((n, p) => n + p.value, 0);
            return (
              <div key={d.tip} className="col">
                {d.parts.filter((p) => p.value > 0).map((p) => <span key={p.name} className="bar" style={{ height: `${(p.value / top) * 100}%`, background: p.colour }} />)}
                <span className={`tip ${i > 22 ? 'right' : i < 6 ? 'left' : ''}`} style={{ bottom: `calc(${(total / top) * 100}% + 12px)`, lineHeight: '17px' }}>
                  {d.tip}<b>{d.total}</b>{[...d.parts].reverse().map((p) => <Fragment key={p.name}>{p.name} {p.text}<br /></Fragment>)}
                </span>
              </div>
            );
          })}
        </div>
      </div>
      <div className="ends">{ends.map((e) => <span key={e}>{e}</span>)}</div>
    </div>
  );
}

export const Key = ({ colour, children }: { colour: string; children: ReactNode }) => <span className="key" style={{ '--key': colour } as React.CSSProperties}>{children}</span>;
export const SENT = 'var(--acc)';
export const ACCEPTED = 'var(--s2)';
