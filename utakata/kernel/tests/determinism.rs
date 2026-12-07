//! Determinism: the same seed always gives the same world, whatever the
//! stepping pattern, across save/load, and however much one looks at it.

use serde_json::{json, Value};
use utakata_kernel::api::{state_hash, Session};
use utakata_kernel::worldgen;

fn call(s: &mut Session, req: Value) -> Value {
    let out: Value = serde_json::from_str(&s.handle(&req.to_string())).expect("valid JSON");
    assert_eq!(out["ok"], true, "{req} -> {out}");
    out
}

fn hash(s: &mut Session) -> String {
    call(s, json!({"cmd": "state_hash"}))["hash"].as_str().unwrap().to_string()
}

#[test]
fn same_seed_same_world_over_150_years() {
    // checkpoints at years 30, 70, 110, 150 and after 10 years of play-like stepping
    let mut a = worldgen::generate_with(7, 30);
    let mut b = worldgen::generate_with(7, 30);
    let mut seen = Vec::new();
    for leg in [0, 40, 40, 40, 10] {
        a.step(leg * 360);
        b.step(leg * 360);
        let (ha, hb) = (state_hash(&a), state_hash(&b));
        assert_eq!(ha, hb, "diverged at day {}", a.day);
        assert_eq!(ha.len(), 16);
        seen.push(ha);
    }
    seen.dedup();
    assert_eq!(seen.len(), 5, "the world must keep changing");
    println!("seed 7 after {} days: {} persons, {} events, hash {}", a.day, a.persons.len(), a.log.len(), seen[4]);
}

#[test]
fn different_seeds_differ() {
    let a = worldgen::generate_with(1, 25);
    let b = worldgen::generate_with(2, 25);
    assert_ne!(state_hash(&a), state_hash(&b));
    assert_ne!(a.settlements[0].name, b.settlements[0].name);
}

#[test]
fn one_long_step_equals_many_short_ones() {
    let mut a = Session::new();
    let mut b = Session::new();
    call(&mut a, json!({"cmd": "new", "seed": 11, "preroll_years": 30}));
    call(&mut b, json!({"cmd": "new", "seed": "11", "preroll_years": 30}));
    assert_eq!(hash(&mut a), hash(&mut b));
    call(&mut a, json!({"cmd": "step", "days": 360}));
    for _ in 0..360 {
        call(&mut b, json!({"cmd": "step", "days": 1}));
    }
    assert_eq!(hash(&mut a), hash(&mut b));
    // waiting is stepping, seen from one place
    call(&mut a, json!({"cmd": "wait", "days": 45}));
    call(&mut b, json!({"cmd": "step", "days": 45}));
    assert_eq!(hash(&mut a), hash(&mut b));
}

#[test]
fn save_load_continue_equals_uninterrupted() {
    let mut a = Session::new();
    call(&mut a, json!({"cmd": "new", "seed": 5, "preroll_years": 40}));
    call(&mut a, json!({"cmd": "step", "days": 400}));
    let saved = call(&mut a, json!({"cmd": "save"}))["data"].as_str().unwrap().to_string();
    println!("save size: {} bytes for {} people ever", saved.len(), a.world().unwrap().persons.len());
    let mut b = Session::new();
    let loaded = call(&mut b, json!({"cmd": "load", "data": saved}));
    assert_eq!(loaded["day"], call(&mut a, json!({"cmd": "summary"}))["day"]);
    assert_eq!(hash(&mut a), hash(&mut b), "a loaded world is the saved world");
    call(&mut a, json!({"cmd": "step", "days": 720}));
    call(&mut b, json!({"cmd": "step", "days": 720}));
    assert_eq!(hash(&mut a), hash(&mut b), "save -> load -> continue must equal the uninterrupted run");
    // the indexes rebuilt on load answer queries identically
    for req in [
        json!({"cmd": "chronicle", "limit": 50}),
        json!({"cmd": "scene"}),
        json!({"cmd": "chronicle", "settlement": 0, "min_sig": 1, "limit": 30}),
        json!({"cmd": "lore", "settlement": 0, "limit": 200}),
        json!({"cmd": "lore", "settlement": 1, "limit": 200}),
        json!({"cmd": "wait", "days": 60}),
    ] {
        assert_eq!(call(&mut a, req.clone()), call(&mut b, req));
    }
}

#[test]
fn looking_changes_nothing() {
    let mut s = Session::new();
    call(&mut s, json!({"cmd": "new", "seed": 9, "preroll_years": 40}));
    call(&mut s, json!({"cmd": "step", "days": 200}));
    let before = hash(&mut s);
    let n = call(&mut s, json!({"cmd": "summary"}))["settlements"].as_u64().unwrap();
    for id in 0..n {
        call(&mut s, json!({"cmd": "settlement", "id": id}));
        call(&mut s, json!({"cmd": "scene", "settlement": id}));
        call(&mut s, json!({"cmd": "calendar", "settlement": id, "days": 60}));
        call(&mut s, json!({"cmd": "graveyard", "settlement": id}));
        call(&mut s, json!({"cmd": "people", "settlement": id, "sort": "age"}));
        call(&mut s, json!({"cmd": "lore", "settlement": id, "limit": 400}));
    }
    for req in [json!({"cmd": "map"}), json!({"cmd": "chronicle"}), json!({"cmd": "metrics"}), json!({"cmd": "search", "text": "ア"}), json!({"cmd": "person", "id": 100}), json!({"cmd": "knows", "person": 100, "event": 500})] {
        call(&mut s, req);
    }
    assert_eq!(before, hash(&mut s), "queries must not touch the state");
}
