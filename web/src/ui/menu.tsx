/** A button that opens a short list. Arrow keys move, and Escape closes it. */
import { useEffect, useRef, useState, type ReactNode } from 'react';

export function Menu({ label, name, className = '', children }: { label: ReactNode; name?: string; className?: string; children: (close: () => void) => ReactNode }) {
  const [open, setOpen] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const items = () => [...(list.current?.querySelectorAll<HTMLElement>('[role=menuitem]') ?? [])];
  useEffect(() => { if (open) items()[0]?.focus(); }, [open]);
  const close = () => { setOpen(false); button.current?.focus(); };
  return (
    <div className="opens" onBlur={(e) => { if (!e.currentTarget.contains(e.relatedTarget)) setOpen(false); }}>
      <button ref={button} type="button" className={className} aria-label={name} aria-haspopup="menu" aria-expanded={open} onClick={() => setOpen(!open)}>{label}</button>
      {open && (
        <div ref={list} className="menu down in" role="menu" tabIndex={-1} onKeyDown={(e) => {
          const all = items();
          const step = e.key === 'ArrowDown' ? 1 : e.key === 'ArrowUp' ? -1 : 0;
          if (step) { e.preventDefault(); all[(all.indexOf(document.activeElement as HTMLElement) + step + all.length) % all.length]?.focus(); }
          if (e.key === 'Escape') close();
        }}>{children(() => setOpen(false))}</div>
      )}
    </div>
  );
}
