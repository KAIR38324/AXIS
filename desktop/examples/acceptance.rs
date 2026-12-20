//! Prepares a synthetic task in a disposable, stopped QA installation only.
use axis_desktop::Host;
use serde_json::{Value, json};
use std::path::PathBuf;

fn request(h: &mut Host, op: &str, args: Value) -> Value {
    let result = h.dispatch(json!({"op":op,"args":args}));
    assert!(result.get("code").is_none(), "{op}: {}", result["code"]);
    result
}

fn main() {
    let root = PathBuf::from(std::env::args_os().nth(1).unwrap())
        .canonicalize()
        .unwrap();
    assert!(
        root.file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("离线验收-")
    );
    assert_eq!(root.parent().unwrap().file_name().unwrap(), "acceptance");
    let home = root.join("本机数据/AXIS");
    let mut host = Host::open_installation(&home.join("workspace"), None).unwrap();
    let tree = request(&mut host, "tree.list", json!({"catalog":true}));
    let p = &tree["projects"][0];
    assert_eq!(p["name"], "隔离首启");
    let date = std::env::args().nth(2).unwrap();
    let task = request(
        &mut host,
        "task.create",
        json!({"parent":p["id"],"name":"计时检查","start":date,"end":date}),
    );
    request(
        &mut host,
        "lock",
        json!({"id":task["id"],"date":date,"min":60}),
    );
    host.enable_mcp(&home.join("control")).unwrap();
    let grant = request(
        &mut host,
        "access.grant",
        json!({"client":"隔离测试","scopes":["read","calendar"],"projects":[p["id"]]}),
    );
    let update = request(&mut host, "update.check", json!({}));
    request(&mut host, "quit", json!({}));
    println!("{}", json!({"grant":grant,"id":task["id"],"update":update}));
}
