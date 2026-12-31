/** One line in a settings panel: what it is, a note, and what you can do. */
import type { ReactNode } from 'react';

export const Row = ({ icon, title, about, last = false, children }: { icon?: ReactNode; title: ReactNode; about: ReactNode; last?: boolean; children?: ReactNode }) => (
  <div className={last ? 'row last' : 'row'}>{icon}<div className="main-text"><div className="med">{title}</div><div className="sm">{about}</div></div>{children}</div>
);
