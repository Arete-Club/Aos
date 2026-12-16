import { useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { Terminal } from '@xterm/xterm';
import { FitAddon } from '@xterm/addon-fit';
import '@xterm/xterm/css/xterm.css';
import { messageOf, type RuntimeProps } from './useRuntime';

export default function TerminalView({ binding, windowId, active, visible, reconnect }: RuntimeProps) {
  const host = useRef<HTMLDivElement>(null);
  const widget = useRef<Terminal | null>(null);
  const [ended, setEnded] = useState('');
  const [connected, setConnected] = useState(false);

  useEffect(() => {
    const element = host.current!;
    const terminal = new Terminal({
      allowProposedApi: false, scrollback: 2000, cursorBlink: true, fontSize: 13, lineHeight: 1.23,
      fontFamily: 'Menlo, Monaco, monospace', theme: { background: '#16232e', foreground: '#e8f1f5', cursor: '#a4e4d0' },
    });
    const fit = new FitAddon();
    terminal.loadAddon(fit);
    terminal.open(element);
    widget.current = terminal;
    const adjust = () => { if (element.clientWidth && element.clientHeight) fit.fit(); };
    adjust();
    const observer = new ResizeObserver(adjust);
    observer.observe(element);
    const scope = { workspaceId: binding.workspaceId, bindingId: binding.bindingId, windowId };
    const encoder = new TextEncoder();
    let disposed = false;
    let sessionId: string | undefined;
    let writes = Promise.resolve();

    function close() {
      const id = sessionId;
      sessionId = undefined;
      if (id) void invoke('close_terminal', { scope, sessionId: id }).catch(() => {});
    }

    function fail(reason: unknown) {
      close();
      if (!disposed) {
        setConnected(false);
        setEnded(messageOf(reason));
      }
    }

    function queue(command: string, args: Record<string, unknown>) {
      writes = writes.then(async () => {
        if (!disposed && sessionId) await invoke(command, { scope, sessionId, ...args });
      }).catch(fail);
    }

    terminal.onData(text => {
      if (!sessionId || !element.closest('[data-active="true"]')) return;
      const bytes = encoder.encode(text);
      for (let offset = 0; offset < bytes.length; offset += 16384) {
        queue('write_terminal', { data: Array.from(bytes.subarray(offset, offset + 16384)) });
      }
    });
    terminal.onResize(size => { if (sessionId) queue('resize_terminal', { size }); });

    async function connect() {
      sessionId = await invoke<string>('attach_terminal', {
        scope, size: { cols: terminal.cols, rows: terminal.rows },
      });
      if (disposed) { close(); return; }
      setConnected(true);
      queue('resize_terminal', { size: { cols: terminal.cols, rows: terminal.rows } });
      while (!disposed && sessionId) {
        const buffer = await invoke<ArrayBuffer>('read_terminal', { scope, sessionId });
        if (disposed || !sessionId) return;
        if (!buffer.byteLength) {
          sessionId = undefined;
          setConnected(false);
          setEnded('셸 연결이 종료되었습니다.');
          return;
        }
        await new Promise<void>(resolve => terminal.write(new Uint8Array(buffer), resolve));
      }
    }
    void connect().catch(fail);
    return () => {
      disposed = true;
      observer.disconnect();
      close();
      widget.current = null;
      terminal.dispose();
    };
  }, [binding.bindingId, binding.workspaceId, windowId]);

  useEffect(() => {
    if (!active || !visible || !connected) { widget.current?.blur(); return; }
    const frame = requestAnimationFrame(() => widget.current?.focus());
    return () => cancelAnimationFrame(frame);
  }, [active, visible, connected]);

  return <div className="terminal-view" onClick={() => widget.current?.focus()}>
    <div className="terminal-host" ref={host} />
    {!connected && <div className="shell-status" role="status">{ended || '셸 연결 중…'}
      {ended && <button onClick={reconnect}>다시 연결</button>}
    </div>}
  </div>;
}
