use axis_desktop::Host;
use serde_json::json;

#[test]
fn demo_is_explicit_atomic_and_persistent() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("empty");
    let clock = || {
        time::OffsetDateTime::parse(
            "2027-01-03T00:25:00+08:00",
            &time::format_description::well_known::Rfc3339,
        )
        .unwrap()
    };
    let mut host = Host::open_with_clock(&dir, clock).unwrap();
    let tree = json!({"op":"tree.list","args":{"catalog":true}});
    assert_eq!(host.dispatch(tree.clone())["projects"], json!([]));
    let request = json!({"op":"demo.import","args":{},"key":"demo-once","revision":1});
    let reply = host.dispatch(request.clone());
    assert!(reply["id"].is_string(), "{reply}");
    assert_eq!(reply, host.dispatch(request));
    drop(host);
    let mut host = Host::open_with_clock(&dir, clock).unwrap();
    assert_eq!(host.dispatch(tree)["projects"].as_array().unwrap().len(), 3);
    let day = host.dispatch(json!({"op":"daily","args":{"date":"2027-01-03","details":true}}));
    assert_eq!(day["total"], 195, "{day}");
    let items = day["items"].as_array().unwrap();
    assert_eq!(items.len(), 5);
    let unestimated = items
        .iter()
        .filter(|r| r["min"].is_null())
        .collect::<Vec<_>>();
    assert_eq!(unestimated.len(), 2);
    for name in ["资料核对", "外观复查"] {
        assert!(unestimated.iter().any(|r| r["name"] == name));
    }
    assert_eq!(
        items
            .iter()
            .map(|i| i["project"].as_str().unwrap())
            .collect::<std::collections::HashSet<_>>()
            .len(),
        3
    );
    assert!(
        items
            .iter()
            .all(|i| (i["min"].is_null() || i["min"].as_i64().unwrap() > 0)
                && i["slots"] == json!([]))
    );
    let overview = host.dispatch(
        json!({"op":"view.read","args":{"kind":"gantt","portfolio":true,"compare":true}}),
    );
    assert_eq!(overview["projects"].as_array().unwrap().len(), 3);
    for item in items {
        let rows = overview["rows"].as_array().unwrap();
        assert!(rows.iter().any(|r| r["id"] == item["id"]
            && r["start"].as_str().unwrap() <= "2027-01-03"
            && r["end"].as_str().unwrap() >= "2027-01-03"));
        assert!(
            rows.iter()
                .any(|r| r["project"] == item["project"] && r["kind"] == "milestone")
        );
    }
    let v = host.dispatch(
        json!({"op":"view.read","args":{"kind":"gantt","project":reply["id"],"compare":true}}),
    );
    let rows = v["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 23);
    let row = |name: &str| rows.iter().find(|r| r["name"] == name).unwrap();
    assert_eq!(row("设备选型")["baseline"]["end"], "2026-12-18");
    assert_eq!(row("样机装配")["progress"], 90);
    assert_eq!(row("通电验证")["dependencies"][0], row("样机装配")["id"]);
}
