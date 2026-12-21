mod support;
use axis_core::{Fault, Store};
use axis_mcp::Runtime;
use serde_json::{Value, json};
use support::Client;

struct Background<'a> {
    store: &'a mut Store,
    wakes: Vec<Value>,
}
impl Runtime for Background<'_> {
    fn store(&mut self) -> &mut Store {
        self.store
    }
    fn action(&mut self, op: &str, a: &Value) -> Result<Value, Fault> {
        assert_eq!(op, "navigate");
        self.wakes.push(a.clone());
        Ok(json!({"opened":true}))
    }
}
#[test]
fn only_explicit_authorized_navigation_wakes_window() {
    let mut c = Client::demo();
    c.grant(json!(["A"]), json!(["read", "write", "window", "history"]));
    let mut tray = Background {
        store: &mut c.store,
        wakes: vec![],
    };
    let ask = |host: &mut Background<'_>, name: &str, args: Value| {
        c.host.rpc(&c.token,json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":name,"arguments":args}}),&c.context,host)["result"]["structuredContent"].clone()
    };
    let q = json!({"id":"T2","days":3,"key":"once","revision":1});
    let a = ask(&mut tray, "shift", q.clone());
    assert_eq!(a["ends"]["T2"], "2026-12-09", "{a}");
    assert_eq!(ask(&mut tray, "shift", q), a);
    assert_eq!(tray.store.revision().unwrap(), 2);
    assert_eq!(
        ask(&mut tray, "navigate", json!({"id":"B-task"})),
        json!({"code":"FORBIDDEN"})
    );
    assert_eq!(
        ask(&mut tray, "navigate", json!({"date":"2026-02-30"}))["code"],
        "INVALID"
    );
    assert_eq!(
        ask(&mut tray, "navigate", json!({"project":"B","id":"T2"}))["code"],
        "FORBIDDEN"
    );
    assert!(tray.wakes.is_empty());
    assert_eq!(
        ask(
            &mut tray,
            "navigate",
            json!({"id":"T2","view":"gantt","date":"2026-12-09"})
        )["opened"],
        true
    );
    assert_eq!(tray.wakes.len(), 1);
    assert_eq!(tray.wakes[0]["project"], "A");
    assert_eq!(tray.wakes[0]["date"], "2026-12-09");
}
#[test]
fn no_window_scope_or_rpc_shortcuts() {
    let mut c = Client::demo();
    assert_eq!(c.ask("navigate", json!({}))["code"], "FORBIDDEN");
    let req = json!({"jsonrpc":"2.0","method":"tools/call","params":{"name":"shift","arguments":{"id":"T2","days":2,"revision":1,"key":"fake"}}});
    assert!(c.wire(req).is_null());
    assert_eq!(c.store.revision().unwrap(), 1);
}

#[test]
fn month_navigation_requires_calendar_and_checks_project() {
    let mut c = Client::demo();
    let target = json!({"view":"month","project":"A","date":"2026-12-22"});
    c.grant(json!(["A"]), json!(["read", "window"]));
    assert_eq!(c.ask("navigate", target.clone())["code"], "FORBIDDEN");
    c.grant(json!(["A"]), json!(["read", "window", "calendar"]));
    assert_eq!(
        c.ask("navigate", json!({"view":"month","project":"B"}))["code"],
        "FORBIDDEN"
    );
    assert_eq!(
        c.ask("navigate", json!({"view":"month","id":"T2"}))["code"],
        "INVALID"
    );
    let mut tray = Background {
        store: &mut c.store,
        wakes: vec![],
    };
    let msg = json!({"jsonrpc":"2.0","id":1,"method":"tools/call",
        "params":{"name":"navigate","arguments":target}});
    let reply = c.host.rpc(&c.token, msg, &c.context, &mut tray);
    assert_eq!(reply["result"]["structuredContent"]["opened"], true);
    assert_eq!(tray.wakes, vec![target]);
}
