import { useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { WorkspaceId } from './desktop';
import type { DesktopSession } from './session';

export type Binding = { workspaceId: WorkspaceId; bindingId: string; root: '/workspace' };
export type RuntimeProps = {
  binding: Binding;
  windowId: string;
  active: boolean;
  visible: boolean;
  reconnect: () => void;
};

export function messageOf(error: unknown) {
  if (typeof error === 'object' && error && 'message' in error) return String(error.message);
  return String(error);
}

const stages = { engine: 'Docker 엔진 확인 중', image: '이미지 준비 중', workspace: '워크스페이스 여는 중' };
type Progress = { workspaceId: WorkspaceId; stage: keyof typeof stages };
type Notice = { workspaceId: WorkspaceId; message: string; retry?: () => void };

export function useRuntime(session: DesktopSession, native: boolean) {
  const [bindings, setBindings] = useState<Partial<Record<WorkspaceId, Binding>>>({});
  const [notice, setNotice] = useState<Notice | null>(null);
  const latest = useRef(0);

  function dismiss() {
    latest.current++;
    setNotice(null);
  }

  async function prepare(workspaceId: WorkspaceId, ready: () => void) {
    const request = ++latest.current;
    if (!native) { ready(); return; }
    setNotice({ workspaceId, message: stages.engine });
    try {
      const binding = await invoke<Binding>('prepare_workspace', { workspaceId });
      if (request !== latest.current) return;
      setBindings(old => ({ ...old, [workspaceId]: binding }));
      setNotice(null);
      ready();
    } catch (error) {
      if (request !== latest.current) return;
      setNotice({ workspaceId, message: messageOf(error), retry: () => void prepare(workspaceId, ready) });
    }
  }

  useEffect(() => {
    if (!native) return;
    const progress = listen<Progress>('workspace-progress', ({ payload }) => {
      setNotice(old => old && !old.retry && old.workspaceId === payload.workspaceId
        ? { ...old, message: stages[payload.stage] } : old);
    });
    const { desktop } = session.read();
    const current = desktop.activeWorkspaceId;
    if (desktop.workspaces[current].windowsBackToFront.some(w => w.app === 'files' || w.app === 'terminal')) {
      void prepare(current, () => {});
    }
    return () => { latest.current++; void progress.then(unlisten => unlisten()); };
  }, [native, session]);

  return { bindings, notice, dismiss, prepare };
}
