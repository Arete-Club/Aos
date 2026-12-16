use crate::docker::{docker, Binding, Failure, Scope, Workspaces, ROOT};
use crate::layout::Workspace;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;
use tauri::{ipc::Response, State, WebviewWindow};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::{Child, ChildStdin, ChildStdout};
use tokio::sync::Mutex;
use tokio::time::timeout;
use uuid::Uuid;

#[derive(Deserialize, Clone, Copy)]
pub struct Size {
    pub cols: u16,
    pub rows: u16,
}

impl Size {
    fn validate(self) -> Result<(), Failure> {
        if self.cols == 0 || self.rows == 0 {
            return Err(Failure::new("size", "터미널 크기를 확인해 주세요."));
        }
        Ok(())
    }
}

struct Shell {
    id: String,
    binding: Binding,
    child: Mutex<Child>,
    input: Mutex<Option<ChildStdin>>,
    output: Mutex<ChildStdout>,
}

impl Shell {
    fn spawn(binding: Binding, size: Size) -> Result<Self, Failure> {
        size.validate()?;
        let mut child = docker()
            .args([
                "exec",
                "-i",
                "--workdir",
                ROOT,
                &binding.container,
                "python3",
                "-I",
                "-u",
                "-B",
                "-c",
                include_str!("terminal.py"),
                &size.cols.to_string(),
                &size.rows.to_string(),
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| Failure::disconnected())?;
        Ok(Self {
            id: Uuid::new_v4().to_string(),
            binding,
            input: Mutex::new(child.stdin.take()),
            output: Mutex::new(child.stdout.take().expect("piped Docker stdout")),
            child: Mutex::new(child),
        })
    }

    async fn send(&self, frame: &[u8]) -> Result<(), Failure> {
        let mut guard = self.input.lock().await;
        let input = guard.as_mut().ok_or_else(Failure::disconnected)?;
        if !matches!(
            timeout(Duration::from_secs(5), input.write_all(frame)).await,
            Ok(Ok(()))
        ) {
            guard.take();
            return Err(Failure::disconnected());
        }
        Ok(())
    }

    async fn close(&self) {
        self.input.lock().await.take();
        let mut child = self.child.lock().await;
        if timeout(Duration::from_secs(2), child.wait()).await.is_err() {
            let _ = child.start_kill();
        }
    }
}

#[derive(Default)]
pub struct Terminals(Mutex<BTreeMap<Workspace, Arc<Shell>>>);

impl Terminals {
    pub async fn attach(
        &self,
        spaces: &Workspaces,
        scope: &Scope,
        size: Size,
    ) -> Result<String, Failure> {
        let binding = spaces.resolve(scope, "terminal").await?;
        let shell = Arc::new(Shell::spawn(binding, size)?);
        let old = self
            .0
            .lock()
            .await
            .insert(scope.workspace_id, shell.clone());
        if let Some(old) = old {
            old.close().await;
        }
        Ok(shell.id.clone())
    }

    async fn get(&self, scope: &Scope, id: &str) -> Result<Arc<Shell>, Failure> {
        let shells = self.0.lock().await;
        let shell = shells
            .get(&scope.workspace_id)
            .filter(|s| s.id == id)
            .ok_or_else(Failure::disconnected)?;
        shell.binding.authorize(scope, "terminal")?;
        Ok(shell.clone())
    }

    // A single outstanding read applies backpressure when the webview cannot paint fast enough.
    pub async fn read(&self, scope: &Scope, id: &str) -> Result<Vec<u8>, Failure> {
        let shell = self.get(scope, id).await?;
        let mut data = vec![0; 16384];
        let count = shell
            .output
            .lock()
            .await
            .read(&mut data)
            .await
            .map_err(|_| Failure::disconnected())?;
        data.truncate(count);
        if count == 0 {
            self.close(scope, id).await?;
        }
        Ok(data)
    }

    pub async fn write(&self, scope: &Scope, id: &str, data: &[u8]) -> Result<(), Failure> {
        if data.len() > 65536 {
            return Err(Failure::new("size", "터미널 입력이 너무 깁니다."));
        }
        let mut frame = vec![b'D'];
        frame.extend_from_slice(&(data.len() as u32).to_be_bytes());
        frame.extend_from_slice(data);
        self.get(scope, id).await?.send(&frame).await
    }

    pub async fn resize(&self, scope: &Scope, id: &str, size: Size) -> Result<(), Failure> {
        size.validate()?;
        let mut frame = vec![b'R'];
        frame.extend_from_slice(&size.cols.to_be_bytes());
        frame.extend_from_slice(&size.rows.to_be_bytes());
        self.get(scope, id).await?.send(&frame).await
    }

    pub async fn close(&self, scope: &Scope, id: &str) -> Result<(), Failure> {
        let shell = {
            let mut shells = self.0.lock().await;
            let Some(shell) = shells.get(&scope.workspace_id) else {
                return Ok(());
            };
            shell.binding.authorize(scope, "terminal")?;
            if shell.id != id {
                return Err(Failure::disconnected());
            }
            shells.remove(&scope.workspace_id).unwrap()
        };
        shell.close().await;
        Ok(())
    }

    // At RunEvent::Exit the webview and its pending reads may already be gone.
    // Closing stdin sends EOF to each PTY bridge. Never wait on Tokio on the
    // macOS event loop. The OS also closes any pipe still held by a writer.
    pub fn shutdown(&self) {
        if let Ok(shells) = self.0.try_lock() {
            for shell in shells.values() {
                if let Ok(mut input) = shell.input.try_lock() {
                    input.take();
                }
            }
        }
    }
}

fn check(window: &WebviewWindow) -> Result<(), Failure> {
    crate::desktop_only(window).map_err(|message| Failure::new("permission", message))
}

#[tauri::command]
pub async fn attach_terminal(
    window: WebviewWindow,
    spaces: State<'_, Workspaces>,
    terminals: State<'_, Terminals>,
    scope: Scope,
    size: Size,
) -> Result<String, Failure> {
    check(&window)?;
    terminals.attach(&spaces, &scope, size).await
}

#[tauri::command]
pub async fn read_terminal(
    window: WebviewWindow,
    terminals: State<'_, Terminals>,
    scope: Scope,
    session_id: String,
) -> Result<Response, Failure> {
    check(&window)?;
    terminals.read(&scope, &session_id).await.map(Response::new)
}

#[tauri::command]
pub async fn write_terminal(
    window: WebviewWindow,
    terminals: State<'_, Terminals>,
    scope: Scope,
    session_id: String,
    data: Vec<u8>,
) -> Result<(), Failure> {
    check(&window)?;
    terminals.write(&scope, &session_id, &data).await
}

#[tauri::command]
pub async fn resize_terminal(
    window: WebviewWindow,
    terminals: State<'_, Terminals>,
    scope: Scope,
    session_id: String,
    size: Size,
) -> Result<(), Failure> {
    check(&window)?;
    terminals.resize(&scope, &session_id, size).await
}

#[tauri::command]
pub async fn close_terminal(
    window: WebviewWindow,
    terminals: State<'_, Terminals>,
    scope: Scope,
    session_id: String,
) -> Result<(), Failure> {
    check(&window)?;
    terminals.close(&scope, &session_id).await
}
