/** Fields, switches and the other small parts that screens are made of. */
import { useId, useState, type InputHTMLAttributes, type ReactNode, type TextareaHTMLAttributes } from 'react';
import Markdown from 'react-markdown';
import gfm from 'remark-gfm';
import { messageOf } from '../lib/client';
import { COLOURS, Robot, anyFace, faceOf, lookOf } from './robot';

/** Runs one request at a time, and keeps its error to show. */
export function useWork() {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const work = async (f: () => Promise<unknown>) => {
    if (busy) return false;
    setBusy(true);
    setError(null);
    try {
      await f();
      return true;
    } catch (e) {
      setError(messageOf(e));
      return false;
    } finally {
      setBusy(false);
    }
  };
  return { busy, error, setError, work };
}

export const Wrong = ({ children }: { children: ReactNode }) =>
  children ? <div className="problem" role="alert">{children}</div> : null;

type FieldProps = InputHTMLAttributes<HTMLInputElement> & {
  label: ReactNode; hint?: ReactNode; problem?: string | null | undefined; side?: ReactNode; onText?: (v: string) => void;
};
export function Field({ label, hint, problem, side, onText, ...rest }: FieldProps) {
  const id = useId();
  return (
    <div className="field">
      {side ? <div className="labelrow"><label htmlFor={id}>{label}</label>{side}</div> : <label htmlFor={id}>{label}</label>}
      <input id={id} aria-invalid={problem ? true : undefined} aria-describedby={hint || problem ? `${id}h` : undefined} onChange={(e) => onText?.(e.target.value)} {...rest} />
      {hint && <div id={`${id}h`} className="hint">{hint}</div>}
      {problem && <div id={`${id}h`} className="problem" role="alert">{problem}</div>}
    </div>
  );
}

type AreaProps = TextareaHTMLAttributes<HTMLTextAreaElement> & { label: ReactNode; hint?: ReactNode; problem?: string | null; onText: (v: string) => void };
export function Area({ label, hint, problem, onText, ...rest }: AreaProps) {
  const id = useId();
  return (
    <div className="field">
      <label htmlFor={id}>{label}</label>
      <textarea id={id} onChange={(e) => onText(e.target.value)} {...rest} />
      {hint && <div className="hint">{hint}</div>}
      <Wrong>{problem}</Wrong>
    </div>
  );
}

/** A row of choices where one is pressed. */
export function Segments<T extends string>({ label, value, options, onPick, className = '' }: {
  label: string; value: T; options: readonly (readonly [T, ReactNode])[]; onPick: (v: T) => void; className?: string;
}) {
  return (
    <div role="group" aria-label={label} className={`segments ${className}`}>
      {options.map(([v, l]) => <button key={v} type="button" aria-pressed={v === value} onClick={() => onPick(v)}>{l}</button>)}
    </div>
  );
}

export const Switch = ({ label, hint, on, onChange }: { label: string; hint?: string; on: boolean; onChange: (on: boolean) => void }) => (
  <div className="setting">
    <div><div className="med">{label}</div>{hint && <div className="sm">{hint}</div>}</div>
    <button type="button" className="switch" aria-pressed={on} aria-label={label} onClick={() => onChange(!on)}><span /></button>
  </div>
);

export function Choice({ name, on, onPick, title, hint, icon }: { name: string; on: boolean; onPick: () => void; title: string; hint: string; icon?: ReactNode }) {
  const id = useId();
  const input = <input id={id} type="radio" name={name} checked={on} onChange={onPick} />;
  return (
    <label htmlFor={id} className={`choice${on ? ' on' : ''}${icon ? '' : ' first'}`}>
      {icon ?? input}
      <span><b>{title}</b><span className="sm">{hint}</span></span>
      {icon && input}
    </label>
  );
}

/** Lets a person build their robot. Size is that of each small robot. */
export function RobotPicker({ face, onPick, size, titles }: { face: number; onPick: (face: number) => void; size: number; titles?: 'heading' | 'legend' }) {
  const look = lookOf(face);
  const rows = [
    ['Shape', 'shape', look.shape], ['Expression', 'expression', look.expression], ['Colour', 'colour', look.colour],
  ] as const;
  return (
    <>
      {rows.map(([title, part, now]) => {
        const row = (
          <div className="robots" role={titles === 'legend' ? undefined : 'group'} aria-label={title}>
            {COLOURS.map((c, n) => (
              <button key={c} type="button" aria-label={`${title} ${n + 1}`} aria-pressed={now === n} onClick={() => onPick(faceOf({ ...look, [part]: n }))}>
                {part === 'colour' ? <i style={{ background: c }} /> : <Robot face={faceOf({ ...look, [part]: n })} size={size} />}
              </button>
            ))}
          </div>
        );
        if (titles === 'legend') return <fieldset key={part}><legend>{title}</legend>{row}</fieldset>;
        return <div key={part} className="robotpart">{titles && <h3>{title}</h3>}{row}</div>;
      })}
    </>
  );
}
export const surprise = (onPick: (face: number) => void) => () => onPick(anyFace());

/** Text from agents. Raw HTML stays text, and pictures become links, so a
 *  picture cannot secretly tell another site that this was opened. */
export const Rich = ({ children, after }: { children: string; after?: ReactNode }) => (
  <div className="answer">
    <Markdown
      remarkPlugins={[gfm]}
      components={{
        a: ({ href, children: c }) => <a href={href} target="_blank" rel="noopener noreferrer">{c}</a>,
        img: ({ src, alt }) => (typeof src === 'string' ? <a href={src} target="_blank" rel="noopener noreferrer">{alt || 'Picture'}</a> : null),
      }}
    >
      {children}
    </Markdown>
    {after}
  </div>
);
