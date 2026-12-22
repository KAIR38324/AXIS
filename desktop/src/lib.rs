use axis_core::{Context, Fault, Store, execute};
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    path::Path,
};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use uuid::Uuid;

#[cfg(windows)]
mod activation;
pub mod backup;
mod clipboard;
pub mod lifecycle;
mod mcp;
pub mod preferences;
pub mod restore;
pub mod update;

fn storage() -> Fault {
    Fault::new("STORAGE", "无法打开工作区")
}

pub struct Host {
    store: Store,
    root: std::path::PathBuf,
    data: std::path::PathBuf,
    workspace: String,
    session: String,
    restore_preview: Option<restore::Preview>,
    local_offset: Option<axis_core::store::LocalOffset>,
    last_daily: Option<time::Date>,
    lifecycle: lifecycle::Lifecycle,
    clock: Box<dyn Fn() -> OffsetDateTime + Send>,
    changed: Option<Box<dyn Fn(Value) + Send>>,
    mcp: Option<axis_mcp::Service>,
    #[cfg(windows)]
    activation: activation::Activation,
    // Drop the connection before releasing the lease.
    _lease: File,
    installation: Option<preferences::Installation>,
}

impl Host {
    pub fn open(path: &Path) -> Result<Host, Fault> {
        let mut host = Self::open_with_clock(path, || {
            OffsetDateTime::now_local().unwrap_or_else(|_| OffsetDateTime::now_utc())
        })?;
        host.set_local_offset(|instant| {
            time::UtcOffset::local_offset_at(instant)
                .map_err(|_| Fault::new("CLOCK", "无法读取本地时区"))
        });
        Ok(host)
    }

    pub fn open_with_clock(
        path: &Path,
        clock: impl Fn() -> OffsetDateTime + Send + 'static,
    ) -> Result<Host, Fault> {
        Self::open_root(path, clock, false, None)
    }

    fn lease(file: &Path) -> Result<File, Fault> {
        let mut options = File::options();
        options.create(true).read(true).write(true).truncate(false);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            use windows_sys::Win32::Storage::FileSystem::{FILE_SHARE_READ, FILE_SHARE_WRITE};
            options.share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE);
        }
        let lease = options.open(file).map_err(|_| storage())?;
        #[cfg(windows)]
        let activation = activation::Activation::new(&lease)?;
        match lease.try_lock() {
            Ok(()) => (),
            Err(fs::TryLockError::WouldBlock) => {
                #[cfg(windows)]
                activation.signal()?;
                return Err(Fault::new("ALREADY_OPEN", "工作区已打开"));
            }
            Err(_) => return Err(storage()),
        }
        Ok(lease)
    }

    fn open_root(
        path: &Path,
        clock: impl Fn() -> OffsetDateTime + Send + 'static,
        existing: bool,
        verify_at: Option<&Path>,
    ) -> Result<Host, Fault> {
        if !existing {
            fs::create_dir_all(path).map_err(|_| storage())?;
        }
        if existing && !path.join("axis.lock").is_file() {
            return Err(storage());
        }
        let lease = Self::lease(&path.join("axis.lock"))?;
        #[cfg(windows)]
        let activation = activation::Activation::new(&lease)?;
        if path
            .join("axis-incomplete")
            .try_exists()
            .map_err(|_| storage())?
        {
            return Err(storage());
        }
        let (workspace, data) = restore::active(path)?;
        if existing {
            preferences::check_database(&data)?;
        }
        if let Some(home) = verify_at {
            restore::verified_schema(&data, home, true)?;
        }
        Ok(Self {
            store: Store::open(&data)?,
            data,
            workspace,
            session: Uuid::new_v4().to_string(),
            restore_preview: None,
            local_offset: None,
            root: path.to_owned(),
            last_daily: None,
            clock: Box::new(clock),
            changed: None,
            mcp: None,
            lifecycle: lifecycle::Lifecycle::default(),
            #[cfg(windows)]
            activation,
            _lease: lease,
            installation: None,
        })
    }

    #[cfg(windows)]
    pub fn activation(&self) -> activation::Activation {
        self.activation.clone()
    }

    pub fn set_local_offset(
        &mut self,
        resolve: fn(OffsetDateTime) -> Result<time::UtcOffset, Fault>,
    ) {
        self.local_offset = Some(resolve);
        self.store.set_local_offset(resolve);
    }
    pub fn on_login(
        &mut self,
        enabled: bool,
        register: impl Fn(bool) -> Result<(), Fault> + Send + 'static,
    ) {
        self.lifecycle.login = enabled;
        self.lifecycle.register = Box::new(register);
    }

    pub fn login_enabled(&self) -> bool {
        self.lifecycle.login
    }

    pub fn on_change(&mut self, callback: impl Fn(Value) + Send + 'static) {
        self.changed = Some(Box::new(callback));
    }

    pub fn data_dir(&self) -> &Path {
        &self.data
    }

    /// Scope persistent receipts and external grants to the current installation of the data.
    pub fn workspace_id(&self) -> &str {
        &self.workspace
    }

    pub fn dispatch(&mut self, req: Value) -> Value {
        self.local(req)
            .unwrap_or_else(|e| json!({"code":e.code,"message":e.message}))
    }

    fn local(&mut self, req: Value) -> Result<Value, Fault> {
        if !req["args"].is_object() || !req["op"].is_string() {
            return Err(Fault::new("INVALID", "参数无效"));
        }
        let action = req["op"].as_str().unwrap();
        if self.lifecycle.closed {
            return lifecycle::transition(self, action);
        }
        if req.get("session").is_some_and(|s| s != &self.session) {
            return Err(Fault::new("STALE_SESSION", "工作区已切换，请重新加载"));
        }
        match action {
            op if op.starts_with("access.") => {
                if req.get("origin").is_some_and(|origin| origin != "ui") {
                    return Err(Fault::new("FORBIDDEN", "仅限本机用户"));
                }
                if matches!(&op[7..], "pending" | "approve" | "reject" | "restore") {
                    return self.access_decision(&op[7..], req["args"].clone());
                }
                let service = self
                    .mcp
                    .as_ref()
                    .ok_or_else(|| Fault::new("UNAVAILABLE", "本机 MCP 通道未启动"))?;
                let mut result =
                    service.local(&op[7..], req["args"].clone(), &self.access_context()?);
                if result.get("token").is_some() {
                    result["command"] = json!(std::env::current_exe().map_err(|_| storage())?);
                }
                if !matches!(op,"access.clients"|"access.diagnostics") {
                    self.approvals_changed()
                }
                Ok(result)
            }
            "status" => {
                let mut status = lifecycle::transition(self, action)?;
                status["workspace"] = json!(self.workspace);
                status["session"] = json!(self.session);
                status["data"] = json!(self.data);
                Ok(status)
            }
            "settings" | "storage.move" | "update.check" => preferences::preferences(self, &req),
            "restore.preview" | "restore.confirm" | "restore.cancel" => {
                if req.get("origin").is_some_and(|origin| origin != "ui") {
                    return Err(Fault::new("FORBIDDEN", "恢复只能由本机窗口确认"));
                }
                restore::local(self, action, &req["args"])
            }
            "backup.idle" => {
                let date = (self.clock)().date();
                if self.last_daily == Some(date) {
                    return Ok(json!({"created":0}));
                }
                let result = backup::backup(self, "daily")?;
                self.last_daily = Some(date);
                Ok(result)
            }
            "backup" => backup::create(self, &req["args"]),
            "backup.list" => backup::list(self),
            "backup.settings" => backup::settings(self, &req["args"]),
            "quit" | "hide" => lifecycle::transition(self, action),
            "reopen" if req["args"].get("id").is_none() => lifecycle::transition(self, action),
            "login" => {
                let enabled = req["args"]["enabled"]
                    .as_bool()
                    .ok_or_else(|| Fault::new("INVALID", "请指定登录启动选项"))?;
                lifecycle::transition(
                    self,
                    if enabled == self.lifecycle.login {
                        "status"
                    } else {
                        "login"
                    },
                )
            }
            "ui.draft" => {
                self.lifecycle.draft = req["args"]["dirty"]
                    .as_bool()
                    .ok_or_else(|| Fault::new("INVALID", "缺少输入状态"))?;
                Ok(json!({"draft":self.lifecycle.draft}))
            }
            "document.stage" => lifecycle::stage(self, req),
            "document.discard" => lifecycle::discard(self, &req),
            "attachment.import" => clipboard::import(self, req),
            "attachment.image" => clipboard::image(self, &req["args"]),
            "document.flush" => {
                lifecycle::flush(self)?;
                Ok(json!({"pending":false,"revision":self.store.revision()?}))
            }
            _ => self.command(req),
        }
    }

    fn command(&mut self, req: Value) -> Result<Value, Fault> {
        let revision = self.store.revision()?;
        let mut command = json!({"op":req["op"],"args":req["args"]});
        command["key"] = req
            .get("key")
            .cloned()
            .unwrap_or_else(|| json!(Uuid::new_v4().to_string()));
        command["revision"] = req
            .get("revision")
            .cloned()
            .unwrap_or_else(|| json!(revision));
        let local = self.context()?;
        let mut reply = execute(&mut self.store, &local, command);
        self.notify_change();
        if reply.is_object() && reply.get("code").is_none() && reply.get("revision").is_none() {
            reply["revision"] = json!(revision);
        }
        Ok(reply)
    }
    fn context(&self) -> Result<Context, Fault> {
        Ok(Context {
            actor: "local".into(),
            workspace: self.workspace.clone(),
            scopes: vec!["*".into()],
            projects: vec!["*".into()],
            now: (self.clock)()
                .format(&Rfc3339)
                .map_err(|_| Fault::new("CLOCK", "无法读取本地时间"))?,
            origin: "ui".into(),
        })
    }
    fn access_context(&self) -> Result<Context, Fault> {
        let mut ctx = self.context()?;
        ctx.workspace = format!(
            "{}|{}",
            self.root.canonicalize().map_err(|_| storage())?.display(),
            self.workspace
        );
        Ok(ctx)
    }
    pub fn enable_mcp(&mut self, control: &Path) -> Result<axis_mcp::LocalConfig, Fault> {
        let service = axis_mcp::Service::open(control)?;
        let config = service.config();
        self.mcp = Some(service);
        Ok(config)
    }
    fn notify_change(&mut self) {
        if let Some(change) = self.store.take_change()
            && let Some(notify) = &self.changed
        {
            notify(change);
        }
    }
}
