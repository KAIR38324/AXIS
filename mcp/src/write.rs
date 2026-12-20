use super::{
    Context, Fault, Store, Value,
    catalog::{Kind, TOOLS, Tool, all, has},
    denied, execute, invalid, json, query,
};

pub fn envelope(op: &str, mut args: Value) -> Result<Value, Fault> {
    let map = args.as_object_mut().ok_or_else(invalid)?;
    let key = map.remove("key").ok_or_else(invalid)?;
    let revision = map.remove("revision").ok_or_else(invalid)?;
    if key
        .as_str()
        .is_none_or(|s| s.trim().is_empty() || s.len() > 200)
        || revision.as_i64().is_none_or(|v| v < 1)
    {
        return Err(invalid());
    }
    Ok(json!({"op":op,"args":args,"key":key,"revision":revision}))
}
pub fn write(s: &mut Store, c: &Context, tool: &Tool, args: Value) -> Result<Value, Fault> {
    let op = tool.op;
    let mut authorized = c.clone();
    if op == "batch" {
        for sub in args["ops"].as_array().ok_or_else(invalid)? {
            let entry = TOOLS
                .iter()
                .find(|t| sub["op"] == t.op && t.kind == Kind::Write)
                .ok_or_else(denied)?;
            if !entry.allowed(c) {
                return Err(denied());
            }
        }
    }
    if op == "template.apply"
        && (args["includeAttachments"] == true || args["includeExternal"] == true)
        && !has(c, "files")
    {
        return Err(denied());
    }
    if op == "view.save"
        && ((args["kind"] == "history" && !has(c, "history"))
            || (args["kind"] == "day" && !has(c, "calendar")))
    {
        return Err(denied());
    }
    // Dedicated baseline/structure permissions authorize exactly the mapped command.
    if !has(c, "write") {
        authorized.scopes.push(op.to_owned())
    }
    let req = envelope(op, args)?;
    let mut result = execute(s, &authorized, req);
    if result["code"] == "FORBIDDEN" || (!all(c) && result["code"] == "NOT_FOUND") {
        return Err(denied());
    }
    query::clean(&mut result, c);
    Ok(result)
}
