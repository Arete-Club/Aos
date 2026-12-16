import { useEffect, useRef, useState, type FormEvent } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { ArrowLeft, ArrowUp, ChevronRight, File, FilePlus2, Folder, FolderPlus, Link2, RotateCw, X } from 'lucide-react';
import { messageOf, type RuntimeProps } from './useRuntime';

type Entry = { name: string; kind: 'directory' | 'file' | 'link' | 'other'; size: number };
type Preview = { name: string; text: string; truncated: boolean };
type CreateKind = 'file' | 'directory';

function formatBytes(size: number) {
  if (size < 1024) return size + ' B';
  if (size < 1048576) return (size / 1024).toFixed(1) + ' KB';
  return (size / 1048576).toFixed(1) + ' MB';
}

export function Files({ binding, windowId, active, visible, reconnect }: RuntimeProps) {
  const [path, setPath] = useState<string[]>([]);
  const [entries, setEntries] = useState<Entry[]>([]);
  const [preview, setPreview] = useState<Preview | null>(null);
  const [creating, setCreating] = useState<CreateKind>();
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<{ message: string; disconnected: boolean }>();
  const [loading, setLoading] = useState(false);
  const revision = useRef(0);
  const scope = { workspaceId: binding.workspaceId, bindingId: binding.bindingId, windowId };

  function report(reason: unknown) {
    const code = (reason as { code?: string })?.code;
    setError({ message: messageOf(reason), disconnected: code === 'disconnected' || code === 'timeout' });
  }

  async function load(target: string[], file?: string) {
    const request = ++revision.current;
    setLoading(true);
    setError(undefined);
    if (target !== path || file !== preview?.name) {
      setPath(target);
      setPreview(null);
      setEntries([]);
    }
    try {
      if (file !== undefined) {
        const data = await invoke<Omit<Preview, 'name'>>('workspace_files', {
          scope, action: 'preview', path: [...target, file],
        });
        if (request === revision.current) setPreview({ ...data, name: file });
      } else {
        const items = await invoke<Entry[]>('workspace_files', { scope, action: 'list', path: target });
        if (request === revision.current) setEntries(items);
      }
    } catch (reason) {
      if (request === revision.current) report(reason);
    } finally {
      if (request === revision.current) setLoading(false);
    }
  }

  useEffect(() => () => { revision.current++; }, []);
  useEffect(() => {
    // Refocus refreshes the current view without interrupting a pending create.
    if (visible && (active || !revision.current) && !saving && !loading) void load(path, preview?.name);
  }, [active, visible]);

  function navigate(target: string[]) {
    setCreating(undefined);
    void load(target);
  }

  function select(item: Entry) {
    if (item.kind === 'directory') navigate([...path, item.name]);
    if (item.kind === 'file') { setCreating(undefined); void load(path, item.name); }
  }

  async function create(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!creating || saving) return;
    const name = String(new FormData(event.currentTarget).get('name'));
    const request = ++revision.current;
    setSaving(true);
    setError(undefined);
    try {
      await invoke('workspace_files', { scope, action: creating, path: [...path, name] });
      if (request === revision.current) navigate(path);
    } catch (reason) {
      if (request === revision.current) report(reason);
    } finally { setSaving(false); }
  }

  const label = creating === 'directory' ? '새 폴더' : '새 파일';
  const disabled = saving || loading;
  return <div className="files-view">
    <div className="file-toolbar">
      {preview
        ? <button aria-label="목록으로" onClick={() => navigate(path)}><ArrowLeft /></button>
        : <button aria-label="상위 폴더" disabled={!path.length || saving} onClick={() => navigate(path.slice(0, -1))}><ArrowUp /></button>}
      <div className="crumbs">
        <button disabled={saving} onClick={() => navigate([])}>{binding.root}</button>
        {path.map((name, index) => <span key={index}><ChevronRight />
          <button disabled={saving} onClick={() => navigate(path.slice(0, index + 1))}>{name}</button></span>)}
        {preview && <span><ChevronRight />{preview.name}</span>}
      </div>
      {!preview && <>
        <button aria-label="새 폴더" title="새 폴더" disabled={disabled} onClick={() => setCreating('directory')}><FolderPlus /></button>
        <button aria-label="새 파일" title="새 파일" disabled={disabled} onClick={() => setCreating('file')}><FilePlus2 /></button>
      </>}
      <button title="새로고침" aria-label="새로고침" disabled={disabled} onClick={() => void load(path, preview?.name)}>
        <RotateCw /></button>
    </div>
    {creating && <form key={creating} className="file-create" onSubmit={create}>
      <input aria-label={label + ' 이름'} autoFocus required name="name" placeholder={label + ' 이름'} disabled={saving}
        onKeyDown={e => { if (e.key === 'Escape') setCreating(undefined); }} />
      <button type="submit" disabled={saving}>만들기</button>
      <button type="button" aria-label="취소" disabled={saving} onClick={() => { setCreating(undefined); setError(undefined); }}><X /></button>
    </form>}
    {error && <div className="file-error" role="alert">{error.message}
      {error.disconnected && <button onClick={reconnect}>다시 연결</button>}
      {!error.disconnected && !creating && <button onClick={() => navigate(path)}>목록 보기</button>}
    </div>}
    {loading && !preview && !entries.length && <p className="files-hint" role="status">불러오는 중…</p>}
    {preview && <div className="file-preview">
      {preview.truncated && <small>처음 64 KiB만 표시합니다.</small>}
      <pre>{preview.text}</pre></div>}
    {!preview && !loading && !error && !entries.length && <div className="files-hint">
      <Folder size={35} strokeWidth={1.35} /><p>비어 있는 폴더입니다.</p></div>}
    {!preview && entries.length > 0 && <div className="file-list">
      {entries.map(item => {
        const Icon = item.kind === 'directory' ? Folder : item.kind === 'link' ? Link2 : File;
        return <button key={item.name} className={'entry entry-' + item.kind}
          disabled={saving || item.kind === 'link' || item.kind === 'other'}
          onDoubleClick={() => select(item)}
          onKeyDown={e => { if (e.key === 'Enter') select(item); }}>
          <Icon size={18} /><span>{item.name}</span>
          <small>{item.kind === 'file' ? formatBytes(item.size) : ''}</small>
        </button>;
      })}
    </div>}
  </div>;
}
