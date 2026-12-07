//! Native half of the native == WASM check, and the native timings:
//! `cargo run --release --example hash -- <seed> <years> [checkpoints]`
//! Prints `seed=<s> year=<y> day=<d> population=<p> events=<n> hash=<16 hex>`
//! at play start and after each checkpoint (stdout), timings on stderr.
//! `tools/determinism.mjs` prints the same lines from kernel.wasm.
use serde_json::{json, Value};
use std::time::Instant;
use utakata_kernel::api::Session;

fn call(s: &mut Session, req: Value) -> Value {
    let out: Value = serde_json::from_str(&s.handle(&req.to_string())).expect("valid JSON");
    assert_eq!(out["ok"], true, "{req} -> {out}");
    out
}

fn line(s: &mut Session, seed: u64, year: i64) {
    let sum = call(s, json!({"cmd": "summary"}));
    let hash = call(s, json!({"cmd": "state_hash"}));
    println!("seed={seed} year={year} day={} population={} events={} hash={}", sum["day"], sum["population"], sum["events"], hash["hash"].as_str().unwrap());
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let seed: u64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(1);
    let years: i64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(100);
    let checkpoints: i64 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(4).max(1);
    let mut s = Session::new();
    let t = Instant::now();
    call(&mut s, json!({"cmd": "new", "seed": seed.to_string()}));
    eprintln!("native: new (150-year pre-roll) {:?}", t.elapsed());
    line(&mut s, seed, 0);
    let t = Instant::now();
    let mut done = 0;
    for c in 1..=checkpoints {
        let target = years * c / checkpoints;
        call(&mut s, json!({"cmd": "step", "days": (target - done) * 360}));
        done = target;
        line(&mut s, seed, target);
    }
    eprintln!("native: {years}-year skip {:?}", t.elapsed());
    let t = Instant::now();
    let h = call(&mut s, json!({"cmd": "state_hash"}));
    eprintln!("native: state_hash {:?} ({})", t.elapsed(), h["hash"].as_str().unwrap());
    let t = Instant::now();
    let saved = call(&mut s, json!({"cmd": "save"}));
    eprintln!("native: save {:?} ({} bytes)", t.elapsed(), saved["data"].as_str().unwrap().len());
}
