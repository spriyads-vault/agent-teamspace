/** Switches between light and dark. */
import { setTheme, useDark } from '../../lib/theme';
import { Icon } from '../../ui/icon';

export function ThemeButton() {
  const dark = useDark();
  return (
    <button type="button" className="it small mut" aria-label={dark ? 'Use light mode' : 'Use dark mode'} onClick={() => setTheme(dark ? 'light' : 'dark')}>
      <Icon name={dark ? 'sun' : 'moon'} size={17} />
    </button>
  );
}
