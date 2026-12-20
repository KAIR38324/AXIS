//! Real client fixture: this example is not packaged with the desktop executable.
#[path = "../tests/support/mod.rs"]
mod support;

use serde_json::{Value, json};
use std::{
    io::{self, BufRead, Write},
    sync::{Arc, Mutex},
};

fn main() -> io::Result<()> {
    if std::env::args().nth(1).as_deref() == Some("--mcp") {
        return axis_mcp::stdio();
    }
    let control = tempfile::tempdir()?;
    let mut rig = support::Rig::demo();
    let host = rig.host();
    let config = host.enable_mcp(control.path()).unwrap();
    let changes = Arc::new(Mutex::new(Vec::new()));
    let copy = changes.clone();
    host.on_change(move |v| copy.lock().unwrap().push(v));
    let grant=host.dispatch(json!({"op":"access.grant","args":{"client":"codex-fixture","projects":["A"],"scopes":["read","write","window","history"]}}));
    host.dispatch(json!({"op":"hide","args":{}}));
    let state = Arc::new(Mutex::new(rig));
    let shared = state.clone();
    let mut listener = Some(
        axis_mcp::serve(
            config,
            Arc::new(move |token, msg| shared.lock().unwrap().host().mcp_rpc(token, msg)),
        )
        .unwrap(),
    );
    let mut stdout = io::stdout().lock();
    writeln!(stdout, "{grant}")?;
    stdout.flush()?;
    for line in io::stdin().lock().lines() {
        let cmd = line?;
        let mut rig = state.lock().unwrap();
        let host = rig.host();
        let status = match cmd.as_str() {
            "revoke" => {
                host.dispatch(json!({"op":"access.revoke","args":{"client":"codex-fixture"}}))
            }
            "quit" => {
                let result = host.dispatch(json!({"op":"quit","args":{}}));
                listener.take();
                result
            }
            _ => host.dispatch(json!({"op":"status","args":{}})),
        };
        let events = changes.lock().unwrap();
        let navigation = events
            .iter()
            .filter(|v| v["opId"] == "navigate")
            .map(|v| &v["target"])
            .collect::<Vec<&Value>>();
        let result = json!({"visible":status["visible"],"alive":status["alive"],"revoked":status["revoked"],"navigation":navigation});
        writeln!(stdout, "{result}")?;
        stdout.flush()?;
        if cmd == "quit" {
            break;
        }
    }
    Ok(())
}
