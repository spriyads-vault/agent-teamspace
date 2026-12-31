/** Settings: a list of pages on the left, one page on the right. */
import type { ReactNode } from 'react';
import type { Request } from '../../api/Request';
import { api } from '../../lib/client';
import { useGet } from '../../lib/live';
import { go } from '../../lib/route';
import { Icon, type IconName } from '../../ui/icon';
import { Robot } from '../../ui/robot';
import { Toast } from '../shell/shell';
import { useDesk } from '../shell/desk';
import { ActivityLog } from './activity';
import { AgentSettings } from './agents';
import { Appearance } from './appearance';
import { Apps } from './apps';
import { Billing } from './billing';
import { Company } from './company';
import { DataPrivacy } from './data';
import { Notifications } from './notifications';
import { People } from './people';
import { Profile } from './profile';
import { Security } from './security';
import { SayContext, useSaid } from './say';
import { UsagePage } from './usage';

const YOU: readonly (readonly [string, string, IconName])[] = [['profile', 'Profile', 'chat'], ['appearance', 'Appearance', 'sun'], ['notifications', 'Notifications', 'bell'], ['security', 'Security', 'lock']];
const COMPANY: readonly (readonly [string, string, IconName])[] = [
  ['company', 'Company', 'settings'], ['people', 'People', 'people'], ['agents', 'Agents', 'agent'], ['apps', 'Connected apps', 'link'],
  ['usage', 'Usage', 'chart'], ['billing', 'Billing', 'card'], ['data', 'Data and privacy', 'review'], ['activity', 'Activity log', 'page'],
];
const PAGES: Record<string, () => ReactNode> = {
  profile: () => <Profile />, appearance: () => <Appearance />, notifications: () => <Notifications />, security: () => <Security />,
  company: () => <Company />, people: () => <People />, agents: () => <AgentSettings />, apps: () => <Apps />,
  usage: () => <UsagePage />, billing: () => <Billing />, data: () => <DataPrivacy />, activity: () => <ActivityLog />,
};

export function Settings({ page = 'profile' }: { page: string | undefined }) {
  const d = useDesk();
  const { person, workspace } = d.start;
  const admin = person.role !== 'member';
  const requests = useGet<Request[]>(admin ? '/requests' : null, ['people']).data?.length ?? 0;
  const { said, say } = useSaid();
  const at = page in PAGES ? page : 'profile';
  const link = ([id, name, icon]: readonly [string, string, IconName]) => (
    <a key={id} href={`#/settings/${id}`} className="it" aria-current={at === id ? 'page' : undefined}>
      {id === 'profile' ? <Robot face={person.face} size={20} /> : <Icon name={icon} />}{name}{id === 'people' && requests > 0 && <small>{requests}</small>}
    </a>
  );
  return (
    <SayContext value={say}>
      <div className="shell settings">
        <div className="stop">
          <a href="#/today" aria-label="Back to Teamspace"><Icon name="back" size={20} /></a>
          <select aria-label="Settings page" value={at} onChange={(e) => go(`settings/${e.target.value}`)}>{[...YOU, ...COMPANY].map(([id, name]) => <option key={id} value={id}>{name}</option>)}</select>
        </div>
        <nav className="snav" aria-label="Settings">
          <a href="#/today" className="it back"><Icon name="back" size={16} />Back to Teamspace</a>
          <div className="label">You</div>{YOU.map(link)}
          <div className="label">{workspace.name}</div>{COMPANY.map(link)}
          <div className="out"><button type="button" className="it" onClick={() => void api('POST', '/logout', {}).then(() => { go('login'); location.reload(); })}>Log out</button></div>
        </nav>
        <main className="set thin"><div key={at} className="in">{PAGES[at]?.()}</div></main>
        {said && <Toast text={said} close={() => say('')} />}
      </div>
    </SayContext>
  );
}
