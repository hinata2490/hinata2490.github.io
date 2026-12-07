//! An old power's leave to unravel time is real: the world goes back to an
//! earlier day by replaying the journal from the seed; the traveller keeps what
//! they learned and remembers the unlived days; no one else does; the power
//! remembers; the leave is spent and its price paid in the new course; and the
//! client's journal (old one + the unravel request) reproduces it exactly.
use serde_json::{json, Value};
use utakata_kernel::api::Session;
use utakata_kernel::events::EventKind;
use utakata_kernel::{magic, powers};

fn call(s: &mut Session, req: Value) -> Value {
    let out: Value = serde_json::from_str(&s.handle(&req.to_string())).unwrap();
    out
}

fn ok(s: &mut Session, req: Value) -> Value {
    let out = call(s, req.clone());
    assert_eq!(out["ok"], json!(true), "{req} -> {out}");
    out
}

fn people_hash(s: &Session) -> String {
    let w = s.world().unwrap();
    // (settlements also tally the events logged in them, and the unravelling is one)
    let body = format!("{}{}{:?}", serde_json::to_string(&w.persons).unwrap(), serde_json::to_string(&w.households).unwrap(), w.settlements.iter().map(|s| (s.residents.len(), s.mana, s.food, s.weather as u8)).collect::<Vec<_>>());
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in body.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{h:016x}")
}

#[test]
fn a_granted_unravelling_goes_back_and_only_the_traveller_remembers() {
    let mut s = Session::new();
    ok(&mut s, json!({ "cmd": "new", "seed": 20261207 }));
    // to the old one of the woods, and a vigil long enough for it to speak
    let (k, seat) = {
        let w = s.world().unwrap();
        let k = w.powers.iter().position(|p| p.domain == powers::D_TIME).expect("no time power");
        (k, w.powers[k].seat)
    };
    ok(&mut s, json!({ "cmd": "travel", "to": seat.0, "route": true }));
    let mut offer = None;
    for ask in ["rain", "harvest", "warmth", "healing", "ground"] {
        let r = ok(&mut s, json!({ "cmd": "pray", "ask": ask, "days": 5 }));
        if let Some(o) = r.get("offer") {
            assert!(o["words"].as_str().unwrap().contains("時の糸"));
            offer = o["index"].as_i64();
            break;
        }
    }
    let i = offer.expect("the old one did not speak");
    ok(&mut s, json!({ "cmd": "accept", "index": i }));
    // a time working does not take on the leave: the leave is used by unravelling
    let held = ok(&mut s, json!({ "cmd": "summary" }));
    let un = &held["player"]["unravel"];
    assert!(un.is_object(), "{}", held["player"]);
    // the morning to go back to, and the world as it stands then
    ok(&mut s, json!({ "cmd": "wait", "days": 3 }));
    let back_to = s.world().unwrap().day;
    let then = people_hash(&s);
    let mana_max = s.world().unwrap().player.mana_max;
    let nb_then = s.world().unwrap().player.notebook.len();
    // days that will not have happened: study, and the world goes on
    ok(&mut s, json!({ "cmd": "study", "topic": "water", "days": 4 }));
    ok(&mut s, json!({ "cmd": "wait", "days": 6 }));
    let left = s.world().unwrap().day;
    let notebook = s.world().unwrap().player.notebook.len();
    assert!(people_hash(&s) != then, "nothing moved in ten days");
    // out of reach
    let far = call(&mut s, json!({ "cmd": "unravel", "day": left - powers::UNRAVEL_DAYS - 1 }));
    assert_eq!(far["ok"], json!(false));
    let r = ok(&mut s, json!({ "cmd": "unravel", "day": back_to }));
    assert_eq!(r["to_day"], json!(back_to));
    assert_eq!(r["from_day"], json!(left));
    assert!(!r["memories"].as_array().unwrap().is_empty());
    let w = s.world().unwrap();
    assert_eq!(w.day, back_to);
    // the world is as it was that morning (everyone, every house)
    assert_eq!(people_hash(&s), then);
    // the traveller keeps what they learned in the unlived days, and remembers them
    let w = s.world().unwrap();
    assert!(notebook > nb_then, "the study wrote nothing");
    assert!(w.player.notebook.len() + 1 >= notebook && w.player.notebook.len() > nb_then, "the study was forgotten: {} of {notebook}", w.player.notebook.len());
    assert_eq!(w.player.unlived.len(), 1);
    assert_eq!((w.player.unlived[0].to, w.player.unlived[0].from), (back_to, left));
    // the power remembers; the leave is spent; the price is paid here
    assert!(w.powers[k].unravelled.contains(&(left, back_to)));
    assert_eq!(w.player.dispensations[i as usize].state, 2);
    if w.player.dispensations[i as usize].price == 0 {
        assert!(w.player.mana_max < mana_max);
    }
    assert!(w.log.events.iter().rev().take(50).any(|e| e.kind == EventKind::Unravelled && e.a == left));
    // spent: no second time
    assert_eq!(call(&mut s, json!({ "cmd": "unravel", "day": back_to - 1 }))["ok"], json!(false));
    let _ = magic::DOM_TIME;
    // the client's journal reproduces this exactly
    let hash = ok(&mut s, json!({ "cmd": "state_hash" }))["hash"].clone();
    let mut again = Session::new();
    for req in r["journal"].as_array().unwrap() {
        call(&mut again, req.clone());
    }
    assert_eq!(ok(&mut again, json!({ "cmd": "state_hash" }))["hash"], hash);
}
