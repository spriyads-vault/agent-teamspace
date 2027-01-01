/** Whose keys the agents use, what they may spend, and what they may do. */
import { useState } from 'react';
import type { Usage } from '../../api/Usage';
import { api } from '../../lib/client';
import { useGet } from '../../lib/live';
import { Field, Segments, Wrong, useWork } from '../../ui/controls';
import { Dialog } from '../../ui/dialog';
import { Empty, Head, Panel } from '../../ui/panel';
import { Robot, agentName } from '../../ui/robot';
import { limitOf, money, spending } from '../agents/spending';
import { useDesk } from '../shell/desk';
import { Rules } from './rules';
import { record, usePrefs, useSay, words } from './say';

export const KINDS: Record<string, readonly [string, string, string]> = {
  claude: ['anthropic', 'Anthropic, for Claude', 'claude-opus-5-6'], chatgpt: ['openai', 'OpenAI, for ChatGPT', ''], grok: ['xai', 'xAI, for Grok', ''], local: ['custom', 'Your own model', ''],
};
const MAY = [['read', 'Read decisions and open rooms'], ['write', 'Write drafts and suggest changes'], ['send', 'Send email or post online'], ['pay', 'Spend money'], ['dm', 'Read private messages']] as const;
const DEFAULT: Record<string, string> = { read: 'always', write: 'always', send: 'ask', pay: 'ask', dm: 'never' };

export function AgentSettings() {
  const d = useDesk();
  const say = useSay();
  const w = d.start.workspace;
  const { prefs, put } = usePrefs('company');
  const spent = spending(useGet<Usage>('/usage', ['run']).data);
  const [key, setKey] = useState<string | null>(null);
  const may = record(prefs['agents']);
  const limits = record(prefs['limits']);
  const agents = w.demo ? ['claude', 'chatgpt', 'grok'] : d.start.agents;
  const [moving, setMoving] = useState<Record<string, number>>({});
  const choose = (id: string, to: string) => {
    if (to === 'always' && id === 'pay') return say('Paying always waits for a person’s yes. That cannot be turned off.');
    if (id === 'dm' && to !== 'never') return say('Agents never read private messages between people. That cannot be turned on.');
    if (to === 'ask' && (id === 'read' || id === 'write')) return say('Asking before each look or draft is not ready yet. Choose Always or Never.');
    put({ agents: { ...DEFAULT, ...may, [id]: to } });
  };
  return (
    <>
      <Head title="Agents" lead="Whose keys they use, how much they may spend and what they may do."><button type="button" className="main" onClick={() => setKey('claude')}>Add an agent</button></Head>
      <div className="stack">
        {agents.length === 0 && <Empty title="No agent yet">Add a key for Claude, ChatGPT or Grok, or the address of your own model. You pay the AI company directly.</Empty>}
        {agents.map((a) => {
          const limit = moving[a] ?? (limitOf(w, a) || 0);
          const ends = words(record(prefs['keys'])[a]);
          const by = words(record(prefs['added'])[a]);
          return (
            <section key={a} className="panel keycard">
              <div><Robot agent={a} size={38} /><div><b style={{ display: 'block' }}>{agentName(a)}</b><div className="sm">{ends ? `Key ending ${ends}, added by ${by}` : 'Connected. Nobody can read the key again'}</div></div><button type="button" className="quiet" onClick={() => setKey(a)}>Replace key</button></div>
              <div className="limit">
                <label htmlFor={`limit-${a}`} className="med">Monthly limit</label>
                <input
                  id={`limit-${a}`} type="range" min={0} max={100} step={5} value={limit} onChange={(e) => setMoving({ ...moving, [a]: Number(e.target.value) })}
                  onPointerUp={() => put({ limits: { ...limits, [a]: limit } })} onKeyUp={() => put({ limits: { ...limits, [a]: limit } })}
                />
                <b>{limit ? `£${limit}` : 'None'}</b><span className="sm">{money(spent.byAgent[a])} used</span>
              </div>
            </section>
          );
        })}
        <Panel title="What every agent may do">
          {MAY.map(([id, text]) => (
            <div key={id} className="may"><span>{text}</span><Segments label={text} value={words(may[id], DEFAULT[id])} onPick={(v) => choose(id, v)} options={id === 'send' ? [['ask', 'Ask'], ['admin', 'Admin too'], ['never', 'Never']] : [['always', 'Always'], ['ask', 'Ask'], ['never', 'Never']]} /></div>
          ))}
          <p className="sm" style={{ margin: '12px 0 0' }}>“Ask” means a person sees the exact message or amount and says yes first. “Admin too” means an owner or admin reads the same words and says yes as well.</p>
        </Panel>
        <Rules agents={agents} rules={record(prefs['rules'])} put={(rules) => put({ rules })} />
        <Panel title="Your own assistant" note="Claude, ChatGPT or any app that supports MCP">
          <div className="copy">
            <div className="field"><input readOnly aria-label="Connection address" value={w.demo ? 'https://mendwell.teamspace.example/mcp' : `${location.origin}/mcp`} /></div>
            <button type="button" className="quiet" onClick={() => say('Connecting your own assistant is not ready yet. The API guide shows what you can use today.')}>Copy address</button>
          </div>
        </Panel>
      </div>
      {key && <KeyDialog agent={key} close={() => setKey(null)} />}
    </>
  );
}

const pence = (pounds: string) => (pounds ? Math.round(Number(pounds) * 100) : null);

function KeyDialog({ agent, close }: { agent: string; close: () => void }) {
  const { start } = useDesk();
  const say = useSay();
  const [who, setWho] = useState(agent);
  const [f, setF] = useState({ key: '', model: '', base: '', price: '', out: '' });
  const { busy, error, work } = useWork();
  const [kind, , usual] = KINDS[who] ?? ['anthropic', '', ''];
  const save = () => work(async () => {
    if (start.workspace.demo) throw new Error('This is a sample company, so it takes no keys. Create your own company to connect one.');
    await api('PUT', `/connections/${kind}`, { key: f.key, model: f.model || usual || null, base: f.base || null, price: pence(f.price), price_out: pence(f.out) });
  }).then((ok) => { if (ok) { close(); say('Key saved. Nobody can read it again.'); } });
  return (
    <Dialog title="Add an API key" width={480} close={close}>
      <form className="stack" onSubmit={(e) => { e.preventDefault(); void save(); }}>
        <div className="field"><label htmlFor="key-from">From</label><select id="key-from" value={who} onChange={(e) => setWho(e.target.value)}>{Object.entries(KINDS).map(([a, [, text]]) => <option key={a} value={a}>{text}</option>)}</select></div>
        <Field label="Key" type="password" autoComplete="off" value={f.key} onText={(key) => setF({ ...f, key })} hint="Stored encrypted. After you save it, nobody can read it again, only replace it." />
        <Field label="Model" autoComplete="off" value={f.model} placeholder={usual || 'The model’s exact name'} onText={(model) => setF({ ...f, model })} />
        {who === 'local' && <Field label="Address" autoComplete="off" value={f.base} placeholder="http://localhost:11434/v1" onText={(base) => setF({ ...f, base })} />}
        <div className="two">
          <Field label="Pounds for a million tokens in" type="number" min={0} step="0.01" value={f.price} placeholder="Optional" onText={(price) => setF({ ...f, price })} />
          <Field label="And for a million out" type="number" min={0} step="0.01" value={f.out} placeholder="Usually higher" onText={(out) => setF({ ...f, out })} />
        </div>
        <p className="sm" style={{ margin: 0 }}>Leave a field empty to keep what you saved before. With the prices from the AI company’s website, usage shows money and the monthly limit works. Without them, usage shows tokens.</p>
        <Wrong>{error}</Wrong><div><button type="submit" className="main tall" disabled={busy}>Save key</button></div>
      </form>
    </Dialog>
  );
}
