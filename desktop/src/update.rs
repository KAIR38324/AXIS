use axis_core::Fault;
use serde_json::{Value, json};

/// Never contact a guessed endpoint or run an unverified installer.
/// No update feed or publisher key has been configured for local builds.
pub fn check_update() -> Result<Value, Fault> {
    Ok(
        json!({"status":"unavailable","installed":false,"version":env!("CARGO_PKG_VERSION"),
 "message":"尚未配置更新源，可继续离线使用。"}),
    )
}
#[cfg(test)]
mod tests {
    #[test]
    fn offline_check_does_not_install_or_claim_latest() {
        let r = super::check_update().unwrap();
        assert_eq!(r["status"], "unavailable");
        assert_eq!(r["installed"], false);
    }
}
