use crate::layout::Workspace;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};
use std::time::{Duration, Instant};
use tokio::process::Command;
use tokio::sync::Mutex;
use tokio::time::{sleep, timeout};
use uuid::Uuid;

const CLI: &str = "/Applications/Docker.app/Contents/Resources/bin/docker";
const IMAGE: &str =
    "python@sha256:168d3a5d10f2152f8e8d77b6843ac82c22a846cfefeef7afdf9aa630404e82a7";
const LABEL: &str = "club.arete.aos.owner";
const USER: &str = "1000:1000";
pub const ROOT: &str = "/workspace";

impl Workspace {
    pub fn key(self) -> &'static str {
        match self {
            Self::Studio => "studio",
            Self::Library => "library",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Failure {
    pub code: &'static str,
    pub message: String,
}

impl Failure {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    pub fn disconnected() -> Self {
        Self::new(
            "disconnected",
            "작업 공간 연결이 끊겼습니다. 다시 연결해 주세요.",
        )
    }

    fn conflict() -> Self {
        Self::new("conflict", "저장된 Docker 볼륨 또는 컨테이너의 소유권과 설정을 확인할 수 없습니다. Docker Desktop에서 기존 리소스를 확인해 주세요.")
    }
}

type Result<T> = std::result::Result<T, Failure>;

#[derive(Clone, Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Binding {
    pub workspace_id: Workspace,
    pub binding_id: String,
    pub root: &'static str,
    #[serde(skip)]
    pub container: String,
    #[serde(skip)]
    started_at: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Scope {
    pub workspace_id: Workspace,
    pub binding_id: String,
    pub window_id: String,
}

impl Binding {
    pub fn authorize(&self, scope: &Scope, app: &str) -> Result<()> {
        if scope.workspace_id != self.workspace_id
            || scope.binding_id != self.binding_id
            || scope.window_id != format!("{}:{app}", self.workspace_id.key())
        {
            return Err(Failure::new(
                "permission",
                "이 창에서는 해당 작업 공간에 접근할 수 없습니다.",
            ));
        }
        Ok(())
    }
}

pub fn docker() -> Command {
    let mut cmd = Command::new(CLI);
    // Finder launches with a minimal PATH. Pin the engine even if the shell has a remote context.
    let home = std::env::home_dir().expect("macOS home directory");
    cmd.env_remove("DOCKER_CONTEXT")
        .env_remove("DOCKER_HOST")
        .env_remove("DOCKER_TLS_VERIFY")
        .env_remove("DOCKER_CERT_PATH")
        .env(
            "PATH",
            "/Applications/Docker.app/Contents/Resources/bin:/usr/local/bin:/usr/bin:/bin",
        )
        .args([
            "--host",
            &format!("unix://{}/.docker/run/docker.sock", home.display()),
        ])
        .stdin(Stdio::null())
        .kill_on_drop(true);
    cmd
}

async fn output(args: &[&str], seconds: u64) -> Result<Output> {
    timeout(Duration::from_secs(seconds), docker().args(args).output())
        .await
        .map_err(|_| Failure::new("timeout", "Docker 응답 시간이 초과되었습니다."))?
        .map_err(|_| {
            Failure::new(
                "unavailable",
                "Docker Desktop 설치와 실행 권한을 확인해 주세요.",
            )
        })
}

pub(crate) async fn run(args: &[&str], seconds: u64) -> Result<String> {
    let result = output(args, seconds).await?;
    if !result.status.success() {
        let reason = String::from_utf8_lossy(&result.stderr);
        let detail = reason.trim().chars().take(350).collect::<String>();
        return Err(Failure::new(
            "disconnected",
            format!(
                "Docker {} 작업에 실패했습니다 ({}). {detail}",
                args[0], result.status
            ),
        ));
    }
    Ok(String::from_utf8_lossy(&result.stdout).trim().into())
}

async fn inspect(kind: &str, name: &str) -> Result<Option<Value>> {
    let result = output(&[kind, "inspect", name], 10).await?;
    if !result.status.success() {
        let message = String::from_utf8_lossy(&result.stderr).to_lowercase();
        if [
            "no such container",
            "no such volume",
            "no such image",
            "no such object",
        ]
        .iter()
        .any(|s| message.contains(s))
        {
            return Ok(None);
        }
        return Err(Failure::disconnected());
    }
    let objects: Vec<Value> =
        serde_json::from_slice(&result.stdout).map_err(|_| Failure::conflict())?;
    objects
        .into_iter()
        .next()
        .map(Some)
        .ok_or_else(Failure::conflict)
}

async fn engine_ready() -> bool {
    run(&["version", "--format", "{{.Server.Os}}"], 4)
        .await
        .is_ok_and(|os| os == "linux")
}

async fn ensure_engine() -> Result<()> {
    timeout(Duration::from_secs(90), async {
        if engine_ready().await {
            return Ok(());
        }
        let status = Command::new(CLI)
            .args(["desktop", "start", "--detach"])
            .env_remove("DOCKER_HOST")
            .env_remove("DOCKER_CONTEXT")
            .kill_on_drop(true)
            .output()
            .await;
        if !status.is_ok_and(|out| out.status.success()) {
            return Err(Failure::new(
                "unavailable",
                "Docker Desktop을 시작할 수 없습니다. 앱을 열어 상태를 확인해 주세요.",
            ));
        }
        loop {
            sleep(Duration::from_secs(1)).await;
            if engine_ready().await {
                return Ok(());
            }
        }
    })
    .await
    .map_err(|_| Failure::new("timeout", "90초 동안 Docker 엔진이 응답하지 않았습니다."))?
}

async fn ensure_image() -> Result<()> {
    if inspect("image", IMAGE).await?.is_none() {
        run(&["pull", IMAGE], 240).await.map_err(|error| {
            Failure::new(
                "image",
                format!("Python 이미지 다운로드에 실패했습니다. {}", error.message),
            )
        })?;
    }
    Ok(())
}

#[derive(Serialize, Deserialize, Debug)]
struct Identity {
    owner: Uuid,
    initialized: bool,
}

impl Identity {
    fn save(&self, path: &Path) -> Result<()> {
        let error = || Failure::new("permission", "워크스페이스 소유 정보를 저장할 수 없습니다.");
        let mut tmp =
            tempfile::NamedTempFile::new_in(path.parent().unwrap()).map_err(|_| error())?;
        serde_json::to_writer(&mut tmp, self).map_err(|_| error())?;
        tmp.as_file().sync_all().map_err(|_| error())?;
        tmp.persist(path).map_err(|_| error())?;
        Ok(())
    }

    fn load(path: &Path) -> Result<Self> {
        match std::fs::read(path) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|_| Failure::conflict()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let id = Self {
                    owner: Uuid::new_v4(),
                    initialized: false,
                };
                id.save(path)?;
                Ok(id)
            }
            Err(_) => Err(Failure::conflict()),
        }
    }
}

pub struct Resources {
    pub name: String,
    pub volume: String,
    pub owner: String,
    path: PathBuf,
    identity: Identity,
}

impl Resources {
    pub fn load(directory: &Path, workspace: Workspace) -> Result<Self> {
        let path = directory.join(format!("docker-{}.json", workspace.key()));
        let identity = Identity::load(&path)?;
        let owner = identity.owner.to_string();
        let name = format!("aos-{}-{owner}", workspace.key());
        Ok(Self {
            volume: format!("{name}-data"),
            name,
            owner,
            path,
            identity,
        })
    }

    fn check_volume(&self, volume: &Value) -> Result<()> {
        if volume["Labels"][LABEL] != self.owner
            || volume["Name"] != self.volume
            || volume["Driver"] != "local"
            || !volume["Options"].is_null() && volume["Options"] != serde_json::json!({})
        {
            return Err(Failure::conflict());
        }
        Ok(())
    }

    fn check_container(&self, value: &Value) -> Result<String> {
        let config = &value["Config"];
        let host = &value["HostConfig"];
        let mounts = value["Mounts"].as_array().ok_or_else(Failure::conflict)?;
        let id = value["Id"].as_str().ok_or_else(Failure::conflict)?;
        if id.len() != 64
            || !id.bytes().all(|b| b.is_ascii_hexdigit())
            || value["Name"] != format!("/{}", self.name)
            || config["Labels"][LABEL] != self.owner
            || config["Image"] != IMAGE
            || config["User"] != USER
            || config["WorkingDir"] != ROOT
            || config["Cmd"] != serde_json::json!(["sleep", "infinity"])
            || !config["Entrypoint"].is_null()
            || host["Init"] != true
            || host["PidMode"] != ""
            || host["IpcMode"] != "private"
            || !host["Devices"].as_array().is_none_or(Vec::is_empty)
            || host["NetworkMode"] != "none"
            || host["Privileged"] != false
            || host["ReadonlyRootfs"] != true
            || host["CapDrop"] != serde_json::json!(["ALL"])
            || !host["CapAdd"].as_array().is_none_or(Vec::is_empty)
            || host["SecurityOpt"] != serde_json::json!(["no-new-privileges"])
            || host["Tmpfs"] != serde_json::json!({"/tmp": "rw,nosuid,nodev,size=128m"})
            || mounts.len() != 1
            || mounts[0]["Type"] != "volume"
            || mounts[0]["Name"] != self.volume
            || mounts[0]["Destination"] != ROOT
            || mounts[0]["RW"] != true
        {
            return Err(Failure::conflict());
        }
        Ok(id.to_owned())
    }

    async fn prepare(&mut self, workspace_id: Workspace) -> Result<Binding> {
        // Docker's default copy-up resets the owner of an empty volume to root.
        let mount = format!(
            "type=volume,source={},target={ROOT},volume-nocopy",
            self.volume
        );
        let label = format!("{LABEL}={}", self.owner);
        let existing = inspect("container", &self.name).await?;
        match inspect("volume", &self.volume).await? {
            Some(volume) => self.check_volume(&volume)?,
            None if self.identity.initialized || existing.is_some() => {
                return Err(Failure::conflict())
            }
            None => {
                run(&["volume", "create", "--label", &label, &self.volume], 15).await?;
                let created = inspect("volume", &self.volume)
                    .await?
                    .ok_or_else(Failure::conflict)?;
                self.check_volume(&created)?;
            }
        }
        if !self.identity.initialized {
            if existing.is_some() {
                return Err(Failure::conflict());
            }
            run(
                &[
                    "run",
                    "--rm",
                    "--network",
                    "none",
                    "--read-only",
                    "--cap-drop",
                    "ALL",
                    "--cap-add",
                    "CHOWN",
                    "--mount",
                    &mount,
                    IMAGE,
                    "chown",
                    USER,
                    ROOT,
                ],
                30,
            )
            .await?;
            self.identity.initialized = true;
            self.identity.save(&self.path)?;
        }
        let container = match existing {
            Some(value) => value,
            None => {
                run(
                    &[
                        "container",
                        "create",
                        "--name",
                        &self.name,
                        "--label",
                        &label,
                        "--mount",
                        &mount,
                        "--user",
                        USER,
                        "--workdir",
                        ROOT,
                        "--init",
                        "--read-only",
                        "--tmpfs",
                        "/tmp:rw,nosuid,nodev,size=128m",
                        "--network",
                        "none",
                        "--ipc",
                        "private",
                        "--cap-drop",
                        "ALL",
                        "--security-opt",
                        "no-new-privileges",
                        "--env",
                        "HOME=/workspace",
                        "--env",
                        "TERM=xterm-256color",
                        IMAGE,
                        "sleep",
                        "infinity",
                    ],
                    30,
                )
                .await?;
                inspect("container", &self.name)
                    .await?
                    .ok_or_else(Failure::conflict)?
            }
        };
        let id = self.check_container(&container)?;
        let running = if container["State"]["Running"] == true {
            container
        } else {
            run(&["start", &id], 30).await?;
            inspect("container", &id)
                .await?
                .ok_or_else(Failure::disconnected)?
        };
        let started_at = running["State"]["StartedAt"]
            .as_str()
            .ok_or_else(Failure::disconnected)?;
        run(&["exec", &id, "python3", "-I", "-B", "-c",
            "import os,sys; sys.exit(0 if os.getuid()==1000 and os.access('/workspace',7) else '워크스페이스 읽기·쓰기 권한이 없습니다.')"], 10).await?;
        Ok(Binding {
            workspace_id,
            binding_id: Uuid::new_v4().to_string(),
            container: id,
            started_at: started_at.to_owned(),
            root: ROOT,
        })
    }

    #[cfg(test)]
    pub async fn cleanup(&self) -> Result<()> {
        if let Some(value) = inspect("container", &self.name).await? {
            let id = self.check_container(&value)?;
            run(&["container", "rm", "-f", &id], 30).await?;
        }
        if let Some(value) = inspect("volume", &self.volume).await? {
            self.check_volume(&value)?;
            run(&["volume", "rm", &self.volume], 15).await?;
        }
        Ok(())
    }
}

// Callers arriving during a preparation share its result, including failures.
// A subsequent explicit retry always inspects the real engine again.
#[derive(Default)]
struct Preparation<T> {
    last: Option<(Instant, Result<T>)>,
}

impl<T: Clone> Preparation<T> {
    fn since(&self, requested: Instant) -> Option<Result<T>> {
        self.last
            .as_ref()
            .filter(|(finished, _)| *finished >= requested)
            .map(|(_, value)| value.clone())
    }
    fn finish(&mut self, value: Result<T>) -> Result<T> {
        self.last = Some((Instant::now(), value.clone()));
        value
    }
}

pub struct Workspaces {
    directory: PathBuf,
    engine: Mutex<Preparation<()>>,
    spaces: BTreeMap<Workspace, Mutex<Preparation<Binding>>>,
}

impl Workspaces {
    pub fn new(directory: PathBuf) -> Self {
        Self {
            directory,
            engine: Mutex::default(),
            spaces: [Workspace::Studio, Workspace::Library]
                .map(|id| (id, Mutex::new(Preparation { last: None })))
                .into(),
        }
    }

    pub async fn prepare(&self, id: Workspace, progress: impl Fn(&str)) -> Result<Binding> {
        let requested = Instant::now();
        let mut state = self.spaces[&id].lock().await;
        if let Some(value) = state.since(requested) {
            return value;
        }
        let result = async {
            progress("engine");
            let mut engine = self.engine.lock().await;
            if let Some(shared) = engine.since(requested) {
                shared?;
            } else {
                let ready = async {
                    ensure_engine().await?;
                    progress("image");
                    ensure_image().await
                }
                .await;
                engine.finish(ready)?;
            }
            drop(engine);
            progress("workspace");
            let binding = Resources::load(&self.directory, id)?.prepare(id).await?;
            if let Some((_, Ok(previous))) = &state.last {
                if previous.container == binding.container
                    && previous.started_at == binding.started_at
                {
                    return Ok(previous.clone());
                }
            }
            Ok(binding)
        }
        .await;
        state.finish(result)
    }

    pub async fn resolve(&self, scope: &Scope, app: &str) -> Result<Binding> {
        let state = self.spaces[&scope.workspace_id].lock().await;
        let Some((_, Ok(binding))) = &state.last else {
            return Err(Failure::disconnected());
        };
        binding.authorize(scope, app)?;
        Ok(binding.clone())
    }

    pub async fn disconnect(&self, binding: &Binding) {
        let mut state = self.spaces[&binding.workspace_id].lock().await;
        // A late error from a stopped container must not revoke its replacement.
        if matches!(&state.last, Some((_, Ok(current))) if current.binding_id == binding.binding_id)
        {
            state.last = None;
        }
    }
}

#[cfg(test)]
#[path = "docker_tests.rs"]
mod tests;
