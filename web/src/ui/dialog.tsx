/** A window over the page. The keyboard stays inside it, and Escape closes it. */
import { useEffect, useRef, type ReactNode } from 'react';
import { Icon } from './icon';

export const Close = ({ close }: { close: () => void }) => (
  <button type="button" className="quiet square bare" aria-label="Close" onClick={close}><Icon name="close" size={16} /></button>
);

export function Dialog({ title, width, bare = false, close, children }: { title: string; width: number; bare?: boolean; close: () => void; children: ReactNode }) {
  const box = useRef<HTMLDivElement>(null);
  const closing = useRef(close);
  useEffect(() => { closing.current = close; }, [close]);
  useEffect(() => {
    const before = document.activeElement as HTMLElement | null;
    const inside = () => [...(box.current?.querySelectorAll<HTMLElement>('button:not(:disabled), input, select, textarea, a[href]') ?? [])];
    (box.current?.querySelector<HTMLElement>('[data-first]') ?? box.current)?.focus();
    const key = (e: KeyboardEvent) => {
      if (e.key === 'Escape') closing.current();
      if (e.key !== 'Tab') return;
      const all = inside();
      const [first, last] = [all[0], all[all.length - 1]];
      if (e.shiftKey && (document.activeElement === first || document.activeElement === box.current)) { e.preventDefault(); last?.focus(); }
      if (!e.shiftKey && document.activeElement === last) { e.preventDefault(); first?.focus(); }
    };
    addEventListener('keydown', key);
    return () => { removeEventListener('keydown', key); before?.focus(); };
  }, []);
  return (
    // The keyboard closes it with Escape, so this is only for the mouse.
    // eslint-disable-next-line jsx-a11y/no-static-element-interactions
    <div className="veil" onMouseDown={(e) => { if (e.target === e.currentTarget) close(); }}>
      <div ref={box} role="dialog" aria-modal="true" aria-label={title} tabIndex={-1} className="dialog in thin" style={{ maxWidth: width }}>
        {bare ? children : (
          <>
            <div className="dialogtop"><h2>{title}</h2><Close close={close} /></div>
            <div className="dialogbody">{children}</div>
          </>
        )}
      </div>
    </div>
  );
}
