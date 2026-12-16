export const apps = ['files', 'browser', 'terminal', 'editor', 'assistant', 'settings'] as const;
export type AppKind = typeof apps[number];
export const workspaceIds = ['studio', 'library'] as const;
export type WorkspaceId = typeof workspaceIds[number];
export const workspaceNames = { studio: '작업실', library: '서재' };
export const wallpapers = { alpine: '산중 호수', tide: '해류', dusk: '황혼' };
export type Wallpaper = keyof typeof wallpapers;
export type Bounds = { x: number; y: number; width: number; height: number };
export type Area = Pick<Bounds, 'width' | 'height'>;
export type DesktopWindow = {
  id: string;
  workspaceId: WorkspaceId;
  app: AppKind;
  normalBounds: Bounds;
  sizeMode: 'normal' | 'maximized';
  minimized: boolean;
};
export type WorkspaceLayout = {
  workspaceId: WorkspaceId;
  windowsBackToFront: DesktopWindow[];
  focusedWindowId: string | null;
};
export type Desktop = {
  revision: number;
  activeWorkspaceId: WorkspaceId;
  wallpaper: Wallpaper;
  workspaces: Record<WorkspaceId, WorkspaceLayout>;
};

export function initialDesktop(): Desktop {
  const empty = (workspaceId: WorkspaceId): WorkspaceLayout =>
    ({ workspaceId, windowsBackToFront: [], focusedWindowId: null });
  return { revision: 0, activeWorkspaceId: 'studio', wallpaper: 'alpine',
    workspaces: { studio: empty('studio'), library: empty('library') } };
}

export function fit(bounds: Bounds, area: Area): Bounds {
  const width = Math.min(area.width, Math.max(280, bounds.width));
  const height = Math.min(area.height, Math.max(175, bounds.height));
  return { width, height,
    x: Math.max(0, Math.min(bounds.x, area.width - width)),
    y: Math.max(0, Math.min(bounds.y, area.height - height)) };
}

export type Action =
  | { type: 'switch'; workspace: WorkspaceId; openFiles?: boolean; area: Area }
  | { type: 'wallpaper'; wallpaper: Wallpaper }
  | { type: 'open'; app: AppKind; area: Area }
  | { type: 'focus' | 'minimize' | 'maximize' | 'close'; id: string }
  | { type: 'bounds'; id: string; bounds: Bounds }
  | { type: 'blur' };

function open(layout: WorkspaceLayout, app: AppKind, area: Area): WorkspaceLayout {
  const wins = layout.windowsBackToFront;
  const existing = wins.find(w => w.app === app);
  if (existing && !existing.minimized && layout.focusedWindowId === existing.id) return layout;
  const offset = (wins.length % 5) * 24;
  const win: DesktopWindow = existing ? { ...existing, minimized: false } : {
    id: layout.workspaceId + ':' + app, workspaceId: layout.workspaceId, app,
    normalBounds: fit({ x: Math.round(area.width * 0.15) + offset,
      y: Math.round(area.height * 0.1) + offset, width: 580, height: 370 }, area),
    sizeMode: 'normal', minimized: false };
  return { ...layout, windowsBackToFront: [...wins.filter(w => w.id !== win.id), win], focusedWindowId: win.id };
}

function editLayout(layout: WorkspaceLayout, action: Exclude<Action, { type: 'switch' | 'wallpaper' }>): WorkspaceLayout {
  const wins = layout.windowsBackToFront;
  if (action.type === 'open') return open(layout, action.app, action.area);
  if (action.type === 'blur') return layout.focusedWindowId === null ? layout : { ...layout, focusedWindowId: null };
  const win = wins.find(w => w.id === action.id);
  if (!win || win.minimized) return layout;
  if (action.type === 'focus') {
    if (layout.focusedWindowId === win.id) return layout;
    return { ...layout, windowsBackToFront: [...wins.filter(w => w.id !== win.id), win], focusedWindowId: win.id };
  }
  if (action.type === 'close' || action.type === 'minimize') {
    const next = action.type === 'close' ? wins.filter(w => w.id !== win.id)
      : wins.map(w => w.id === win.id ? { ...w, minimized: true } : w);
    const front = [...next].reverse().find(w => !w.minimized);
    return { ...layout, windowsBackToFront: next,
      focusedWindowId: layout.focusedWindowId === win.id ? front?.id ?? null : layout.focusedWindowId };
  }
  const updated: DesktopWindow = action.type === 'bounds' ? { ...win, normalBounds: action.bounds }
    : { ...win, sizeMode: win.sizeMode === 'normal' ? 'maximized' : 'normal' };
  return { ...layout, windowsBackToFront: wins.map(w => w.id === win.id ? updated : w) };
}

export function transition(state: Desktop, action: Action): Desktop {
  if (action.type === 'wallpaper') return state.wallpaper === action.wallpaper ? state
    : { ...state, wallpaper: action.wallpaper, revision: state.revision + 1 };
  const target = action.type === 'switch' ? action.workspace : state.activeWorkspaceId;
  const layout = state.workspaces[target];
  const next = action.type === 'switch'
    ? (action.openFiles ? open(layout, 'files', action.area) : layout)
    : editLayout(layout, action);
  if (target === state.activeWorkspaceId && next === layout) return state;
  return { ...state, activeWorkspaceId: target, revision: state.revision + 1,
    workspaces: { ...state.workspaces, [target]: next } };
}
