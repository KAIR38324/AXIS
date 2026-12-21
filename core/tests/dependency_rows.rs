mod support;
use serde_json::json;
use support::Lab;

#[test]
fn dependency_labels_follow_both_projects_without_exposing_out_of_scope_names() {
    let mut h = Lab::demo();
    let args = json!({"id":"E","target":"B-task"});
    assert_eq!(h.call("dependency.set", args.clone())["enabled"], true);
    let a = json!({"project":"A","where":{"id":["E"]},"relations":true});
    let b = json!({"project":"B","relations":true});
    let source = h.call("view.read", b.clone());
    assert_eq!(source["rows"][0]["successors"][0]["name"], "E");
    assert_eq!(
        h.call("view.read", a.clone())["rows"][0]["predecessors"][0]["name"],
        "B-task"
    );
    h.context.projects = vec!["B".into()];
    let limited = h.call("view.read", b.clone());
    assert!(limited["rows"][0]["successors"].is_null());
    h.context.projects = vec!["*".into()];
    assert_eq!(
        h.call(
            "dependency.set",
            json!({"id":"E","target":"B-task","enabled":false})
        )["enabled"],
        false
    );
    assert!(h.call("view.read", a)["rows"][0]["predecessors"].is_null());
    assert!(h.call("view.read", b)["rows"][0]["successors"].is_null());
}
