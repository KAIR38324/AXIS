#[path = "support/roundtrip.rs"]
mod roundtrip;
mod support;

#[test]
fn q3() {
    let result = roundtrip::roundtrip(true);
    assert_eq!(result["missingLinks"], 1);
    assert_eq!(result["oldClientAllowed"], false);
    assert!(result["manualDiff"].is_object());
    assert_eq!(result["manualDiff"], result["mcpDiff"]);
    assert_eq!(result["afterUndoEnd"], "2026-12-06");
}
#[test]
fn reachable_link_is_not_packaged_or_deleted() {
    let result = roundtrip::roundtrip(false);
    assert_eq!(result["missingLinks"], 0);
    assert_eq!(result["manualDiff"], result["mcpDiff"]);
}
