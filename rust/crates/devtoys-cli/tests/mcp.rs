use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

use serde_json::{Value, json};

#[test]
fn an_mcp_client_can_list_and_call_tools() {
    let mut server = Command::new(env!("CARGO_BIN_EXE_devboys"))
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = server.stdin.take().unwrap();
    let mut stdout = BufReader::new(server.stdout.take().unwrap());
    let mut request = |message: Value| -> Value {
        writeln!(stdin, "{message}").unwrap();
        let mut line = String::new();
        stdout.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap()
    };

    let initialized = request(json!({
        "jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": { "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "test", "version": "1" } }
    }));
    assert_eq!(initialized["result"]["serverInfo"]["name"], json!("devboys"));
    assert_eq!(initialized["result"]["protocolVersion"], json!("2025-06-18"));

    let tools = request(json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }));
    assert!(tools["result"]["tools"].as_array().unwrap().len() > 25);

    let encoded = request(json!({
        "jsonrpc": "2.0", "id": 3, "method": "tools/call",
        "params": { "name": "base64", "arguments": { "input": "hello" } }
    }));
    assert_eq!(encoded["result"]["isError"], json!(false));
    assert_eq!(
        encoded["result"]["content"][0]["text"].as_str().unwrap().trim_end(),
        "aGVsbG8="
    );

    let invalid = request(json!({
        "jsonrpc": "2.0", "id": 4, "method": "tools/call",
        "params": { "name": "base64", "arguments": { "input": "%%%", "conversion": "decode" } }
    }));
    assert_eq!(invalid["result"]["isError"], json!(true));

    let long_text = "line\n".repeat(8_000);
    let compared = request(json!({
        "jsonrpc": "2.0", "id": 5, "method": "tools/call",
        "params": { "name": "textcompare", "arguments": { "original": "line\n", "modified": long_text } }
    }));
    assert_eq!(compared["result"]["isError"], json!(false), "{compared}");
    assert!(
        compared["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("+line")
    );

    drop(stdin);
    assert!(server.wait().unwrap().success());
}
