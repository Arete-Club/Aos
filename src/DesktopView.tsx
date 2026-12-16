import { lazy, Suspense, useEffect, useLayoutEffect, useRef, useState, useSyncExternalStore } from 'react';
import { Check, ChevronDown, Layers2, Layers3, X } from 'lucide-react';
import { apps, workspaceIds, workspaceNames, type AppKind, type Area, type WorkspaceId } from './desktop';
import { DesktopSession } from './session';
import { AppContent, AppIcon, appInfo, WorkspaceFolder } from './apps';
import { FloatingWindow } from './FloatingWindow';
import { useRuntime } from './useRuntime';
import { Files } from './Files';
import './workspace.css';

const TerminalView = lazy(() => import('./TerminalView'));
const formatDate = new Intl.DateTimeFormat('ko-KR', { month: 'short', day: 'numeric', weekday: 'short' });
const formatTime = new Intl.DateTimeFormat('ko-KR', { hour: '2-digit', minute: '2-digit', hour12: false });
function Clock() {
  const [now, setNow] = useState(() => new Date());
  useEffect(() => { const timer = setInterval(() => setNow(new Date()), 5000); return () => clearInterval(timer); }, []);
  return <time className="clock"><span>{formatDate.format(now)}</span> {formatTime.format(now)}</time>;
}

export function DesktopView({ session, native, shortcutAvailable }: { session: DesktopSession; native: boolean; shortcutAvailable: boolean }) {
  const { desktop, error } = useSyncExternalStore(session.subscribe, session.read);
  const { bindings, notice, prepare, dismiss } = useRuntime(session, native);
  const [resets, setResets] = useState<Record<string, number>>({});
  const resetView = (id: string) => setResets(prev => ({ ...prev, [id]: (prev[id] ?? 0) + 1 }));
  const current = desktop.activeWorkspaceId, layout = desktop.workspaces[current];
  const [menu, setMenu] = useState<'apps' | 'windows' | 'workspace' | null>(null);
  const stage = useRef<HTMLElement>(null);
  const menubar = useRef<HTMLElement>(null);
  const [area, setArea] = useState<Area>({ width: window.innerWidth, height: Math.max(1, window.innerHeight - 132) });
  useLayoutEffect(() => {
    const el = stage.current!;
    const measure = () => setArea({ width: el.clientWidth, height: el.clientHeight });
    measure();
    const observer = new ResizeObserver(measure); observer.observe(el);
    return () => observer.disconnect();
  }, []);
  useLayoutEffect(() => {
    if (layout.focusedWindowId === null) stage.current?.focus({ preventScroll: true });
  }, [current, layout.focusedWindowId]);
  useEffect(() => {
    const dismiss = (e: globalThis.PointerEvent) => { if (!menubar.current?.contains(e.target as Node)) setMenu(null); };
    const key = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setMenu(null);
      if (e.ctrlKey && e.altKey && !e.metaKey && !e.shiftKey && e.code === 'KeyA') {
        e.preventDefault(); session.dispatch({ type: 'open', app: 'assistant', area });
      }
    };
    document.addEventListener('pointerdown', dismiss);
    document.addEventListener('keydown', key);
    return () => { document.removeEventListener('pointerdown', dismiss); document.removeEventListener('keydown', key); };
  }, [session, area]);

  const open = (app: AppKind) => {
    setMenu(null);
    const display = () => {
      session.dispatch({ type: 'open', app, area });
      requestAnimationFrame(() => {
        const front = stage.current?.querySelector<HTMLElement>('[data-active="true"]');
        (front?.querySelector<HTMLElement>('.xterm-helper-textarea') ?? front)?.focus();
      });
    };
    const existing = layout.windowsBackToFront.some(w => w.app === app);
    if ((app === 'files' || app === 'terminal') && (!bindings[current] || !existing)) {
      void prepare(current, display);
    } else {
      dismiss();
      display();
    }
  };
  const switchTo = (workspace: WorkspaceId, openFiles = false) => {
    setMenu(null);
    void prepare(workspace, () => {
      if (openFiles) resetView(workspace + ':files');
      session.dispatch({ type: 'switch', workspace, openFiles, area });
    });
  };
  const focused = layout.windowsBackToFront.find(w => w.id === layout.focusedWindowId);
  const toggle = (name: NonNullable<typeof menu>) => setMenu(menu === name ? null : name);

  return <main className={'desktop bg-' + desktop.wallpaper}>
    <header ref={menubar} className={'system-bar' + (native ? ' native' : '')}>
      <div className="menu-anchor"><button className="brand" onClick={() => toggle('apps')} aria-expanded={menu === 'apps'}>
        <Layers3 size={20} strokeWidth={2.1} />Aos</button>
        {menu === 'apps' && <div className="popup">{apps.map(a =>
          <button key={a} onClick={() => open(a)}>{appInfo[a].title}</button>)}</div>}</div>
      <div className="menu-anchor"><button onClick={() => toggle('windows')} aria-expanded={menu === 'windows'}>윈도우</button>
        {menu === 'windows' && <div className="popup">
          {layout.windowsBackToFront.length === 0 && <span>열린 창 없음</span>}
          {[...layout.windowsBackToFront].reverse().map(w => <button key={w.id} onClick={() => open(w.app)}>
            {appInfo[w.app].title}{w.minimized ? ' (최소화)' : ''}{w.id === focused?.id && <Check size={14} />}</button>)}
        </div>}</div>
      <div className="bar-space" data-tauri-drag-region />
      <div className="menu-anchor"><button className="workspace-menu" aria-label="워크스페이스 전환" aria-expanded={menu === 'workspace'}
        onClick={() => toggle('workspace')}><Layers2 size={15} />{workspaceNames[current]}<ChevronDown size={13} /></button>
        {menu === 'workspace' && <div className="popup align-right">{workspaceIds.map(id =>
          <button key={id} onClick={() => switchTo(id)}>{workspaceNames[id]}{id === current && <Check size={14} />}</button>)}</div>}</div>
      <Clock />
    </header>
    <section className="stage" ref={stage} aria-label="바탕화면" tabIndex={-1}
      onPointerDown={e => { if (e.target === stage.current) { session.dispatch({ type: 'blur' }); stage.current?.focus(); } }}>
      <div className="desktop-icons">{workspaceIds.map(id =>
        <button key={id} onDoubleClick={() => switchTo(id, true)}
          onKeyDown={e => { if (e.key === 'Enter') switchTo(id, true); }} title={workspaceNames[id] + ' 열기'}>
          <WorkspaceFolder id={id} /><span>{workspaceNames[id]}</span></button>)}
        <button onDoubleClick={() => open('assistant')} onKeyDown={e => { if (e.key === 'Enter') open('assistant'); }}
          title={shortcutAvailable ? '어시스턴트 열기 (⌃⌥A)' : '어시스턴트 열기'}><AppIcon app="assistant" /><span>어시스턴트</span></button>
      </div>
      {workspaceIds.flatMap(id => desktop.workspaces[id].windowsBackToFront.map((win, i) => {
        const visible = id === current && !win.minimized;
        const active = visible && layout.focusedWindowId === win.id;
        const runtimeApp = win.app === 'files' || win.app === 'terminal';
        const binding = bindings[id];
        // Mounted PTYs retain their emulator state across minimize and workspace switches.
        if (!visible && !(runtimeApp && binding)) return null;
        const reconnect = () => void prepare(id, () => resetView(win.id));
        const RuntimeView = win.app === 'files' ? Files : TerminalView;
        return <FloatingWindow key={win.id} win={win} visible={visible} active={active} z={i + 1} area={area} dispatch={session.dispatch}>
          {runtimeApp && binding
            ? <Suspense fallback={<div className="files-hint">셸 연결 중…</div>}>
                <RuntimeView key={binding.bindingId + ':' + (resets[win.id] ?? 0)} binding={binding}
                  windowId={win.id} active={active} visible={visible} reconnect={reconnect} />
              </Suspense>
            : runtimeApp && native
              ? <div className="files-hint">{notice && !notice.retry && notice.workspaceId === id
                  ? '작업 공간 연결 중…' : <button onClick={reconnect}>다시 연결</button>}</div>
              : <AppContent app={win.app} workspace={id} wallpaper={desktop.wallpaper} native={native}
                  setWallpaper={wallpaper => session.dispatch({ type: 'wallpaper', wallpaper })} />}
        </FloatingWindow>;
      }))}
    </section>
    <nav className="dock" aria-label="Dock">{apps.map(app => {
      const running = layout.windowsBackToFront.find(w => w.app === app);
      return <button key={app} aria-label={appInfo[app].title} onClick={() => open(app)}
        data-running={Boolean(running)} data-focused={running?.id === focused?.id && !!running}>
        <span className="dock-label">{appInfo[app].title}</span><AppIcon app={app} /><i /></button>;
    })}</nav>
    {error && <div role="alert" className="save-error">배치를 저장하지 못했습니다. {error}
      <button onClick={() => void session.flush().catch(() => {})}>다시 시도</button></div>}
    {notice && <div className="runtime-notice" role={notice.retry ? 'alert' : 'status'}>
      <strong>{workspaceNames[notice.workspaceId]}</strong><span>{notice.message}</span>
      {notice.retry && <button onClick={notice.retry}>다시 시도</button>}
      <button aria-label="알림 닫기" onClick={dismiss}><X size={15} /></button>
    </div>}
  </main>;
}
