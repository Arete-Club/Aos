import { transition, type Action, type Desktop, type WorkspaceId, type WorkspaceLayout, type Wallpaper } from './desktop';

export type LayoutChange = {
  revision: number; workspaceId: WorkspaceId; layout: WorkspaceLayout; wallpaper: Wallpaper;
};

export class DesktopSession {
  private listeners = new Set<() => void>();
  private pending = new Map<WorkspaceId, LayoutChange>();
  private writing?: Promise<void>;
  private snapshot: { desktop: Desktop; error: string | null };

  constructor(desktop: Desktop, private write: (change: LayoutChange) => Promise<void>) {
    this.snapshot = { desktop, error: null };
  }

  read = () => this.snapshot;
  subscribe = (listener: () => void) => {
    this.listeners.add(listener);
    return () => { this.listeners.delete(listener); };
  };

  private publish(desktop: Desktop, error: string | null) {
    this.snapshot = { desktop, error };
    for (const listener of this.listeners) listener();
  }

  dispatch = (action: Action) => {
    const next = transition(this.snapshot.desktop, action);
    if (next === this.snapshot.desktop) return;
    const id = next.activeWorkspaceId;
    this.pending.set(id, { workspaceId: id, layout: next.workspaces[id],
      revision: next.revision, wallpaper: next.wallpaper });
    this.publish(next, this.snapshot.error);
    void this.flush().catch(() => { /* The desktop displays the save error. */ });
  };

  flush = (): Promise<void> => {
    if (!this.writing) {
      this.writing = this.drain().finally(() => { this.writing = undefined; });
    }
    return this.writing;
  };

  private async drain() {
    try {
      while (this.pending.size) {
        const [id, change] = this.pending.entries().next().value!;
        await this.write(change);
        if (this.pending.get(id) === change) this.pending.delete(id);
      }
      if (this.snapshot.error) this.publish(this.snapshot.desktop, null);
    } catch (error) {
      this.publish(this.snapshot.desktop, String(error));
      throw error;
    }
  }
}
