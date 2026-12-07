//! Lore and rumour: who knows what, and how it got there.
//!
//! * Every settlement keeps the stories it tells (`Settlement::lore`): its
//!   own notable past, and what named carriers brought from elsewhere.
//! * News travels only inside people: merchants on their rounds, villagers on
//!   errands to market, people visiting kin, brides and migrants. Each trip is
//!   a dated item of `World::queue`. A place no carrier reaches does not hear.
//! * A story may change in the retelling — across a road or a generation — by
//!   one of a few motivated operators. The variant is data (`Variant`); the
//!   same templates render the truth and the variant.
//! * Stories age: Living -> Hearsay -> Legend. Most are forgotten; what is
//!   rare for the place lasts.
//! * The fever travels with the same carriers as the news.

use crate::events::*;
use crate::ids::*;
use crate::mind;
use crate::model::*;
use crate::purposes as P;
use crate::rng::Rng;
use crate::time::*;
use crate::world::World;

pub const LORE_CAP: usize = 160;
pub const HEARSAY_CAP: usize = 16;
pub const LEGEND_CAP: usize = 10;
/// Of those, how many may be other places' stories.
pub const HEARSAY_FAR_CAP: usize = 6;
pub const LEGEND_FAR_CAP: usize = 3;
/// News older than this is no longer worth carrying.
pub const FRESH_DAYS: i32 = 150;
/// How long a place's small talk is worth carrying down the road.
pub const GOSSIP_DAYS: i32 = 60;
pub const HEARSAY_YEARS: i32 = 20;
pub const LEGEND_YEARS: i32 = 60;
/// `Settlement::last_kind` has one slot per event kind and one per cause of death.
pub const KIND_SLOTS: usize = EventKind::ALL.len() + DeathCause::ALL.len() + 2 * Occupation::COUNT;
const NEVER: Day = i32::MIN / 2;

/// Stands in for an actor whom nobody in the place could name. No person
/// record lies behind it: `commit` leaves no life trace for it, and text
/// says 旅の者. (Hook for M2, where the player's deeds enter lore.)
pub const UNKNOWN_TRAVELLER: PersonId = PersonId(u32::MAX - 1);

// ----- salience -------------------------------------------------------------------------------

/// What counts as "the same kind of thing": deaths by their cause; a
/// finished apprenticeship or a master laying down the tools, by the trade.
pub fn kind_slot(ev: &Event) -> usize {
    let n = EventKind::ALL.len();
    let d = DeathCause::ALL.len();
    let trade = (ev.a.max(0) as usize).min(Occupation::COUNT - 1);
    match ev.kind {
        EventKind::Died => n + (ev.a.max(0) as usize).min(d - 1),
        EventKind::FinishedApprenticeship => n + d + trade,
        EventKind::Retired => n + d + Occupation::COUNT + trade,
        _ => ev.kind as usize,
    }
}

/// Days since the same kind of thing last happened where `ev` happens
/// (`None`: never before).
pub fn days_since(w: &World, ev: &Event) -> Option<i32> {
    if ev.place.is_none() {
        return Some(0);
    }
    let last = w.s(ev.place).last_kind.get(kind_slot(ev)).copied().unwrap_or(NEVER);
    if last == NEVER {
        None
    } else {
        Some(ev.day - last)
    }
}

/// Years since the same kind of thing last happened where `ev` happens
/// (255: never before; 0 while the place is too young for that to mean much).
pub fn rarity(w: &World, ev: &Event) -> u8 {
    if ev.place.is_none() {
        return 0;
    }
    match days_since(w, ev) {
        None => {
            if ev.day - w.s(ev.place).founded >= 12 * DAYS_PER_YEAR {
                255
            } else {
                0
            }
        }
        Some(d) => (d / DAYS_PER_YEAR).clamp(0, 250) as u8,
    }
}

/// Significance follows salience, not only the kind: what a place has not
/// seen for years earns a line in its chronicle, and what it sees every
/// season does not. (A hamlet buries one of its old perhaps once a year and
/// remembers each; a town buries one every few weeks.)
pub fn promote(w: &World, ev: &mut Event, rarity: u8) {
    use EventKind::*;
    let since = days_since(w, ev);
    match ev.kind {
        // the expected death of one of the old, soon after another like it
        Died if ev.sig == 2 && ev.b >= 60 && matches!(DeathCause::from_code(ev.a), DeathCause::OldAge | DeathCause::Illness) && since.map_or(false, |d| d <= 120) => ev.sig = 1,
        // a wedding in a place that held another within the season (towns, mostly)
        Married if ev.sig == 2 && since.map_or(false, |d| d <= 90) => ev.sig = 1,
        // the place's first new smith (weaver, healer…) in ten years, or the last one laying down the tools
        FinishedApprenticeship | Retired if ev.sig == 1 && rarity >= 10 && Occupation::from_code(ev.a).is_craft() => ev.sig = 2,
        Arrived if ev.sig == 1 && rarity >= 5 => ev.sig = 2,
        // a cradle after years without one
        Born if ev.sig == 1 && rarity >= 2 && rarity != 255 => ev.sig = 2,
        Reconciled if ev.sig == 1 && rarity >= 3 => ev.sig = 2,
        Taught | KinVisit if ev.sig == 1 && rarity >= 6 => ev.sig = 2,
        MerchantCame if ev.sig == 1 && rarity >= 2 && rarity != 255 => ev.sig = 2,
        _ => {}
    }
}

/// Whether a local event becomes one of the stories the place tells.
pub fn eligible(ev: &Event) -> bool {
    use EventKind::*;
    ev.sig >= 3 || (ev.sig == 2 && !matches!(ev.kind, Died | Married | Funeral | Betrothed | HouseholdFounded | HouseholdDissolved))
}

/// Kinds with a lore template of their own: only these outlive living memory.
pub fn has_body(kind: EventKind) -> bool {
    use EventKind::*;
    matches!(
        kind,
        Deed | Recognized | Remembrance | Suspected | SettlementFounded | Died | Fire | Flood | Drought | LongRain | Blight | Frost | Hail | HardWinter | Harvest | ShortageBegan | ShortageEnded | Famine | Relief | EpidemicBegan | EpidemicEnded | RoadClosed | RoadReopened | Cleared | Quarrel | Reconciled | Helped | SuitRefused | WeddingCalledOff | Inherited | TakenIn | Arrived | Born
    )
}

fn salience(ev: &Event, rarity: u8, hops: u8) -> u8 {
    let mut s = ev.sig as i32 * 30;
    s += if rarity == 255 { 60 } else { rarity.min(40) as i32 * 2 };
    s += match ev.kind {
        EventKind::SettlementFounded => 200,
        EventKind::EpidemicEnded => (ev.a * 3).min(60),
        EventKind::Famine => 30,
        EventKind::Died if ev.b >= 90 => 20,
        _ => 0,
    };
    (s - hops as i32 * 12).clamp(10, 250) as u8
}

/// Called by `World::commit` once an event is in the log: remember when this
/// kind last happened here, and take it into the place's lore if it is one
/// of the things people will tell.
pub fn note(w: &mut World, id: EventId, rarity: u8) {
    let ev = &w.log.events[id.ix()];
    if ev.place.is_none() {
        return;
    }
    let (place, slot, day) = (ev.place, kind_slot(ev), ev.day);
    let entry = if ev.kind == EventKind::Deed { crate::mage::deed_lore(w, ev, rarity) } else if eligible(ev) { Some(Lore { event: id, var: Variant::TRUE, strength: salience(ev, rarity, 0), stage: Stage::Living, learned: day, via: PersonId::NONE, from: SettleId::NONE, hops: 0, rarity }) } else { None };
    let st = w.sm(place);
    if st.last_kind.len() < KIND_SLOTS {
        st.last_kind.resize(KIND_SLOTS, NEVER);
    }
    st.last_kind[slot] = day;
    if let Some(l) = entry {
        st.lore.push(l);
        if st.lore.len() > LORE_CAP + 24 {
            trim(st, day);
        }
    }
}

/// Keep the lore within its cap: the faintest living-memory entries go first
/// (never this year's news, which people are still passing on).
fn trim(st: &mut Settlement, day: Day) {
    while st.lore.len() > LORE_CAP {
        let pick = |fresh_too: bool| st.lore.iter().enumerate().filter(|(_, l)| l.stage == Stage::Living && (fresh_too || day - l.learned > DAYS_PER_YEAR)).min_by_key(|&(i, l)| (l.strength, l.learned, i)).map(|(i, _)| i);
        match pick(false).or_else(|| pick(true)) {
            Some(i) => {
                st.lore.remove(i);
            }
            None => break,
        }
    }
}

// ----- variants ---------------------------------------------------------------------------------

/// The event as a variant tells it: a copy with exactly the operator's field changed.
pub fn apply(var: Variant, ev: &Event) -> Event {
    let mut e = ev.clone();
    match var.op {
        VarOp::None | VarOp::Moralized => {}
        VarOp::NumberDrift => {
            if ev.kind == EventKind::Died {
                e.b = var.n;
            } else {
                e.a = var.n;
            }
        }
        VarOp::CauseSwap => e.a = var.n,
        VarOp::WhoSwap => e.actor = var.who,
        VarOp::PlaceLocal => e.place = SettleId(var.n.max(0) as u16),
    }
    e
}

/// The event fields an operator touches for a kind of event (`[]` for the
/// truth and for a moral, which adds a clause and changes no field).
pub fn changed_fields(op: VarOp, kind: EventKind) -> &'static [&'static str] {
    match op {
        VarOp::None | VarOp::Moralized => &[],
        VarOp::NumberDrift => {
            if kind == EventKind::Died {
                &["b"]
            } else {
                &["a"]
            }
        }
        VarOp::CauseSwap => &["a"],
        VarOp::WhoSwap => &["actor"],
        VarOp::PlaceLocal => &["place"],
    }
}

/// Whether the telling of `ev` carries a number that can drift (only what
/// is said aloud can change in the retelling).
fn has_number(ev: &Event) -> bool {
    use EventKind::*;
    match ev.kind {
        Died => ev.b >= 13 && matches!(DeathCause::from_code(ev.a), DeathCause::OldAge | DeathCause::Illness),
        EpidemicEnded => ev.a > 0,
        Harvest => ev.a < 580,
        Cleared | Reconciled => true,
        ShortageEnded => ev.a >= 14,
        _ => false,
    }
}

fn moralizable(ev: &Event) -> bool {
    use EventKind::*;
    matches!(ev.kind, Fire | Flood | Drought | LongRain | Blight | Frost | Hail | HardWinter | Famine | ShortageBegan | EpidemicBegan | EpidemicEnded) || (ev.kind == Died && DeathCause::from_code(ev.a).is_accident())
}

/// Someone the deed might be told of instead: a better-known name of the
/// telling place for a good deed, otherwise the actor's father, mother or
/// child of the same sex (the generations blur).
fn who_instead(w: &World, here: SettleId, ev: &Event, rng: &mut Rng) -> Option<PersonId> {
    use EventKind::*;
    if ev.actor.is_none() || ev.actor.ix() >= w.persons.len() || !matches!(ev.kind, Helped | Reconciled | Fire | Quarrel | SuitRefused | Died) {
        return None;
    }
    let a = w.p(ev.actor);
    let famous = || {
        w.s(here).lore.iter().filter(|l| l.strength >= 70).map(|l| w.log.events[l.event.ix()].actor).find(|&x| x.is_some() && x.ix() < w.persons.len() && x != ev.actor && x != ev.patient && x != ev.third && w.p(x).sex == a.sex && w.p(x).born + 16 * DAYS_PER_YEAR <= ev.day && w.p(x).died.map_or(true, |d| d > ev.day))
    };
    let kin = || {
        let mut ks: Vec<PersonId> = [a.father, a.mother].into_iter().chain(a.children.iter().copied()).filter(|&k| k.is_some() && w.p(k).sex == a.sex && k != ev.patient && k != ev.third && w.p(k).born + 14 * DAYS_PER_YEAR <= ev.day && w.p(k).died.map_or(true, |d| d > ev.day)).collect();
        ks.sort_unstable();
        ks.first().copied()
    };
    if matches!(ev.kind, Helped | Reconciled) && rng.permille(600) {
        famous().or_else(kin)
    } else {
        kin().or_else(famous)
    }
}

/// A story changes in the retelling: choose an operator that fits the kind
/// of event and compute what it puts in place of the truth.
///
/// `generation`: the story passes to people who were not there (as opposed
/// to fresh news crossing one road). Only then can it be told as having
/// happened here: those who lived through the year would know better.
pub fn mutate(w: &World, here: SettleId, l: &Lore, generation: bool, rng: &mut Rng) -> Variant {
    let ev = &w.log.events[l.event.ix()];
    if ev.kind == EventKind::Deed {
        return crate::mage::mutate_deed(w, here, l, generation, rng);
    }
    let who = who_instead(w, here, ev, rng);
    let foreign = l.from.is_some() && ev.place != here;
    let origin_swap = ev.kind == EventKind::EpidemicBegan && w.settlements.len() > 2;
    let ws = [
        if has_number(ev) { 30 } else { 0 },
        if ev.kind == EventKind::Died || origin_swap { 24 } else { 0 },
        if who.is_some() { 26 } else { 0 },
        if foreign && generation && matches!(ev.kind, EventKind::Fire | EventKind::Flood | EventKind::Died | EventKind::Helped | EventKind::HardWinter | EventKind::Hail | EventKind::Frost | EventKind::Famine) { 22 } else { 0 },
        if moralizable(ev) { 26 } else { 0 },
    ];
    let var = |op, n, who| Variant { op, n, who };
    match rng.weighted(&ws) {
        Some(0) => {
            let r = rng.below(100) as i32;
            let n = match ev.kind {
                EventKind::Died => {
                    if ev.b >= 60 {
                        (ev.b + 4 + r % 12).min(118)
                    } else if ev.b <= 15 {
                        (ev.b - 1 - r % 3).max(1).min(ev.b.max(2) - 1).max(1)
                    } else {
                        ev.b - 3 - r % 6
                    }
                }
                EventKind::EpidemicEnded => ev.a * (16 + r % 15) / 10 + 2,
                EventKind::Cleared => ev.a * 2 + 1,
                EventKind::Harvest => {
                    if ev.a >= 1000 {
                        ev.a + 120
                    } else {
                        (ev.a - 160).max(120)
                    }
                }
                _ => ev.a * 2 + 30,
            };
            let truth = if ev.kind == EventKind::Died { ev.b } else { ev.a };
            if n == truth {
                Variant::TRUE
            } else {
                var(VarOp::NumberDrift, n, PersonId::NONE)
            }
        }
        Some(1) => {
            if ev.kind == EventKind::Died {
                use DeathCause::*;
                let to = match DeathCause::from_code(ev.a) {
                    Illness => [Cold, Hunger][rng.below(2) as usize],
                    Cold | Hunger | Childbirth | OldAge | Plague | Withered => Illness,
                    Calamity => Mishap,
                    Drowning => Fall,
                    Fall => Mishap,
                    Mishap => Drowning,
                };
                var(VarOp::CauseSwap, to.code(), PersonId::NONE)
            } else {
                // the fever is said to have come from somewhere the tellers like less
                let own = w.s(here).realm;
                let mut cs: Vec<SettleId> = w.settlements.iter().filter(|s| s.id.0 as i32 != ev.a && s.id != ev.place && s.id != here).map(|s| s.id).collect();
                cs.sort_by_key(|&s| (w.s(s).realm == own, s));
                match cs.first() {
                    Some(&s) => var(VarOp::CauseSwap, s.0 as i32, PersonId::NONE),
                    None => Variant::TRUE,
                }
            }
        }
        Some(2) => var(VarOp::WhoSwap, 0, who.unwrap_or(PersonId::NONE)),
        Some(3) => var(VarOp::PlaceLocal, here.0 as i32, PersonId::NONE),
        Some(4) => var(VarOp::Moralized, 1 + rng.below(4) as i32, PersonId::NONE),
        _ => Variant::TRUE,
    }
}

// ----- the yearly pass: ageing, drifting, forgetting ---------------------------------------------------

pub fn yearly(w: &mut World, s: SettleId) {
    let day = w.day;
    let year = year_of(day);
    let mut lore = std::mem::take(&mut w.sm(s).lore);
    let mut kept: Vec<Lore> = Vec::with_capacity(lore.len());
    for mut l in lore.drain(..) {
        let ev = &w.log.events[l.event.ix()];
        let age = (day - ev.day) / DAYS_PER_YEAR;
        let mut roll = 0;
        match l.stage {
            Stage::Living => {
                l.strength = l.strength.saturating_sub(2);
                if age >= HEARSAY_YEARS {
                    if !has_body(ev.kind) || l.strength < 45 {
                        continue; // forgotten with those who saw it
                    }
                    l.stage = Stage::Hearsay;
                    roll = 350;
                }
            }
            Stage::Hearsay => {
                if l.strength > 30 {
                    l.strength -= 1;
                }
                if age >= LEGEND_YEARS {
                    l.stage = Stage::Legend;
                    roll = 600;
                }
            }
            Stage::Legend => {
                if age % 20 == 0 {
                    roll = 250;
                }
            }
        }
        if l.stage == Stage::Living && l.strength < 12 {
            continue;
        }
        if roll > 0 && l.var.op == VarOp::None {
            let mut rng = Rng::keyed(w.seed, (s.0 as u64) << 32 | l.event.0 as u64, year as i64, P::LORE_MUTATE);
            if rng.permille(roll) {
                l.var = mutate(w, s, &l, true, &mut rng);
                w.tally.ops[l.var.op as usize] += 1;
            }
        }
        kept.push(l);
    }
    cap_stages(&mut kept);
    let st = w.sm(s);
    st.lore = kept;
    trim(st, day);
}

/// Only so many old stories are kept alive: the strongest — and a place
/// keeps its own before other people's (a few of those at most).
fn cap_stages(kept: &mut Vec<Lore>) {
    for (stage, cap, far_cap) in [(Stage::Hearsay, HEARSAY_CAP, HEARSAY_FAR_CAP), (Stage::Legend, LEGEND_CAP, LEGEND_FAR_CAP)] {
        for far_only in [true, false] {
            loop {
                let of = |l: &Lore| l.stage == stage && (!far_only || l.from.is_some());
                let n = kept.iter().filter(|l| of(l)).count();
                if n <= if far_only { far_cap } else { cap } {
                    break;
                }
                let i = kept.iter().enumerate().filter(|(_, l)| of(l)).min_by_key(|&(i, l)| (l.strength, i)).map(|(i, _)| i).unwrap();
                kept.remove(i);
            }
        }
    }
}

// ----- who knows ----------------------------------------------------------------------------------------

/// Day since which `p` has lived in their present settlement.
pub fn resident_since(w: &World, p: PersonId) -> Day {
    let x = w.p(p);
    for &e in x.life.iter().rev() {
        let ev = &w.log.events[e.ix()];
        if ev.actor == p && ev.place == x.home && matches!(ev.kind, EventKind::Moved | EventKind::Arrived | EventKind::Founder) {
            return ev.day;
        }
        if ev.actor == p && ev.kind == EventKind::TakenIn && ev.a != ev.b {
            return ev.day;
        }
    }
    x.born
}

/// Whether a person knows of an event. Pure: took part or saw it; lives
/// under one roof with someone who took part; was told by a carrier; was
/// living in the place when it happened (and was old enough to remember);
/// or it is among the stories their settlement tells — the old also recall
/// the faint ones.
pub fn knows(w: &World, p: PersonId, e: EventId) -> bool {
    let Some(ev) = w.log.get(e) else { return false };
    if p.is_none() || p.ix() >= w.persons.len() {
        return false;
    }
    let x = w.p(p);
    if x.forgot.contains(&e) {
        return false;
    }
    if ev.people().any(|q| q == p) || ev.witnesses.contains(&p) || x.beliefs.iter().any(|b| b.event == e) {
        return true;
    }
    if x.born > ev.day {
        // born later: only what is still told
        return w.s(x.home).lore.iter().any(|l| l.event == e && (l.strength >= 40 || x.age_on(w.day) >= 60));
    }
    if x.present() && ev.people().any(|q| w.present(q) && w.p(q).household == x.household) {
        return true;
    }
    // a death, a wedding or a birth is known to the whole place even when it is no chronicle line
    let public = ev.sig >= 2 || (ev.sig >= 1 && matches!(ev.kind, EventKind::Died | EventKind::Funeral | EventKind::Married | EventKind::Born));
    if ev.place == x.home && public && x.born + 8 * DAYS_PER_YEAR <= ev.day && resident_since(w, p) <= ev.day {
        return true;
    }
    w.s(x.home).lore.iter().any(|l| l.event == e && (l.strength >= 40 || w.day - l.learned <= DAYS_PER_YEAR || x.age_on(w.day) >= 60))
}

// ----- carriers -----------------------------------------------------------------------------------------

fn closed(w: &World, s: SettleId) -> bool {
    w.s(s).closed_until >= w.day
}

/// A carrier from `from` tells in `to` what was known in `from` as of the day
/// they left (`as_of`): the weightiest fresh news becomes lore of `to`, and
/// people of `to` hear of deaths, weddings and births among their kin.
pub fn deliver(w: &mut World, from: SettleId, to: SettleId, carrier: PersonId, as_of: Day) {
    if from == to {
        return;
    }
    let day = w.day;
    // 1. what the whole place will soon be talking about
    let mut picks: Vec<Lore> = w
        .s(from)
        .lore
        .iter()
        .filter(|l| l.learned <= as_of && as_of - l.learned <= FRESH_DAYS && l.hops < 3 && l.from != to)
        .filter(|l| {
            let ev = &w.log.events[l.event.ix()];
            // (a founding is a place's own story, not news for the road)
            ev.sig >= 3 && ev.kind != EventKind::SettlementFounded && ev.place != to && !w.s(to).lore.iter().any(|x| x.event == l.event)
        })
        .copied()
        .collect();
    picks.sort_by_key(|l| (std::cmp::Reverse(l.strength), l.event));
    picks.truncate(5);
    // ...and a little gossip: the freshest talk of the carrier's own place
    // (a feud begun, a suit refused, a new smith) goes one road and no further
    let mut gossip: Vec<Lore> = w
        .s(from)
        .lore
        .iter()
        .filter(|l| l.hops == 0 && l.learned <= as_of && as_of - l.learned <= GOSSIP_DAYS)
        .filter(|l| {
            let ev = &w.log.events[l.event.ix()];
            ev.sig == 2 && ev.place == from && !w.s(to).lore.iter().any(|x| x.event == l.event)
        })
        .copied()
        .collect();
    gossip.sort_by_key(|l| (std::cmp::Reverse(l.strength), l.event));
    gossip.truncate(2);
    picks.extend(gossip);
    for l in picks {
        let ev = &w.log.events[l.event.ix()];
        let hops = l.hops + 1;
        let mut n = Lore { event: l.event, var: l.var, strength: salience(ev, l.rarity, hops), stage: if hops >= 2 { Stage::Hearsay } else { l.stage }, learned: day, via: carrier, from, hops, rarity: l.rarity };
        if n.var.op == VarOp::None {
            let mut rng = Rng::keyed(w.seed, (to.0 as u64) << 32 | l.event.0 as u64, day as i64, P::LORE_MUTATE);
            if rng.permille(if hops >= 2 { 300 } else { 90 }) {
                n.var = mutate(w, to, &n, false, &mut rng);
                w.tally.ops[n.var.op as usize] += 1;
            }
        }
        let (kind, place, id) = (ev.kind, ev.place, ev.id);
        w.sm(to).lore.push(n);
        if kind == EventKind::EpidemicBegan {
            maybe_close(w, to, id, place);
        }
    }
    if w.s(to).lore.len() > LORE_CAP + 24 {
        trim(w.sm(to), day);
    }
    // 2. word of kin
    let mut told = 0;
    let recent: Vec<EventId> = w.log.at(from).iter().rev().copied().take_while(|&e| as_of - w.log.events[e.ix()].day <= 45).filter(|&e| w.log.events[e.ix()].day <= as_of).collect();
    for e in recent.into_iter().rev() {
        let ev = &w.log.events[e.ix()];
        let (about, kin): (PersonId, Vec<PersonId>) = match ev.kind {
            EventKind::Died if ev.b >= 2 => {
                let d = w.p(ev.actor);
                (ev.actor, [d.mother, d.father].into_iter().chain(d.children.iter().copied()).chain(w.siblings(ev.actor)).collect())
            }
            EventKind::Married => {
                let (m, f) = (w.p(ev.actor), w.p(ev.patient));
                (if m.born_in == to { ev.actor } else { ev.patient }, vec![m.mother, m.father, f.mother, f.father])
            }
            EventKind::Born if ev.a != 2 => {
                let mut gs = w.parents(ev.patient).to_vec();
                if ev.third.is_some() {
                    gs.extend(w.parents(ev.third));
                }
                (ev.actor, gs)
            }
            _ => continue,
        };
        let since = day - ev.day;
        let sig = if ev.kind == EventKind::Died { 1 } else { 0 };
        let part: Vec<PersonId> = ev.people().collect();
        for k in kin {
            if told >= 4 {
                break;
            }
            if !w.present(k) || w.p(k).home != to || k == carrier || w.p(k).age_on(day) < 10 || w.p(k).beliefs.iter().any(|b| b.event == e) || part.contains(&k) {
                continue;
            }
            told += 1;
            let beliefs = &mut w.pm(k).beliefs;
            if beliefs.len() >= 4 {
                beliefs.remove(0);
            }
            beliefs.push(Belief { event: e, learned: day, via: carrier });
            let word = w.ev(EventKind::WordCame, to).actor(k).patient(about).third(carrier).a(since).b(from.0 as i32).sig(sig).reason(Reason::Kin).cause(e);
            w.commit(word);
        }
    }
}

/// The merchant who makes the round from `home` to `dest`: the same one year
/// after year, for as long as they keep the trade.
fn regular_merchant(w: &World, home: SettleId, dest: SettleId) -> Option<PersonId> {
    let day = w.day;
    w.s(home)
        .residents
        .iter()
        .copied()
        .filter(|&r| {
            let p = w.p(r);
            p.occupation == Occupation::Merchant && p.health.is_up() && p.age_on(day) >= 18
        })
        .max_by_key(|&r| (crate::rng::hash4(w.seed, r.0 as u64, dest.0 as u64, P::CARRIER as u64), r))
}

/// Someone of `home` with an errand elsewhere: the head of a household, fit to walk.
fn errand_goer(w: &World, home: SettleId, rng: &mut Rng) -> Option<PersonId> {
    let hs = &w.s(home).households;
    let day = w.day;
    for _ in 0..12 {
        if hs.is_empty() {
            break;
        }
        let c = w.h(hs[rng.below(hs.len() as u32) as usize]).head;
        let p = w.p(c);
        if p.present() && p.health.is_up() && (18..=64).contains(&p.age_on(day)) && p.pregnancy.is_none() {
            return Some(c);
        }
    }
    None
}

fn road_open(w: &World, a: SettleId, b: SettleId) -> bool {
    if closed(w, a) || closed(w, b) {
        return false;
    }
    let day = w.day;
    let (sa, sb) = (w.s(a), w.s(b));
    let month = Date::from_day(day).month;
    let mountain = sa.terrain == Terrain::Mountain || sb.terrain == Terrain::Mountain;
    // snow shuts the passes; a hard winter shuts every road it lies on
    !(mountain && month >= 11) && sa.hard_winter_until < day && sb.hard_winter_until < day
}

/// The year's rounds, errands and visits are fixed at the new year (and the
/// rare year in which the fever comes from beyond the map).
pub fn plan_year(w: &mut World) {
    let year = year_of(w.day);
    let start = w.day;
    let routes = w.routes.clone();
    for r in &routes {
        for (home, dest) in [(r.a, r.b), (r.b, r.a)] {
            let (hk, dk) = (w.s(home).kind, w.s(dest).kind);
            let mut rng = Rng::keyed(w.seed, (home.0 as u64) << 16 | dest.0 as u64, year as i64, P::TRIPS);
            let (merchants, errands) = match (hk, dk) {
                (SettleKind::Town, SettleKind::Town) => (3, 0),
                (SettleKind::Town, _) => (6, 0),
                (SettleKind::Hamlet, SettleKind::Town) => (0, 2),
                (_, SettleKind::Town) => (0, 3),
                _ => (0, 1),
            };
            for (n, kind, lo, span) in [(merchants, 0u8, 12, 310), (errands, 1u8, 40, 285)] {
                for k in 0..n {
                    let slot = span / n;
                    let doy = lo + k * slot + rng.below(slot as u32) as i32;
                    w.schedule(start + doy.max(1), Scheduled::TripOut(home, dest, kind));
                }
            }
        }
    }
    for i in 0..w.settlements.len() {
        let s = SettleId::from_ix(i);
        let mut rng = Rng::keyed(w.seed, 0xF000 | i as u64, year as i64, P::TRIPS);
        let n = 2 + w.pop(s) / 250;
        for _ in 0..n {
            w.schedule(start + 15 + rng.below(320) as i32, Scheduled::KinVisit(s));
        }
    }
    let mut rng = Rng::keyed(w.seed, 0, year as i64, P::EPIDEMIC);
    if year >= 8 && rng.permille(26) {
        let towns: Vec<SettleId> = w.settlements.iter().filter(|s| s.kind == SettleKind::Town).map(|s| s.id).collect();
        if let Some(&t) = rng.pick(&towns) {
            w.schedule(start + 50 + rng.below(210) as i32, Scheduled::Outbreak(t));
        }
    }
}

/// A carrier of `home` reaches `dest` (queue).
pub fn trip_out(w: &mut World, home: SettleId, dest: SettleId, kind: u8) {
    if !road_open(w, home, dest) {
        return;
    }
    let day = w.day;
    let mut rng = Rng::keyed(w.seed, (home.0 as u64) << 16 | dest.0 as u64, day as i64, P::CARRIER);
    let carrier = if kind == 0 { regular_merchant(w, home, dest) } else { None }.or_else(|| errand_goer(w, home, &mut rng));
    let Some(c) = carrier else { return };
    let travel = w.travel_days[home.ix()][dest.ix()] as i32;
    carry_fever(w, home, dest, c);
    deliver(w, home, dest, c, day - travel);
    if w.p(c).occupation == Occupation::Merchant {
        let ev = w.ev(EventKind::MerchantCame, dest).actor(c).a(home.0 as i32).sig(1).reason(Reason::Work);
        w.commit(ev);
    }
    w.schedule(day + 1 + travel, Scheduled::TripBack(c, home, dest));
}

/// The carrier is home again, with what they heard (queue).
pub fn trip_back(w: &mut World, c: PersonId, home: SettleId, from: SettleId) {
    if !w.present(c) || w.p(c).home != home || closed(w, home) {
        return;
    }
    let travel = w.travel_days[home.ix()][from.ix()] as i32;
    carry_fever(w, from, home, c);
    deliver(w, from, home, c, w.day - travel);
}

/// Someone of `home` sets out to see kin elsewhere (queue).
pub fn kin_visit(w: &mut World, home: SettleId) {
    if closed(w, home) {
        return;
    }
    let day = w.day;
    let mut rng = Rng::keyed(w.seed, home.0 as u64, day as i64, P::KIN_VISIT);
    let rs = &w.s(home).residents;
    for _ in 0..16 {
        if rs.is_empty() {
            return;
        }
        let v = rs[rng.below(rs.len() as u32) as usize];
        let p = w.p(v);
        if !(18..=70).contains(&p.age_on(day)) || !p.health.is_up() || p.pregnancy.is_some() {
            continue;
        }
        let mut kin: Vec<PersonId> = [p.mother, p.father].into_iter().chain(p.children.iter().copied()).chain(w.siblings(v)).filter(|&k| w.present(k) && w.p(k).home != home && w.p(k).age_on(day) >= 16 && (w.travel_days[home.ix()][w.p(k).home.ix()] as i32) <= 4 && road_open(w, home, w.p(k).home)).collect();
        kin.sort_by_key(|&k| (std::cmp::Reverse(mind::opinion(w, v, k)), k));
        if let Some(&host) = kin.first() {
            let travel = w.travel_days[home.ix()][w.p(host).home.ix()] as i32;
            w.schedule(day + travel.max(1), Scheduled::VisitArrives(v, host));
            return;
        }
    }
}

/// The visitor reaches the host's door (queue).
pub fn visit_arrives(w: &mut World, v: PersonId, host: PersonId) {
    if !w.present(v) || !w.present(host) || !w.p(v).health.is_up() {
        return;
    }
    let (home, dest) = (w.p(v).home, w.p(host).home);
    if home == dest || !road_open(w, home, dest) {
        return;
    }
    let day = w.day;
    let travel = w.travel_days[home.ix()][dest.ix()] as i32;
    let stay = 2 + Rng::keyed(w.seed, v.0 as u64, day as i64, P::KIN_VISIT).below(5) as i32;
    carry_fever(w, home, dest, v);
    deliver(w, home, dest, v, day - travel);
    let ev = w.ev(EventKind::KinVisit, dest).actor(v).patient(host).a(home.0 as i32).b(stay).sig(1).reason(Reason::Kin);
    w.commit(ev);
    w.schedule(day + stay + travel, Scheduled::TripBack(v, home, dest));
}

/// Somebody who moves brings their old home's news (and whatever else they carry).
pub fn mover_brings(w: &mut World, who: PersonId, from: SettleId, to: SettleId) {
    if from.is_none() || to.is_none() || from == to || from.ix() >= w.settlements.len() {
        return;
    }
    let travel = w.travel_days[from.ix()][to.ix()] as i32;
    carry_fever(w, from, to, who);
    deliver(w, from, to, who, w.day - travel);
}

// ----- the fever ------------------------------------------------------------------------------------------

/// The fever arrives in a town with the caravans from beyond the map (queue).
pub fn outbreak(w: &mut World, s: SettleId) {
    if w.s(s).plague_until >= w.day || w.day <= w.s(s).plague_immune_until || w.s(s).residents.is_empty() {
        return;
    }
    begin_fever(w, s, PersonId::NONE, SettleId::NONE);
}

pub fn begin_fever(w: &mut World, s: SettleId, carrier: PersonId, from: SettleId) {
    let day = w.day;
    let cause = if from.is_some() { w.s(from).plague_event } else { EventId::NONE };
    let mut rng = Rng::keyed(w.seed, s.0 as u64, day as i64, P::EPIDEMIC);
    let until = day + 55 + rng.below(70) as i32;
    // how hard this fever is: drawn where it first breaks out, and the same wherever it is carried
    let virulence = match w.log.get(cause) {
        Some(e) => e.b.clamp(1, 3),
        None => match rng.below(100) {
            0..=49 => 1,
            50..=84 => 2,
            _ => 3,
        },
    };
    let ev = w.ev(EventKind::EpidemicBegan, s).actor(carrier).a(if from.is_some() { from.0 as i32 } else { -1 }).b(virulence).sig(4).reason(Reason::Plague).cause(cause);
    let id = w.commit(ev);
    let st = w.sm(s);
    st.plague_until = until;
    st.plague_event = id;
    w.schedule(until + 1, Scheduled::EpidemicEnds(s));
}

/// A carrier who left a place where the fever was may bring it along.
fn carry_fever(w: &mut World, from: SettleId, to: SettleId, carrier: PersonId) {
    let day = w.day;
    let travel = w.travel_days[from.ix()][to.ix()] as i32;
    let (sf, st) = (w.s(from), w.s(to));
    if sf.plague_until < day - travel || sf.plague_event.is_none() || st.plague_until >= day || day <= st.plague_immune_until {
        return;
    }
    // it had to be there already when the carrier left
    if w.log.get(sf.plague_event).map_or(true, |e| e.day > day - travel) {
        return;
    }
    if Rng::keyed(w.seed, (from.0 as u64) << 16 | to.0 as u64, day as i64, P::CONTAGION).permille(400) {
        begin_fever(w, to, carrier, from);
    }
}

/// The fever burns out (queue).
pub fn epidemic_ends(w: &mut World, s: SettleId) {
    let st = w.s(s);
    let day = w.day;
    if st.plague_until + 1 != day {
        return;
    }
    let began = st.plague_event;
    let since = w.log.get(began).map_or(day, |e| e.day);
    let plague = DeathCause::Plague.code();
    let deaths = w.log.at(s).iter().rev().map(|&e| &w.log.events[e.ix()]).take_while(|e| e.id > began).filter(|e| e.kind == EventKind::Died && e.a == plague).count() as i32;
    let ev = w.ev(EventKind::EpidemicEnded, s).a(deaths).b(day - since).sig(if deaths >= 3 { 4 } else { 3 }).reason(Reason::Plague).cause(began);
    w.commit(ev);
    w.sm(s).plague_immune_until = day + 15 * DAYS_PER_YEAR;
}

/// A place that hears of the fever nearby, and has not got it yet, may shut its roads.
fn maybe_close(w: &mut World, s: SettleId, fever: EventId, at: SettleId) {
    let day = w.day;
    let st = w.s(s);
    if st.plague_until >= day || st.closed_until >= day || day <= st.plague_immune_until || at == s || w.travel_days[s.ix()][at.ix()] > 6 {
        return;
    }
    let chance = match st.kind {
        SettleKind::Hamlet => 750,
        SettleKind::Village => 520,
        SettleKind::Town => 120,
    };
    let mut rng = Rng::keyed(w.seed, s.0 as u64, day as i64, P::ROAD);
    if !rng.permille(chance) {
        return;
    }
    let until = day + 100 + rng.below(70) as i32;
    let ev = w.ev(EventKind::RoadClosed, s).a(at.0 as i32).sig(3).reason(Reason::Plague).cause(fever);
    let id = w.commit(ev);
    let st = w.sm(s);
    st.closed_until = until;
    st.closed_event = id;
    w.schedule(until + 1, Scheduled::RoadReopens(s));
}

/// The roads are opened again (queue).
pub fn road_reopens(w: &mut World, s: SettleId) {
    let st = w.s(s);
    let day = w.day;
    if st.closed_until + 1 != day {
        return;
    }
    let shut = st.closed_event;
    let since = w.log.get(shut).map_or(day, |e| e.day);
    let spared = !(st.plague_event.is_some() && st.plague_event > shut);
    let ev = w.ev(EventKind::RoadReopened, s).a(spared as i32).b(day - since).sig(if spared { 3 } else { 2 }).reason(Reason::Plague).cause(shut);
    w.commit(ev);
}
