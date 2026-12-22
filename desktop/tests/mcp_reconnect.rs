#![cfg(all(windows, feature = "custom-protocol"))]

use axis_core::Context;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

#[test]
fn assistant_starts_before_desktop() {
    let root = tempfile::tempdir().unwrap();
    let service = axis_mcp::Service::open(&root.path().join("AXIS/control")).unwrap();
    let ctx = Context {
        actor: "local".into(),
        workspace: "isolated".into(),
        origin: "ui".into(),
        now: String::new(),
        projects: vec![],
        scopes: vec![],
    };
    let client = json!({"client":"test","projects":["*"],"scopes":["read"]});
    let grant = service.local("grant", client.clone(), &ctx);
    let mut child = Command::new(env!("CARGO_BIN_EXE_axis-desktop"))
        .arg("--mcp")
        .env("LOCALAPPDATA", root.path())
        .env("AXIS_CHANNEL", grant["channel"].as_str().unwrap())
        .env("AXIS_TOKEN", grant["token"].as_str().unwrap())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap()).lines();
    let mut rpc = |id: u32, method: &str| {
        let msg = json!({"jsonrpc":"2.0","id":id,"method":method,"params":{"name":"daily"}});
        writeln!(input, "{msg}").unwrap();
        let reply: Value =
            serde_json::from_str(&output.next().expect("MCP exited").unwrap()).unwrap();
        assert_eq!(reply["id"], id);
        reply
    };
    assert_eq!(rpc(1, "initialize")["result"]["serverInfo"]["name"], "axis");
    assert!(
        rpc(2, "tools/list")["result"]["tools"]
            .as_array()
            .unwrap()
            .len()
            > 1
    );
    assert_eq!(rpc(3, "tools/call")["error"]["code"], -32000);
    assert_eq!(rpc(4, "ping")["result"], json!({}));
    // A pipe served by this test executable must never receive the desktop token.
    let impostor = axis_mcp::serve(
        service.config(),
        std::sync::Arc::new(|_, _| json!({"id":5,"result":"unexpected"})),
    )
    .unwrap();
    assert_eq!(rpc(5, "tools/list")["error"]["code"], -32000);
    drop(impostor);
    std::thread::sleep(std::time::Duration::from_millis(350));
    assert_eq!(rpc(6, "ping")["result"], json!({}));
    service.local("revoke", client, &ctx);
    assert_eq!(rpc(7, "tools/list")["error"]["code"], -32001);
    drop(input);
    assert!(child.wait().unwrap().success());
    assert!(!root.path().join("AXIS/workspace").exists());
}
