import test from 'node:test';
import assert from 'node:assert/strict';
import { fit, initialDesktop, transition, type Action, type AppKind } from '../src/desktop';
import { DesktopSession, type LayoutChange } from '../src/session';

const area = { width: 1120, height: 700 };
const open = (app: AppKind): Action => ({ type: 'open', app, area });
const before = (...actions: Action[]) => actions.reduce(transition, initialDesktop());

test('focus raises one window and ignores ids from another workspace', () => {
  const state = before(open('files'), open('editor'), { type: 'focus', id: 'studio:files' });
  const layout = state.workspaces.studio;
  assert.deepEqual(layout.windowsBackToFront.map(w => w.app), ['editor', 'files']);
  assert.equal(layout.focusedWindowId, 'studio:files');
  assert.equal(transition(state, { type: 'close', id: 'library:files' }), state);
});

test('minimized maximized window restores to its original normal bounds', () => {
  const id = 'studio:files', bounds = { x: 70, y: 25, width: 499, height: 271 };
  const state = before(open('files'), { type: 'bounds', id, bounds },
    { type: 'maximize', id }, { type: 'minimize', id }, open('files'));
  const [window] = state.workspaces.studio.windowsBackToFront;
  assert.equal(window.minimized, false);
  assert.equal(window.sizeMode, 'maximized');
  const restored = transition(state, { type: 'maximize', id }).workspaces.studio.windowsBackToFront[0];
  assert.equal(restored.sizeMode, 'normal');
  assert.deepEqual(restored.normalBounds, bounds);
});

test('workspace switching restores layout and double click opens its own file window', () => {
  const state = before(open('assistant'), { type: 'switch', workspace: 'library', openFiles: true, area },
    { type: 'switch', workspace: 'studio', area });
  assert.equal(state.workspaces.studio.focusedWindowId, 'studio:assistant');
  assert.equal(state.workspaces.library.focusedWindowId, 'library:files');
});

test('closing front window skips minimized windows and falls back to desktop', () => {
  const state = before(open('files'), open('editor'), { type: 'minimize', id: 'studio:editor' },
    open('browser'), { type: 'close', id: 'studio:browser' });
  assert.equal(state.workspaces.studio.focusedWindowId, 'studio:files');
  const next = transition(state, { type: 'close', id: 'studio:files' });
  assert.equal(next.workspaces.studio.focusedWindowId, null);
});

test('smaller display keeps the visible window inside the working area', () => {
  assert.deepEqual(fit({ x: 840, y: 520, width: 640, height: 430 }, { width: 500, height: 320 }),
    { x: 0, y: 0, width: 500, height: 320 });
});

test('failed workspace write remains retryable while switching workspaces', async () => {
  const results: LayoutChange[] = [];
  let fail = true;
  const session = new DesktopSession(initialDesktop(), async change => {
    if (fail) throw new Error('disk full');
    results.push(change);
  });
  session.dispatch(open('editor'));
  await assert.rejects(session.flush(), /disk full/);
  assert.ok(session.read().error);
  fail = false;
  session.dispatch({ type: 'switch', workspace: 'library', openFiles: true, area });
  await session.flush();
  assert.deepEqual(results.map(c => c.workspaceId), ['studio', 'library']);
  assert.equal(session.read().error, null);
});
