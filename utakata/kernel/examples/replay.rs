//! Replay JSON requests (one per line, from stdin) natively and print each
//! response's `ok` and the final state hash — to compare with the same
//! requests sent to kernel.wasm (`node tools/replay.mjs < script`).
use std::io::BufRead;
use utakata_kernel::api::Session;

fn main() {
    let mut s = Session::new();
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        if line.trim().is_empty() {
            continue;
        }
        let r: serde_json::Value = serde_json::from_str(&s.handle(&line)).unwrap();
        println!("{} {}", r["ok"], line.chars().take(60).collect::<String>());
    }
    let h: serde_json::Value = serde_json::from_str(&s.handle(r#"{"cmd":"state_hash"}"#)).unwrap();
    println!("hash {}", h["hash"]);
}
