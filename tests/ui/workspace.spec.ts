import { expect, test, type Page } from '@playwright/test';
import { initialDesktop } from '../../src/desktop';

// Only UI tests fake IPC. The Rust docker_*_live tests exercise the real engine.
async function desktop(page: Page, mode: 'files' | 'retry' | 'race' | 'terminal') {
  await page.addInitScript(({ layout, mode }) => {
    const state = {
      attach: [] as string[], input: [] as string[], close: [] as string[],
      release: undefined as (() => void) | undefined,
    };
    let attempts = 0;
    const root: { name: string; kind: string; size: number }[] = [];
    function pause() {
      return new Promise<void>(resolve => { state.release = resolve; });
    }
    type Request = {
      workspaceId: string; scope: { workspaceId: string; bindingId: string; windowId: string };
      path: string[]; action: string; sessionId: string; data: number[];
    };
    Object.assign(window, { isTauri: true, qa: state, __TAURI_INTERNALS__: {
      metadata: { currentWindow: { label: 'main' } },
      transformCallback: () => 1,
      async invoke(cmd: string, args: Request) {
        if (cmd === 'load_desktop') return layout;
        if (cmd === 'prepare_workspace') {
          const { workspaceId } = args;
          if (mode === 'race' && workspaceId === 'library') await pause();
          if (mode === 'retry' && attempts++ < 2) {
            if (attempts === 1) throw { code: 'timeout', message: '엔진 시간 초과' };
            throw { code: 'image', message: '이미지 다운로드 실패' };
          }
          return { workspaceId, bindingId: workspaceId + '-binding', root: '/workspace' };
        }
        if (cmd === 'workspace_files') {
          const { action, path, scope } = args;
          if (scope.windowId !== scope.workspaceId + ':files' || scope.bindingId !== scope.workspaceId + '-binding') {
            throw Error('wrong scope');
          }
          if (action === 'directory') root.push({ name: path[0], kind: 'directory', size: 0 });
          if (action === 'list') {
            if (!path.length) return [...root];
            await pause();
            return [{ name: 'late.txt', kind: 'file', size: 0 }];
          }
        }
        if (cmd === 'attach_terminal') {
          state.attach.push(args.scope.windowId);
          return args.scope.workspaceId + '-' + state.attach.length;
        }
        if (cmd === 'read_terminal') return new Promise(() => {});
        if (cmd === 'write_terminal') state.input.push(args.sessionId + ':' + String.fromCharCode(...args.data));
        if (cmd === 'close_terminal') state.close.push(args.sessionId);
        return true;
      },
    } });
  }, { layout: initialDesktop(), mode });
  await page.goto('/');
}

type QA = Window & { qa: { attach: string[]; input: string[]; close: string[]; release?: () => void } };
async function finishDelayedRequest(page: Page) {
  await page.evaluate(async () => {
    (window as unknown as QA).qa.release!();
    await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
  });
}

test('failed workspace start keeps the previous desktop and allows retry', async ({ page }) => {
  await desktop(page, 'retry');
  await page.getByTitle('서재 열기').press('Enter');
  await expect(page.getByRole('alert')).toContainText('엔진 시간 초과');
  await expect(page.locator('.workspace-menu')).toContainText('작업실');
  await page.getByText('다시 시도').click();
  await expect(page.getByRole('alert')).toContainText('이미지 다운로드 실패');
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await page.getByText('다시 시도').click();
  await expect(page.locator('[data-window="library:files"]')).toContainText('/workspace');
  await expect(page.getByRole('alert')).toHaveCount(0);
});

test('an older preparation cannot switch away from the latest selection', async ({ page }) => {
  await desktop(page, 'race');
  await page.getByTitle('서재 열기').dblclick();
  await expect(page.locator('.runtime-notice')).toContainText('서재');
  await page.getByTitle('작업실 열기').dblclick();
  await expect(page.locator('[data-window="studio:files"]')).toBeVisible();
  await finishDelayedRequest(page);
  await expect(page.locator('.workspace-menu')).toContainText('작업실');
  await expect(page.locator('[data-window="library:files"]')).toHaveCount(0);
});

test('file manager ignores late directory results after returning to the root', async ({ page }) => {
  await desktop(page, 'files');
  await page.getByRole('navigation').getByRole('button', { name: '파일', exact: true }).click();
  await expect(page.getByText('비어 있는 폴더입니다.')).toBeVisible();
  await expect(page.getByLabel('상위 폴더')).toBeDisabled();
  await page.getByTitle('새 폴더').click();
  await page.getByLabel('새 폴더 이름').fill('공유 문서');
  await page.getByText('만들기').click();
  await page.locator('.entry').press('Enter');
  await expect(page.getByRole('status')).toContainText('불러오는 중');
  await page.getByLabel('상위 폴더').click();
  await expect(page.locator('.entry')).toHaveText('공유 문서');
  await finishDelayedRequest(page);
  await expect(page.locator('.entry')).toHaveText('공유 문서');
  await expect(page.getByLabel('상위 폴더')).toBeDisabled();
});

test('only the focused shell gets input and restoring a hidden terminal reuses its session', async ({ page }) => {
  await desktop(page, 'terminal');
  const terminal = page.getByRole('navigation').getByRole('button', { name: '터미널' });
  const type = async (id: string, key: string) => {
    await expect(page.locator('[data-window="' + id + ':terminal"] textarea')).toBeFocused();
    await page.keyboard.press(key);
  };
  await terminal.click();
  await type('studio', 'a');
  await page.getByLabel('터미널 최소화').click();
  await page.keyboard.press('x');
  await page.getByTitle('서재 열기').dblclick();
  await expect(page.locator('[data-window="library:files"]')).toBeVisible();
  await terminal.click();
  await type('library', 'b');
  await page.getByTitle('작업실 열기').dblclick();
  await expect(page.locator('[data-window="studio:files"]')).toBeVisible();
  await page.keyboard.press('y');
  await terminal.click();
  await type('studio', 'c');
  await page.getByRole('button', { name: '터미널 닫기' }).click();
  await expect.poll(() => page.evaluate(() => (window as unknown as QA).qa)).toEqual({
    attach: ['studio:terminal', 'library:terminal'],
    input: ['studio-1:a', 'library-2:b', 'studio-1:c'], close: ['studio-1'],
  });
});
