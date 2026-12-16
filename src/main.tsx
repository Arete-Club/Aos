import { createRoot } from 'react-dom/client';
import { invoke, isTauri } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { initialDesktop, type Desktop } from './desktop';
import { DesktopSession } from './session';
import { DesktopView } from './DesktopView';
import './style.css';

const root = createRoot(document.getElementById('root')!);
async function launch() {
  const native = isTauri();
  const desktop = native ? await invoke<Desktop>('load_desktop') : initialDesktop();
  const session = new DesktopSession(desktop, native
    ? change => invoke('save_layout', { change }) : async () => {});
  let shortcutAvailable = false;
  if (native) {
    const appWindow = getCurrentWindow();
    await appWindow.listen('assistant-open', () => {
      const stage = document.querySelector('.stage');
      if (stage) session.dispatch({ type: 'open', app: 'assistant', area: { width: stage.clientWidth, height: stage.clientHeight } });
    });
    shortcutAvailable = await invoke<boolean>('enable_assistant_shortcut');
    await appWindow.onCloseRequested(async event => {
      event.preventDefault();
      try { await session.flush(); } catch { return; }
      await appWindow.destroy();
    });
  }
  root.render(<DesktopView session={session} native={native} shortcutAvailable={shortcutAvailable} />);
}

void launch().catch(error => root.render(<main className="startup-error" role="alert">
  <h1>Aos를 열 수 없습니다</h1><p>{String(error)}</p>
  <button onClick={() => location.reload()}>다시 시도</button>
</main>));
