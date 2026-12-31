/** Light or dark, and movement. Saved on this device only. */
import { setCalm, setTheme, useCalm, useTheme } from '../../lib/theme';
import { Switch } from '../../ui/controls';
import { Head, Panel } from '../../ui/panel';

const Mock = ({ night = false }: { night?: boolean }) => (
  <span className={night ? 'mock night' : 'mock'} aria-hidden="true">
    <span>{[80, 60, 70, 50].map((w) => <i key={w} style={{ width: `${w}%` }} />)}</span><span><i style={{ width: '60%' }} /><i style={{ width: '85%' }} /><i style={{ width: '70%' }} /><i /></span>
  </span>
);
const THEMES = [['light', 'Light', 'Bright and neutral'], ['dark', 'Dark', 'Easier at night'], ['system', 'System', 'Follows your device']] as const;

export function Appearance() {
  const theme = useTheme();
  const calm = useCalm();
  return (
    <>
      <Head title="Appearance" lead="How Teamspace looks on this device." />
      <div className="stack">
        <Panel title="Theme">
          <div className="three themes" role="radiogroup" aria-label="Theme">
            {THEMES.map(([id, name, about]) => (
              <label key={id} htmlFor={`theme-${id}`} className={theme === id ? 'on' : ''}>
                {id === 'system' ? <span className="halves"><Mock /><span className="night"><Mock night /></span></span> : <Mock night={id === 'dark'} />}
                <span><input id={`theme-${id}`} type="radio" name="theme" checked={theme === id} onChange={() => setTheme(id)} /><span><b>{name}</b><span className="sm">{about}</span></span></span>
              </label>
            ))}
          </div>
        </Panel>
        <Panel title="Motion"><Switch label="Reduce motion" hint="Stops the moving dots and fades" on={calm} onChange={setCalm} /></Panel>
      </div>
    </>
  );
}
