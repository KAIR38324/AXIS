//! All transitions run under the same exclusive Host borrow as ordinary commands.
use crate::{Fault, Host};
use serde_json::{Value, json};

pub(crate) struct Lifecycle {
    pub(crate) visible: bool,
    pub(crate) closed: bool,
    pub(crate) login: bool,
    pub(crate) register: Box<dyn Fn(bool) -> Result<(), Fault> + Send>,
    pending: Option<Value>,
    pub(crate) draft: bool,
}

impl Default for Lifecycle {
    fn default() -> Self {
        Self {
            visible: true,
            closed: false,
            login: false,
            register: Box::new(|_| Ok(())),
            pending: None,
            draft: false,
        }
    }
}

// A single editor may replace its draft, but switching objects must save first.
// Keep the request (including optimistic revision and key) intact on failure.
pub(crate) fn stage(host: &mut Host, mut req: Value) -> Result<Value, Fault> {
    let id = &req["args"]["id"];
    if !id.is_string() || !req["args"]["blocks"].is_array() {
        return Err(Fault::new("INVALID", "正文参数无效"));
    }
    if host
        .lifecycle
        .pending
        .as_ref()
        .is_some_and(|p| &p["args"]["id"] != id)
    {
        flush(host)?;
    }
    req["op"] = json!("document.save");
    if req.get("revision").is_none() {
        req["revision"] = match &host.lifecycle.pending {
            Some(pending) => pending["revision"].clone(),
            None => json!(host.store.revision()?),
        };
    }
    host.lifecycle.pending = Some(req);
    Ok(json!({"pending":true}))
}

pub(crate) fn discard(host: &mut Host, req: &Value) -> Result<Value, Fault> {
    let id = &req["args"]["id"];
    if !id.is_string()
        || req["revision"] != host.store.revision()?
        || host
            .lifecycle
            .pending
            .as_ref()
            .is_some_and(|p| &p["args"]["id"] != id)
    {
        return Err(Fault::new("CONFLICT", "内容已经变更，请重新核对最新正文"));
    }
    host.lifecycle.pending = None;
    Ok(json!({"pending":false}))
}

pub fn flush(host: &mut Host) -> Result<(), Fault> {
    if let Some(req) = host.lifecycle.pending.clone() {
        let reply = host.command(req)?;
        if reply["code"].is_string() {
            return Err(Fault::new(
                "UNSAVED",
                if reply["code"] == "CONFLICT" {
                    "内容已经变更，请核对正文后重试"
                } else {
                    "正文未能保存，请检查输入和磁盘后重试"
                },
            ));
        }
        host.lifecycle.pending = None;
    }
    Ok(())
}

fn timer(host: &mut Host) -> Result<Value, Fault> {
    let state = host.command(json!({"op":"timer.resumeCheck","args":{}}))?;
    if !state["state"].is_string() {
        return Err(Fault::new("UNSAVED", "未能读取计时状态，请重试"));
    }
    Ok(state["state"].clone())
}

fn settle(host: &mut Host, quit: bool) -> Result<Value, Fault> {
    flush(host)?;
    if quit && host.lifecycle.draft {
        return Err(Fault::new(
            "UNSAVED",
            "项目尚未创建。请取消退出，新建项目或清空项目名称后再退出。",
        ));
    }
    let state = timer(host)?;
    // A previous session's timer must remain pending for manual confirmation.
    if quit && state == "running" {
        let reply = host.command(json!({"op":"timer.stop","args":{}}))?;
        if reply["code"].is_string() {
            return Err(Fault::new(
                "UNSAVED",
                "计时未能结清，请检查结束时间和磁盘后重试",
            ));
        }
        return Ok(json!("idle"));
    }
    Ok(state)
}

fn status(host: &Host, timer: Value) -> Value {
    let life = &host.lifecycle;
    json!({"alive":!life.closed, "visible":life.visible, "timer":timer,
        "pending":life.pending.is_some(),"draft":life.draft, "login":life.login,
        "activeServices":usize::from(!life.closed)})
}

/// Native quit needs a fresh answer from the editor. An earlier ui.draft
/// notification may have failed or still be in flight.
pub fn checked_quit(host: &mut Host, draft: Option<bool>) -> Result<Value, Fault> {
    let Some(dirty) = draft else {
        host.lifecycle.visible = true;
        return Err(Fault::new(
            "UNSAVED",
            "无法核对窗口中的输入，AXIS 已保留窗口。请重试。",
        ));
    };
    host.lifecycle.draft = dirty;
    transition(host, "quit")
}

pub fn transition(host: &mut Host, action: &str) -> Result<Value, Fault> {
    if host.lifecycle.closed {
        return match action {
            "status" | "quit" => Ok(status(host, json!("idle"))),
            _ => Err(Fault::new("CLOSED", "工作区已退出")),
        };
    }
    let state = match action {
        "hide" | "quit" => {
            let quit = action == "quit";
            match settle(host, quit) {
                Ok(state) => {
                    host.lifecycle.visible = false;
                    host.lifecycle.closed = quit;
                    state
                }
                Err(error) => {
                    host.lifecycle.visible = true;
                    return Err(if error.code == "UNSAVED" {
                        error
                    } else {
                        Fault::new("UNSAVED", "工作区未能保存，请检查磁盘后重试")
                    });
                }
            }
        }
        "reopen" => {
            host.lifecycle.visible = true;
            timer(host)?
        }
        "login" => {
            let state = timer(host)?;
            let enabled = !host.lifecycle.login;
            (host.lifecycle.register)(enabled)?;
            host.lifecycle.login = enabled;
            state
        }
        "status" => timer(host)?,
        _ => return Err(Fault::new("INVALID", "未知窗口操作")),
    };
    Ok(status(host, state))
}
