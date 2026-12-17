mod settings;

use base64::Engine;
use devtoys_api::{GroupInfo, ToolError, ToolInfo};
use devtoys_core::detection::{self, DetectedTool};
use serde::Serialize;
use serde_json::{Map, Value};
use settings::SettingsStore;
use tauri::Manager;

#[derive(Serialize)]
struct Registry {
    groups: Vec<GroupInfo>,
    tools: Vec<ToolInfo>,
}

#[tauri::command]
fn registry() -> Registry {
    Registry {
        groups: devtoys_core::groups().collect(),
        tools: devtoys_core::tool_infos(),
    }
}

#[tauri::command]
async fn invoke_tool(tool: String, op: String, payload: Value) -> Result<Value, ToolError> {
    tauri::async_runtime::spawn_blocking(move || devtoys_core::invoke(&tool, &op, payload))
        .await
        .map_err(|e| ToolError::Failed(e.to_string()))?
}

#[tauri::command]
async fn detect(text: String) -> Vec<DetectedTool> {
    tauri::async_runtime::spawn_blocking(move || detection::detect_text(&text))
        .await
        .unwrap_or_default()
}

#[tauri::command]
fn settings_load(store: tauri::State<'_, SettingsStore>) -> Map<String, Value> {
    store.all()
}

#[tauri::command]
fn settings_set(store: tauri::State<'_, SettingsStore>, key: String, value: Value) -> Result<(), String> {
    store.set(key, value).map_err(|e| e.to_string())
}

#[tauri::command]
fn read_text_file(path: String) -> Result<String, String> {
    std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))
}

#[tauri::command]
fn write_text_file(path: String, text: String) -> Result<(), String> {
    std::fs::write(&path, text).map_err(|e| format!("{path}: {e}"))
}

#[tauri::command]
fn write_binary_file(path: String, base64: String) -> Result<(), String> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(base64)
        .map_err(|e| e.to_string())?;
    std::fs::write(&path, bytes).map_err(|e| format!("{path}: {e}"))
}

#[tauri::command]
fn log_frontend(level: String, message: String) {
    eprintln!("[frontend {level}] {message}");
}

/// How an MCP client starts this app as an MCP server, and the i18n key of a warning when that command will not last.
#[derive(serde::Serialize)]
struct McpServer {
    command: String,
    args: [&'static str; 1],
    warning: Option<&'static str>,
}

#[tauri::command]
fn mcp_server() -> Result<McpServer, String> {
    // An AppImage runs from a mount point that disappears when it exits; APPIMAGE names the file itself.
    let command = match std::env::var_os("APPIMAGE") {
        Some(appimage) => std::path::PathBuf::from(appimage),
        None => std::env::current_exe().map_err(|error| error.to_string())?,
    };
    let command = command.to_string_lossy().into_owned();
    // macOS runs a downloaded app that was not moved from a random read-only copy (App Translocation).
    let warning = command.contains("/AppTranslocation/").then_some("McpTranslocated");
    Ok(McpServer {
        command,
        args: ["mcp"],
        warning,
    })
}

#[tauri::command]
fn app_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_window_state::Builder::new().build())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let path = app.path().app_config_dir()?.join("settings.json");
            app.manage(SettingsStore::load(path));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            registry,
            invoke_tool,
            detect,
            settings_load,
            settings_set,
            read_text_file,
            write_text_file,
            write_binary_file,
            app_version,
            mcp_server,
            log_frontend,
        ])
        .run(tauri::generate_context!())
        .expect("error while running DevToys");
}
