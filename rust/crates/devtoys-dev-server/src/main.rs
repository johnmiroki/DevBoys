//! Development-only HTTP bridge that serves the Tauri commands to the UI running in a regular
//! browser (`pnpm dev:web`), so pages can be exercised with browser tooling. It listens on
//! 127.0.0.1 only and keeps settings in memory.

use std::collections::HashMap;

use serde_json::{Map, Value, json};
use tiny_http::{Header, Method, Response, Server};

const ADDRESS: &str = "127.0.0.1:1430";

fn main() {
    let server = Server::http(ADDRESS).expect("cannot bind dev server");
    eprintln!("DevBoys dev server on http://{ADDRESS}");
    let mut settings = Map::new();
    let cors = [
        Header::from_bytes("Access-Control-Allow-Origin", "http://localhost:1420").unwrap(),
        Header::from_bytes("Access-Control-Allow-Headers", "content-type").unwrap(),
        Header::from_bytes("Content-Type", "application/json").unwrap(),
    ];

    for mut request in server.incoming_requests() {
        if request.method() == &Method::Options {
            let mut response = Response::empty(204);
            cors.iter().for_each(|header| response.add_header(header.clone()));
            let _ = request.respond(response);
            continue;
        }
        let command = request.url().trim_start_matches("/invoke/").to_owned();
        let mut body = String::new();
        let _ = request.as_reader().read_to_string(&mut body);
        let args: HashMap<String, Value> = serde_json::from_str(&body).unwrap_or_default();
        let (status, payload) = handle(&command, args, &mut settings);
        let mut response = Response::from_string(payload.to_string()).with_status_code(status);
        cors.iter().for_each(|header| response.add_header(header.clone()));
        let _ = request.respond(response);
    }
}

fn handle(command: &str, mut args: HashMap<String, Value>, settings: &mut Map<String, Value>) -> (u16, Value) {
    let mut take = |key: &str| args.remove(key).unwrap_or(Value::Null);
    match command {
        "registry" => (
            200,
            json!({ "groups": devtoys_core::groups().collect::<Vec<_>>(), "tools": devtoys_core::tool_infos() }),
        ),
        "invoke_tool" => {
            let tool = take("tool");
            let op = take("op");
            let payload = take("payload");
            match devtoys_core::invoke(
                tool.as_str().unwrap_or_default(),
                op.as_str().unwrap_or_default(),
                payload,
            ) {
                Ok(value) => (200, value),
                Err(error) => (400, serde_json::to_value(error).unwrap_or_default()),
            }
        }
        "detect" => (
            200,
            json!(devtoys_core::detection::detect_text(
                take("text").as_str().unwrap_or_default()
            )),
        ),
        "settings_load" => (200, Value::Object(settings.clone())),
        "settings_set" => {
            let key = take("key").as_str().unwrap_or_default().to_owned();
            match take("value") {
                Value::Null => settings.remove(&key),
                value => settings.insert(key, value),
            };
            (200, Value::Null)
        }
        "app_version" => (200, json!(env!("CARGO_PKG_VERSION"))),
        "mcp_server" => {
            let devboys = std::env::current_exe()
                .map(|exe| exe.with_file_name(if cfg!(windows) { "devboys.exe" } else { "devboys" }))
                .unwrap_or_default();
            (200, json!({ "command": devboys.to_string_lossy(), "args": ["mcp"] }))
        }
        "log_frontend" => {
            eprintln!("[frontend {}] {}", take("level"), take("message"));
            (200, Value::Null)
        }
        _ => (
            404,
            json!({ "kind": "failed", "message": format!("dev server does not implement '{command}'") }),
        ),
    }
}
