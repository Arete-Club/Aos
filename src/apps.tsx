import { Aperture, Compass, FilePenLine, FolderOpen, Layers2, Settings2, SquareTerminal } from 'lucide-react';
import { wallpapers, workspaceNames, type AppKind, type Wallpaper, type WorkspaceId } from './desktop';

export const appInfo = {
  files: { title: '파일', icon: FolderOpen },
  browser: { title: '브라우저', icon: Compass },
  terminal: { title: '터미널', icon: SquareTerminal },
  editor: { title: '편집기', icon: FilePenLine },
  assistant: { title: '어시스턴트', icon: Aperture },
  settings: { title: '시스템 설정', icon: Settings2 },
};

export function AppIcon({ app }: { app: AppKind }) {
  const Icon = appInfo[app].icon;
  return <span aria-hidden="true" className={'app-icon icon-' + app}><Icon strokeWidth={1.8} /></span>;
}

export function WorkspaceFolder({ id }: { id: WorkspaceId }) {
  return <span aria-hidden="true" className={'folder-art folder-' + id}><i /><Layers2 /></span>;
}

const unavailable = {
  browser: '웹 탐색 기능은 아직 연결되지 않았습니다.',
  files: '워크스페이스 파일을 보려면 Mac에서 Aos를 열어 주세요.',
  terminal: 'Docker 터미널을 사용하려면 Mac에서 Aos를 열어 주세요.',
  editor: '문서 편집 기능은 아직 연결되지 않았습니다.',
  assistant: 'AI 세션이 아직 연결되지 않았습니다.',
};

type Props = { app: AppKind; workspace: WorkspaceId; wallpaper: Wallpaper; native: boolean;
  setWallpaper: (wallpaper: Wallpaper) => void };

export function AppContent({ app, workspace, wallpaper, native, setWallpaper }: Props) {
  if (app === 'settings') return <div className="settings-content">
    <h2>배경화면</h2><div className="wallpaper-list">{(Object.keys(wallpapers) as Wallpaper[]).map(key =>
      <button key={key} aria-pressed={key === wallpaper} onClick={() => setWallpaper(key)}>
        <span className={'swatch bg-' + key} /><span>{wallpapers[key]}</span>
      </button>)}</div>
    <p className="settings-note">{native ? '배경화면과 창 배치를 이 Mac에 저장합니다.' : '웹 미리보기에서는 현재 페이지를 닫으면 배치가 초기화됩니다.'}</p>
  </div>;
  return <div className={'app-empty empty-' + app}><AppIcon app={app} /><h2>{appInfo[app].title}</h2>
    <p>{unavailable[app]}</p><small><Layers2 size={13} />{workspaceNames[workspace]}</small></div>;
}
