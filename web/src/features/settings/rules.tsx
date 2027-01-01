/** Stricter choices for one agent, or for everyone with a role. */
import { Panel } from '../../ui/panel';
import { Robot, agentName } from '../../ui/robot';
import { Icon } from '../../ui/icon';
import { record, words } from './say';

const ROLES = [['role:member', 'Members', 'When a member asks an agent'], ['role:admin', 'Admins', 'When an admin asks an agent']] as const;
const DO = [['read', 'Read'], ['write', 'Write'], ['send', 'Send']] as const;

export function Rules({ agents, rules, put }: { agents: string[]; rules: Record<string, unknown>; put: (rules: Record<string, unknown>) => void }) {
  const choose = (who: string, what: string, to: string) => {
    const mine = { ...record(rules[who]), [what]: to };
    // An empty choice is not saved, so it follows the one above.
    put({ ...rules, [who]: Object.fromEntries(Object.entries(mine).filter(([, v]) => v)) });
  };
  const row = (id: string, name: string, about: string, face: React.ReactNode) => (
    <tr key={id}>
      <td><div className="name">{face}<div><b>{name}</b><span className="sm">{about}</span></div></div></td>
      {DO.map(([what, label]) => (
        <td key={what}>
          <span className="what" aria-hidden="true">{label}</span>
          <select aria-label={`${name}: ${label}`} value={words(record(rules[id])[what])} onChange={(e) => choose(id, what, e.target.value)}>
            <option value="">As above</option>
            {what === 'send' && id !== 'role:admin' && <option value="admin">Admin too</option>}
            <option value="never">Never</option>
          </select>
        </td>
      ))}
    </tr>
  );
  return (
    <Panel title="Stricter for some" note="The strictest choice always wins">
      <div className="rules">
        <table>
          <thead><tr><th scope="col">Who</th>{DO.map(([id, label]) => <th key={id} scope="col">{label}</th>)}</tr></thead>
          <tbody>
            {agents.map((a) => row(`agent:${a}`, agentName(a), 'For everybody who asks it', <Robot agent={a} size={32} />))}
            {ROLES.map(([id, name, about]) => row(id, name, about, <span className="initials" aria-hidden="true"><Icon name="people" size={16} /></span>))}
          </tbody>
        </table>
      </div>
      <p className="sm" style={{ margin: '12px 0 0' }}>What people write themselves, without an agent, is always theirs to send.</p>
    </Panel>
  );
}
