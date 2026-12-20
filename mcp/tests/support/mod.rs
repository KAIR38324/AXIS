#![allow(dead_code)]
#[path = "../../../core/tests/support/mod.rs"]
mod core_fixture;
use axis_core::{Context, Store, execute};
use axis_mcp::Service;
use serde_json::{Value, json};
use std::path::PathBuf;
pub struct Client {
    pub host: Service,
    pub context: Context,
    pub token: String,
    pub store: Store,
    pub home: PathBuf,
    _root: tempfile::TempDir,
}
impl Client {
    pub fn demo() -> Self {
        let lab = core_fixture::Lab::demo();
        let context = lab.context.clone();
        let (root, path) = lab.into_fixture();
        let home = root.path().join("control");
        let host = Service::open(&home).unwrap();
        let store = Store::open(&path).unwrap();
        let mut c = Self {
            host,
            store,
            home,
            context,
            token: String::new(),
            _root: root,
        };
        c.grant(json!(["A"]), json!(["read", "write", "calendar"]));
        c
    }
    pub fn grant(&mut self, projects: Value, scopes: Value) {
        let a = self.local(
            "grant",
            json!({"client":"test","projects":projects,"scopes":scopes}),
        );
        self.token = a["token"].as_str().unwrap().to_owned();
    }
    pub fn local(&mut self, op: &str, mut args: Value) -> Value {
        if matches!(op, "pending" | "approve" | "reject") {
            return self.host.decision(op, args, &self.context, &mut self.store);
        }
        if matches!(op, "grant" | "revoke" | "clients") {
            return self.host.local(op, args, &self.context);
        }
        let key = args
            .as_object_mut()
            .unwrap()
            .remove("key")
            .unwrap_or_else(|| json!(uuid::Uuid::new_v4().to_string()));
        let revision = self.store.revision().unwrap();
        execute(
            &mut self.store,
            &self.context,
            json!({"op":op,"args":args,"key":key,"revision":revision}),
        )
    }
    pub fn wire(&mut self, msg: Value) -> Value {
        self.host
            .rpc(&self.token, msg, &self.context, &mut self.store)
    }
    pub fn ask(&mut self, name: &str, args: Value) -> Value {
        let reply=self.wire(json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":name,"arguments":args}}));
        reply["result"]["structuredContent"].clone()
    }
}
