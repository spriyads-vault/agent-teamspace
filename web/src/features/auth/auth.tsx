/** Getting in: log in, sign up, reset a password, ask for an invite, accept one. */
import { useState, type ReactNode } from 'react';
import type { Setup } from '../../api/Setup';
import { go, useRoute } from '../../lib/route';
import { Logo } from '../../ui/robot';
import { Toast } from '../shell/shell';
import { ThemeButton } from '../shell/theme-button';
import { Invite } from './invite';
import { LogIn } from './log-in';
import { Forgot, Reset } from './password';
import { RequestInvite } from './request';
import { SignUp } from './sign-up';
import { Preview, type PreviewOf } from './preview';

/** What a form tells the page around it. */
export interface Frame { preview: PreviewOf | null; corner: 'login' | 'signup' | null }

export function Auth({ setup, onIn }: { setup: Setup | null; onIn: () => void }) {
  const [page, token] = useRoute();
  const [say, setSay] = useState('');
  const [note, setNote] = useState('');
  const open = setup !== null && (!setup.ready || setup.open_signup);
  const canEmail = setup?.can_email ?? false;
  const [frame, setFrame] = useState<Frame>({ preview: { is: 'work' }, corner: null });

  let form: ReactNode;
  if (page === 'invite' && token) form = <Invite key={token} token={token} onIn={onIn} onFrame={setFrame} say={setSay} />;
  else if (page === 'reset' && token) form = <Reset token={token} onFrame={setFrame} onDone={() => { setNote('Your password is changed. Log in with the new one.'); go('login'); }} />;
  else if (page === 'forgot') form = <Forgot canEmail={canEmail} onFrame={setFrame} />;
  else if (page === 'request') form = <RequestInvite onFrame={setFrame} />;
  else if (open && (page === 'signup' || !setup.can_log_in)) form = <SignUp canEmail={canEmail} link={page === 'signup' && token ? token : null} blocked={setup.needs_link && !(page === 'signup' && token)} onIn={onIn} onFrame={setFrame} say={setSay} />;
  else form = <LogIn note={note} onIn={onIn} onFrame={setFrame} say={setSay} />;

  return (
    <div className={frame.preview ? 'auth' : 'auth solo'}>
      <main className="thin">
        <header>
          <Logo size={28} />Teamspace
          <span>
            {frame.corner === 'login' && setup?.can_log_in && <><span className="wideonly">Have an account? </span><Go to="login">Log in</Go></>}
            {frame.corner === 'signup' && <><span className="wideonly">New here? </span>{open ? <Go to="signup">Create an account</Go> : <Go to="request">Request an invite</Go>}</>}
          </span>
        </header>
        <div className="inner"><div className="in">{form}</div></div>
        <footer>
          <a href="https://github.com/spriyads-vault/agent-teamspace#readme" target="_blank" rel="noreferrer">Help</a>
          <a href="https://github.com/spriyads-vault/agent-teamspace/blob/main/docs/privacy.md" target="_blank" rel="noreferrer">Privacy</a>
          <a href="https://github.com/spriyads-vault/agent-teamspace/blob/main/LICENSE" target="_blank" rel="noreferrer">Terms</a>
          {frame.corner === 'signup' && <a href="https://github.com/spriyads-vault/agent-teamspace/blob/main/docs/self-hosting.md" target="_blank" rel="noreferrer">Use your own server</a>}
          <span><ThemeButton /></span>
        </footer>
      </main>
      {frame.preview && <Preview of={frame.preview} />}
      {say && <Toast text={say} close={() => setSay('')} />}
    </div>
  );
}

export const Go = ({ to, children }: { to: string; children: ReactNode }) => <button type="button" className="text" onClick={() => go(to)}>{children}</button>;
