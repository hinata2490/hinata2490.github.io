//! Minds: what people make of one another, and why.
//!
//! One direction of causation: an event happens -> those who come to know of
//! it `learn` it -> each `appraise`s it -> an opinion modifier with a typed
//! reason, a value, the day and the event id is added to a tie. Nothing else
//! writes to a tie (apart from slow forgetting). Ties then steer what people
//! do: whom they court and whether the families consent, who helps whom, who
//! takes in an orphan, whom a dying head names heir, who cannot bear to stay.
//!
//! A person holds at most `MAX_TIES` ties; everyone else is seen through the
//! kin / household baseline only.

use crate::economy;
use crate::events::*;
use crate::ids::*;
use crate::model::*;
use crate::purposes as P;
use crate::rng::Rng;
use crate::time::*;
use crate::world::World;

pub const MAX_TIES: usize = 12;
pub const MAX_MODS: usize = 4;
pub const MAX_WITNESSES: usize = 6;
/// A tie this sour is a feud: consent is refused, people look away, some leave.
pub const FEUD: i32 = -40;
/// A tie this warm is a friendship worth naming.
pub const FRIEND: i32 = 25;

// ----- reading ties ---------------------------------------------------------------------------

/// What kinship and a shared roof are worth before anything has happened.
pub fn baseline(w: &World, a: PersonId, b: PersonId) -> i32 {
    if a.is_none() || b.is_none() || a == b {
        return 0;
    }
    let (pa, pb) = (w.p(a), w.p(b));
    if pa.spouse == b || pb.spouse == a {
        45
    } else if pa.mother == b || pa.father == b || pb.mother == a || pb.father == a {
        35
    } else if (pa.mother.is_some() && pa.mother == pb.mother) || (pa.father.is_some() && pa.father == pb.father) {
        25
    } else if pa.household == pb.household && pa.present() && pb.present() {
        12
    } else {
        0
    }
}

pub fn tie<'a>(w: &'a World, a: PersonId, b: PersonId) -> Option<&'a Tie> {
    if a.is_none() {
        return None;
    }
    w.p(a).ties.iter().find(|t| t.who == b)
}

/// Sum of the modifiers `a` holds toward `b` (no baseline).
pub fn mods_sum(w: &World, a: PersonId, b: PersonId) -> i32 {
    tie(w, a, b).map_or(0, |t| t.mods.iter().map(|m| m.v as i32).sum())
}

/// What `a` thinks of `b`, -100..=100.
pub fn opinion(w: &World, a: PersonId, b: PersonId) -> i32 {
    (baseline(w, a, b) + mods_sum(w, a, b)).clamp(-100, 100)
}

pub fn find_mod(w: &World, a: PersonId, b: PersonId, why: Why) -> Option<Mod> {
    tie(w, a, b).and_then(|t| t.mods.iter().copied().find(|m| m.why == why))
}

/// The modifier that weighs most in a tie, on the side its sum falls.
pub fn chief_mod(t: &Tie) -> Option<Mod> {
    let sum: i32 = t.mods.iter().map(|m| m.v as i32).sum();
    if sum >= 0 {
        t.mods.iter().copied().max_by_key(|m| (m.v, m.day))
    } else {
        t.mods.iter().copied().min_by_key(|m| (m.v, -m.day))
    }
}

/// The person at home `p` can least bear, if it has come to a feud: (who, the event behind it).
pub fn enemy_at_home(w: &World, p: PersonId) -> Option<(PersonId, EventId)> {
    let x = w.p(p);
    let mut worst: Option<(i32, PersonId, EventId)> = None;
    for t in &x.ties {
        if !w.present(t.who) || w.p(t.who).home != x.home || w.p(t.who).household == x.household {
            continue;
        }
        let sum: i32 = t.mods.iter().map(|m| m.v as i32).sum();
        if sum <= FEUD - 5 && worst.map_or(true, |(s, _, _)| sum < s) {
            let ev = chief_mod(t).map_or(EventId::NONE, |m| m.ev);
            worst = Some((sum, t.who, ev));
        }
    }
    worst.map(|(_, who, ev)| (who, ev))
}

// ----- writing ties: only through `appraise` ----------------------------------------------------

/// How far repeated modifiers of one kind can pile up.
fn pile_cap(why: Why) -> i32 {
    match why {
        Why::Kindness => 45,
        Why::Quarrel => 80,
        Why::InLawFriction | Why::Rival => 60,
        Why::InLawWarmth => 50,
        Why::Mourned => 30,
        Why::Admired => 24,
        _ => 0,
    }
}

pub fn add_mod(w: &mut World, holder: PersonId, other: PersonId, why: Why, v: i32, ev: EventId) {
    if holder.is_none() || other.is_none() || holder == other || v == 0 || !w.present(holder) || other.ix() >= w.persons.len() {
        return; // (nobody holds a tie to someone they cannot name)
    }
    let day = w.day;
    w.tally.why[why as usize] += 1;
    let ties = &mut w.pm(holder).ties;
    let ix = match ties.iter().position(|t| t.who == other) {
        Some(i) => i,
        None => {
            if ties.len() >= MAX_TIES {
                // forget the faintest tie, unless this one is fainter still
                let weight = |t: &Tie| t.mods.iter().map(|m| m.v as i32).sum::<i32>().abs() + if t.mods.iter().any(|m| m.why == Why::Grief) { 20 } else { 0 };
                let (weakest, wv) = ties.iter().enumerate().map(|(i, t)| (i, weight(t))).min_by_key(|&(i, x)| (x, i)).unwrap();
                if wv >= v.abs() {
                    return;
                }
                ties.remove(weakest);
            }
            ties.push(Tie { who: other, mods: Vec::new() });
            ties.len() - 1
        }
    };
    let t = &mut ties[ix];
    let cap = pile_cap(why);
    if let Some(m) = t.mods.iter_mut().find(|m| m.why == why) {
        let nv = if cap > 0 { (m.v as i32 + v).clamp(-cap, cap) } else if v.abs() >= (m.v as i32).abs() { v } else { m.v as i32 };
        m.v = nv.clamp(-100, 100) as i8;
        m.day = day;
        m.ev = ev;
    } else {
        if t.mods.len() >= MAX_MODS {
            let faint = t.mods.iter().enumerate().min_by_key(|&(i, m)| ((m.v as i32).abs(), i)).map(|(i, _)| i).unwrap();
            t.mods.remove(faint);
        }
        t.mods.push(Mod { why, v: v.clamp(-100, 100) as i8, day, ev });
    }
}

/// Bad blood between two people is talked out: the sore modifiers are halved.
pub fn soften(w: &mut World, holder: PersonId, other: PersonId) {
    if let Some(t) = w.pm(holder).ties.iter_mut().find(|t| t.who == other) {
        for m in &mut t.mods {
            if m.v < 0 {
                m.v /= 2;
            }
        }
        t.mods.retain(|m| m.v != 0);
    }
}

/// A person comes to know of an event — by taking part, by seeing it, by
/// living under the same roof, or because a carrier told them — and makes of
/// it what they will. The only door into a mind.
pub fn learn(w: &mut World, who: PersonId, ev: EventId) {
    if w.present(who) {
        appraise(w, who, ev);
    }
}

/// Parents-in-law the one marrying in will share a roof with.
fn inlaws_under_roof(w: &World, ev: &Event) -> (PersonId, Vec<PersonId>) {
    let (mover, stayer) = match ev.a {
        1 => (ev.patient, ev.actor),
        2 => (ev.actor, ev.patient),
        _ => return (PersonId::NONE, Vec::new()),
    };
    let s = w.p(stayer);
    let olds = [s.mother, s.father].into_iter().filter(|&o| w.present(o) && w.p(o).household == s.household).collect();
    (mover, olds)
}

/// How the in-laws take to each other: fixed for a pair, from their natures.
fn inlaw_lean(w: &World, a: PersonId, b: PersonId) -> i32 {
    let (lo, hi) = (a.0.min(b.0) as u64, a.0.max(b.0) as u64);
    let mut rng = Rng::keyed(w.seed, lo << 32 | hi, 0, P::INLAW);
    let (ta, tb) = (w.p(a).traits, w.p(b).traits);
    (ta.kind as i32 + tb.kind as i32) / 2 - (ta.traditional as i32 - tb.traditional as i32).abs() / 4 + rng.range(-45, 45)
}

/// Others who ply the same craft in a place that does not want so many.
fn craft_rivals(w: &World, newcomer: PersonId) -> Vec<PersonId> {
    let p = w.p(newcomer);
    if !p.occupation.is_craft() || !p.present() {
        return Vec::new();
    }
    let st = w.s(p.home);
    let same: Vec<PersonId> = st.residents.iter().copied().filter(|&r| r != newcomer && w.p(r).occupation == p.occupation && w.p(r).household != p.household && !w.is_kin(newcomer, r)).collect();
    let wanted = economy::wanted(st, st.residents.len() as i32, p.occupation).max(1);
    let have = st.residents.iter().filter(|&&r| w.p(r).occupation == p.occupation).count() as i32;
    if have <= wanted || same.is_empty() {
        return Vec::new();
    }
    // the one whose custom the newcomer most threatens: nearest in skill
    let mut same = same;
    same.sort_by_key(|&r| ((w.p(r).skill as i32 - p.skill as i32).abs(), r));
    same.truncate(2);
    same
}

/// Who learns of an event at once, beyond those taking part and the witnesses.
fn household_learners(w: &World, ev: &Event) -> Vec<PersonId> {
    use EventKind::*;
    let day = w.day;
    let mut out: Vec<PersonId> = Vec::new();
    let head_of = |p: PersonId| if w.present(p) { w.h(w.p(p).household).head } else { PersonId::NONE };
    match ev.kind {
        Helped => {
            if w.present(ev.patient) {
                out.extend(w.h(w.p(ev.patient).household).members.iter().copied().filter(|&m| w.p(m).age_on(day) >= 14));
            }
        }
        Quarrel => {
            for x in [ev.actor, ev.patient] {
                if w.present(x) {
                    out.push(w.p(x).spouse);
                }
            }
        }
        WeddingCalledOff | SuitRefused => out.extend([head_of(ev.actor), head_of(ev.patient)]),
        Recovered => out.push(head_of(ev.actor)),
        Married => out.extend(inlaws_under_roof(w, ev).1),
        FinishedApprenticeship | Arrived => out.extend(craft_rivals(w, ev.actor)),
        _ => {}
    }
    out
}

fn has_appraisal(kind: EventKind) -> bool {
    use EventKind::*;
    matches!(
        kind,
        Inseparable | Taught | Visited | Gift | LentHand | Quarrel | Reconciled | Helped | SuitRefused | WeddingCalledOff | Inherited | FinishedApprenticeship | Arrived | Recovered | TakenIn | Married | Funeral | KinVisit | WordCame
    )
}

/// Called by `World::commit` once an event is in the log: everyone who knows
/// of it at once learns it.
pub fn react(w: &mut World, id: EventId) {
    let ev = &w.log.events[id.ix()];
    if !has_appraisal(ev.kind) || ev.people().any(|p| p.ix() >= w.persons.len()) {
        return; // (what people make of a nameless traveller's deeds is M2's business)
    }
    let mut learners: Vec<PersonId> = ev.people().collect();
    learners.extend(ev.witnesses.iter().copied());
    learners.extend(household_learners(w, ev));
    let mut seen: Vec<PersonId> = Vec::with_capacity(learners.len());
    for l in learners {
        if l.is_some() && !seen.contains(&l) {
            seen.push(l);
            learn(w, l, id);
        }
    }
}

/// What `who` makes of event `id`: the table of appraisals.
fn appraise(w: &mut World, who: PersonId, id: EventId) {
    use EventKind::*;
    let ev = &w.log.events[id.ix()];
    let (kind, actor, patient, third, a, b, reason) = (ev.kind, ev.actor, ev.patient, ev.third, ev.a, ev.b, ev.reason);
    let is_witness = ev.witnesses.contains(&who);
    let other_party = if who == actor { patient } else { actor };
    match kind {
        Inseparable if who == actor || who == patient => add_mod(w, who, other_party, Why::Playmate, 30, id),
        Taught => {
            if who == patient {
                add_mod(w, who, actor, Why::Mentor, 24, id);
            } else if who == actor {
                add_mod(w, who, patient, Why::Mentor, 15, id);
            }
        }
        Visited => {
            if who == patient {
                add_mod(w, who, actor, Why::Kindness, if a <= 2 { 14 } else { 9 }, id);
            } else if who == actor {
                add_mod(w, who, patient, Why::Kindness, 5, id);
            }
        }
        Gift | KinVisit => {
            if who == patient {
                add_mod(w, who, actor, Why::Kindness, 10, id);
            } else if who == actor {
                add_mod(w, who, patient, Why::Kindness, if kind == KinVisit { 10 } else { 4 }, id);
            }
        }
        LentHand => {
            if a == 3 && (who == actor || who == patient) {
                add_mod(w, who, other_party, Why::InLawWarmth, 14, id);
            } else if who == patient {
                add_mod(w, who, actor, Why::Kindness, 12, id);
            } else if who == actor {
                add_mod(w, who, patient, Why::Kindness, 5, id);
            }
        }
        Quarrel => {
            if who == actor || who == patient {
                let (why, v) = match a {
                    5 => (Why::Rival, -20),
                    6 if is_inlaw(w, actor, patient) => (Why::InLawFriction, -18),
                    6 => (Why::Quarrel, -16),
                    8 => (Why::Quarrel, -32),
                    _ => (Why::Quarrel, -25),
                };
                add_mod(w, who, other_party, why, v, id);
            } else if !is_witness {
                // a spouse takes the side of their own
                let foe = if w.p(who).spouse == actor { patient } else { actor };
                if w.p(foe).household != w.p(who).household {
                    add_mod(w, who, foe, Why::Quarrel, -10, id);
                }
            }
        }
        Reconciled => {
            if who == actor || who == patient {
                soften(w, who, other_party);
                add_mod(w, who, other_party, Why::Reconciled, 22, id);
                add_mod(w, who, third, Why::Admired, 8, id);
            }
        }
        Helped => {
            if who == patient {
                add_mod(w, who, actor, Why::Helped, if a == 0 { 36 } else if a == 2 { 30 } else { 26 }, id);
            } else if who == actor {
                add_mod(w, who, patient, Why::Kindness, 8, id);
            } else if is_witness {
                add_mod(w, who, actor, Why::Admired, 8, id);
            } else {
                add_mod(w, who, actor, Why::Helped, 14, id);
            }
        }
        SuitRefused => {
            if who == actor {
                add_mod(w, who, third, Why::Refused, -35, id);
            } else if who == patient {
                if mods_sum(w, who, actor) >= 20 {
                    add_mod(w, who, third, Why::Refused, -20, id);
                }
            } else if who != third {
                add_mod(w, who, third, Why::Refused, -15, id);
            }
        }
        WeddingCalledOff if reason == Reason::Feud => {
            // actor: whose house broke it off; patient: the one left standing; third: the head who broke it
            let their_head = if w.present(patient) { w.h(w.p(patient).household).head } else { PersonId::NONE };
            if who == patient {
                add_mod(w, who, third, Why::Jilted, -40, id);
                if actor != third {
                    add_mod(w, who, actor, Why::Jilted, -20, id);
                }
            } else if who == actor {
                add_mod(w, who, patient, Why::Jilted, -15, id);
            } else if who == third {
                add_mod(w, who, their_head, Why::Jilted, -25, id);
            } else if who == their_head {
                add_mod(w, who, third, Why::Jilted, -35, id);
            }
        }
        Inherited if who == third => add_mod(w, who, actor, Why::PassedOver, -45, id),
        FinishedApprenticeship | Arrived => {
            if kind == FinishedApprenticeship && third.is_some() && (who == actor || who == third) {
                let kin = w.p(actor).mother == third || w.p(actor).father == third;
                if !kin && who == actor {
                    add_mod(w, who, third, if b == 1 { Why::HarshMaster } else { Why::GoodMaster }, if b == 1 { -30 } else { 30 }, id);
                } else if !kin {
                    add_mod(w, who, actor, Why::Pupil, if b == 1 { -22 } else { 24 }, id);
                }
            }
            if who == actor {
                for r in craft_rivals(w, actor) {
                    add_mod(w, who, r, Why::Rival, -18, id);
                }
            } else if who != third && craft_rivals(w, actor).contains(&who) {
                add_mod(w, who, actor, Why::Rival, -22, id);
            }
        }
        Recovered if third.is_some() => {
            if who == actor {
                add_mod(w, who, third, Why::Healed, 30, id);
            } else if who != third {
                add_mod(w, who, third, Why::Healed, 18, id);
            }
        }
        TakenIn => {
            let child = w.p(actor).age_on(w.day) < 16;
            if who == actor {
                add_mod(w, who, patient, if child { Why::TookIn } else { Why::Kindness }, if child { 30 } else { 12 }, id);
            } else if who == patient {
                add_mod(w, who, actor, Why::Kindness, 10, id);
            }
        }
        Married => {
            let (mover, olds) = {
                let ev = &w.log.events[id.ix()];
                inlaws_under_roof(w, ev)
            };
            let pairs: Vec<(PersonId, PersonId)> = if who == mover { olds.iter().map(|&o| (who, o)).collect() } else if olds.contains(&who) { vec![(who, mover)] } else { Vec::new() };
            for (x, y) in pairs {
                let lean = inlaw_lean(w, x, y);
                if lean >= 25 {
                    add_mod(w, x, y, Why::InLawWarmth, 15, id);
                } else if lean <= -25 {
                    add_mod(w, x, y, Why::InLawFriction, -15, id);
                }
            }
        }
        Funeral => {
            // those who stood at the grave together
            if who == patient {
                let ws = w.log.events[id.ix()].witnesses.clone();
                for x in ws {
                    add_mod(w, who, x, Why::Mourned, 12, id);
                }
            } else if is_witness {
                add_mod(w, who, patient, Why::Mourned, 12, id);
            }
        }
        WordCame if who == actor => {
            // word of a death: the grief begins when it is learned, not when it happened
            let about = w.log.events[id.ix()].causes[0];
            if w.log.get(about).map_or(false, |e| e.kind == Died) && find_mod(w, who, patient, Why::Grief).is_none() {
                add_mod(w, who, patient, Why::Grief, 32, id);
            }
        }
        _ => {}
    }
}

/// Slow forgetting, once a year around the birthday: modifiers fade toward
/// nothing, and ties with nothing left in them are dropped.
pub fn decay(w: &mut World, pid: PersonId) {
    if w.p(pid).ties.is_empty() {
        return;
    }
    let mut ties = std::mem::take(&mut w.pm(pid).ties);
    ties.retain_mut(|t| {
        let o = w.p(t.who);
        if o.left.is_some() || (o.died.is_some() && !t.mods.iter().any(|m| m.why == Why::Grief)) {
            return false;
        }
        for m in &mut t.mods {
            let mag = (m.v as i32).abs();
            let step = match m.why {
                Why::Playmate => 1,
                Why::Grief | Why::PassedOver | Why::Jilted | Why::TookIn | Why::GoodMaster | Why::HarshMaster | Why::Healed | Why::Helped => 2,
                _ => (mag / 8).max(2),
            };
            let nv = (mag - step).max(0);
            m.v = if m.v < 0 { -nv } else { nv } as i8;
        }
        t.mods.retain(|m| (m.v as i32).abs() >= 3);
        !t.mods.is_empty()
    });
    w.pm(pid).ties = ties;
    if w.p(pid).beliefs.iter().any(|b| w.day - b.learned > 2 * DAYS_PER_YEAR) {
        let day = w.day;
        w.pm(pid).beliefs.retain(|b| day - b.learned <= 2 * DAYS_PER_YEAR);
    }
}

/// At the graveside: what the dead held toward others is let go; those who
/// held them dear keep one thing, their grief.
pub fn mourn(w: &mut World, dead: PersonId, death: EventId) {
    let ties = std::mem::take(&mut w.pm(dead).ties);
    w.pm(dead).beliefs.clear();
    let home = w.p(dead).home;
    let grieve = |w: &mut World, who: PersonId, v: i32| {
        if let Some(t) = w.pm(who).ties.iter_mut().find(|t| t.who == dead) {
            t.mods.clear();
        }
        add_mod(w, who, dead, Why::Grief, v, death);
    };
    for t in &ties {
        let o = t.who;
        if !w.present(o) {
            continue;
        }
        let op = opinion(w, o, dead);
        if op >= 30 && w.p(o).home == home {
            grieve(w, o, (op / 2).clamp(15, 50));
        } else {
            w.pm(o).ties.retain(|x| x.who != dead);
        }
    }
    // the nearest, whether or not anything was ever written between them
    let d = w.p(dead);
    let day = w.day;
    let mut near: Vec<(PersonId, i32)> = Vec::new();
    if d.spouse.is_some() {
        near.push((d.spouse, 45));
    }
    near.extend(d.children.iter().map(|&c| (c, 35)));
    near.extend([d.mother, d.father].into_iter().map(|x| (x, 40)));
    for (o, v) in near {
        if w.present(o) && w.p(o).home == home && w.p(o).age_on(day) >= 8 && find_mod(w, o, dead, Why::Grief).is_none() {
            grieve(w, o, v);
        }
    }
}

// ----- witnesses ----------------------------------------------------------------------------------

/// People of the households next door (the settlement's household list is
/// its street): up to `n`, old enough to notice, keyed.
pub fn neighbours(w: &World, of: PersonId, rng: &mut Rng, n: usize, min_age: i32) -> Vec<PersonId> {
    let mut out: Vec<PersonId> = Vec::new();
    if !w.present(of) {
        return out;
    }
    let p = w.p(of);
    let hs = &w.s(p.home).households;
    let Ok(pos) = hs.binary_search(&p.household) else { return out };
    let day = w.day;
    for _ in 0..n * 3 {
        if out.len() >= n || hs.len() < 2 {
            break;
        }
        let off = rng.range(1, 3) * if rng.permille(500) { 1 } else { -1 };
        let j = (pos as i32 + off).rem_euclid(hs.len() as i32) as usize;
        if hs[j] == p.household {
            continue;
        }
        let ms = &w.h(hs[j]).members;
        if ms.is_empty() {
            continue;
        }
        let m = ms[rng.below(ms.len() as u32) as usize];
        if w.p(m).age_on(day) >= min_age && w.p(m).health.is_up() && !out.contains(&m) {
            out.push(m);
        }
    }
    out
}

/// Who happened to see an event that took place in the open. `index` is the
/// event's position in the log (its id-to-be).
pub fn witnesses_for(w: &World, ev: &Event, index: usize) -> Vec<PersonId> {
    use EventKind::*;
    let mut rng = Rng::keyed(w.seed, index as u64, ev.day as i64, P::WITNESS);
    let n = match ev.kind {
        Quarrel if ev.a <= 5 => 1 + rng.below(3) as usize,
        Fire => 2 + rng.below(3) as usize,
        Helped | Reconciled => 1 + rng.below(2) as usize,
        Died if DeathCause::from_code(ev.a).is_accident() => rng.below(3) as usize,
        Funeral => {
            // friends of the dead, nearest first
            let dead = w.p(ev.actor);
            let mut friends: Vec<(i32, PersonId)> = dead.ties.iter().filter(|t| w.present(t.who) && w.p(t.who).home == ev.place && t.who != ev.patient).map(|t| (opinion(w, t.who, ev.actor), t.who)).filter(|x| x.0 >= 15).collect();
            friends.sort_by_key(|&(o, p)| (std::cmp::Reverse(o), p));
            return friends.into_iter().take(4).map(|x| x.1).collect();
        }
        _ => return Vec::new(),
    };
    let anchor = if ev.kind == Helped { ev.patient } else { ev.actor };
    let mut out = neighbours(w, anchor, &mut rng, n.min(MAX_WITNESSES), 10);
    out.retain(|&x| x != ev.actor && x != ev.patient && x != ev.third);
    out
}

// ----- help in hardship ----------------------------------------------------------------------------

/// Who comes to the aid of `victim`'s house: among the heads of other
/// households, by how they already regard the victim and by their kindness.
pub fn pick_helper(w: &mut World, victim: PersonId) -> Option<PersonId> {
    let v = w.p(victim);
    let st = w.s(v.home);
    let day = w.day;
    let mut rng = Rng::keyed(w.seed, victim.0 as u64, day as i64, P::HELPER);
    let n = st.households.len();
    let take = n.min(40);
    let start = rng.below(n.max(1) as u32) as usize;
    let mut best: Option<(i32, PersonId, i32)> = None;
    let (mut cands, mut warm) = (0u32, 0u32);
    for k in 0..take {
        let h = w.h(st.households[(start + k) % n]);
        let c = h.head;
        if h.id == v.household || !w.present(c) || !w.p(c).health.is_up() || w.p(c).age_on(day) < 18 {
            continue;
        }
        let op = opinion(w, c, victim);
        cands += 1;
        if op > 0 {
            warm += 1;
        }
        let poor = if economy::wealth_class(w, h.id) == 0 { 40 } else { 0 };
        let score = op * 2 + w.p(c).traits.kind as i32 + rng.range(0, 70) - poor;
        if best.map_or(true, |(s, _, _)| score > s) {
            best = Some((score, c, op));
        }
    }
    let (score, helper, op) = best?;
    if score < 35 {
        return None;
    }
    w.tally.help_picks += 1;
    w.tally.help_cands += cands;
    w.tally.help_cands_warm += warm;
    if op > 0 {
        w.tally.help_warm += 1;
    }
    Some(helper)
}

/// `helper` stands by `victim` in a misfortune (`what`: 0 fire, 1 illness, 2
/// shortage, 3 the fever), which is itself an event; coin changes hands for
/// fire and shortage.
pub fn help(w: &mut World, helper: PersonId, victim: PersonId, what: i32, cause: EventId) -> EventId {
    let (hh, vh) = (w.p(helper).household, w.p(victim).household);
    let coin = if what == 0 || what == 2 { (w.h(hh).wealth / 8).min(60) } else { 0 };
    w.hm(hh).wealth -= coin;
    w.hm(vh).wealth += coin;
    let reason = if opinion(w, helper, victim) >= FRIEND { Reason::Friendship } else { Reason::Custom };
    let sig = if what == 1 { 1 } else { 2 };
    let ev = w.ev(EventKind::Helped, w.p(victim).home).actor(helper).patient(victim).a(what).b(coin).sig(sig).reason(reason).cause(cause);
    w.commit(ev)
}

// ----- small acts between people -------------------------------------------------------------------

/// Acts per year in a settlement of `pop` people: a hamlet is not ten times
/// quieter than a town.
fn acts_per_year(pop: u64) -> u64 {
    90 + pop / 5
}

fn is_inlaw(w: &World, a: PersonId, b: PersonId) -> bool {
    let (pa, pb) = (w.p(a), w.p(b));
    let via = |x: &Person, y: PersonId| x.spouse.is_some() && (w.p(x.spouse).mother == y || w.p(x.spouse).father == y);
    via(pa, b) || via(pb, a)
}

/// One week of one person's dealings with others: usually nothing; sometimes
/// a visit, a gift, a hand lent, a lesson, a quarrel, a making-up.
pub fn social_tick(w: &mut World, pid: PersonId) {
    let day = w.day;
    let p = w.p(pid);
    if !p.health.is_up() {
        return;
    }
    let age = p.age_on(day);
    if age < 5 {
        return;
    }
    let home = p.home;
    let pop = w.s(home).residents.len().max(1) as u64;
    let mut rng = Rng::keyed(w.seed, pid.0 as u64, day as i64, P::SOCIAL);
    if rng.below(1_000_000) as u64 >= acts_per_year(pop) * 1_000_000 / (pop * 60) {
        return;
    }
    if age < 13 {
        child_play(w, pid, age, &mut rng);
        return;
    }
    // whom: those already tied, those under the same roof, those next door
    let mut cands: Vec<(PersonId, u32)> = Vec::new();
    for t in &p.ties {
        let o = w.p(t.who);
        if o.present() && o.home == home && o.age_on(day) >= 8 {
            let sum: i32 = t.mods.iter().map(|m| m.v as i32).sum();
            cands.push((t.who, 24 + sum.unsigned_abs()));
        }
    }
    for &m in &w.h(p.household).members {
        if m != pid && w.p(m).age_on(day) >= 13 && !cands.iter().any(|c| c.0 == m) {
            cands.push((m, if is_inlaw(w, pid, m) { 30 } else { 6 }));
        }
    }
    for nb in neighbours(w, pid, &mut rng, 3, 8) {
        if !cands.iter().any(|c| c.0 == nb) {
            cands.push((nb, 22));
        }
    }
    let weights: Vec<u32> = cands.iter().map(|c| c.1).collect();
    let Some(i) = rng.weighted(&weights) else { return };
    let other = cands[i].0;
    let o = w.p(other);
    let oage = o.age_on(day);
    let same_roof = o.household == p.household;
    let sum = mods_sum(w, pid, other);
    let (kind, okind) = (p.traits.kind as i32, o.traits.kind as i32);
    let month = Date::from_day(day).month;

    if sum <= -20 {
        // estranged: make it up, or have it out again, or pass by in silence
        let sore = tie(w, pid, other).and_then(|t| t.mods.iter().copied().filter(|m| m.v < 0).min_by_key(|m| m.day));
        let since = sore.map_or(day, |m| m.day);
        if oage >= 13 && day - since >= DAYS_PER_YEAR / 2 && rng.permille((150 + kind + okind).clamp(40, 500) as u32) {
            let mediator = w.s(home).residents.iter().copied().find(|&r| w.p(r).occupation == Occupation::ShrineKeeper && r != pid && r != other && rng.permille(600)).unwrap_or(PersonId::NONE);
            let first = tie(w, pid, other).and_then(|t| t.mods.iter().copied().filter(|m| m.v < 0).min_by_key(|m| m.v)).map_or(EventId::NONE, |m| m.ev);
            let long = day - since >= 2 * DAYS_PER_YEAR || sum <= FEUD;
            let ev = w.ev(EventKind::Reconciled, home).actor(pid).patient(other).third(mediator).a(day - since).sig(if long { 2 } else { 1 }).cause(first).reason(Reason::Custom);
            w.commit(ev);
        } else if oage >= 13 && rng.permille((260 - kind * 2).clamp(60, 500) as u32) {
            quarrel(w, pid, other, &mut rng);
        }
        return;
    }
    if oage < 13 {
        // an old hand and a neighbour's child
        if age >= 55 && (8..=15).contains(&oage) && !same_roof && p.trade != Occupation::Child && find_mod(w, other, pid, Why::Mentor).is_none() {
            let ev = w.ev(EventKind::Taught, home).actor(pid).patient(other).a(p.trade.code()).sig(1).reason(Reason::Custom);
            w.commit(ev);
        }
        return;
    }
    let inlaw = same_roof && is_inlaw(w, pid, other);
    let same_trade = p.occupation.is_craft() && p.occupation == o.occupation && !same_roof;
    let crowded = same_roof && w.h(p.household).members.len() >= 7;
    let friction = 80 - kind - okind / 2 + if inlaw { 90 } else { 0 } + if same_trade { 120 } else { 0 } + if crowded { 40 } else { 0 } - sum.min(60);
    if rng.permille(friction.clamp(15, 450) as u32) {
        quarrel(w, pid, other, &mut rng);
        return;
    }
    if rng.permille((300 - kind * 3 - p.traits.sociable as i32 * 2).clamp(0, 700) as u32) {
        return; // kept to themselves
    }
    // a kindness, as the moment calls for
    let st = w.s(home);
    let doy = day_of_year(day);
    let harvest = economy::harvest_doy(home);
    let bereaved = !same_roof
        && w.log.at(home).iter().rev().map(|&e| &w.log.events[e.ix()]).take_while(|e| day - e.day <= 30).any(|e| e.kind == EventKind::Died && w.p(e.actor).household == o.household);
    let newborn = !same_roof && o.children.iter().any(|&c| w.present(c) && day - w.p(c).born <= 30);
    let ev = if !same_roof && matches!(o.health, Health::Ill { severity: 2..=9, .. } | Health::Bedridden { .. }) {
        w.ev(EventKind::Visited, home).actor(pid).patient(other).a(0).sig(1)
    } else if bereaved {
        w.ev(EventKind::Visited, home).actor(pid).patient(other).a(2).sig(1)
    } else if newborn {
        w.ev(EventKind::Visited, home).actor(pid).patient(other).a(3).sig(1)
    } else if !same_roof && oage >= 68 && age < 60 {
        w.ev(EventKind::Visited, home).actor(pid).patient(other).a(1).sig(1)
    } else if !same_roof && (harvest..harvest + 12).contains(&doy) && st.plots_total > 0 && w.h(o.household).plots > 0 {
        w.ev(EventKind::LentHand, home).actor(pid).patient(other).a(0).sig(1)
    } else if inlaw {
        w.ev(EventKind::LentHand, home).actor(pid).patient(other).a(3).sig(1)
    } else if same_roof {
        return;
    } else if (9..=10).contains(&month) && rng.permille(500) {
        w.ev(EventKind::LentHand, home).actor(pid).patient(other).a(2).sig(1)
    } else if (2..=8).contains(&month) && rng.permille(250) {
        w.ev(EventKind::LentHand, home).actor(pid).patient(other).a(1).sig(1)
    } else if rng.permille(650) {
        w.ev(EventKind::Gift, home).actor(pid).patient(other).a(p.trade.code()).sig(1)
    } else {
        w.ev(EventKind::Visited, home).actor(pid).patient(other).a(4).sig(0)
    };
    let reason = if sum >= FRIEND { Reason::Friendship } else { Reason::Custom };
    w.commit(ev.reason(reason));
}

/// Two children find each other.
fn child_play(w: &mut World, pid: PersonId, age: i32, rng: &mut Rng) {
    let p = w.p(pid);
    if p.ties.iter().filter(|t| t.mods.iter().any(|m| m.why == Why::Playmate)).count() >= 2 {
        return;
    }
    let day = w.day;
    let rs = &w.s(p.home).residents;
    for _ in 0..10 {
        let c = rs[rs.len() - 1 - rng.below((rs.len() as u32).min(rs.len() as u32 / 3 + 40)) as usize];
        let x = w.p(c);
        let cage = x.age_on(day);
        if c == pid || x.household == p.household || !(5..=12).contains(&cage) || (cage - age).abs() > 2 || !x.health.is_up() {
            continue;
        }
        if find_mod(w, pid, c, Why::Playmate).is_some() || x.ties.iter().filter(|t| t.mods.iter().any(|m| m.why == Why::Playmate)).count() >= 2 {
            continue;
        }
        let ev = w.ev(EventKind::Inseparable, p.home).actor(pid).patient(c).sig(1).reason(Reason::Friendship);
        w.commit(ev);
        return;
    }
}

/// Two people have words. The topic follows from what stands between them.
fn quarrel(w: &mut World, a: PersonId, b: PersonId, rng: &mut Rng) {
    let (pa, pb) = (w.p(a), w.p(b));
    let home = pa.home;
    let same_roof = pa.household == pb.household;
    let topic = if same_roof {
        // brothers and sisters after a parent's death fall out over what was left
        let sibs = (pa.mother.is_some() && pa.mother == pb.mother) || (pa.father.is_some() && pa.father == pb.father);
        if sibs && w.h(pa.household).head == a || sibs && w.h(pa.household).head == b {
            7
        } else {
            6
        }
    } else if pa.occupation.is_craft() && pa.occupation == pb.occupation {
        5
    } else {
        let farmers = pa.occupation == Occupation::Farmer && pb.occupation == Occupation::Farmer;
        let herd = pa.occupation == Occupation::Herder || pb.occupation == Occupation::Herder;
        let poor = economy::wealth_class(w, pa.household) == 0 || economy::wealth_class(w, pb.household) == 0;
        let ws = [30, if farmers { 40 } else { 0 }, if poor { 30 } else { 10 }, if herd { 45 } else { 5 }, 30];
        rng.weighted(&ws).unwrap_or(4) as i32
    };
    let before = mods_sum(w, a, b);
    let hit = match topic {
        5 => -20,
        6 => -18,
        _ => -25,
    };
    let heads = w.h(pa.household).head == a && w.h(pb.household).head == b && !same_roof;
    let breaks = before > FEUD && before + hit <= FEUD;
    let first = tie(w, a, b).and_then(|t| t.mods.iter().copied().filter(|m| m.v < 0).min_by_key(|m| m.day)).map_or(EventId::NONE, |m| m.ev);
    let _ = heads;
    // a quarrel is the place's business once it has made two people enemies
    let sig = if breaks { 2 } else { 1 };
    let ev = w.ev(EventKind::Quarrel, home).actor(a).patient(b).a(topic).b(breaks as i32).sig(sig).reason(if before < 0 { Reason::Feud } else { Reason::Chance }).cause(first);
    let q = w.commit(ev);
    crate::gift::on_quarrel(w, q);
}

/// The regard between two houses, as their heads hold it: how each head
/// looks on the other house's grown people (the suitor among them). A head
/// who has fallen out with anyone under the other roof will not bless the
/// match; warmth between the heads, or toward the suitor, speeds it.
/// Returns (regard, the sourest head, the event behind the sourness).
pub fn house_regard(w: &World, m: PersonId, f: PersonId) -> (i32, PersonId, EventId) {
    let day = w.day;
    let (hm, hf) = (w.h(w.p(m).household).head, w.h(w.p(f).household).head);
    let mut worst = (i32::MAX, PersonId::NONE, EventId::NONE);
    let mut warm = 0;
    // (who judges, whose house they look at, the one who comes courting from it)
    for (judge, other_head, suitor) in [(hf, hm, m), (hm, hf, f)] {
        if judge == m || judge == f || !w.present(judge) {
            continue; // one who is their own master asks nobody
        }
        let house = w.p(suitor).household;
        if w.p(judge).household == house {
            continue;
        }
        for &whom in &w.h(house).members {
            if whom == judge || (whom != suitor && w.p(whom).age_on(day) < 16) {
                continue;
            }
            let s = mods_sum(w, judge, whom);
            if whom == other_head || whom == suitor {
                warm += s.max(0);
            }
            if s < worst.0 {
                let ev = tie(w, judge, whom).and_then(chief_mod).map_or(EventId::NONE, |x| x.ev);
                worst = (s, judge, ev);
            }
        }
    }
    if worst.0 == i32::MAX {
        return (0, PersonId::NONE, EventId::NONE);
    }
    if worst.0 < 0 {
        worst
    } else {
        (warm.min(100), worst.1, EventId::NONE)
    }
}
