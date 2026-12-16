import { useLayoutEffect, useRef, useState, type PointerEvent, type ReactNode } from 'react';
import { Minus, Plus, X } from 'lucide-react';
import { appInfo } from './apps';
import { fit, workspaceNames, type Action, type Area, type Bounds, type DesktopWindow } from './desktop';

type Edge = 'n' | 's' | 'e' | 'w' | 'ne' | 'nw' | 'se' | 'sw';
const edges: Edge[] = ['n', 's', 'e', 'w', 'ne', 'nw', 'se', 'sw'];
type Gesture = { pointer: number; mode: Edge | 'move'; x: number; y: number; bounds: Bounds };

function gestureBounds(g: Gesture, x: number, y: number, area: Area): Bounds {
  const b = g.bounds, dx = x - g.x, dy = y - g.y;
  if (g.mode === 'move') return fit({ ...b, x: b.x + dx, y: b.y + dy }, area);
  let left = b.x, top = b.y, right = left + b.width, bottom = top + b.height;
  const minW = Math.min(area.width, 280), minH = Math.min(area.height, 175);
  if (g.mode.includes('e')) right = Math.min(area.width, Math.max(left + minW, right + dx));
  if (g.mode.includes('w')) left = Math.max(0, Math.min(right - minW, left + dx));
  if (g.mode.includes('s')) bottom = Math.min(area.height, Math.max(top + minH, bottom + dy));
  if (g.mode.includes('n')) top = Math.max(0, Math.min(bottom - minH, top + dy));
  return { x: left, y: top, width: right - left, height: bottom - top };
}

type Props = { win: DesktopWindow; active: boolean; visible: boolean; area: Area;
  z: number; dispatch: (action: Action) => void; children: ReactNode };

export function FloatingWindow({ win, active, visible, area, z, dispatch, children }: Props) {
  const section = useRef<HTMLElement>(null);
  const gesture = useRef<Gesture | null>(null);
  const [preview, setPreview] = useState<Bounds | null>(null);
  const max = win.sizeMode === 'maximized';
  const bounds = max ? { x: 0, y: 0, ...area } : fit(preview ?? win.normalBounds, area);
  const title = appInfo[win.app].title;
  useLayoutEffect(() => {
    if (active && !section.current?.contains(document.activeElement)) section.current?.focus({ preventScroll: true });
  }, [active, win.id]);

  function start(e: PointerEvent<HTMLElement>, mode: Gesture['mode']) {
    if (max || e.button !== 0 || !e.isPrimary) return;
    e.preventDefault();
    e.currentTarget.setPointerCapture(e.pointerId);
    gesture.current = { pointer: e.pointerId, mode, x: e.clientX, y: e.clientY, bounds };
  }
  function move(e: PointerEvent<HTMLElement>, finish: boolean) {
    const g = gesture.current;
    if (!g || g.pointer !== e.pointerId) return;
    const next = gestureBounds(g, e.clientX, e.clientY, area);
    if (!finish) { setPreview(next); return; }
    if (e.clientX !== g.x || e.clientY !== g.y) dispatch({ type: 'bounds', id: win.id, bounds: next });
    gesture.current = null;
    setPreview(null);
  }
  const focus = () => { if (!active) dispatch({ type: 'focus', id: win.id }); };
  return <section ref={section} role="dialog" aria-label={title} tabIndex={-1} hidden={!visible}
    data-window={win.id} data-active={active} className={'app-window' + (max ? ' maximized' : '')}
    style={{ left: bounds.x, top: bounds.y, width: bounds.width, height: bounds.height, zIndex: z }}
    onFocusCapture={focus} onPointerDownCapture={focus} onPointerMove={e => move(e, false)}
    onPointerUp={e => move(e, true)} onLostPointerCapture={() => { gesture.current = null; setPreview(null); }}>
    <header className="titlebar" onPointerDown={e => start(e, 'move')}
      onDoubleClick={() => dispatch({ type: 'maximize', id: win.id })}>
      <div className="window-controls" onPointerDown={e => e.stopPropagation()} onDoubleClick={e => e.stopPropagation()}>
        <button className="close" aria-label={title + ' 닫기'} onClick={() => dispatch({ type: 'close', id: win.id })}><X /></button>
        <button className="min" aria-label={title + ' 최소화'} onClick={() => dispatch({ type: 'minimize', id: win.id })}><Minus /></button>
        <button className="max" aria-label={title + (max ? ' 이전 크기' : ' 최대화')} onClick={() => dispatch({ type: 'maximize', id: win.id })}><Plus /></button>
      </div>
      <strong>{title}</strong><span>{workspaceNames[win.workspaceId]}</span>
    </header>
    <div className="window-body">{children}</div>
    {!max && edges.map(edge => <div key={edge} className={'resize edge-' + edge}
      data-resize={edge} onPointerDown={e => start(e, edge)} />)}
  </section>;
}
