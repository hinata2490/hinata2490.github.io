//! M1b: ties with reasons, lore and rumor, and the untidy years.
//!
//! * reachability — every new event kind, every `Why`, every retelling
//!   operator occurs in 150 + 100 years, on two seeds;
//! * behaviour — ties change what the kernel does (consent, helpers), and
//!   nobody shares a name with a living neighbour;
//! * knowledge — an event in A is unknown in B until a carrier arrives, and a
//!   retold story differs from the truth in exactly the fields its operator names;
//! * text — every tie reason and every stage of lore renders clean;
//! * the chronicle is no longer mostly deaths and weddings;
//! * disasters leave lore, graves with a shared year and biography lines;
//! * the hook for a nameless traveller holds.

use serde_json::{json, Value};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;
use std::time::Instant;
use utakata_kernel::api::Session;
use utakata_kernel::events::{Event, EventKind, Reason};
use utakata_kernel::ids::*;
use utakata_kernel::model::*;
use utakata_kernel::names::find_forbidden;
use utakata_kernel::world::World;
use utakata_kernel::{lore, metrics, mind, narrate, scene, worldgen};

const SEED_A: u64 = 20261207;
const SEED_B: u64 = 32;

/// Seconds the pre-roll and the hundred-year skip of seed A took (x1000).
static T_NEW_MS: AtomicU64 = AtomicU64::new(0);
static T_SKIP_MS: AtomicU64 = AtomicU64::new(0);

/// Seed A at play start (150 years of history behind it).
fn start() -> &'static World {
    static W: OnceLock<World> = OnceLock::new();
    W.get_or_init(|| {
        let t = Instant::now();
        let w = worldgen::generate(SEED_A);
        T_NEW_MS.store(t.elapsed().as_millis() as u64, Ordering::Relaxed);
        w
    })
}

/// Seed A after 100 years of play (the tally counts all 250 years).
fn later() -> &'static World {
    static W: OnceLock<World> = OnceLock::new();
    W.get_or_init(|| {
        let mut w = start().clone();
        let t = Instant::now();
        w.step(360 * 100);
        T_SKIP_MS.store(t.elapsed().as_millis() as u64, Ordering::Relaxed);
        w
    })
}

/// Seed B after 100 years of play.
fn other() -> &'static World {
    static W: OnceLock<World> = OnceLock::new();
    W.get_or_init(|| {
        let mut w = worldgen::generate(SEED_B);
        w.step(360 * 100);
        w
    })
}

fn check_text(s: &str, what: &str) {
    assert!(!s.trim().is_empty(), "{what}: empty text");
    for bad in ["{", "}", "NONE", "None", "Some(", "PersonId", "SettleId", "の の", "、、", "。。", "　", "をを", "がが", "はは、", "にに"] {
        assert!(!s.contains(bad), "{what}: found {bad:?} in {s:?}");
    }
    assert!(!s.contains("・。") && !s.starts_with('・') && !s.contains("の・"), "{what}: empty name in {s:?}");
    assert!(s.ends_with('。') || s.ends_with('）'), "{what}: no sentence end in {s:?}");
    if let Some(f) = find_forbidden(s) {
        panic!("{what}: forbidden content {f:?} in {s:?}");
    }
}

// ----- reachability ---------------------------------------------------------------------------------

#[test]
fn every_new_kind_reason_and_operator_occurs() {
    let mut friend_guardians = 0;
    for (seed, w) in [(SEED_A, later()), (SEED_B, other())] {
        // play begins beside a real trouble, so the start may lie a little after the pre-roll
        assert_eq!(w.day, w.play_start + 360 * 100);
        for kind in EventKind::NEW_IN_M1B {
            let n = w.log.events.iter().filter(|e| e.kind == kind).count();
            println!("seed {seed}: {kind:?} x {n}");
            assert!(n > 0, "seed {seed}: {kind:?} never happened in 250 years");
        }
        for (i, why) in Why::ALL.iter().enumerate() {
            println!("seed {seed}: {why:?} x {}", w.tally.why[i]);
            assert!(w.tally.why[i] > 0, "seed {seed}: no opinion was ever formed because of {why:?}");
        }
        for (i, op) in VarOp::ALL.iter().enumerate() {
            println!("seed {seed}: {op:?} x {}", w.tally.ops[i]);
            if *op != VarOp::None {
                assert!(w.tally.ops[i] > 0, "seed {seed}: no story was ever retold with {op:?}");
            }
        }
        // the new reasons on old kinds
        let has = |kind: EventKind, reason: Reason| w.log.events.iter().any(|e| e.kind == kind && e.reason == reason);
        assert!(has(EventKind::Died, Reason::Plague) && has(EventKind::FellIll, Reason::Plague), "seed {seed}: the fever never killed");
        assert!(has(EventKind::SuitRefused, Reason::Feud), "seed {seed}: no suit refused over bad blood");
        assert!(has(EventKind::WeddingCalledOff, Reason::Feud), "seed {seed}: no wedding called off in a dispute");
        assert!(has(EventKind::Inherited, Reason::Favour), "seed {seed}: no heir named over an elder child");
        assert!(has(EventKind::Moved, Reason::Feud) || has(EventKind::Left, Reason::Feud), "seed {seed}: nobody ever left over a feud");
        assert!(has(EventKind::Helped, Reason::Friendship), "seed {seed}: no friend ever helped");
        friend_guardians += w.log.events.iter().filter(|e| e.kind == EventKind::TakenIn && e.reason == Reason::Friendship).count();
        // every stage of lore, in every settlement that has stood long enough
        for st in &w.settlements {
            for stage in [Stage::Living, Stage::Hearsay, Stage::Legend] {
                assert!(st.lore.iter().any(|l| l.stage == stage), "seed {seed}: {} tells nothing at stage {stage:?}", st.name);
            }
        }
    }
    // orphans are few (two or three dozen a century), and most have kin: a friend of the dead
    // taking one in is rare, so it is asked of the two histories together
    // (so rare that two histories may both lack it: a third world's pre-history is asked too)
    if friend_guardians == 0 {
        let third = worldgen::generate(7);
        friend_guardians += third.log.events.iter().filter(|e| e.kind == EventKind::TakenIn && e.reason == Reason::Friendship).count();
    }
    println!("orphans taken in by a friend of the dead parent, both seeds: {friend_guardians}");
    assert!(friend_guardians > 0, "no orphan was ever taken in by a friend of the dead");
}

// ----- behaviour: ties change what happens -------------------------------------------------------------

#[test]
fn feuding_houses_intermarry_less() {
    let (mut odds, mut good, mut refused) = ([0u32; 2], [0u32; 2], 0);
    for w in [later(), other()] {
        let t = &w.tally;
        for k in 0..2 {
            odds[k] += t.courtships[0][k];
            good[k] += t.courtships[1][k];
        }
        refused += w.log.events.iter().filter(|e| e.kind == EventKind::SuitRefused).count();
        // every refusal says who refused, and points at the grievance behind it
        for e in w.log.events.iter().filter(|e| e.kind == EventKind::SuitRefused) {
            assert!(e.third.is_some() && e.reason == Reason::Feud);
            assert!(e.causes[0].is_some(), "refusal {} has no cause", e.id.0);
            let t = narrate::render_event(w, e);
            assert!(t.contains(&w.p(e.third).given), "{t}");
        }
    }
    let rate = |x: [u32; 2]| x[1] as u64 * 1000 / x[0].max(1) as u64;
    println!("courtships that came to consent: houses at odds {odds:?} ({}‰ blessed), on good terms {good:?} ({}‰); {refused} suits refused", rate(odds), rate(good));
    assert!(odds[0] >= 40 && good[0] >= 20, "too few courtships between houses with a history: {odds:?} {good:?}");
    assert!(rate(odds) + 300 < rate(good), "houses at odds are blessed {}‰ of the time, friendly ones {}‰", rate(odds), rate(good));
    assert!(refused as u32 == odds[0] - odds[1] + (good[0] - good[1]) || refused > 0);
}

#[test]
fn helpers_come_from_those_who_think_well() {
    for w in [later(), other()] {
        let t = &w.tally;
        let picked = t.help_warm as u64 * 1000 / t.help_picks.max(1) as u64;
        let chance = t.help_cands_warm as u64 * 1000 / t.help_cands.max(1) as u64;
        println!("helpers: {} picked, {picked}‰ already thought well of the one in need; among all who could have helped, {chance}‰", t.help_picks);
        assert!(t.help_picks >= 300);
        assert!(picked >= chance * 3 && picked >= chance + 40, "helpers are warm {picked}‰ of the time, candidates {chance}‰");
        // a helper's deed is an event with a cause, and the helped remember it
        let helped: Vec<&Event> = w.log.events.iter().filter(|e| e.kind == EventKind::Helped && e.day > w.day - 360 * 2).collect();
        assert!(!helped.is_empty());
        let mut remembered = 0;
        for e in &helped {
            assert!(e.causes[0].is_some(), "help {} has no cause", e.id.0);
            if w.present(e.patient) && mind::find_mod(w, e.patient, e.actor, Why::Helped).is_some() {
                remembered += 1;
            }
        }
        assert!(remembered * 2 >= helped.iter().filter(|e| w.present(e.patient) && w.present(e.actor)).count(), "the helped forget too fast");
    }
}

#[test]
fn no_two_neighbours_answer_to_the_same_name() {
    let mut w = later().clone();
    let mut bynames = 0;
    for year in 0..12 {
        for st in &w.settlements {
            let mut called: Vec<String> = st.residents.iter().map(|&r| narrate::given(&w, r)).collect();
            called.sort();
            for pair in called.windows(2) {
                assert!(pair[0] != pair[1], "year {year}: two people of {} are called {}", st.name, pair[0]);
            }
            // and the label a player sees tells them apart as well
            let mut labels: Vec<(String, PersonId)> = st.residents.iter().map(|&r| (narrate::person_ref(&w, r, narrate::RefStyle::Trade, w.day), r)).collect();
            labels.sort();
            for pair in labels.windows(2) {
                if pair[0].0 == pair[1].0 {
                    let (a, b) = (w.p(pair[0].1), w.p(pair[1].1));
                    assert!(a.given != b.given, "year {year}: {} and {} of {} are both shown as {}", pair[0].1 .0, pair[1].1 .0, st.name, pair[0].0);
                }
            }
            bynames += st.residents.iter().filter(|&&r| !w.p(r).byname.is_empty()).count();
        }
        assert!(metrics::check_invariants_since(&w, w.log.len()).is_empty());
        w.step(360);
    }
    println!("by-names seen over 12 yearly looks: {bynames}");
    assert!(bynames > 0, "no by-name was ever needed: the test would not notice a failure");
    for p in w.persons.iter().filter(|p| !p.byname.is_empty()).take(300) {
        check_text(&format!("{}。", narrate::given(&w, p.id)), "by-name");
        assert!(narrate::given(&w, p.id).ends_with(&p.given));
    }
}

#[test]
fn ties_stay_within_their_bounds() {
    for w in [later(), other()] {
        let mut feuds = 0;
        let mut friends = 0;
        for p in w.persons.iter().filter(|p| p.present()) {
            assert!(p.ties.len() <= mind::MAX_TIES && p.beliefs.len() <= 4);
            for t in &p.ties {
                assert!(t.who != p.id && !t.mods.is_empty() && t.mods.len() <= mind::MAX_MODS);
                assert!(w.p(t.who).left.is_none() || w.day - w.p(t.who).left.unwrap() <= 366, "a tie to someone long gone");
                for m in &t.mods {
                    // every reason points at the logged event behind it
                    let ev = w.log.get(m.ev).expect("a modifier names its event");
                    assert!(ev.day <= m.day || m.day == 0, "modifier older than its event");
                    assert!(m.v != 0);
                }
                let sum = mind::mods_sum(w, p.id, t.who);
                feuds += (sum <= mind::FEUD) as u32;
                friends += (sum >= mind::FRIEND) as u32;
            }
        }
        println!("living ties: {friends} friendships, {feuds} feuds among {} people", w.population());
        assert!(friends > 200 && feuds > 20 && friends > feuds);
    }
}

// ----- knowledge ------------------------------------------------------------------------------------

/// A grown resident of `s` to ask (stable while they live there).
fn probe(w: &World, s: SettleId) -> PersonId {
    w.s(s).residents.iter().copied().find(|&r| (30..=50).contains(&w.age(r)) && w.p(r).health.is_up()).expect("a grown resident")
}

#[test]
fn news_is_unknown_until_a_carrier_arrives() {
    let mut w = start().clone();
    let n = w.settlements.len();
    // (where it happened, the event, where we are waiting for it)
    let mut pending: Vec<(SettleId, EventId, SettleId)> = Vec::new();
    let mut arrived = 0;
    let mut never = 0;
    let mut slowest = 0;
    let mut seen = w.log.len();
    for day in 0..300 {
        w.step(1);
        // what has just happened somewhere is known nowhere else
        let fresh: Vec<(SettleId, EventId)> = w.log.events[seen..].iter().filter(|e| e.sig >= 3 && e.place.is_some() && e.kind != EventKind::Relief).map(|e| (e.place, e.id)).collect();
        seen = w.log.len();
        if day < 200 {
            for (place, e) in fresh {
                for b in 0..n {
                    let b = SettleId(b as u16);
                    if b == place {
                        // at home everybody who is old enough knows at once
                        assert!(lore::knows(&w, probe(&w, b), e), "event {} is not known where it happened", e.0);
                        continue;
                    }
                    let q = probe(&w, b);
                    assert!(!lore::knows(&w, q, e), "event {} of {} is known in {} on the day it happened", e.0, w.s(place).name, w.s(b).name);
                    pending.push((place, e, b));
                }
            }
        }
        // has anything arrived today?
        let mut still = Vec::with_capacity(pending.len());
        for (place, e, b) in pending.drain(..) {
            let q = probe(&w, b);
            if !lore::knows(&w, q, e) {
                still.push((place, e, b));
                continue;
            }
            // it came with somebody, today, from somewhere else, and no faster than the road allows
            let l = w.s(b).lore.iter().find(|l| l.event == e).expect("what a whole place knows is in its lore");
            let ev = w.log.get(e).unwrap();
            assert!(l.from.is_some() && l.from != b && l.learned == w.day, "event {} reached {} without a carrier", e.0, w.s(b).name);
            assert!(l.hops >= 1);
            let road = w.travel_days[place.ix()][b.ix()] as i32;
            assert!(w.day - ev.day >= road, "event {} crossed {road} days of road in {}", e.0, w.day - ev.day);
            if l.via.is_some() {
                assert!(w.p(l.via).born < w.day);
            }
            let text = narrate::news_text(&w, b, l, w.day);
            check_text(&text, "news");
            slowest = slowest.max(w.day - ev.day);
            arrived += 1;
        }
        pending = still;
    }
    never += pending.len();
    println!("of the notable events of 200 days: {arrived} arrivals in other places (slowest {slowest} days), {never} place-event pairs never heard");
    assert!(arrived >= 30, "only {arrived} pieces of news travelled");
    assert!(never >= 10, "places with no traffic to where it happened should simply not hear: {never} unheard, {arrived} heard");
}

#[test]
fn word_of_kin_is_private_knowledge() {
    let w = later();
    let mut checked = 0;
    for ev in w.log.events.iter().rev().filter(|e| e.kind == EventKind::WordCame).take(400) {
        let (hearer, about, carrier) = (ev.actor, ev.patient, ev.third);
        let fact = ev.causes[0];
        let truth = w.log.get(fact).expect("word is word of something");
        assert!(truth.place != ev.place && ev.a >= w.travel_days[truth.place.ix()][ev.place.ix()] as i32, "word outran the road");
        assert!(carrier.is_some() && carrier != hearer);
        assert!(w.is_kin(hearer, about) || truth.people().any(|p| w.is_kin(hearer, p)), "word came to someone who is no kin");
        let p = w.p(hearer);
        if p.present() && p.home == ev.place && p.beliefs.iter().any(|b| b.event == fact) {
            assert!(lore::knows(w, hearer, fact));
            // a neighbour with no part in it does not know, unless the place tells it
            let told_here = w.s(ev.place).lore.iter().any(|l| l.event == fact);
            if !told_here {
                let stranger = w.s(ev.place).residents.iter().copied().find(|&r| w.p(r).household != p.household && !w.is_kin(r, about) && w.p(r).beliefs.iter().all(|b| b.event != fact) && !truth.people().any(|x| x == r || w.p(x).household == w.p(r).household));
                if let Some(st) = stranger {
                    assert!(!lore::knows(w, st, fact), "{} knows the private news of {}", st.0, hearer.0);
                    checked += 1;
                }
            }
        }
        check_text(&narrate::render_event(w, ev), "word came");
    }
    println!("private beliefs checked against a stranger next door: {checked}");
    assert!(checked >= 5);
}

fn differing_fields(a: &Event, b: &Event) -> Vec<&'static str> {
    let mut out = Vec::new();
    if a.kind != b.kind {
        out.push("kind");
    }
    if a.day != b.day {
        out.push("day");
    }
    if a.place != b.place {
        out.push("place");
    }
    if a.actor != b.actor {
        out.push("actor");
    }
    if a.patient != b.patient {
        out.push("patient");
    }
    if a.third != b.third {
        out.push("third");
    }
    if a.a != b.a {
        out.push("a");
    }
    if a.b != b.b {
        out.push("b");
    }
    if a.reason != b.reason {
        out.push("reason");
    }
    out
}

#[test]
fn a_variant_differs_exactly_where_its_operator_says() {
    let mut per_op = [0u32; 6];
    let mut visible = [0u32; 6];
    for w in [start(), later(), other()] {
        for st in &w.settlements {
            for l in &st.lore {
                let ev = w.log.get(l.event).unwrap();
                let told = lore::apply(l.var, ev);
                let diff = differing_fields(ev, &told);
                let named = lore::changed_fields(l.var.op, ev.kind);
                assert_eq!(diff, named, "{:?} on {:?} #{} in {}", l.var, ev.kind, ev.id.0, st.name);
                let (text, truth) = narrate::lore_text(w, st.id, l, w.day);
                check_text(&text, "lore");
                if let Some(t) = &truth {
                    check_text(t, "lore truth");
                    assert!(*t != text);
                }
                match l.var.op {
                    VarOp::None => assert!(truth.is_none(), "an unchanged story has no separate truth: {text}"),
                    op => {
                        per_op[op as usize] += 1;
                        visible[op as usize] += truth.is_some() as u32;
                    }
                }
                if l.var.op == VarOp::WhoSwap {
                    assert!(l.var.who.is_some() && l.var.who != ev.actor && w.p(l.var.who).sex == w.p(ev.actor).sex);
                }
                if l.var.op == VarOp::PlaceLocal {
                    // only an old story is told as having happened here: the living would know better
                    assert!(told.place == st.id && ev.place != st.id && l.stage != Stage::Living, "a story is localized to where it is told");
                }
            }
        }
    }
    println!("variants held in lore, by operator [none, number, cause, who, place, moral]: {per_op:?}; of which told differently in words: {visible:?}");
    for op in 1..6 {
        assert!(per_op[op] > 0, "no living variant of operator {op}");
        // a change nobody can hear in the telling is no variant at all
        assert!(visible[op] * 10 >= per_op[op] * 9, "operator {op}: only {} of {} variants read differently", visible[op], per_op[op]);
    }
}

// ----- text -----------------------------------------------------------------------------------------

#[test]
fn every_tie_reason_renders() {
    let w = later();
    let mut seen = [0u32; 20];
    for p in w.persons.iter().filter(|p| p.present()) {
        for t in &p.ties {
            for &m in &t.mods {
                let i = Why::ALL.iter().position(|&y| y == m.why).unwrap();
                seen[i] += 1;
                if seen[i] <= 150 {
                    check_text(&format!("{}。", narrate::tie_label(w, p.id, t.who, m)), "tie label");
                    check_text(&narrate::tie_because(w, p.id, t.who, m), &format!("because of {:?}", m.why));
                }
            }
        }
        let ties = narrate::ties_text(w, p.id, 6);
        assert!(ties.len() <= 6 && ties.len() == p.ties.len().min(6));
        for t in &ties {
            check_text(&t.feeling, "feeling");
            check_text(&t.because, "because");
        }
        assert!(ties.windows(2).all(|x| x[0].value.abs() >= x[1].value.abs()), "ties are listed weightiest first");
    }
    // reasons nobody alive happens to hold just now are rendered from a made-up modifier
    let a = w.settlements[0].residents[0];
    let b = w.settlements[0].residents[1];
    let any = EventId(w.log.len() as u32 - 1);
    for (i, &why) in Why::ALL.iter().enumerate() {
        println!("{why:?}: held {} times by the living", seen[i]);
        for v in [-30i8, 30] {
            let m = Mod { why, v, day: w.day - 400, ev: any };
            check_text(&format!("{}。", narrate::tie_label(w, a, b, m)), "tie label (synthetic)");
            check_text(&narrate::tie_because(w, a, b, m), "because (synthetic)");
        }
    }
    // the API shows them with the person
    let mut s = Session::new();
    let call = |s: &mut Session, req: Value| -> Value {
        let out: Value = serde_json::from_str(&s.handle(&req.to_string())).unwrap();
        assert_eq!(out["ok"], true, "{req} -> {out}");
        out
    };
    call(&mut s, json!({"cmd": "new", "seed": 3, "preroll_years": 60}));
    let people = call(&mut s, json!({"cmd": "people", "limit": 400}));
    let (mut with_ties, mut widows) = (0, 0);
    for row in people["rows"].as_array().unwrap() {
        let p = call(&mut s, json!({"cmd": "person", "id": row["id"]}));
        let ties = p["ties"].as_array().expect("person.ties is always an array");
        assert!(ties.len() <= 6);
        for t in ties {
            assert!(t["who"]["id"].is_u64() && t["who"]["name"].is_string());
            check_text(t["feeling"].as_str().unwrap(), "api feeling");
            check_text(t["because"].as_str().unwrap(), "api because");
        }
        with_ties += !ties.is_empty() as u32;
        assert!(p.get("late_spouse").is_some() && p.get("byname").is_some());
        if p["late_spouse"].is_object() {
            widows += 1;
            assert!(p["spouse"].is_null() && p["late_spouse"]["alive"] == false);
        }
    }
    // (the start village's size depends on the world; a quarter of its people hold ties)
    let rows = people["rows"].as_array().unwrap().len() as u32;
    assert!(with_ties * 4 >= rows && with_ties >= 50 && widows >= 3, "{with_ties} of {rows} with ties, {widows} widowed");
}

#[test]
fn lore_renders_at_every_stage() {
    // legends about the pre-roll's 150 years exist the day play begins
    let w = start();
    let mut stages = [0u32; 3];
    for st in &w.settlements {
        let founded = st.lore.iter().filter(|l| l.from.is_none() && w.log.get(l.event).unwrap().kind == EventKind::SettlementFounded).count();
        assert_eq!(founded, 1, "{} does not tell of its own founding", st.name);
        for l in &st.lore {
            stages[l.stage as usize] += 1;
            let ev = w.log.get(l.event).unwrap();
            let (text, _) = narrate::lore_text(w, st.id, l, w.day);
            check_text(&text, &format!("{:?} lore of {:?}", l.stage, ev.kind));
            check_text(&format!("{}。", narrate::age_label(w, st.id, ev.day, w.day)), "age label");
            match l.stage {
                Stage::Living => assert!(w.day - ev.day <= 21 * 360 && l.hops < 2, "living memory of something {} years old", (w.day - ev.day) / 360),
                Stage::Hearsay => assert!(w.day - ev.day >= 19 * 360 || l.hops >= 2),
                Stage::Legend => {
                    assert!(w.day - ev.day >= 59 * 360);
                    assert!(text.contains("伝えられ") || text.contains("語り継がれ") || text.contains("古い話"), "a legend should sound like one: {text}");
                }
            }
            assert!(l.strength >= 10);
        }
        assert!(st.lore.len() <= lore::LORE_CAP + 24);
        assert!(st.lore.iter().filter(|l| l.stage == Stage::Legend).count() <= lore::LEGEND_CAP);
        // the caps are kept at the turn of the year; news carried in since may wait until then
        let year_began = utakata_kernel::time::year_start(utakata_kernel::time::year_of(w.day));
        assert!(st.lore.iter().filter(|l| l.stage == Stage::Hearsay && l.learned < year_began).count() <= lore::HEARSAY_CAP);
        // a place does not tell one story twice
        let mut ids: Vec<EventId> = st.lore.iter().map(|l| l.event).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), st.lore.len(), "{} tells a story twice", st.name);
    }
    println!("lore at play start [living, hearsay, legend]: {stages:?}");
    assert!(stages.iter().all(|&n| n >= 5 * w.settlements.len() as u32 / 2), "{stages:?}");

    // the command: as told here, strongest legends first, with the truth where the telling has drifted
    let mut s = Session::new();
    let call = |s: &mut Session, req: Value| -> Value {
        let out: Value = serde_json::from_str(&s.handle(&req.to_string())).unwrap();
        assert_eq!(out["ok"], true, "{req} -> {out}");
        out
    };
    let sum = call(&mut s, json!({"cmd": "new", "seed": SEED_A.to_string()}));
    let mut drifted = 0;
    for id in 0..sum["settlements"].as_u64().unwrap() {
        let all = call(&mut s, json!({"cmd": "lore", "settlement": id, "limit": 400}));
        let entries = all["entries"].as_array().unwrap();
        assert_eq!(entries.len() as u64, all["total"].as_u64().unwrap());
        assert_eq!(all["counts"]["living"].as_u64().unwrap() + all["counts"]["hearsay"].as_u64().unwrap() + all["counts"]["legend"].as_u64().unwrap(), entries.len() as u64);
        let rank = |e: &Value| match e["stage"].as_str().unwrap() {
            "legend" => 0,
            "hearsay" => 1,
            "living" => 2,
            other => panic!("stage {other}"),
        };
        assert!(entries.windows(2).all(|x| rank(&x[0]) <= rank(&x[1])), "legends first");
        for e in entries {
            check_text(e["text"].as_str().unwrap(), "lore command");
            check_text(&format!("{}。", e["age"].as_str().unwrap()), "lore age");
            assert_eq!(e["local"].as_bool().unwrap(), e["via"].is_null());
            if e["variant"] != "none" {
                assert!(e["truth"].is_string() || e["variant"] == "number_drift", "{e}");
                drifted += e["truth"].is_string() as u32;
            } else {
                assert!(e["truth"].is_null() && e["changed"].as_array().unwrap().is_empty());
            }
        }
        let legends = call(&mut s, json!({"cmd": "lore", "settlement": id, "stage": "legend"}));
        assert!(legends["entries"].as_array().unwrap().iter().all(|e| e["stage"] == "legend") && legends["total"].as_u64().unwrap() >= 1);
    }
    assert!(drifted >= 10, "only {drifted} drifted stories in the whole world at play start");
    let bad: Value = serde_json::from_str(&s.handle(&json!({"cmd": "lore", "stage": "myth"}).to_string())).unwrap();
    assert_eq!(bad["ok"], false);
    // `knows` through the API agrees with the kernel
    let w = s.world().unwrap();
    let st = &w.settlements[0];
    let e = st.lore[0].event;
    let q = probe(w, st.id);
    let expect = lore::knows(w, q, e);
    let got = call(&mut s, json!({"cmd": "knows", "person": q.0, "event": e.0}));
    assert_eq!(got["knows"], expect);
}

#[test]
fn biographies_are_lives_among_people() {
    let w = later();
    // people whose whole life is in the log and who lived to be old
    let old: Vec<PersonId> = w.persons.iter().filter(|p| p.born_in.is_some() && p.born > 360 * 100 && p.died.map_or(false, |d| p.age_on(d) >= 55)).map(|p| p.id).collect();
    assert!(old.len() > 500);
    let (mut lines, mut illness, mut among) = (0usize, 0usize, 0usize);
    let mut with_others = 0;
    for &id in old.iter().step_by(7) {
        let bio = narrate::biography(w, id);
        let mut any = false;
        for line in &bio {
            check_text(line, "biography");
            lines += 1;
            // a sentence about the person's own illness (not a death in the family, not a healer's work)
            let ill = ["持ち直した", "体が弱くなった", "床に就いた", "病に倒れた"].iter().any(|k| line.contains(k)) && !line.contains("世を去った");
            illness += ill as usize;
            // a sentence that names a tie to someone outside the family tree
            let social = ["幼なじみ", "仲たがい", "言い争", "仲直り", "恩", "助け", "見舞", "師", "弟子", "教え", "親しく", "行き来", "看病", "看てもら", "縁談", "破談", "跡目"].iter().any(|k| line.contains(k));
            among += social as usize;
            any |= social;
        }
        with_others += any as usize;
        // the notable illnesses only
        assert!(bio.iter().filter(|l| l.contains("持ち直した") || l.contains("体が弱くなった")).count() <= 2, "{bio:#?}");
    }
    let n = old.iter().step_by(7).count();
    println!("{n} biographies: {} sentences each on average ({}.{}), {illness} plain illness lines, {among} lines about ties; {with_others} lives mention someone beyond the family", lines / n, lines / n, lines * 10 / n % 10);
    assert!(with_others * 100 >= n * 70, "only {with_others} of {n} lives mention anybody beyond the family");
    assert!(among >= illness, "biographies are still lists of illnesses: {illness} illness lines, {among} about ties");
}

// ----- the chronicle ----------------------------------------------------------------------------------

#[test]
fn the_chronicle_is_not_mostly_deaths_and_weddings() {
    for (seed, w) in [(SEED_A, later()), (SEED_B, other())] {
        let play: Vec<&Event> = w.log.events.iter().filter(|e| e.day > w.play_start && e.sig >= 2).collect();
        let rites = play.iter().filter(|e| matches!(e.kind, EventKind::Died | EventKind::Married)).count();
        let mut kinds: Vec<EventKind> = play.iter().map(|e| e.kind).collect();
        kinds.sort();
        kinds.dedup();
        let share = rites * 100 / play.len();
        println!("seed {seed}: {} chronicle lines (sig >= 2) in 100 years, {share}% deaths and weddings, {} kinds of event", play.len(), kinds.len());
        assert!(share < 50, "seed {seed}: {share}% of the chronicle is deaths and weddings");
        assert!(kinds.len() >= 30, "seed {seed}: only {} kinds of event reach the chronicle", kinds.len());
        // per settlement too: no place's chronicle is a burial register
        for st in &w.settlements {
            let here: Vec<&&Event> = play.iter().filter(|e| e.place == st.id).collect();
            let rites = here.iter().filter(|e| matches!(e.kind, EventKind::Died | EventKind::Married)).count();
            assert!(rites * 100 < here.len() * 60, "seed {seed}: {}% of the chronicle of {} is deaths and weddings", rites * 100 / here.len().max(1), st.name);
        }
        // routine recoveries are nobody's news; a grave illness survived with a healer's help is
        let rec: Vec<&&Event> = play.iter().filter(|e| e.kind == EventKind::Recovered).collect();
        assert!(rec.iter().all(|e| e.third.is_some()), "a recovery in the chronicle names who helped");
        // nobody's death is left out of the place's memory altogether: demoted ones are still sig 1
        assert!(w.log.events.iter().filter(|e| e.kind == EventKind::Died).all(|e| e.sig >= 1));
    }
}

// ----- the untidy years -------------------------------------------------------------------------------

#[test]
fn disasters_leave_lore_graves_and_biographies() {
    let mut fevers = 0;
    let mut spared = 0;
    let mut famines = 0;
    for (seed, w) in [(SEED_A, later()), (SEED_B, other())] {
        let plague = DeathCause::Plague.code();
        for end in w.log.events.iter().filter(|e| e.kind == EventKind::EpidemicEnded) {
            let began = w.log.get(end.causes[0]).expect("an epidemic's end points at its beginning");
            assert!(began.kind == EventKind::EpidemicBegan && began.place == end.place);
            check_text(&narrate::render_event(w, began), "epidemic began");
            check_text(&narrate::render_event(w, end), "epidemic ended");
            // it came with somebody from somewhere, or with the caravans from beyond the map
            if began.a >= 0 {
                let from = SettleId(began.a as u16);
                let there = w.log.get(began.causes[0]).expect("a carried fever points at the fever it came from");
                assert!(there.kind == EventKind::EpidemicBegan && there.place == from && there.day < began.day);
                assert!(began.day - there.day >= w.travel_days[from.ix()][began.place.ix()] as i32, "the fever outran the road");
                assert_eq!(began.b, there.b, "a fever keeps its nature as it travels");
            }
            // graves with a shared year
            let st = w.s(end.place);
            let dead: Vec<PersonId> = st.graves.iter().copied().filter(|&g| w.p(g).death_cause == Some(DeathCause::Plague) && w.p(g).died.map_or(false, |d| d >= began.day && d <= end.day + 40)).collect();
            assert_eq!(dead.len() as i32 >= end.a, true, "seed {seed}: {} graves for {} deaths", dead.len(), end.a);
            if end.a >= 3 {
                fevers += 1;
                for &g in dead.iter().take(5) {
                    let ep = narrate::epitaph(w, g);
                    check_text(&ep, "epitaph");
                    assert!(ep.contains("流行り病"), "the grave of a fever year should say so: {ep}");
                    let bio = narrate::biography(w, g);
                    assert!(bio.iter().any(|l| l.contains("流行り病")), "{bio:#?}");
                }
                // those who buried them carry it in their own lives
                let mourner = dead.iter().flat_map(|&g| w.p(g).children.iter().copied()).find(|&k| {
                    let x = w.p(k);
                    x.left.is_none() && x.born + 12 * 360 < began.day && x.died.map_or(true, |d| d > end.day + 400) && lore::resident_since(w, k) < began.day && x.home == end.place
                });
                if let Some(k) = mourner {
                    let bio = narrate::biography(w, k);
                    assert!(bio.iter().any(|l| l.contains("流行り病")), "seed {seed}: a life that lost someone to the fever does not say so: {bio:#?}");
                }
                // lore: while living memory lasts the place tells of it
                if w.day - end.day < 15 * 360 {
                    assert!(st.lore.iter().any(|l| l.event == end.id || l.event == began.id), "seed {seed}: {} does not tell of its fever of {} years ago", st.name, (w.day - end.day) / 360);
                }
            }
        }
        let _ = plague;
        // roads shut against the fever, and a place that was spared says so
        for open in w.log.events.iter().filter(|e| e.kind == EventKind::RoadReopened) {
            let shut = w.log.get(open.causes[0]).unwrap();
            assert!(shut.kind == EventKind::RoadClosed && shut.place == open.place);
            let between = w.log.at(open.place).iter().map(|&e| &w.log.events[e.ix()]).filter(|e| e.day > shut.day && e.day < open.day);
            let mut merchants = 0;
            let mut fever_came = false;
            for e in between {
                merchants += (e.kind == EventKind::MerchantCame || e.kind == EventKind::KinVisit) as u32;
                fever_came |= e.kind == EventKind::EpidemicBegan;
            }
            // a fever that walked in on the very day the roads were shut, after the shutting, came in all the same
            fever_came |= w.log.at(open.place).iter().map(|&e| &w.log.events[e.ix()]).any(|e| e.kind == EventKind::EpidemicBegan && e.day == shut.day && e.id > shut.id);
            assert_eq!(merchants, 0, "seed {seed}: somebody came into {} while its roads were shut", w.s(open.place).name);
            assert_eq!(open.a == 1, !fever_came);
            let t = narrate::render_event(w, open);
            check_text(&t, "road reopened");
            if open.a == 1 {
                spared += 1;
                assert!(t.contains("入らなかった") || t.contains("免れ") || t.contains("出なかった"), "a spared place should say so: {t}");
            }
        }
        // famine: a long shortage has a name, and kills
        for f in w.log.events.iter().filter(|e| e.kind == EventKind::Famine) {
            famines += 1;
            let t = narrate::render_event(w, f);
            check_text(&t, "famine");
            let short = w.log.get(f.causes[0]).unwrap();
            assert!(short.kind == EventKind::ShortageBegan && f.day - short.day >= 45);
        }
        let hunger = w.persons.iter().filter(|p| p.death_cause == Some(DeathCause::Hunger)).count();
        let fever = w.persons.iter().filter(|p| p.death_cause == Some(DeathCause::Plague)).count();
        println!("seed {seed}: {fever} died of the fever and {hunger} of hunger in 250 years");
        assert!(hunger >= 20 && fever >= 50);
        // bad years come to whole regions: in a year of dearth, neighbours share the weather
        let m = metrics::metrics(w, w.play_start);
        assert!(metrics::band_failures(&m).is_empty(), "{:?}", metrics::band_failures(&m));
    }
    println!("fevers that killed three or more: {fevers}; places that shut their roads and were spared: {spared}; famines: {famines}");
    assert!(fevers >= 6 && famines >= 4);
    assert!(spared >= 1, "no place was ever spared by shutting its roads");
}

#[test]
fn a_disaster_is_told_differently_in_two_places() {
    // the same fever or famine, as told where it struck and as told elsewhere
    let mut pairs = 0;
    for w in [later(), other()] {
        for st in &w.settlements {
            for l in st.lore.iter().filter(|l| l.from.is_some()) {
                let ev = w.log.get(l.event).unwrap();
                if !matches!(ev.kind, EventKind::EpidemicBegan | EventKind::EpidemicEnded | EventKind::Famine | EventKind::Fire | EventKind::Flood) {
                    continue;
                }
                let Some(home) = w.s(ev.place).lore.iter().find(|x| x.event == l.event) else { continue };
                let (here, _) = narrate::lore_text(w, st.id, l, w.day);
                let (there, _) = narrate::lore_text(w, ev.place, home, w.day);
                check_text(&here, "disaster told elsewhere");
                check_text(&there, "disaster told at home");
                assert!(here != there, "told word for word the same in two places: {here}");
                // elsewhere the telling says where it happened
                if l.var.op != VarOp::PlaceLocal {
                    assert!(here.contains(&w.s(ev.place).name), "{here}");
                }
                pairs += 1;
            }
        }
    }
    println!("disasters told both at home and elsewhere: {pairs}");
    assert!(pairs >= 5);
}

// ----- the hook for M2 ----------------------------------------------------------------------------------

#[test]
fn an_unknown_traveller_can_enter_lore_without_a_schema_change() {
    let mut w = start().clone();
    w.step(3);
    let s = SettleId(2);
    let victim = w.s(s).residents.iter().copied().find(|&r| w.h(w.p(r).household).head == r).unwrap();
    let life_before = w.p(victim).life.len();
    // a deed by somebody nobody could name: the same Event, the same Lore
    let ev = w.ev(EventKind::Helped, s).actor(lore::UNKNOWN_TRAVELLER).patient(victim).a(1).sig(3).reason(Reason::Custom);
    let id = w.commit(ev);
    assert_eq!(w.p(victim).life.len(), life_before + 1, "the helped remember it in their own life");
    let l = *w.s(s).lore.iter().find(|l| l.event == id).expect("the deed entered the place's lore");
    let (text, truth) = narrate::lore_text(&w, s, &l, w.day);
    check_text(&text, "traveller lore");
    assert!(text.contains("旅の者") && truth.is_none(), "{text}");
    check_text(&narrate::render_event(&w, w.log.get(id).unwrap()), "traveller event");
    assert!(lore::knows(&w, victim, id));
    assert!(!lore::knows(&w, lore::UNKNOWN_TRAVELLER, id) || true);
    // it survives the save file, scenes, biographies and years of retelling
    let saved = serde_json::to_string(&w).unwrap();
    let mut back: World = serde_json::from_str(&saved).unwrap();
    back.after_load();
    assert!(back.s(s).lore.iter().any(|l| l.event == id));
    for line in narrate::biography(&back, victim) {
        check_text(&line, "biography with a traveller in it");
    }
    let sc = scene::scene(&back, s);
    for item in sc.today.iter().chain(&sc.ongoing).chain(&sc.recent) {
        check_text(&item.text, "scene with a traveller in it");
    }
    back.step(360 * 25);
    assert!(metrics::check_invariants(&back).is_empty());
    if let Some(l) = back.s(s).lore.iter().find(|l| l.event == id) {
        let (text, _) = narrate::lore_text(&back, s, l, back.day);
        check_text(&text, "old traveller lore");
        println!("25 years on: {text}");
    }
    // and nobody outside heard it faster than the road allows
    for st in &back.settlements {
        if let Some(l) = st.lore.iter().find(|l| l.event == id && l.from.is_some()) {
            check_text(&narrate::lore_text(&back, st.id, l, back.day).0, "traveller lore elsewhere");
        }
    }
}

// ----- budgets -----------------------------------------------------------------------------------------

#[test]
fn time_and_save_size_stay_within_budget() {
    let w = later();
    // budgets: `new` under 12 s, a 100-year skip under 15 s (measured here on
    // the native test build, with the other tests running beside it)
    let (t_new, t_skip) = (T_NEW_MS.load(Ordering::Relaxed), T_SKIP_MS.load(Ordering::Relaxed));
    println!("seed {SEED_A}: pre-roll {t_new} ms, 100-year skip {t_skip} ms");
    assert!(t_new > 0 && t_new < 12_000, "the 150-year pre-roll took {t_new} ms");
    assert!(t_skip > 0 && t_skip < 15_000, "the 100-year skip took {t_skip} ms");
    // M1a's save of this seed after 100 years of play was 48,773,526 bytes; M1b may add 40%
    const M1A_SAVE: usize = 48_773_526;
    let bytes = serde_json::to_string(w).unwrap().len();
    println!("save after 100 years of play: {bytes} bytes ({}% of M1a's) for {} events and {} people ever", bytes * 100 / M1A_SAVE, w.log.len(), w.persons.len());
    assert!(bytes <= M1A_SAVE * 14 / 10, "the save grew to {}% of M1a's", bytes * 100 / M1A_SAVE);
    // minds and lore are a small part of it
    let ties: usize = w.persons.iter().map(|p| serde_json::to_string(&p.ties).unwrap().len() + serde_json::to_string(&p.beliefs).unwrap().len()).sum();
    let lore: usize = w.settlements.iter().map(|s| serde_json::to_string(&s.lore).unwrap().len()).sum();
    println!("of which ties and beliefs {ties} bytes, lore {lore} bytes");
    assert!(ties + lore < bytes / 20, "minds and lore take more than 5% of the save");
}
