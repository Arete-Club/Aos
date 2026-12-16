use crate::docker::{run, Failure, Scope, Workspaces};
use serde::Deserialize;
use serde_json::Value;
use tauri::{State, WebviewWindow};

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FileAction {
    List,
    File,
    Directory,
    Preview,
}

fn validate_path(path: &[String], action: FileAction) -> Result<(), Failure> {
    if (path.is_empty() && !matches!(action, FileAction::List))
        || path.iter().any(|name| {
            matches!(name.as_str(), "" | "." | "..")
                || name.contains(['/', '\0'])
                || name.len() > 255
        })
        || path.iter().map(|part| part.len() + 1).sum::<usize>() > 4096
    {
        return Err(Failure::new(
            "permission",
            "워크스페이스 안의 올바른 이름을 사용해 주세요.",
        ));
    }
    Ok(())
}

pub async fn access(
    spaces: &Workspaces,
    scope: &Scope,
    action: FileAction,
    path: &[String],
) -> Result<Value, Failure> {
    validate_path(path, action)?;
    let binding = spaces.resolve(scope, "files").await?;
    let operation = match action {
        FileAction::List => "list",
        FileAction::File => "file",
        FileAction::Directory => "directory",
        FileAction::Preview => "preview",
    };
    // Paths are a single data argument. Python runs without user startup files or workspace imports.
    let json_path = serde_json::to_string(path)
        .map_err(|_| Failure::new("permission", "잘못된 경로입니다."))?;
    let result = run(
        &[
            "exec",
            &binding.container,
            "python3",
            "-I",
            "-B",
            "-c",
            include_str!("files.py"),
            operation,
            &json_path,
        ],
        15,
    )
    .await;
    let result = match result {
        Err(error) if error.code == "disconnected" => {
            spaces.disconnect(&binding).await;
            return Err(Failure::disconnected());
        }
        other => other?,
    };
    spaces.resolve(scope, "files").await?;
    let response: Value = serde_json::from_str(&result)
        .map_err(|_| Failure::new("file", "파일 이름 또는 목록을 읽을 수 없습니다."))?;
    if let Some(data) = response.get("data") {
        return Ok(data.clone());
    }
    let (code, message) = match response["error"].as_str() {
        Some("duplicate") => ("duplicate", "같은 이름의 항목이 이미 있습니다."),
        Some("missing") => (
            "missing",
            "항목을 찾을 수 없습니다. 목록을 새로고침해 주세요.",
        ),
        Some("permission") => ("permission", "이 항목에 접근할 권한이 없습니다."),
        Some("binary" | "unsupported") => (
            "unsupported",
            "일반 UTF-8 텍스트 파일만 미리 볼 수 있습니다.",
        ),
        _ => ("file", "이 항목을 열거나 만들 수 없습니다."),
    };
    Err(Failure::new(code, message))
}

#[tauri::command]
pub async fn workspace_files(
    window: WebviewWindow,
    spaces: State<'_, Workspaces>,
    scope: Scope,
    action: FileAction,
    path: Vec<String>,
) -> Result<Value, Failure> {
    crate::desktop_only(&window).map_err(|e| Failure::new("permission", e))?;
    access(&spaces, &scope, action, &path).await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paths_are_component_scoped() {
        assert!(validate_path(&[], FileAction::List).is_ok());
        assert!(validate_path(&[], FileAction::File).is_err());
        for name in [
            ".",
            "..",
            "",
            "../secret",
            "/root",
            "nested/file",
            "file\0tail",
        ] {
            assert!(validate_path(&[name.into()], FileAction::Preview).is_err());
        }
        assert!(validate_path(&["가 나\n' ".into()], FileAction::Directory).is_ok());
    }
}
