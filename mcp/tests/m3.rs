mod support;
use serde_json::json;
use support::Client;

#[test]
fn calendar_change_cannot_indirectly_reschedule_b() {
    let mut c = Client::demo();
    // A scheduled task without an estimate has no automatic allocation to move.
    assert_eq!(
        c.local("allocate", json!({"id":"B-task","min":30}))["revision"],
        2
    );
    let before = c.local("day", json!({"date":"2026-12-22"}));
    let a = c.local("get", json!({"id":"E"}));
    let b = c.local("get", json!({"id":"B-task"}));
    let v = c.ask(
        "calendar_override",
        json!({"date":"2026-12-22","work":false,"key":"holiday","revision":2}),
    );
    assert_eq!(v, json!({"code":"FORBIDDEN"}));
    assert_eq!(c.local("day", json!({"date":"2026-12-22"})), before);
    assert_eq!(c.local("get", json!({"id":"E"})), a);
    assert_eq!(c.local("get", json!({"id":"B-task"})), b);
    assert_eq!(c.store.revision().unwrap(), 2);
    c.grant(json!(["A", "B"]), json!(["read", "write", "calendar"]));
    assert_eq!(
        c.ask(
            "calendar_override",
            json!({"date":"2026-12-22","work":false,"key":"holiday","revision":2})
        )["revision"],
        3
    );
}
#[test]
fn unsized_b_task_is_unchanged_and_does_not_block() {
    let mut c = Client::demo();
    let b = c.local("get", json!({"id":"B-task"}));
    let result = c.ask(
        "calendar_override",
        json!({"date":"2026-12-22","work":false,"key":"holiday","revision":1}),
    );
    assert_eq!(result["affected"], json!(["E"]));
    assert_eq!(c.local("get", json!({"id":"B-task"})), b);
}
#[test]
fn no_cross_scope_preview_write_batch_or_undo() {
    let mut c = Client::demo();
    for (op, args) in [
        ("preview", json!({"ids":["T2","B-task"],"days":2})),
        ("move_preview", json!({"id":"T2","target":"B"})),
        (
            "batch",
            json!({"ops":[{"op":"rename","id":"T2","name":"x"},{"op":"rename","id":"B-task","name":"y"}],"key":"mixed","revision":1}),
        ),
        (
            "batch",
            json!({"ops":[{"op":"freeze","project":"A","base":"B0"}],"key":"scope","revision":1}),
        ),
        (
            "freeze",
            json!({"project":"A","base":"B0","key":"single","revision":1}),
        ),
    ] {
        assert_eq!(c.ask(op, args), json!({"code":"FORBIDDEN"}), "{op}");
    }
    assert_eq!(c.local("get", json!({"id":"T2"}))["name"], "设备选型");
    let change = c.local("rename", json!({"id":"B-task","name":"secret"}));
    c.grant(json!(["A"]), json!(["read", "write", "history"]));
    assert_eq!(
        c.ask(
            "undo",
            json!({"opId":change["opId"],"key":"undo","revision":2})
        ),
        json!({"code":"FORBIDDEN"})
    );
}
#[test]
fn ordinary_writes_are_atomic_and_observable() {
    let mut c = Client::demo();
    assert_eq!(
        c.ask("rename", json!({"id":"T2","name":"新"}))["code"],
        "INVALID"
    );
    let args = json!({"id":"T2","name":"新","key":"abc","revision":1});
    let result = c.ask("rename", args.clone());
    assert_eq!(result["revision"], 2, "{result}");
    assert_eq!(result["opId"], "op-2");
    assert_eq!(c.ask("rename", args), result);
    assert_eq!(
        c.ask(
            "rename",
            json!({"id":"T2","name":"X","key":"abc","revision":2})
        )["code"],
        "KEY_REUSE"
    );
    assert_eq!(
        c.ask(
            "rename",
            json!({"id":"T2","name":"X","key":"def","revision":1})
        )["code"],
        "CONFLICT"
    );
    assert_eq!(c.local("get", json!({"id":"T2"}))["name"], "新");
    c.grant(json!(["A"]), json!(["read"]));
    assert_eq!(
        c.ask(
            "task_edit",
            json!({"id":"T2","name":"X","key":"def","revision":2})
        )["code"],
        "FORBIDDEN"
    );
}
#[test]
fn structure_grant_does_not_grant_ordinary_writes() {
    let mut c = Client::demo();
    c.grant(json!(["A"]), json!(["read", "structure"]));
    let field=c.ask("field_define",json!({"project":"A","type":"text","name":"说明","inherit":false,"key":"field","revision":1}));
    assert_eq!(field["revision"], 2, "{field}");
    assert_eq!(
        c.ask(
            "rename",
            json!({"id":"T2","name":"X","key":"x","revision":2})
        )["code"],
        "FORBIDDEN"
    );
}
