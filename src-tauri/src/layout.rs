use fs2::FileExt;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Workspace {
    Studio,
    Library,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum App {
    Files,
    Browser,
    Terminal,
    Editor,
    Assistant,
    Settings,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Wallpaper {
    Alpine,
    Tide,
    Dusk,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum SizeMode {
    Normal,
    Maximized,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Bounds {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Window {
    id: String,
    workspace_id: Workspace,
    app: App,
    normal_bounds: Bounds,
    size_mode: SizeMode,
    minimized: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Layout {
    workspace_id: Workspace,
    windows_back_to_front: Vec<Window>,
    focused_window_id: Option<String>,
}

impl Layout {
    fn empty(workspace_id: Workspace) -> Self {
        Self {
            workspace_id,
            windows_back_to_front: Vec::new(),
            focused_window_id: None,
        }
    }

    fn validate(&self, owner: Workspace) -> Result<(), String> {
        if self.workspace_id != owner || self.windows_back_to_front.len() > 6 {
            return Err("워크스페이스 배치가 올바르지 않습니다.".into());
        }
        let mut ids = HashSet::new();
        for w in &self.windows_back_to_front {
            let expected = format!("{:?}:{:?}", owner, w.app).to_ascii_lowercase();
            let b = &w.normal_bounds;
            if w.workspace_id != owner || w.id != expected || !ids.insert(&w.id) {
                return Err("창이 해당 워크스페이스에 속하지 않거나 중복됩니다.".into());
            }
            if [b.x, b.y, b.width, b.height].iter().any(|v| !v.is_finite())
                || b.width <= 0.0
                || b.height <= 0.0
            {
                return Err("창 크기가 올바르지 않습니다.".into());
            }
        }
        let front = self
            .windows_back_to_front
            .iter()
            .rev()
            .find(|w| !w.minimized);
        if self
            .focused_window_id
            .as_ref()
            .is_some_and(|id| front.map(|w| &w.id) != Some(id))
        {
            return Err("포커스를 받을 수 없는 창입니다.".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Desktop {
    revision: u64,
    active_workspace_id: Workspace,
    wallpaper: Wallpaper,
    workspaces: BTreeMap<Workspace, Layout>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    revision: u64,
    workspace_id: Workspace,
    layout: Layout,
    wallpaper: Wallpaper,
}

#[derive(Clone, Serialize, Deserialize)]
struct Saved {
    desktop: Desktop,
    revisions: BTreeMap<Workspace, u64>,
}

const WORKSPACES: [Workspace; 2] = [Workspace::Studio, Workspace::Library];

impl Default for Saved {
    fn default() -> Self {
        Self {
            desktop: Desktop {
                revision: 0,
                active_workspace_id: Workspace::Studio,
                wallpaper: Wallpaper::Alpine,
                workspaces: WORKSPACES.map(|id| (id, Layout::empty(id))).into(),
            },
            revisions: WORKSPACES.map(|id| (id, 0)).into(),
        }
    }
}

pub struct Store {
    saved: Saved,
    directory: PathBuf,
    _lock: File,
}

impl Store {
    pub fn open(directory: PathBuf) -> Result<Self, String> {
        fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(directory.join("layout.lock"))
            .map_err(|e| e.to_string())?;
        lock.try_lock_exclusive()
            .map_err(|e| format!("배치 저장소를 열 수 없습니다. {e}"))?;
        let saved: Saved = match fs::read(directory.join("layout-v1.json")) {
            Ok(data) => serde_json::from_slice(&data).map_err(|e| e.to_string())?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Saved::default(),
            Err(e) => return Err(e.to_string()),
        };
        for id in WORKSPACES {
            saved
                .desktop
                .workspaces
                .get(&id)
                .ok_or("워크스페이스 배치 누락")?
                .validate(id)?;
            if saved
                .revisions
                .get(&id)
                .is_none_or(|r| *r > saved.desktop.revision)
            {
                return Err("배치 저장 순서가 올바르지 않습니다.".into());
            }
        }
        Ok(Self {
            saved,
            directory,
            _lock: lock,
        })
    }

    pub fn desktop(&self) -> &Desktop {
        &self.saved.desktop
    }

    pub fn apply(&mut self, change: Change) -> Result<(), String> {
        let id = change.workspace_id;
        change.layout.validate(id)?;
        if change.revision <= self.saved.revisions[&id] {
            return Ok(());
        }
        let mut next = self.saved.clone();
        next.revisions.insert(id, change.revision);
        next.desktop.workspaces.insert(id, change.layout);
        if change.revision > next.desktop.revision {
            next.desktop.revision = change.revision;
            next.desktop.active_workspace_id = id;
            next.desktop.wallpaper = change.wallpaper;
        }
        let mut file =
            tempfile::NamedTempFile::new_in(&self.directory).map_err(|e| e.to_string())?;
        serde_json::to_writer(&mut file, &next).map_err(|e| e.to_string())?;
        file.as_file().sync_all().map_err(|e| e.to_string())?;
        file.persist(self.directory.join("layout-v1.json"))
            .map_err(|e| e.to_string())?;
        self.saved = next;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn change(owner: &str, app: &str, revision: u64) -> Change {
        let id = format!("{owner}:{app}");
        serde_json::from_value(json!({
            "revision": revision, "workspaceId": owner, "wallpaper": "tide",
            "layout": {"workspaceId": owner, "focusedWindowId": id,
                "windowsBackToFront": [{"id": id, "workspaceId": owner, "app": app,
                    "normalBounds": {"x": 30, "y": 45, "width": 510, "height": 320},
                    "sizeMode": "maximized", "minimized": false}]}
        }))
        .unwrap()
    }

    #[test]
    fn persists_layout_and_preferences_across_restart() {
        let root = tempfile::tempdir().unwrap();
        let open = || Store::open(root.path().into()).unwrap();
        let mut first = open();
        first.apply(change("studio", "files", 1)).unwrap();
        first.apply(change("library", "settings", 2)).unwrap();
        let expected = serde_json::to_value(first.desktop()).unwrap();
        drop(first);
        assert_eq!(serde_json::to_value(open().desktop()).unwrap(), expected);
    }

    #[test]
    fn delayed_saves_preserve_latest_layout_and_other_workspace() {
        let root = tempfile::tempdir().unwrap();
        let mut store = Store::open(root.path().into()).unwrap();
        store.apply(change("studio", "editor", 5)).unwrap();
        store.apply(change("library", "browser", 3)).unwrap();
        store.apply(change("studio", "files", 1)).unwrap();
        assert_eq!(store.desktop().revision, 5);
        assert_eq!(store.desktop().active_workspace_id, Workspace::Studio);
        assert_eq!(
            store.desktop().workspaces[&Workspace::Studio]
                .focused_window_id
                .as_deref(),
            Some("studio:editor")
        );
        assert_eq!(
            store.desktop().workspaces[&Workspace::Library]
                .focused_window_id
                .as_deref(),
            Some("library:browser")
        );
    }

    #[test]
    fn rejects_foreign_window_and_invalid_focus_without_mutation() {
        let root = tempfile::tempdir().unwrap();
        let mut store = Store::open(root.path().into()).unwrap();
        store.apply(change("studio", "editor", 1)).unwrap();
        let disk = root.path().join("layout-v1.json");
        let before = fs::read(&disk).unwrap();
        let mut foreign = change("library", "files", 2);
        foreign.layout.windows_back_to_front[0].workspace_id = Workspace::Studio;
        assert!(store.apply(foreign).is_err());
        let mut invalid = change("library", "files", 3);
        invalid.layout.windows_back_to_front[0].minimized = true;
        assert!(store.apply(invalid).is_err());
        assert_eq!(fs::read(disk).unwrap(), before);
        assert_eq!(store.desktop().revision, 1);
    }

    #[test]
    fn failed_write_can_be_retried_and_second_writer_cannot_open_store() {
        let root = tempfile::tempdir().unwrap();
        let mut store = Store::open(root.path().into()).unwrap();
        assert!(Store::open(root.path().into()).is_err());
        let path = root.path().join("layout-v1.json");
        fs::create_dir(&path).unwrap();
        assert!(store.apply(change("studio", "terminal", 1)).is_err());
        assert_eq!(store.desktop().revision, 0);
        fs::remove_dir(path).unwrap();
        store.apply(change("studio", "terminal", 1)).unwrap();
        assert_eq!(store.desktop().revision, 1);
    }
}
