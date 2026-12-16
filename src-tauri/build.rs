fn main() {
    let manifest = tauri_build::AppManifest::new().commands(&[
        "load_desktop",
        "prepare_workspace",
        "workspace_files",
        "attach_terminal",
        "read_terminal",
        "write_terminal",
        "resize_terminal",
        "close_terminal",
        "save_layout",
        "enable_assistant_shortcut",
    ]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))
        .expect("Aos capability manifest");
}
