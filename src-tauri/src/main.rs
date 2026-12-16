mod docker;
mod files;
mod layout;
mod terminal;
use terminal::Terminals;

use layout::{Change, Desktop, Store};
use std::sync::Mutex;
use tauri::{Emitter, Manager, State, WebviewWindow};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

type LayoutStore = Mutex<Option<Store>>;

#[tauri::command]
async fn prepare_workspace(
    window: WebviewWindow,
    spaces: State<'_, docker::Workspaces>,
    workspace_id: layout::Workspace,
) -> Result<docker::Binding, docker::Failure> {
    desktop_only(&window).map_err(|e| docker::Failure::new("permission", e))?;
    spaces
        .prepare(workspace_id, |stage| {
            let _ = window.emit(
                "workspace-progress",
                serde_json::json!({"workspaceId":workspace_id,"stage":stage}),
            );
        })
        .await
}

fn desktop_only(window: &WebviewWindow) -> Result<(), String> {
    if window.label() == "main" {
        Ok(())
    } else {
        Err("Aos 데스크톱 창에서만 사용할 수 있습니다.".into())
    }
}

#[tauri::command]
fn load_desktop(window: WebviewWindow, store: State<LayoutStore>) -> Result<Desktop, String> {
    desktop_only(&window)?;
    let mut slot = store.lock().map_err(|e| e.to_string())?;
    if slot.is_none() {
        *slot = Some(Store::open(
            window.path().app_data_dir().map_err(|e| e.to_string())?,
        )?);
    }
    Ok(slot
        .as_ref()
        .expect("opened desktop store")
        .desktop()
        .clone())
}

#[tauri::command]
async fn save_layout(
    window: WebviewWindow,
    store: State<'_, LayoutStore>,
    change: Change,
) -> Result<(), String> {
    desktop_only(&window)?;
    store
        .lock()
        .map_err(|e| e.to_string())?
        .as_mut()
        .ok_or("데스크톱 배치를 먼저 열어야 합니다.")?
        .apply(change)
}

#[tauri::command]
async fn enable_assistant_shortcut(window: WebviewWindow) -> Result<bool, String> {
    desktop_only(&window)?;
    let key = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyA);
    let shortcuts = window.app_handle().global_shortcut();
    Ok(shortcuts.is_registered(key) || shortcuts.register(key).is_ok())
}

fn main() {
    tauri::Builder::default()
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _, event| {
                    if event.state() == ShortcutState::Pressed {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.unminimize();
                            let _ = window.set_focus();
                            let _ = window.emit("assistant-open", ());
                        }
                    }
                })
                .build(),
        )
        .manage(LayoutStore::default())
        .manage(Terminals::default())
        .setup(|app| {
            let directory = app.path().app_data_dir()?;
            std::fs::create_dir_all(&directory)?;
            app.manage(docker::Workspaces::new(directory));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            prepare_workspace,
            files::workspace_files,
            terminal::attach_terminal,
            terminal::read_terminal,
            terminal::write_terminal,
            terminal::resize_terminal,
            terminal::close_terminal,
            load_desktop,
            save_layout,
            enable_assistant_shortcut
        ])
        .build(tauri::generate_context!())
        .expect("Aos 데스크톱을 시작할 수 없습니다.")
        .run(|app, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                app.state::<Terminals>().shutdown();
            }
        });
}
