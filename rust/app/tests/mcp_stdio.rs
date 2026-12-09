use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

use serde_json::{Value, json};

#[test]
fn mcp_stdio_lists_13_tools_and_calls_ident() {
    let tmp = tempfile::tempdir().unwrap();
    let sample = tmp.path().join("sample.xml");
    std::fs::write(&sample, "<manifest package=\"test\"/>").unwrap();

    let mut child = Command::new(env!("CARGO_BIN_EXE_freya"))
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn freya mcp");

    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());

    let mut read_response = |expected_id: i64| -> Value {
        let mut line = String::new();
        loop {
            line.clear();
            let n = stdout.read_line(&mut line).unwrap();
            assert!(n > 0, "unexpected EOF waiting for id {expected_id}");
            let v: Value = serde_json::from_str(&line).unwrap();
            if v["id"] == expected_id {
                return v;
            }
        }
    };

    writeln!(
        stdin,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2024-11-05",
                "capabilities": {},
                "clientInfo": { "name": "integration-test", "version": "0.1" }
            }
        })
    )
    .unwrap();
    stdin.flush().unwrap();
    let _init = read_response(1);

    writeln!(
        stdin,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "method": "notifications/initialized"
        })
    )
    .unwrap();
    writeln!(
        stdin,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/list",
            "params": {}
        })
    )
    .unwrap();
    stdin.flush().unwrap();
    let list_resp = read_response(2);
    let tools = list_resp["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 13);

    writeln!(
        stdin,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {
                "name": "freya_ident",
                "arguments": {
                    "files": [sample.to_str().unwrap()]
                }
            }
        })
    )
    .unwrap();
    stdin.flush().unwrap();
    let call_resp = read_response(3);
    let item = &call_resp["result"]["structuredContent"]["items"][0];
    assert_eq!(item["label"], "xml?");
    assert_eq!(item["likely_encrypted"], false);

    drop(stdin);
    let status = child.wait().unwrap();
    assert!(status.success());
}
