//! The JSON command boundary. Everything a host (browser Observatory, tests,
//! later the game engine) can do to a world goes through [`Session::handle`]:
//! one JSON request in, one JSON response out. Responses are always an object
//! with `"ok": true|false`; failures carry `"error"`.

use serde_json::{json, Value};

/// Kernel API version. Bump when a command or response shape changes incompatibly.
pub const API_VERSION: u32 = 1;

/// One host session: holds at most one world.
#[derive(Default)]
pub struct Session {}

impl Session {
    pub fn new() -> Session {
        Session::default()
    }

    /// Handle one request. Never panics on malformed input.
    pub fn handle(&mut self, request: &str) -> String {
        let response = match serde_json::from_str::<Value>(request) {
            Ok(req) => self.dispatch(&req),
            Err(e) => fail(format!("invalid JSON request: {e}")),
        };
        response.to_string()
    }

    fn dispatch(&mut self, req: &Value) -> Value {
        match req.get("cmd").and_then(Value::as_str) {
            Some("ping") => json!({ "ok": true, "kernel": "utakata", "api": API_VERSION }),
            Some(other) => fail(format!("unknown cmd: {other}")),
            None => fail("request needs a string field \"cmd\"".to_string()),
        }
    }
}

/// Build a failure response.
pub fn fail(message: String) -> Value {
    json!({ "ok": false, "error": message })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ping_and_errors() {
        let mut s = Session::new();
        let v: Value = serde_json::from_str(&s.handle(r#"{"cmd":"ping"}"#)).unwrap();
        assert_eq!(v["ok"], true);
        assert_eq!(v["api"], API_VERSION);
        for bad in ["", "{", "[]", r#"{"cmd":1}"#, r#"{"cmd":"nope"}"#] {
            let v: Value = serde_json::from_str(&s.handle(bad)).unwrap();
            assert_eq!(v["ok"], false, "{bad}");
            assert!(v["error"].is_string());
        }
    }
}
