//! Line-oriented bridge for Playwright. Built separately from the desktop app.
#[path = "../tests/support/mod.rs"]
mod support;

use serde_json::{Value, json};
use std::io::{self, BufRead, Write};
use std::sync::{Arc, Mutex};

fn main() -> io::Result<()> {
    let mut rig = if std::env::args().nth(1).as_deref() == Some("--empty") {
        support::Rig::empty()
    } else {
        support::Rig::demo()
    };
    let control = tempfile::tempdir()?;
    rig.host().enable_mcp(control.path()).unwrap();
    let changes = Arc::new(Mutex::new(Vec::new()));
    let queue = changes.clone();
    rig.host()
        .on_change(move |event| queue.lock().unwrap().push(event));

    for line in io::stdin().lock().lines() {
        let req: Value = serde_json::from_str(&line?)?;
        let data = if req["op"] == "driver.mcp" {
            let a = &req["args"];
            let reply=rig.host().mcp_rpc(a["token"].as_str().unwrap_or_default(),json!({"jsonrpc":"2.0","method":"tools/call","id":1,"params":{"name":a["name"],"arguments":a["input"]}}));
            reply["result"]["structuredContent"].clone()
        } else {
            rig.host().dispatch(req)
        };
        let events = std::mem::take(&mut *changes.lock().unwrap());
        let mut out = io::stdout().lock();
        writeln!(out, "{}", json!({"data":data,"events":events}))?;
        out.flush()?;
    }
    Ok(())
}
