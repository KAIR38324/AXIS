mod support;

use serde_json::json;
use support::Rig;

#[test]
fn clipboard_files_are_managed_and_do_not_escape_the_import_directory() {
    let mut r = Rig::demo();
    for name in ["../outside.png", r"..\outside.png", "D:outside", ".", ""] {
        assert_eq!(
            r.call(
                "attachment.import",
                json!({"id":"E","name":name,"bytes":"QUJD"})
            )["code"],
            "INVALID"
        );
    }
    let a = r.call(
        "attachment.import",
        json!({"id":"E","name":"图纸.txt","bytes":"QUJD"}),
    );
    assert_eq!(a["mode"], "managed");
    let doc = r.call("attachment.list", json!({"id":"E"}));
    assert!(
        doc["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["ref"] == a["ref"] && f["available"] == true)
    );
    assert_eq!(
        r.call("attachment.image", json!({"id":"E","ref":a["ref"]}))["code"],
        "INVALID"
    );
    r.call(
        "document.stage",
        json!({"id":"E","blocks":[{"type":"paragraph","text":"检查图纸"}]}),
    );
    r.call("hide", json!({}));
    assert_eq!(
        r.call("document.get", json!({"id":"E"}))["text"],
        "检查图纸"
    );
}

#[test]
fn reopening_a_task_never_activates_the_window() {
    let mut r = Rig::demo();
    r.call("complete", json!({"id":"E"}));
    r.call("hide", json!({}));
    assert_eq!(r.call("reopen", json!({"id":"E"}))["completed"], false);
    assert_eq!(r.call("status", json!({}))["visible"], false);
    assert_eq!(r.call("reopen", json!({}))["visible"], true);
}

#[test]
fn d2() {
    let mut r = Rig::demo();
    r.call("timer.start", json!({"id":"E"}));
    assert_eq!(r.call("hide", json!({}))["timer"], "running");
    r.fail("flush");
    assert_eq!(r.call("quit", json!({}))["code"], "UNSAVED");
    let s = r.call("status", json!({}));
    assert_eq!(s["alive"], true);
    assert_eq!(s["timer"], "running");
    assert_eq!(s["visible"], true);
    assert_eq!(r.call("quit", json!({}))["activeServices"], 0);
}

#[test]
fn quit_ok() {
    let mut r = Rig::demo();
    r.call(
        "timer.start",
        json!({"id":"E","at":"2026-12-21T07:30:00+08:00"}),
    );
    assert_eq!(r.call("hide", json!({}))["visible"], false);
    assert_eq!(r.call("reopen", json!({}))["timer"], "running");
    assert_eq!(r.call("timer.resumeCheck", json!({}))["id"], "E");
    assert_eq!(r.call("quit", json!({}))["activeServices"], 0);
    assert_eq!(r.call("quit", json!({}))["activeServices"], 0);
    assert_eq!(r.call("timer.start", json!({"id":"E"}))["code"], "CLOSED");
    let path = r.path().to_owned();
    r.restart();
    assert_eq!(r.path(), path);
    assert_eq!(r.call("timer.resumeCheck", json!({}))["state"], "idle");
    let row = r.call("get", json!({"id":"E"}));
    assert_eq!(row["actual"].as_array().unwrap().len(), 1);
    assert_eq!(row["actual"][0]["minutes"], 30);
}

#[test]
fn hide_flushes_document_or_keeps_draft_for_retry() {
    let mut r = Rig::demo();
    let draft = json!({"id":"E","blocks":[{"type":"heading","text":"未提交输入"}]});
    assert_eq!(r.call("document.stage", draft.clone())["pending"], true);
    r.fail("flush");
    assert_eq!(r.call("hide", json!({}))["code"], "UNSAVED");
    assert_eq!(r.call("status", json!({}))["pending"], true);
    assert_eq!(r.call("status", json!({}))["visible"], true);
    assert_eq!(r.call("hide", json!({}))["visible"], false);
    assert_eq!(
        r.call("document.get", json!({"id":"E"}))["blocks"],
        draft["blocks"]
    );
    assert_eq!(r.call("status", json!({}))["pending"], false);
}

#[test]
fn quit_keeps_timer_until_document_commits() {
    let mut r = Rig::demo();
    r.call("timer.start", json!({"id":"E"}));
    let draft = json!({"id":"E","blocks":[{"type":"heading","text":"完全退出前"}]});
    r.call("document.stage", draft.clone());
    r.fail("flush");
    assert_eq!(r.call("quit", json!({}))["code"], "UNSAVED");
    assert_eq!(r.call("status", json!({}))["timer"], "running");
    assert_eq!(r.call("status", json!({}))["pending"], true);
    assert_eq!(r.call("quit", json!({}))["alive"], false);
    r.restart();
    assert_eq!(
        r.call("document.get", json!({"id":"E"}))["blocks"],
        draft["blocks"]
    );
    assert_eq!(
        r.call("get", json!({"id":"E"}))["actual"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn login_opt_in() {
    let mut r = Rig::demo();
    assert_eq!(r.call("status", json!({}))["login"], false);
    assert_eq!(r.call("login", json!({"enabled":true}))["login"], true);
    assert_eq!(r.call("login", json!({"enabled":false}))["login"], false);
}

#[test]
fn crash_recovery_remains_pending_after_normal_quit() {
    let mut r = Rig::demo();
    r.call("timer.start", json!({"id":"E"}));
    r.restart();
    assert_eq!(r.call("status", json!({}))["timer"], "pending");
    assert_eq!(r.call("quit", json!({}))["alive"], false);
    r.restart();
    assert_eq!(r.call("timer.resumeCheck", json!({}))["state"], "pending");
}
#[test]
fn workspace_midnights_follow_dst() {
    let mut r = Rig::demo();
    r.host().set_local_offset(|t| {
        let dst = (time::macros::datetime!(2026-03-08 07:00 UTC)
            ..time::macros::datetime!(2026-11-01 06:00 UTC))
            .contains(&t);
        Ok(time::UtcOffset::from_hms(if dst { -4 } else { -5 }, 0, 0).unwrap())
    });
    for (id, start, end, middle, minutes) in [
        (
            "E",
            "2026-03-07T23:50:00-05:00",
            "2026-03-09T00:10:00-04:00",
            "2026-03-09T00:00:00-04:00",
            1380,
        ),
        (
            "K",
            "2026-10-31T23:50:00-04:00",
            "2026-11-02T00:10:00-05:00",
            "2026-11-02T00:00:00-05:00",
            1500,
        ),
    ] {
        assert_eq!(r.call("timer.start", json!({"id":id,"at":start}))["id"], id);
        let result = r.call("timer.stop", json!({"at":end}));
        assert_eq!(result["minutes"], json!([10, minutes, 10]));
        let row = r.call("get", json!({"id":id}));
        let parts = &row["actual"];
        assert_eq!(parts[0]["start"], start);
        assert_eq!(parts[1]["end"], middle);
        assert_eq!(parts[2]["start"], middle);
        assert_eq!(parts[2]["end"], end);
    }
}

#[test]
fn new_project_requires_explicit_submit_or_clear_before_quit() {
    let mut r = Rig::demo();
    r.call("ui.draft", json!({"dirty":true}));
    assert_eq!(r.call("hide", json!({}))["visible"], false);
    assert_eq!(r.call("quit", json!({}))["code"], "UNSAVED");
    assert_eq!(r.call("status", json!({}))["visible"], true);
    assert_eq!(r.call("status", json!({}))["alive"], true);
    r.call("ui.draft", json!({"dirty":false}));
    assert_eq!(r.call("quit", json!({}))["alive"], false);
}

#[test]
fn editing_after_conflict_does_not_rebase_without_review() {
    let mut r = Rig::demo();
    let draft = json!({"id":"E","blocks":[{"type":"heading","text":"自己的修改"}]});
    r.call("document.stage", draft.clone());
    let other = json!({"id":"E","blocks":[{"type":"heading","text":"其他修改"}]});
    let rev = r.call("document.save", other.clone())["revision"].clone();
    r.call("document.stage", draft.clone());
    assert_eq!(r.call("hide", json!({}))["code"], "UNSAVED");
    assert_eq!(
        r.call("document.get", json!({"id":"E"}))["blocks"],
        other["blocks"]
    );
    let mut reviewed = draft.clone();
    reviewed["revision"] = rev;
    r.call("document.stage", reviewed);
    assert_eq!(r.call("document.flush", json!({}))["pending"], false);
    assert_eq!(
        r.call("document.get", json!({"id":"E"}))["blocks"],
        draft["blocks"]
    );
}

#[test]
fn login_failure_keeps_previous_state() {
    let mut r = Rig::demo();
    r.host()
        .on_login(false, |_| Err(axis_core::Fault::new("LOGIN", "注册失败")));
    assert_eq!(r.call("login", json!({"enabled":true}))["code"], "LOGIN");
    assert_eq!(r.call("status", json!({}))["login"], false);
}

#[test]
fn tray_rechecks_live_input_after_failed_draft_notification_and_save() {
    let mut r = Rig::demo();
    r.call("timer.start", json!({"id":"E"}));
    assert_eq!(r.call("ui.draft", json!({"dirty":null}))["code"], "INVALID");
    r.fail("receipt");
    assert_eq!(
        r.call("project.create", json!({"name":"待确认的项目"}))["code"],
        "WRITE_FAILED"
    );
    assert_eq!(r.call("hide", json!({}))["draft"], false);
    for draft in [Some(true), None] {
        let err = axis_desktop::lifecycle::checked_quit(r.host(), draft).unwrap_err();
        assert_eq!(err.code, "UNSAVED");
        let state = r.call("status", json!({}));
        assert_eq!(state["alive"], true);
        assert_eq!(state["visible"], true);
        assert_eq!(state["timer"], "running");
    }
    assert_eq!(
        axis_desktop::lifecycle::checked_quit(r.host(), Some(false)).unwrap()["activeServices"],
        0
    );
}

#[test]
fn missing_webview_reply_cannot_authorize_quit() {
    let mut r = Rig::demo();
    assert_eq!(r.call("hide", json!({}))["draft"], false);
    assert_eq!(
        axis_desktop::lifecycle::checked_quit(r.host(), None)
            .unwrap_err()
            .code,
        "UNSAVED"
    );
    assert_eq!(r.call("status", json!({}))["visible"], true);
    assert_eq!(r.call("status", json!({}))["alive"], true);
}
