/** Everything that was meant for this person, newest first. */
import type { Notice } from '../../api/Notice';
import { whenLong } from '../../lib/words';
import { Dialog } from '../../ui/dialog';
import { markRead } from './notices';

export function NoticesDialog({ all, open, close }: { all: readonly Notice[]; open: (link: string) => void; close: () => void }) {
  return (
    <Dialog title="For you" width={560} close={close}>
      <ul className="moves">
        {all.map((n) => (
          <li key={n.id}>
            <button type="button" className="line" onClick={() => { close(); markRead(n.link); open(n.link); }}>
              <span className="grow"><b style={{ fontWeight: n.read ? 400 : 600 }}>{n.title}</b><span className="sm" style={{ display: 'block' }}>{n.body}</span></span>
              <span className="sm">{n.read ? '' : 'New, '}{whenLong(n.created_at)}</span>
            </button>
          </li>
        ))}
      </ul>
      {all.length === 0 && <p className="mut" style={{ margin: 0 }}>Nothing yet. When someone calls you by name, or an agent needs you, it shows here.</p>}
      {all.some((n) => !n.read) && <div className="dialogend"><button type="button" className="quiet tall" onClick={() => markRead('')}>Mark all as read</button></div>}
    </Dialog>
  );
}
