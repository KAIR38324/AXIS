use super::support::Rig;
use serde_json::{Value, json};
use std::{fs, path::Path};

fn grant(r: &mut Rig) -> String {
    let control = r.path().with_file_name("control");
    r.host().enable_mcp(&control).unwrap();
    let reply = r.call(
        "access.grant",
        json!({"client":"QA","projects":["A"],"scopes":["read","write","history"]}),
    );
    reply["token"].as_str().unwrap().to_owned()
}
fn rpc(r: &mut Rig, token: &str, name: &str, args: Value) -> Value {
    let reply = r.host().mcp_rpc(
        token,
        json!({"jsonrpc":"2.0","method":"tools/call","id":1,
        "params":{"name":name,"arguments":args}}),
    );
    assert!(
        reply["result"]["structuredContent"].is_object(),
        "missing structured result for {name}"
    );
    reply["result"]["structuredContent"].clone()
}
fn dates(r: &mut Rig) -> Value {
    let mut state = json!({});
    for id in ["T2", "MB"] {
        let v = r.call("get", json!({"id":id}));
        assert_eq!(v["id"], id);
        state[id] = json!({"start":v["start"],"end":v["end"]});
    }
    state
}
fn baseline(r: &mut Rig) -> Value {
    let v = r.call(
        "view.read",
        json!({"project":"A","kind":"gantt","compare":true}),
    );
    let rows = v["rows"].as_array().unwrap();
    let t = rows.iter().find(|t| t["id"] == "T2").unwrap();
    t["baseline"].clone()
}
pub fn roundtrip(missing_link: bool) -> Value {
    let mut src = Rig::demo();
    let mut dst = Rig::demo();
    assert_ne!(src.path(), dst.path());
    let first = grant(&mut src);
    let old = grant(&mut dst);
    assert_eq!(rpc(&mut dst, &old, "get", json!({"id":"T2"}))["id"], "T2");
    let file = src.path().join("独立资料.txt");
    let hidden = src.path().join("临时移出.txt");
    fs::write(&file, b"managed sample").unwrap();
    let managed = src.call(
        "attachment.add",
        json!({"id":"E","mode":"managed","path":file}),
    );
    let external = src.call(
        "attachment.add",
        json!({"id":"E","mode":"link","path":file}),
    );
    assert!(external["ref"].is_string());
    let blocks = json!([{"type":"paragraph","text":"装配说明"}]);
    assert!(src.call("document.save", json!({"id":"E","blocks":blocks}))["code"].is_null());
    let allocation = src.call(
        "lock",
        json!({"id":"E","date":"2026-12-21","min":60,"key":"old-lock"}),
    );
    assert!(allocation["opId"].is_string(), "{allocation}");
    let base = baseline(&mut src);
    assert_eq!(base["end"], "2026-12-05");
    let path = src.call("backup", json!({"kind":"manual"}))["path"].clone();
    assert!(path.is_string());
    if missing_link {
        fs::rename(&file, &hidden).unwrap();
    }
    let pre = dst.call("restore.preview", json!({"path":path}));
    let restored = dst.call("restore.confirm", json!({"path":path,"token":pre["token"]}));
    assert_eq!(restored["restored"], true, "{restored}");
    let denied = rpc(&mut dst, &old, "get", json!({"id":"T2"}));
    assert_eq!(denied["code"], "UNAUTHORIZED", "{denied}");
    assert_eq!(
        rpc(&mut dst, &first, "get", json!({"id":"T2"}))["code"],
        "UNAUTHORIZED"
    );
    dst.restart();
    assert_eq!(
        dst.call("document.get", json!({"id":"E"}))["blocks"],
        blocks
    );
    assert_eq!(
        dst.call("get", json!({"id":"E"}))["locks"]["2026-12-21"],
        60
    );
    assert_eq!(baseline(&mut dst), base);
    assert_eq!(
        dst.call("undo", json!({"opId":allocation["opId"]}))["code"],
        "IRREVERSIBLE"
    );
    let copy = dst
        .host()
        .data_dir()
        .join("attachments")
        .join(managed["ref"].as_str().unwrap());
    assert_eq!(fs::read(copy).unwrap(), b"managed sample");
    assert_eq!(
        fs::read(if missing_link { &hidden } else { &file }).unwrap(),
        b"managed sample"
    );
    let imported = dst.call("attachment.list", json!({"id":"E"}));
    assert_eq!(
        imported["missing"],
        pre["missing"].as_array().unwrap().len()
    );
    let before = dates(&mut src);
    assert_eq!(before, dates(&mut dst));
    let manual = src.call("shift", json!({"ids":["T2"],"days":3}));
    assert_eq!(manual["ends"]["T2"], "2026-12-09", "{manual}");
    let fresh = grant(&mut dst);
    let rev = dst.call("get", json!({"id":"T2"}))["revision"].clone();
    let args = json!({"id":"T2","days":3,"revision":rev,"key":"once-shift"});
    let change = rpc(&mut dst, &fresh, "shift", args.clone());
    assert_eq!(change["ends"]["T2"], "2026-12-09", "{change}");
    assert_eq!(rpc(&mut dst, &fresh, "shift", args), change);
    let mcp = dates(&mut dst);
    assert_eq!(mcp["MB"]["end"], "2026-12-09");
    let undo = rpc(
        &mut dst,
        &fresh,
        "undo",
        json!({"opId":change["opId"],"key":"once-undo","revision":change["revision"]}),
    );
    assert!(undo["code"].is_null(), "{undo}");
    let after = dates(&mut dst);
    assert_eq!(before, after);
    let current = dst.call("status", json!({}))["workspace"].clone();
    fs::write(
        Path::new(path.as_str().unwrap()).join("attachments/SHARED"),
        b"corrupt",
    )
    .unwrap();
    assert_eq!(
        dst.call("restore.preview", json!({"path":path}))["code"],
        "INVALID_BACKUP"
    );
    assert_eq!(current, dst.call("status", json!({}))["workspace"]);
    json!({"missingLinks":imported["missing"],"oldClientAllowed":denied["id"].is_string(),
        "manualDiff":{"before":before,"after":dates(&mut src)},"mcpDiff":{"before":before,"after":mcp},"afterUndoEnd":after["T2"]["end"]})
}
