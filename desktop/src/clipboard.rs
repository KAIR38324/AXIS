use super::{Fault, Host, Value, fs, json};
use base64::{Engine, engine::general_purpose::STANDARD};
use std::{
    io::{Read, Write},
    path::Path,
};

fn invalid() -> Fault {
    Fault::new("INVALID", "附件无效，请选择本地文件重试")
}
fn storage() -> Fault {
    Fault::new("STORAGE", "无法读取或保存附件")
}

fn component(s: &str) -> bool {
    !s.is_empty()
        && !s.contains(['/', '\\', ':', '\0'])
        && !s.ends_with([' ', '.'])
        && Path::new(s).file_name().and_then(|v| v.to_str()) == Some(s)
}

// Dropped web files and clipboard data have no trusted source path. Stage them
// in a private temporary directory and use the normal managed-copy transaction.
pub fn import(host: &mut Host, mut req: Value) -> Result<Value, Fault> {
    let a = &req["args"];
    let name = a["name"]
        .as_str()
        .filter(|s| component(s))
        .ok_or_else(invalid)?;
    let bytes = a["bytes"]
        .as_str()
        .filter(|v| v.len() <= 48 * 1024 * 1024)
        .ok_or_else(invalid)?;
    let data = STANDARD.decode(bytes).map_err(|_| invalid())?;
    let dir = tempfile::tempdir().map_err(|_| storage())?;
    let path = dir.path().join(name);
    fs::File::create_new(&path)
        .and_then(|mut f| f.write_all(&data))
        .map_err(|_| storage())?;
    req["args"] = json!({"id":a["id"],"mode":"managed","path":path});
    req["op"] = json!("attachment.add");
    host.command(req)
}

// Only a verified, managed raster image attached to this record may be previewed.
pub fn image(host: &mut Host, a: &Value) -> Result<Value, Fault> {
    let key = a["ref"]
        .as_str()
        .filter(|s| component(s))
        .ok_or_else(invalid)?;
    let list = host.command(json!({"op":"attachment.list","args":{"id":a["id"]}}))?;
    if !list["items"].as_array().is_some_and(|files| {
        files
            .iter()
            .any(|f| f["ref"] == key && f["mode"] == "managed" && f["available"] == true)
    }) {
        return Err(invalid());
    }
    let mut data = Vec::new();
    let limit = 16 * 1024 * 1024;
    fs::File::open(host.data.join("attachments").join(key))
        .map_err(|_| storage())?
        .take(limit + 1)
        .read_to_end(&mut data)
        .map_err(|_| storage())?;
    if data.len() as u64 > limit {
        return Err(invalid());
    }
    let mime = if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        "image/png"
    } else if data.starts_with(&[255, 216, 255]) {
        "image/jpeg"
    } else if data.starts_with(b"RIFF") && data.get(8..12) == Some(b"WEBP") {
        "image/webp"
    } else {
        return Err(invalid());
    };
    Ok(json!({"url":format!("data:{mime};base64,{}",STANDARD.encode(&data))}))
}
