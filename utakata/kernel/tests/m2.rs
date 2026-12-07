//! M2 slice: the mage in a world that moves on its own.
//!
//! * the composition space: any composition, cast anywhere, is logged as what
//!   happened (a deed or an attempt) and a notebook line — never a silent no-op,
//!   never a panic; the outcome class follows the true cause, one to one;
//! * mana: making costs more than moving, and moving takes from somewhere;
//!   the caster's reserve and the land never go below zero and come back the
//!   same way every time; a large working thins the land, visibly;
//! * matter: a new substance is named in the place's own sounds, worked,
//!   priced, and outlives the year;
//! * laws: a place's own law changes the result while the mage's preview
//!   (their theory) stays the same; what is beyond mortal craft rebounds,
//!   and holds while a power's dispensation is held — at a logged price;
//! * the notebook holds what was seen, never why; the truth is kept apart;
//! * people: witnesses follow venue and hour; seen deeds are credited to the
//!   traveller, unseen ones to someone else; small favours are forgotten,
//!   a calamity is not; the unchanged face is known again after decades;
//!   a day of remembrance is proposed, with a proposer and a reason;
//! * the whole loop reads clean; and the same actions give the same world.

use std::sync::OnceLock;
use utakata_kernel::events::EventKind;
use utakata_kernel::ids::*;
use utakata_kernel::magic::{self, Args, Cause, How, Outcome};
use utakata_kernel::model::*;
use utakata_kernel::names::find_forbidden;
use utakata_kernel::rng::Rng;
use utakata_kernel::world::World;
use utakata_kernel::{mage, narrate as n, scene, talk, worldgen};

const SEED: u64 = 20261207;

fn start() -> World {
    static W: OnceLock<World> = OnceLock::new();
    W.get_or_init(|| worldgen::generate(SEED)).clone()
}

fn comp(op: u8, q: u8, scope: u8, dur: u8, power: u8) -> Comp {
    Comp::new(op, q, scope, dur, power)
}

/// Every topic at this level (x1000 points).
fn learned(w: &mut World, level: u16) {
    let g = &mut w.player.grasp;
    for x in g.quantity.iter_mut().chain(g.op.iter_mut()) {
        *x = (*x).max(level * 1000 + 100);
    }
    g.scale = g.scale.max(level * 1000 + 100);
    g.precision = g.precision.max(level * 1000 + 100);
}

fn adult_here(w: &World) -> PersonId {
    let here = w.player.loc;
    w.s(here).residents.iter().copied().find(|&r| w.present(r) && w.p(r).age_on(w.day) >= 20 && w.p(r).health.is_up()).unwrap()
}

fn leave_and_return(w: &mut World, years: i32) {
    let home = w.player.loc;
    let away = w.neighbours(home)[0].0;
    w.player.travelling = Some(Travel { from: home, to: away, arrive_day: w.day + 2 });
    w.step(2);
    w.player.travelling = None;
    w.player.loc = away;
    mage::arrive(w, away, home);
    w.step(360 * years);
    w.player.travelling = Some(Travel { from: away, to: home, arrive_day: w.day + 2 });
    w.step(2);
    w.player.travelling = None;
    w.player.loc = home;
    mage::arrive(w, home, away);
}

fn check_line(s: &str, what: &str) {
    assert!(!s.trim().is_empty(), "{what}: empty");
    for bad in ["{", "}", "NONE", "None", "Some(", "PersonId", "SettleId", "の の", "、、", "。。", "　", "〇人"] {
        assert!(!s.contains(bad), "{what}: found {bad:?} in {s:?}");
    }
    assert!(!s.contains("・。") && !s.contains("の・"), "{what}: empty name in {s:?}");
    if let Some(f) = find_forbidden(s) {
        panic!("{what}: forbidden content {f:?} in {s:?}");
    }
}

// ----- the composition space --------------------------------------------------------------------

#[test]
fn every_composition_is_logged_as_what_happened() {
    let mut w = start();
    let here = w.player.loc;
    let mut rng = Rng::keyed(SEED, 0, 0, 0);
    let mut by_cause: Vec<Option<u8>> = vec![None; 7];
    let mut outcomes = [0usize; 7];
    for i in 0..360 {
        if i % 60 == 59 {
            // grow in understanding as the years of trying would
            let lvl = (i / 60 + 2) as u16;
            learned(&mut w, lvl.min(5));
        }
        let c = Comp::new(rng.below(6) as u8, rng.below(13) as u8, rng.below(5) as u8, rng.below(5) as u8, 1 + rng.below(3) as u8).share(if rng.permille(200) { 10 + rng.below(80) as u8 } else { 0 });
        let res: Vec<PersonId> = w.s(here).residents.iter().copied().filter(|&r| w.present(r)).collect();
        let target = if c.person_level() || rng.permille(300) { res[rng.below(res.len() as u32) as usize] } else { PersonId::NONE };
        let props = if rng.permille(400) { Some([rng.below(100) as u8, rng.below(100) as u8, rng.below(100) as u8, rng.below(9) as u8, rng.below(100) as u8, rng.below(100) as u8, rng.below(100) as u8, rng.below(100) as u8]) } else { None };
        let how = How { venue: rng.below(6) as u8, slot: rng.below(4) as u8, send_away: rng.permille(200), proxy: rng.permille(150), hide: 0 };
        let n_events = w.log.events.len();
        let n_notes = w.player.notebook.len();
        let Ok(r) = magic::cast(&mut w, c, Args { target, props, ..Default::default() }, how) else { continue };
        // logged: one event at least, of the right kind, and one notebook line
        assert!(w.log.events.len() > n_events, "{c:?}: nothing logged");
        assert!(w.player.notebook.len() == n_notes + 1 || n_notes >= 400, "{c:?}: no notebook line");
        let ev = &w.log.events[r.event.ix()];
        if r.outcome == Outcome::Took {
            assert_eq!(ev.kind, EventKind::Deed, "{c:?}");
            assert_eq!(magic::outcome_of(r.cause), Outcome::Took);
        } else {
            assert_eq!(ev.kind, EventKind::Attempt, "{c:?}");
            assert_eq!(ev.b, r.outcome as i32, "{c:?}: attempt records the outcome seen");
        }
        // the outcome class is the cause's, always the same one
        assert_eq!(magic::outcome_of(r.cause), r.outcome);
        let slot = &mut by_cause[r.cause as usize];
        assert!(slot.map_or(true, |o| o == r.outcome as u8), "{:?} gave two outcome classes", r.cause);
        *slot = Some(r.outcome as u8);
        outcomes[r.outcome as usize] += 1;
        // the truth is kept in the omniscient field only
        assert_eq!(w.player.notebook.last().unwrap().truth, r.cause as u8);
        assert!(w.player.mana >= 0 && w.s(here).mana >= 0, "mana below zero after {c:?}");
        let text = n::render_event(&w, &w.log.events[r.event.ix()]);
        check_line(&text, &format!("{c:?}"));
        // keep going: mana back, a day passes now and then
        w.player.mana = w.player.mana_max;
        if i % 20 == 19 {
            w.step(1);
        }
    }
    // the space is wide: several outcome classes really occur
    let classes = outcomes.iter().filter(|&&n| n > 0).count();
    assert!(classes >= 4, "outcome classes seen: {outcomes:?}");
    assert!(outcomes[Outcome::Took as usize] >= 20, "held: {outcomes:?}");
}

#[test]
fn the_notebook_holds_observations_not_causes() {
    let mut w = start();
    let t = adult_here(&w);
    // a spread of workings that fail for different reasons
    let tries = [
        (comp(magic::O_CHANGE, magic::Q_MATTER, magic::S_HOUSE, magic::D_LASTING, 2), Some([90u8, 20, 90, 4, 50, 100, 80, 0])),
        (comp(magic::O_HOLD, magic::Q_TIME, magic::S_PLACE, magic::D_DAY, 1), None),
        (comp(magic::O_ADD, magic::Q_STAR, magic::S_PERSON, magic::D_DAY, 1), None),
        (comp(magic::O_ADD, magic::Q_WATER, magic::S_REGION, magic::D_LASTING, 3), None),
        (comp(magic::O_REMOVE, magic::Q_MEMORY, magic::S_PERSON, magic::D_LASTING, 1), None),
    ];
    let mut causes = Vec::new();
    for (c, props) in tries {
        let r = magic::cast(&mut w, c, Args { target: t, props, ..Default::default() }, How::default()).unwrap();
        causes.push(r.cause);
    }
    assert!(causes.iter().any(|&c| c != Cause::Held), "{causes:?}");
    let words = ["理解", "法則", "領分", "原因", "なぜなら", "ので失敗", "神の", "女神", "人の手に", "届かない"];
    for o in &w.player.notebook {
        let t = magic::observation_text(&w, o);
        check_line(&t, "notebook");
        for bad in words {
            assert!(!t.contains(bad), "notebook draws a conclusion ({bad}): {t}");
        }
        for k in magic::CAUSE_KEYS {
            assert!(!t.contains(k), "notebook names a cause: {t}");
        }
    }
    // the API's notebook is plain; the omniscient one carries the truth
    let w2 = w.clone();
    let mut s = utakata_kernel::api::Session::from_world(w2);
    let plain: serde_json::Value = serde_json::from_str(&s.handle(r#"{"cmd":"notebook"}"#)).unwrap();
    let all: serde_json::Value = serde_json::from_str(&s.handle(r#"{"cmd":"notebook","omniscient":true}"#)).unwrap();
    let ps = plain.to_string();
    assert!(!ps.contains("\"truth\"") && !CAUSE_KEYS_IN(&ps), "plain notebook leaks the cause: {ps}");
    let al = all.to_string();
    assert!(al.contains("\"truth\""), "omniscient notebook lacks the truth: {al}");
}

#[allow(non_snake_case)]
fn CAUSE_KEYS_IN(s: &str) -> bool {
    ["\"understanding\"", "\"precision\"", "\"local_law\"", "\"nothing_there\""].iter().any(|k| s.contains(k))
}

// ----- mana ------------------------------------------------------------------------------------------

#[test]
fn moving_is_cheaper_than_making_and_takes_from_somewhere() {
    let w = start();
    let l = magic::actual_law();
    let e = magic::Effects::default();
    for q in [magic::Q_WATER, magic::Q_FIRE, magic::Q_WARMTH, magic::Q_GROWTH, magic::Q_MATTER] {
        let make = magic::cost_under(&l, &comp(magic::O_ADD, q, magic::S_PLACE, magic::D_SEASON, 2), &e, w.day);
        let mv = magic::cost_under(&l, &comp(magic::O_MOVE, q, magic::S_PLACE, magic::D_SEASON, 2), &e, w.day);
        assert!(mv * 2 < make, "{q}: moving {mv} vs making {make}");
    }
    // moving water to a place takes it from a neighbour: somewhere else gets drier
    let mut found = false;
    for s in 0..w.settlements.len() {
        let mut v = w.clone();
        v.player.loc = SettleId(s as u16);
        if let Ok(e) = magic::effects(&v, &comp(magic::O_MOVE, magic::Q_WATER, magic::S_PLACE, magic::D_SEASON, 2), &Args::default()) {
            if e.changes.iter().any(|c| matches!(c, magic::Change::Weather { s: o, .. } if *o != v.player.loc)) {
                found = true;
                break;
            }
        }
    }
    assert!(found, "moving water never took it from anywhere");
}

#[test]
fn mana_never_negative_and_comes_back_the_same_way() {
    let mut w = start();
    learned(&mut w, 5);
    let here = w.player.loc;
    let before_land = w.s(here).mana;
    // a working too large for anyone: it falters, and what was there is drawn
    let big = comp(magic::O_ADD, magic::Q_WATER, magic::S_REGION, magic::D_LASTING, 3);
    let r = magic::cast(&mut w, big, Args::default(), How::default()).unwrap();
    assert_eq!(r.outcome, Outcome::Faltered, "{:?}", r.cause);
    assert!(w.player.mana >= 0 && w.s(here).mana >= 0);
    // a place-wide one that holds draws down the land
    w.player.mana = w.player.mana_max;
    let c = comp(magic::O_ADD, magic::Q_GROWTH, magic::S_PLACE, magic::D_LASTING, 3);
    let r = magic::cast(&mut w, c, Args::default(), How::default()).unwrap();
    assert!(w.player.mana >= 0 && w.s(here).mana >= 0);
    assert!(w.s(here).mana < before_land, "the land was not drawn ({:?})", r.outcome);
    let low_self = w.player.mana;
    let low_land = w.s(here).mana;
    // recovery: a day brings back the same, in two copies, and by the law's rate
    let mut a = w.clone();
    let mut b = w.clone();
    a.step(1);
    b.step(1);
    assert_eq!((a.player.mana, a.s(here).mana), (b.player.mana, b.s(here).mana));
    let law = magic::law_at(&w, here).clone();
    // (the vessel refills by the law's rate, faster on rich land and slower on drained: `mana::refill_factor`)
    let add = (w.player.mana_max as i64 * law.regen_self as i64 / 1000 * utakata_kernel::mana::refill_factor(&w, here) as i64 / 1000) as i32;
    assert_eq!(a.player.mana, (low_self + add.max(1)).min(w.player.mana_max));
    assert!(a.s(here).mana > low_land);
    a.step(3 * 360);
    assert!(a.s(here).mana <= a.s(here).mana_base && a.s(here).mana > low_land);
}

#[test]
fn a_large_working_thins_the_land_and_it_shows() {
    let mut w = start();
    learned(&mut w, 5);
    let here = w.player.loc;
    let full = scene::scene(&w, here).land.clone();
    let c = comp(magic::O_ADD, magic::Q_GROWTH, magic::S_PLACE, magic::D_SEASON, 3);
    // (the traveller's vessel would pay for it alone; hiding the degree, they draw the land as an ordinary mage must)
    let r = magic::cast(&mut w, c, Args::default(), How { hide: 1, ..How::default() }).unwrap();
    assert_eq!(r.outcome, Outcome::Took, "{:?}", r.cause);
    assert!(r.land_drawn > 0);
    let thin = scene::scene(&w, here).land.clone();
    assert_ne!(full, thin, "the land reads the same after it was drawn");
    check_line(&thin, "land");
    // and the neighbours are not drawn by a one-place working
    for (nb, _) in w.neighbours(here) {
        assert_eq!(w.s(nb).mana, start().s(nb).mana);
    }
}

// ----- matter ----------------------------------------------------------------------------------------

#[test]
fn a_new_substance_is_named_priced_and_handed_on() {
    let mut w = start();
    learned(&mut w, 5);
    let t = adult_here(&w);
    let c = comp(magic::O_CHANGE, magic::Q_MATTER, magic::S_HOUSE, magic::D_LASTING, 2);
    let r = magic::cast(&mut w, c, Args { target: t, props: Some([95, 25, 90, 4, 55, 100, 85, 0]), ..Default::default() }, How { venue: 1, slot: 3, ..Default::default() }).unwrap();
    assert_eq!(r.outcome, Outcome::Took, "{:?}", r.cause);
    let i = w.substances.iter().position(|s| s.made == r.event).expect("no substance recorded");
    assert!(w.households.iter().any(|h| h.goods.iter().any(|g| g.sub == i as u16 && g.qty > 0)), "nobody holds it");
    w.step(420);
    let s = &w.substances[i];
    assert!(!s.name.is_empty(), "never named");
    assert!(!s.name.contains('金'), "named with a borrowed word: {}", s.name);
    assert!(s.price > 0, "never priced");
    let steps: Vec<i32> = w.log.events.iter().filter(|e| e.kind == EventKind::Matter && e.a == i as i32).map(|e| e.b).collect();
    assert!(steps.contains(&(magic::MatterStep::Named as i32)) && steps.contains(&(magic::MatterStep::Priced as i32)), "{steps:?}");
    for e in w.log.events.iter().filter(|e| e.kind == EventKind::Matter) {
        let t = n::render_event(&w, e);
        check_line(&t, "matter");
        assert!(t.contains(&w.substances[i].name), "{t}");
    }
}

// ----- laws ------------------------------------------------------------------------------------------

#[test]
fn a_place_law_changes_the_result_not_the_preview() {
    let mut w = start();
    learned(&mut w, 5);
    let odd = magic::anomaly(&w).expect("no anomalous place");
    w.player.loc = odd;
    let t = w.s(odd).residents.iter().copied().find(|&r| w.present(r) && w.p(r).age_on(w.day) >= 20).unwrap();
    let c = comp(magic::O_ADD, magic::Q_FIRE, magic::S_HOUSE, magic::D_INSTANT, 1);
    let a = Args { target: t, ..Default::default() };
    // the same world without the place's own law
    let mut plain = w.clone();
    plain.laws.local.clear();
    let (e1, e2) = (magic::expect(&w, &c, &a), magic::expect(&plain, &c, &a));
    assert_eq!((e1.cost, e1.sense, e1.from_self, e1.from_land), (e2.cost, e2.sense, e2.from_self, e2.from_land), "the preview saw the law");
    assert_ne!(magic::law_at(&w, odd), magic::theory_at(&w, odd));
    let r1 = magic::cast(&mut w, c, a.clone(), How::default()).unwrap();
    let r2 = magic::cast(&mut plain, c, a, How::default()).unwrap();
    assert_eq!(r1.outcome, Outcome::Dispersed, "{:?}", r1.cause);
    assert_eq!(r1.cause, Cause::LocalLaw);
    assert_eq!(r2.outcome, Outcome::Took, "{:?}", r2.cause);
}

#[test]
fn beyond_mortal_craft_holds_only_by_a_dispensation_and_its_price_is_logged() {
    let mut w = start();
    learned(&mut w, 5);
    // someone at the end of a long life, and the place they live
    let old = w.persons.iter().filter(|p| p.present() && matches!(p.health, Health::Failing { .. } | Health::Bedridden { .. })).map(|p| p.id).min().expect("no one failing");
    w.player.loc = w.p(old).home;
    let end = |w: &World| match w.p(old).health {
        Health::Failing { end_day, .. } | Health::Bedridden { end_day, .. } => end_day,
        _ => -1,
    };
    let before = end(&w);
    let c = comp(magic::O_ADD, magic::Q_LIFE, magic::S_PERSON, magic::D_YEAR, 3);
    let a = Args { target: old, ..Default::default() };
    let mut without = w.clone();
    let r = magic::cast(&mut without, c, a.clone(), How::default()).unwrap();
    assert_eq!((r.cause, r.outcome), (Cause::Law, Outcome::Rebound));
    assert_eq!(end(&without), before, "the end moved without a dispensation");
    // a power's dispensation, held
    w.player.dispensations.push(Dispensation { grantor: 1, domain: magic::DOM_DEATH, quantity: magic::Q_LIFE, op: magic::O_ADD, scope: magic::S_PERSON, until: 0, uses: 1, price: 0, amount: 6000, terms: "one_life".into(), state: 1 });
    let max = w.player.mana_max;
    let r = magic::cast(&mut w, c, a.clone(), How::default()).unwrap();
    assert_eq!(r.outcome, Outcome::Took, "{:?}", r.cause);
    assert!(end(&w) > before, "the end did not move ({} -> {})", before, end(&w));
    assert_eq!(w.player.dispensations[0].state, 2, "spent");
    assert_eq!(w.player.mana_max, max - 6000, "the price was not taken");
    let pact = w.log.events.iter().rev().find(|e| e.kind == EventKind::Pact).expect("no Pact event");
    assert_eq!(pact.causes.first().copied(), Some(r.event));
    check_line(&n::render_event(&w, pact), "pact");
    // once spent, the wall is there again
    assert_eq!(magic::true_cause(&w, &c, &a, &How::default()).0, Cause::Law);
    // and a dispensation does not raise the dead: nothing there for it to act on
    let dead = w.persons.iter().filter(|p| p.home == w.player.loc && p.died.is_some()).map(|p| p.id).max().unwrap();
    w.player.dispensations[0].state = 1;
    w.player.dispensations[0].uses = 1;
    assert_eq!(magic::true_cause(&w, &c, &Args { target: dead, ..Default::default() }, &How::default()).0, Cause::NothingThere);
}

// ----- people ----------------------------------------------------------------------------------------

#[test]
fn witnesses_follow_venue_and_hour_and_credit_follows_witnesses() {
    let base = start();
    let tr = mage::trouble(&base, base.player.loc).and_then(|t| t.answer).expect("start has a trouble with an answer");
    let mut seen = Vec::new();
    let mut credit = Vec::new();
    for how in [How { venue: 0, slot: 1, ..Default::default() }, How { venue: 5, slot: 3, ..Default::default() }] {
        let mut w = base.clone();
        learned(&mut w, 4);
        let r = magic::cast(&mut w, tr, Args::default(), how).unwrap();
        assert_eq!(r.outcome, Outcome::Took, "{:?}", r.cause);
        let ev = w.log.events[r.event.ix()].clone();
        seen.push(ev.witnesses.len());
        let l = w.s(ev.place).lore.iter().find(|l| l.event == ev.id).cloned();
        credit.push(l.map(|l| l.var == Variant::TRUE));
    }
    assert!(seen[0] > 0 && seen[1] == 0, "beside at midday vs outside at night: {seen:?}");
    assert_eq!(credit[0], Some(true), "seen deed credited elsewhere");
    assert_eq!(credit[1], Some(false), "unseen deed credited to the traveller");
}

#[test]
fn small_favours_fade_a_calamity_does_not() {
    let mut w = start();
    learned(&mut w, 5);
    let here = w.player.loc;
    let t = adult_here(&w);
    let small = magic::cast(&mut w, comp(magic::O_ADD, magic::Q_FEELING, magic::S_PERSON, magic::D_DAY, 1), Args { target: t, ..Default::default() }, How::default()).unwrap();
    assert_eq!(small.outcome, Outcome::Took, "{:?}", small.cause);
    assert!(mage::small(&w.log.events[small.event.ix()]));
    w.step(3);
    w.player.mana = w.player.mana_max;
    let graves = w.s(here).graves.len();
    let c = comp(magic::O_REMOVE, magic::Q_GROUND, magic::S_PLACE, magic::D_INSTANT, 3).share(30);
    let x = magic::expect(&w, &c, &Args::default());
    let promised = x.effects.as_ref().unwrap().deaths;
    let big = magic::cast(&mut w, c, Args::default(), How { venue: 5, slot: 3, ..Default::default() }).unwrap();
    assert_eq!(big.outcome, Outcome::Took, "{:?}", big.cause);
    let died = w.log.events.iter().filter(|e| e.kind == EventKind::Died && e.causes.contains(&big.event)).count() as i32;
    assert!(died > 0 && died == promised, "deaths {died} vs foreseen {promised}");
    // each lies in the graveyard of their own home (a visitor is carried home)
    let local = w.log.events.iter().filter(|e| e.kind == EventKind::Died && e.causes.contains(&big.event) && e.place == here).count();
    assert!(w.s(here).graves.len() >= graves + local, "graves {} -> {} for {local}", graves, w.s(here).graves.len());
    leave_and_return(&mut w, 30);
    let lore = &w.s(here).lore;
    assert!(!lore.iter().any(|l| l.event == small.event), "a warm hand is still told of after 30 years");
    assert!(lore.iter().any(|l| l.event == big.event), "the collapse is forgotten after 30 years");
    for l in lore.iter().filter(|l| l.event == big.event) {
        check_line(&n::lore_text(&w, here, l, w.day).0, "calamity lore");
    }
}

#[test]
fn the_unchanged_face_is_known_again() {
    let mut w = start();
    learned(&mut w, 4);
    let here = w.player.loc;
    let tr = mage::trouble(&w, here).and_then(|t| t.answer).unwrap();
    // talk with people first, then work openly among them
    for p in talk::approaches(&w).into_iter().map(|x| x.0).take(3) {
        if talk::talk(&mut w, p).is_ok() {
            let _ = talk::say(&mut w, "name");
        }
    }
    magic::cast(&mut w, tr, Args::default(), How { venue: 0, slot: 1, ..Default::default() }).unwrap();
    leave_and_return(&mut w, 20);
    let mut known = 0;
    let res = w.s(here).residents.clone();
    for (i, p) in res.into_iter().enumerate() {
        if mage::try_recognize(&mut w, p, i as i64) {
            known += 1;
        }
    }
    let logged = w.log.events.iter().filter(|e| e.kind == EventKind::Recognized && e.place == here).count();
    assert!(known + logged > 0, "nobody knew the face after twenty years");
}

#[test]
fn remembrance_is_proposed_with_a_reason() {
    let mut w = start();
    learned(&mut w, 4);
    let here = w.player.loc;
    let tr = mage::trouble(&w, here).and_then(|t| t.answer).unwrap();
    // as a player would: hear them out, give a name, promise to try
    for p in talk::approaches(&w).into_iter().map(|x| x.0).take(2) {
        if talk::talk(&mut w, p).is_ok() {
            for k in ["ask", "promise_help"] {
                let _ = talk::say(&mut w, k);
            }
        }
    }
    let target = w.s(here).residents.iter().copied().find(|&r| w.p(r).memo.is_some()).unwrap();
    let r = magic::cast(&mut w, tr, Args { target, ..Default::default() }, How { venue: 0, slot: 1, ..Default::default() }).unwrap();
    assert_eq!(r.outcome, Outcome::Took, "{:?}", r.cause);
    w.step(400);
    let props: Vec<_> = w.log.events.iter().filter(|e| e.kind == EventKind::Remembrance && e.causes.contains(&r.event) && matches!(e.a, 1 | 3)).collect();
    assert!(!props.is_empty(), "no one proposed a day for it");
    for e in props {
        assert!(e.actor.is_some(), "a proposal without a proposer");
        check_line(&n::render_event(&w, e), "remembrance");
    }
}

// ----- the whole loop ----------------------------------------------------------------------------

fn play(w: &mut World, p: PersonId, lines: &mut Vec<String>) {
    let Ok(s) = talk::talk(w, p) else { return };
    lines.extend(s.lines.iter().cloned());
    let mut cur = s;
    for _ in 0..4 {
        if cur.ended {
            break;
        }
        let Some(k) = cur.choices.first().map(|c| c.0.clone()) else { break };
        cur = talk::say(w, &k).unwrap();
        lines.extend(cur.lines.iter().cloned());
    }
}

#[test]
fn the_loop_reads_clean_and_replays_the_same() {
    let run = || {
        let mut w = start();
        let here = w.player.loc;
        let mut lines: Vec<String> = Vec::new();
        let sc = scene::scene(&w, here);
        lines.extend([sc.sky.clone(), sc.feel.clone(), sc.land.to_string()]);
        for p in talk::approaches(&w).into_iter().map(|x| x.0).take(3) {
            play(&mut w, p, &mut lines);
        }
        learned(&mut w, 4);
        let tr = mage::trouble(&w, here).and_then(|t| t.answer).unwrap();
        let x = magic::expect(&w, &tr, &Args::default());
        lines.push(magic::effect_text(&w, x.effects.as_ref().unwrap()));
        let r = magic::cast(&mut w, tr, Args::default(), How::default()).unwrap();
        lines.push(n::render_event(&w, &w.log.events[r.event.ix()]));
        lines.push(magic::observation_text(&w, w.player.notebook.last().unwrap()));
        w.step(7);
        for p in talk::approaches(&w).into_iter().map(|x| x.0).take(3) {
            play(&mut w, p, &mut lines);
        }
        for r in w.s(here).residents.clone().into_iter().take(5) {
            lines.push(talk::small_talk(&w, r));
        }
        leave_and_return(&mut w, 30);
        let sc = scene::scene(&w, here);
        lines.extend(sc.today.iter().chain(sc.recent.iter()).map(|i| i.text.clone()));
        for p in talk::approaches(&w).into_iter().map(|x| x.0).take(4) {
            play(&mut w, p, &mut lines);
        }
        for l in &w.s(here).lore {
            lines.push(n::lore_text(&w, here, l, w.day).0);
        }
        (w, lines)
    };
    let (w1, l1) = run();
    for l in &l1 {
        check_line(l, "loop");
    }
    assert!(l1.len() > 30, "{}", l1.len());
    let (w2, l2) = run();
    assert_eq!(l1, l2, "the same actions read differently");
    assert_eq!(w1.log.events.len(), w2.log.events.len());
    assert_eq!(w1.player.mana, w2.player.mana);
    assert_eq!(serde_json::to_string(&w1.player).unwrap(), serde_json::to_string(&w2.player).unwrap());
}
