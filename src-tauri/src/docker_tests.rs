use super::*;
use std::future::Future;
use std::sync::Arc;

const STUDIO: Workspace = Workspace::Studio;
const LIBRARY: Workspace = Workspace::Library;

async fn live<F: Future<Output = ()> + Send + 'static>(test: impl FnOnce(Arc<Workspaces>) -> F) {
    let dir = tempfile::tempdir().unwrap();
    let workspaces = Arc::new(Workspaces::new(dir.path().to_owned()));
    let result = tokio::spawn(test(workspaces.clone())).await;
    for id in [STUDIO, LIBRARY] {
        if dir
            .path()
            .join(format!("docker-{}.json", id.key()))
            .exists()
        {
            let resources = Resources::load(dir.path(), id).unwrap();
            resources.cleanup().await.unwrap();
        }
    }
    result.unwrap();
}

fn scope(binding: &Binding, app: &str) -> Scope {
    Scope {
        workspace_id: binding.workspace_id,
        binding_id: binding.binding_id.clone(),
        window_id: format!("{}:{app}", binding.workspace_id.key()),
    }
}

#[test]
fn failed_prepare_is_shared_only_for_overlapping_requests() {
    for code in ["unavailable", "image", "conflict", "timeout"] {
        let mut flight = Preparation::<()>::default();
        let before = Instant::now();
        flight
            .finish(Err(Failure::new(code, "failure")))
            .unwrap_err();
        assert_eq!(flight.since(before).unwrap().unwrap_err().code, code);
        assert!(flight
            .since(Instant::now() + Duration::from_secs(1))
            .is_none());
        flight.finish(Ok(())).unwrap();
        assert!(flight.since(before).unwrap().is_ok());
    }
}

#[test]
fn phase_one_layout_remains_compatible_with_docker_identity() {
    let directory = tempfile::tempdir().unwrap();
    let saved = serde_json::json!({
        "desktop": {"revision": 3, "activeWorkspaceId": "studio", "wallpaper": "alpine",
            "workspaces": {
                "studio": {"workspaceId": "studio", "focusedWindowId": "studio:terminal",
                    "windowsBackToFront": [{
                        "id":"studio:terminal", "workspaceId":"studio", "app":"terminal",
                        "normalBounds":{"x":5.0,"y":8.0,"width":520.0,"height":360.0},
                        "sizeMode":"normal", "minimized":false
                    }]},
                "library": {"workspaceId":"library","focusedWindowId":null,"windowsBackToFront":[]}
            }},
        "revisions": {"studio":3,"library":0}
    });
    let path = directory.path().join("layout-v1.json");
    std::fs::write(&path, saved.to_string()).unwrap();
    let layout = crate::layout::Store::open(directory.path().into()).unwrap();
    Resources::load(directory.path(), STUDIO).unwrap();
    assert_eq!(
        serde_json::to_value(layout.desktop()).unwrap(),
        saved["desktop"]
    );
    assert_eq!(std::fs::read_to_string(path).unwrap(), saved.to_string());
}

#[test]
fn foreign_volumes_are_rejected() {
    let directory = tempfile::tempdir().unwrap();
    let resources = Resources::load(directory.path(), STUDIO).unwrap();
    let foreign = serde_json::json!({"Driver":"local", "Name":resources.volume, "Labels":{}});
    assert_eq!(
        resources.check_volume(&foreign).unwrap_err().code,
        "conflict"
    );
}

#[tokio::test]
#[ignore = "requires Docker Desktop"]
async fn docker_runtime_live_concurrent_start_and_resume() {
    live(|spaces| async move {
        let (a, b) = tokio::join!(
            spaces.prepare(STUDIO, |_| {}),
            spaces.prepare(STUDIO, |_| {})
        );
        let first = a.unwrap();
        assert_eq!(first.binding_id, b.unwrap().binding_id);
        let again = spaces.prepare(STUDIO, |_| {}).await.unwrap();
        assert_eq!(again.binding_id, first.binding_id);
        let resources = Resources::load(&spaces.directory, STUDIO).unwrap();
        let mut changed = inspect("container", &first.container)
            .await
            .unwrap()
            .unwrap();
        changed["HostConfig"]["NetworkMode"] = "bridge".into();
        assert_eq!(
            resources.check_container(&changed).unwrap_err().code,
            "conflict"
        );
        let state = run(&["exec", &first.container, "id", "-u"], 10)
            .await
            .unwrap();
        assert_eq!(state, "1000");
        run(&["stop", "-t", "2", &first.container], 15)
            .await
            .unwrap();
        let old = scope(&first, "files");
        assert_eq!(
            access(&spaces, &old, List, &[]).await.unwrap_err().code,
            "disconnected"
        );
        assert!(spaces.resolve(&old, "files").await.is_err());
        let resumed = spaces.prepare(STUDIO, |_| {}).await.unwrap();
        assert_eq!(first.container, resumed.container);
        assert_ne!(first.binding_id, resumed.binding_id);
        spaces.disconnect(&first).await;
        assert!(spaces
            .resolve(&scope(&resumed, "files"), "files")
            .await
            .is_ok());
        assert!(spaces
            .resolve(&scope(&first, "files"), "files")
            .await
            .is_err());
    })
    .await;
}

#[tokio::test]
#[ignore = "requires Docker Desktop"]
async fn docker_runtime_live_rebuild_and_detect_volume_loss() {
    live(|spaces| async move {
        let first = spaces.prepare(STUDIO, |_| {}).await.unwrap();
        run(&["exec", &first.container, "touch", "marker"], 10)
            .await
            .unwrap();
        run(&["container", "rm", "-f", &first.container], 20)
            .await
            .unwrap();
        let fresh = Workspaces::new(spaces.directory.clone());
        let next = fresh.prepare(STUDIO, |_| {}).await.unwrap();
        assert_ne!(next.container, first.container);
        run(
            &["exec", &next.container, "test", "-f", "/workspace/marker"],
            10,
        )
        .await
        .unwrap();
        Resources::load(&spaces.directory, STUDIO)
            .unwrap()
            .cleanup()
            .await
            .unwrap();
        assert_eq!(
            fresh.prepare(STUDIO, |_| {}).await.unwrap_err().code,
            "conflict"
        );
    })
    .await;
}

use crate::files::{access, FileAction::*};

#[tokio::test]
#[ignore = "requires Docker Desktop"]
async fn docker_files_live_create_preview_and_isolate() {
    live(|spaces| async move {
        let studio = spaces.prepare(STUDIO, |_| {}).await.unwrap();
        let library = spaces.prepare(LIBRARY, |_| {}).await.unwrap();
        let a = scope(&studio, "files");
        let b = scope(&library, "files");
        let folder = "가을 작업\n'\"";
        let path = [folder.to_owned(), "hello.txt".to_owned()];
        access(&spaces, &a, Directory, &path[..1]).await.unwrap();
        access(&spaces, &a, File, &path).await.unwrap();
        run(
            &[
                "exec",
                &studio.container,
                "python3",
                "-I",
                "-c",
                "import sys; open(sys.argv[1],'w').write('가'*30000)",
                &path.join("/"),
            ],
            10,
        )
        .await
        .unwrap();
        let duplicate = access(&spaces, &a, File, &path).await.unwrap_err();
        assert_eq!(duplicate.code, "duplicate");
        let list = access(&spaces, &a, List, &[]).await.unwrap();
        assert_eq!(list[0]["name"], folder);
        let preview = access(&spaces, &a, Preview, &path).await.unwrap();
        assert_eq!(preview["truncated"], true);
        assert_eq!(preview["text"], "가".repeat(65536 / 3));
        assert_eq!(
            access(&spaces, &b, List, &[]).await.unwrap(),
            serde_json::json!([])
        );
        let mut foreign = a.clone();
        foreign.window_id = b.window_id.clone();
        assert_eq!(
            access(&spaces, &foreign, List, &[]).await.unwrap_err().code,
            "permission"
        );
        foreign = b.clone();
        foreign.binding_id = a.binding_id.clone();
        assert_eq!(
            access(&spaces, &foreign, List, &[]).await.unwrap_err().code,
            "permission"
        );
        assert!(access(&spaces, &a, Preview, &["..".into(), "etc".into()])
            .await
            .is_err());
    })
    .await;
}

#[tokio::test]
#[ignore = "requires Docker Desktop"]
async fn docker_files_live_refuses_links_and_special_files() {
    live(|spaces| async move {
        let binding = spaces.prepare(STUDIO, |_| {}).await.unwrap();
        let files = scope(&binding, "files");
        let setup = "import os\n\
            os.symlink('/etc','outside')\n\
            os.symlink('/etc/hosts','link')\n\
            os.mkfifo('pipe')\n\
            open('raw','wb').write(b'a\\0b')";
        run(
            &["exec", &binding.container, "python3", "-I", "-c", setup],
            10,
        )
        .await
        .unwrap();
        for name in ["link", "pipe", "raw"] {
            assert_eq!(
                access(&spaces, &files, Preview, &[name.into()])
                    .await
                    .unwrap_err()
                    .code,
                "unsupported"
            );
        }
        assert!(access(&spaces, &files, List, &["outside".into()])
            .await
            .is_err());
        assert!(access(
            &spaces,
            &files,
            Preview,
            &["outside".into(), "hosts".into()]
        )
        .await
        .is_err());
        assert!(
            access(&spaces, &files, File, &["outside".into(), "new".into()])
                .await
                .is_err()
        );
    })
    .await;
}

use crate::terminal::{Size, Terminals};

async fn until(terms: &Terminals, scope: &Scope, id: &str, needle: &str) -> String {
    let mut all = Vec::new();
    let result = timeout(Duration::from_secs(8), async {
        loop {
            let bytes = terms.read(scope, id).await.unwrap();
            assert!(
                !bytes.is_empty(),
                "shell exited: {}",
                String::from_utf8_lossy(&all)
            );
            all.extend(bytes);
            if String::from_utf8_lossy(&all).contains(needle) {
                return;
            }
        }
    })
    .await;
    let output = String::from_utf8_lossy(&all).into_owned();
    assert!(result.is_ok(), "waiting for {needle:?}, got {output:?}");
    output
}

const SIZE: Size = Size { cols: 80, rows: 25 };

#[tokio::test]
#[ignore = "requires Docker Desktop"]
async fn docker_terminal_live_pty_and_file_exchange() {
    live(|spaces| async move {
        let a = spaces.prepare(STUDIO, |_| {}).await.unwrap();
        let b = spaces.prepare(LIBRARY, |_| {}).await.unwrap();
        let files = scope(&a, "files");
        let shell = scope(&a, "terminal");
        let other = scope(&b, "terminal");
        let terms = Terminals::default();
        let path = ["notes".into(), "README.txt".into()];
        access(&spaces, &files, Directory, &path[..1])
            .await
            .unwrap();
        let id = terms.attach(&spaces, &shell, SIZE).await.unwrap();
        until(&terms, &shell, &id, "$ ").await;
        terms.write(&shell, &id, b"pwd; stty size\n").await.unwrap();
        let initial = until(&terms, &shell, &id, "25 80").await;
        assert!(initial.contains("/workspace\r\n"));
        terms
            .resize(
                &shell,
                &id,
                Size {
                    cols: 113,
                    rows: 34,
                },
            )
            .await
            .unwrap();
        terms
            .write(&shell, &id, b"cd notes; stty size\n")
            .await
            .unwrap();
        until(&terms, &shell, &id, "34 113").await;
        let second = terms.attach(&spaces, &other, SIZE).await.unwrap();
        until(&terms, &other, &second, "$ ").await;
        assert!(terms.write(&other, &id, b"echo wrong\n").await.is_err());
        assert!(terms.read(&other, &id).await.is_err());
        assert!(terms.close(&other, &id).await.is_err());
        terms
            .write(
                &shell,
                &id,
                "printf '도커 연동' > README.txt; pwd\n".as_bytes(),
            )
            .await
            .unwrap();
        until(&terms, &shell, &id, "/workspace/notes\r\n").await;
        let preview = access(&spaces, &files, Preview, &path).await.unwrap();
        assert_eq!(preview["text"], "도커 연동");
        assert_eq!(
            access(&spaces, &scope(&b, "files"), List, &[])
                .await
                .unwrap(),
            serde_json::json!([])
        );
        terms.write(&shell, &id, b"sleep 30\n").await.unwrap();
        until(&terms, &shell, &id, "sleep 30").await;
        sleep(Duration::from_millis(100)).await;
        terms.write(&shell, &id, &[3]).await.unwrap();
        terms.write(&shell, &id, b"pwd\n").await.unwrap();
        until(&terms, &shell, &id, "/workspace/notes\r\n").await;
        terms.shutdown();
        timeout(Duration::from_secs(5), async {
            while !terms.read(&shell, &id).await.unwrap().is_empty() {}
            while !terms.read(&other, &second).await.unwrap().is_empty() {}
        })
        .await
        .unwrap();
        let processes = run(&["top", &a.container, "-eo", "pid,comm"], 10)
            .await
            .unwrap();
        assert!(processes.contains("sleep"));
        assert!(
            !processes
                .lines()
                .any(|p| matches!(p.split_whitespace().last(), Some("sh" | "python3"))),
            "orphaned PTY: {processes}"
        );
        run(&["stop", "-t", "2", &a.container], 15).await.unwrap();
        let restored = spaces.prepare(STUDIO, |_| {}).await.unwrap();
        assert_eq!(
            access(&spaces, &scope(&restored, "files"), Preview, &path)
                .await
                .unwrap()["text"],
            "도커 연동"
        );
    })
    .await;
}

#[tokio::test]
#[ignore = "requires Docker Desktop"]
async fn docker_terminal_live_close_reopen_and_stop() {
    live(|spaces| async move {
        let binding = spaces.prepare(STUDIO, |_| {}).await.unwrap();
        let shell = scope(&binding, "terminal");
        let terms = Terminals::default();
        let first = terms.attach(&spaces, &shell, SIZE).await.unwrap();
        until(&terms, &shell, &first, "$ ").await;
        terms.close(&shell, &first).await.unwrap();
        assert!(terms.write(&shell, &first, b"pwd\n").await.is_err());
        let next = terms.attach(&spaces, &shell, SIZE).await.unwrap();
        assert_ne!(first, next);
        until(&terms, &shell, &next, "$ ").await;
        terms.write(&shell, &next, b"exit\n").await.unwrap();
        timeout(Duration::from_secs(5), async {
            while !terms.read(&shell, &next).await.unwrap().is_empty() {}
        })
        .await
        .unwrap();
        let third = terms.attach(&spaces, &shell, SIZE).await.unwrap();
        until(&terms, &shell, &third, "$ ").await;
        run(&["stop", "-t", "2", &binding.container], 15)
            .await
            .unwrap();
        timeout(Duration::from_secs(5), async {
            while !terms.read(&shell, &third).await.unwrap().is_empty() {}
        })
        .await
        .unwrap();
        terms.shutdown();
    })
    .await;
}
