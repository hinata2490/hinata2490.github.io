//! The weekly life tick and the dated arcs that follow from it: illness,
//! decline, death, coming of age, work, courtship, conception and birth,
//! and the push to move on.
//!
//! Life here is pre-industrial but gentler than real history. Grave things do
//! not strike out of nowhere: an illness, an old person's decline and a
//! pregnancy are arcs whose outcome and date are drawn at onset and stored as
//! real state (a later milestone lets the mage change a fate).
//!
//! All rates are annual, in parts per million, divided by 60 life ticks a year.

use crate::economy;
use crate::events::*;
use crate::households::{self, NewPerson};
use crate::mind;
use crate::ids::*;
use crate::model::*;
use crate::names;
use crate::purposes as P;
use crate::rng::Rng;
use crate::time::*;
use crate::world::World;

const TICKS_PER_YEAR: u64 = 60;

// ----- the life table ------------------------------------------------------------------------

/// (illness onsets per million per year, case fatality in permille) by age.
/// Tuned so that 8–15 % of children die before ten and those who reach
/// fifteen live to 60–68 on average.
fn illness_rate(age: i32) -> (u64, u32) {
    match age {
        0 => (200_000, 195),
        1..=4 => (110_000, 100),
        5..=9 => (70_000, 45),
        10..=14 => (50_000, 30),
        15..=29 => (45_000, 40),
        30..=39 => (50_000, 65),
        40..=49 => (60_000, 100),
        50..=59 => (75_000, 150),
        60..=69 => (95_000, 210),
        70..=79 => (115_000, 280),
        _ => (135_000, 350),
    }
}

/// Onsets of the final decline of old age per million per year.
fn decline_rate(age: i32) -> u64 {
    match age {
        i32::MIN..=54 => 0,
        55..=59 => 6_000,
        60..=64 => 16_000,
        65..=69 => 36_000,
        70..=74 => 70_000,
        75..=79 => 115_000,
        80..=84 => 170_000,
        85..=89 => 250_000,
        90..=94 => 400_000,
        _ => 700_000,
    }
}

/// Onsets per million per year while a fever of middling virulence is in a
/// place: over the two to four months it stays, about a third of the people
/// take it (a mild one finds a quarter, a grave one nearly half).
const PLAGUE_ONSET: u64 = 1_500_000;

/// How hard the fever now in `s` is (1 mild, 2 hard, 3 grave).
fn virulence(w: &World, s: SettleId) -> i64 {
    w.log.get(w.s(s).plague_event).map_or(1, |e| e.b.clamp(1, 3)) as i64
}

fn accident_rate(p: &Person, age: i32) -> u64 {
    let base: u64 = match age {
        0..=2 => 300,
        3..=12 => 500,
        13..=59 => 800,
        _ => 900,
    };
    let risky = match p.occupation {
        Occupation::Fisher => 25,
        Occupation::Woodcutter | Occupation::Hunter => 20,
        Occupation::Guard => 15,
        _ => 10,
    };
    let sex = if p.sex == Sex::Male { 14 } else { 6 };
    base * risky / 10 * sex / 10 * (1000 + p.traits.bold as i64 * 4) as u64 / 1000
}

/// Conceptions per million per year for a married woman, before modifiers.
fn conception_rate(age: i32) -> u64 {
    match age {
        16..=19 => 210_000,
        20..=24 => 300_000,
        25..=29 => 290_000,
        30..=34 => 240_000,
        35..=39 => 155_000,
        40..=44 => 60_000,
        _ => 0,
    }
}

/// Homeostasis: births slow as a settlement nears what it can feed and rise
/// when it is well below (permille).
fn pressure_birth_factor(pressure: i32) -> u64 {
    match pressure {
        i32::MIN..=599 => 1400,
        600..=749 => 1250,
        750..=849 => 1120,
        850..=899 => 1000,
        900..=949 => 880,
        950..=999 => 720,
        1000..=1049 => 560,
        _ => 400,
    }
}

pub fn random_traits(rng: &mut Rng) -> Traits {
    let mut a = [0i8; 6];
    for x in &mut a {
        *x = rng.bell(0, 40).clamp(-100, 100) as i8;
    }
    Traits::from_array(a)
}

// ----- the tick ------------------------------------------------------------------------------

/// One week of one life. A single keyed draw decides what, if anything,
/// begins this week; further keyed draws settle the details.
pub fn life_tick(w: &mut World, pid: PersonId) {
    let day = w.day;
    let age_days = day - w.p(pid).born;
    let age = w.p(pid).age_on(day);
    milestones(w, pid, age, age_days);
    // an elf's year comes slower (`folk`): every hazard and turn per day scaled
    let folk = w.p(pid).folk;
    let pace = crate::folk::pace(folk, age);
    let per = |rate: u64| if pace == 1000 { rate / TICKS_PER_YEAR } else { rate * pace / (1000 * TICKS_PER_YEAR) };

    let p = w.p(pid);
    let st = w.s(p.home);
    let shortage = st.shortage_since.is_some();
    let famine = st.famine_event.is_some();
    let plague = st.plague_until >= day;
    let hard_winter = st.hard_winter_until >= day;
    let roll = Rng::keyed(w.seed, pid.0 as u64, day as i64, P::LIFE_ROLL).below(1_000_000) as u64;
    let mut edge: u64 = 0;

    // 1. Sudden death by accident: rare, the one fate without warning.
    if !matches!(p.health, Health::Ill { .. } | Health::Bedridden { .. }) {
        edge += per(accident_rate(p, age));
        if roll < edge {
            accident(w, pid);
            return;
        }
    }
    if !p.health.is_up() {
        return;
    }
    let frail = p.health == Health::Frail;

    // 2. Falling ill.
    let mut onset = illness_rate(age).0 * (1000 + p.frailty as i64 * 5) as u64 / 1000;
    if frail {
        onset = onset * 13 / 10;
    }
    if day_of_year(day) >= 270 {
        onset = onset * 13 / 10; // winter
    }
    if famine {
        onset = onset * 4;
    } else if shortage {
        onset = onset * 2;
    }
    let exposed = age >= 60 || age < 3;
    if hard_winter && exposed {
        onset = onset * 18 / 10;
    }
    // the fever takes whom it finds, whatever their age
    let fever = if plague { PLAGUE_ONSET * [8, 11, 15][virulence(w, p.home) as usize - 1] / 10 } else { 0 };
    let fever = if folk == 0 { fever } else { fever / 3 };
    edge += per(onset) + fever / TICKS_PER_YEAR;
    if roll < edge {
        let by_fever = plague && roll >= edge - fever / TICKS_PER_YEAR;
        fall_ill(w, pid, age, shortage, hard_winter && exposed, by_fever);
        return;
    }

    // 3. The decline of old age begins.
    let mut decline = decline_rate(age) * (1000 + p.frailty as i64 * 4) as u64 / 1000;
    if frail {
        decline = decline * 14 / 10;
    }
    if shortage || hard_winter {
        decline = decline * 13 / 10;
    }
    edge += per(decline);
    if roll < edge {
        begin_to_fail(w, pid, age);
        return;
    }

    // 4. Courtship. People mostly look in their twenties; men a little later.
    if eligible_single(p, age, day) {
        let years = if p.sex == Sex::Male { age - 1 } else { age + 2 };
        let rate: u64 = if p.widowed.is_some() {
            500_000
        } else {
            match years {
                i32::MIN..=21 => 80_000,
                22..=26 => 900_000,
                27..=36 => 800_000,
                _ => 350_000,
            }
        };
        edge += per(rate);
        if roll < edge {
            seek_partner(w, pid);
            return;
        }
    }

    // 5. Conception.
    if p.sex == Sex::Female && p.spouse.is_some() && p.pregnancy.is_none() && (16..=44).contains(&age) && day - p.last_birth >= 300 {
        let husband = w.p(p.spouse);
        if husband.present() && husband.health.is_up() {
            let living = p.children.iter().filter(|&&c| w.persons[c.ix()].present()).count();
            let parity: u64 = match living {
                0 => 2000,
                1 => 1300,
                2 => 900,
                3 => 450,
                4 => 250,
                _ => 130,
            };
            let mut rate = conception_rate(age) * parity / 1000 * pressure_birth_factor(economy::pressure(w, p.home)) / 1000;
            if shortage {
                rate /= 2;
            }
            edge += per(rate) * crate::folk::fertility(folk) / 1000;
            if roll < edge {
                conceive(w, pid, age);
                return;
            }
        }
    }

    // 6. A married son who is not the heir sets up his own hearth when there is room.
    if p.sex == Sex::Male && p.spouse.is_some() {
        let hh = w.h(p.household);
        if hh.head != pid && hh.head != p.spouse {
            edge += per(100_000);
            if roll < edge {
                let head = w.p(hh.head);
                let mut heirs: Vec<PersonId> = head.children.iter().copied().filter(|&c| w.present(c) && w.p(c).household == hh.id).collect();
                heirs.sort_by_key(|&c| (w.p(c).born, c));
                let heir = heirs.first().copied().unwrap_or(PersonId::NONE);
                if heir != pid && heir != p.spouse && economy::housing_room(w, p.home) {
                    households::branch_off(w, pid);
                }
                return;
            }
        }
    }

    // 7. Moving on: crowding and shortage push, room elsewhere pulls.
    if folk == 0 && (16..=45).contains(&age) && p.betrothed.is_none() && p.pregnancy.is_none() {
        let hh = w.h(p.household);
        let alone = hh.members.len() == 1;
        let pr = economy::pressure(w, p.home);
        let reason = if shortage {
            Reason::Shortage
        } else if pr > 950 {
            Reason::Crowding
        } else {
            Reason::Work
        };
        // someone they cannot bear to live beside any longer (looked up only
        // when the roll is low enough for it to matter)
        let enemy_if = |bound: u64| if roll < bound && !p.ties.is_empty() { mind::enemy_at_home(w, pid) } else { None };
        if p.spouse.is_none() && age <= 40 && p.occupation.is_working() && (hh.head != pid || alone) {
            let has_small = p.children.iter().any(|&c| w.present(c) && w.p(c).age_on(day) < 16);
            if !has_small {
                let mut rate: u64 = 8_000 + ((pr - 850).max(0) as u64 * 1500).min(250_000);
                if shortage {
                    rate += 120_000;
                }
                if st.prosperity < 300 {
                    rate += 10_000;
                }
                let enemy = enemy_if(edge + (rate + 60_000) / TICKS_PER_YEAR);
                let feud: u64 = if enemy.is_some() { 60_000 } else { 0 };
                edge += (rate + feud) / TICKS_PER_YEAR;
                if roll < edge {
                    match enemy {
                        Some((foe, why)) if roll >= edge - feud / TICKS_PER_YEAR => households::migrate_single(w, pid, Reason::Feud, foe, why),
                        _ => households::migrate_single(w, pid, reason, PersonId::NONE, EventId::NONE),
                    }
                    return;
                }
            }
        } else if hh.head == pid && (2..=8).contains(&hh.members.len()) {
            let rate: u64 = if shortage {
                50_000
            } else if pr > 980 {
                10_000
            } else {
                800
            };
            let enemy = enemy_if(edge + (rate + 25_000) / TICKS_PER_YEAR);
            let feud: u64 = if enemy.is_some() { 25_000 } else { 0 };
            edge += (rate + feud) / TICKS_PER_YEAR;
            if roll < edge {
                let fit = hh.members.iter().all(|&m| !matches!(w.p(m).health, Health::Ill { .. } | Health::Bedridden { .. }));
                if fit {
                    match enemy {
                        Some((foe, why)) if roll >= edge - feud / TICKS_PER_YEAR => households::migrate_family(w, pid, Reason::Feud, foe, why),
                        _ => households::migrate_family(w, pid, reason, PersonId::NONE, EventId::NONE),
                    }
                }
            }
        }
    }
}

/// Things that come with age rather than chance.
fn milestones(w: &mut World, pid: PersonId, age: i32, age_days: i32) {
    let day = w.day;
    let p = w.p(pid);
    if p.occupation == Occupation::Child && age >= 12 {
        let start = 12 + Rng::keyed(w.seed, pid.0 as u64, 0, P::WORK_AGE).below(4) as i32;
        if age >= start {
            take_up_work(w, pid);
        }
    }
    if !w.p(pid).adult && age >= 16 {
        w.pm(pid).adult = true;
        let ev = w.ev(EventKind::CameOfAge, w.p(pid).home).actor(pid).reason(Reason::Custom);
        w.commit(ev);
    }
    let p = w.p(pid);
    if p.occupation == Occupation::Apprentice && age >= 18 && day - p.work_since >= 4 * DAYS_PER_YEAR {
        finish_apprenticeship(w, pid, Reason::Custom);
    }
    let p = w.p(pid);
    if p.occupation.is_working() && age >= 57 {
        let at = 60 + Rng::keyed(w.seed, pid.0 as u64, 0, P::RETIRE_AGE).below(11) as i32 - if p.health == Health::Frail { 3 } else { 0 };
        if age >= at {
            retire(w, pid, Reason::OldAge);
        }
    }
    // Once a year, around the birthday: an old person left alone moves in with a grown child.
    let p = w.p(pid);
    if age_days % DAYS_PER_YEAR < 6 && age >= 62 && w.h(p.household).members.len() == 1 && p.betrothed.is_none() {
        let can_travel = p.health.is_up();
        let mut kids: Vec<PersonId> = p.children.iter().copied().filter(|&c| w.present(c) && w.p(c).age_on(day) >= 18 && (can_travel || w.p(c).home == p.home)).collect();
        // the eldest at hand, by custom — unless there is bad blood under that roof
        kids.sort_by_key(|&c| (w.p(c).home != p.home, w.p(c).born, c));
        if let Some(&first) = kids.first() {
            let sour = |c: PersonId| {
                let sp = w.p(c).spouse;
                mind::mods_sum(w, pid, c).min(if sp.is_some() { mind::mods_sum(w, pid, sp).min(mind::mods_sum(w, sp, pid)) } else { 0 })
            };
            let child = if sour(first) <= -20 { kids.iter().copied().find(|&c| sour(c) > -20) } else { None };
            match child {
                Some(c) => households::move_in_with(w, pid, c, first),
                None => households::move_in_with(w, pid, first, PersonId::NONE),
            }
        }
    }
    // Once a year, around the birthday: old grudges and old kindnesses fade a little.
    if age_days % DAYS_PER_YEAR < 6 {
        mind::decay(w, pid);
    }
    // Once a year, around the birthday: skill grows with practice toward a personal ceiling.
    let p = w.p(pid);
    if age_days % DAYS_PER_YEAR < 6 && (p.occupation.is_working() || p.occupation == Occupation::Apprentice) {
        let cap = (50 + p.traits.diligent as i32 / 4 + Rng::keyed(w.seed, pid.0 as u64, 0, P::SKILL_CAP).below(30) as i32).clamp(25, 100);
        let skill = p.skill as i32;
        if skill < cap {
            w.pm(pid).skill = (skill + ((cap - skill) * 12 / 100).max(1)) as u8;
        }
    }
}

// ----- work ---------------------------------------------------------------------------------------

/// What an unskilled newcomer or youth does when nothing better offers.
pub fn default_work(w: &World, s: SettleId) -> Occupation {
    let st = w.s(s);
    if st.kind == SettleKind::Town || st.plots_total == 0 {
        Occupation::Laborer
    } else {
        Occupation::Farmer
    }
}

const TRADES: [Occupation; 16] = [
    Occupation::Farmer,
    Occupation::Herder,
    Occupation::Hunter,
    Occupation::Fisher,
    Occupation::Woodcutter,
    Occupation::Miller,
    Occupation::Smith,
    Occupation::Carpenter,
    Occupation::Weaver,
    Occupation::Brewer,
    Occupation::Merchant,
    Occupation::Healer,
    Occupation::ShrineKeeper,
    Occupation::Guard,
    Occupation::Clerk,
    Occupation::Laborer,
];

/// How badly each trade lacks hands (0 = supplied), as a weight for choosing.
fn trade_needs(w: &World, s: SettleId) -> ([u32; 16], [i32; Occupation::COUNT]) {
    let st = w.s(s);
    let pop = st.residents.len() as i32;
    let (have, learning) = economy::trade_counts(w, s);
    let mut needs = [0u32; 16];
    for (i, &occ) in TRADES.iter().enumerate() {
        let want = economy::wanted(st, pop, occ);
        let cur = have[occ as usize] + learning[occ as usize];
        if want > cur {
            // mostly by how many hands are missing, a little by how badly
            needs[i] = ((want - cur) * 100 + (want - cur) * 100 / want) as u32;
        }
    }
    (needs, have)
}

/// The trade a skilled newcomer brings: one the settlement lacks.
pub fn newcomer_trade(w: &World, s: SettleId, rng: &mut Rng) -> Occupation {
    let (needs, _) = trade_needs(w, s);
    rng.weighted(&needs).map(|i| TRADES[i]).unwrap_or_else(|| default_work(w, s))
}

/// A youth takes up work: usually the family's trade, otherwise an
/// apprenticeship with a master whose trade lacks hands.
fn take_up_work(w: &mut World, pid: PersonId) {
    let day = w.day;
    let p = w.p(pid);
    let s = p.home;
    let hh = p.household;
    let mut rng = Rng::keyed(w.seed, pid.0 as u64, day as i64, P::WORK_CHOICE);
    let (mut needs, have) = trade_needs(w, s);
    // A parent under the same roof to learn from.
    let mut parent: Option<(PersonId, Occupation)> = None;
    for par in [p.father, p.mother] {
        if w.present(par) && w.p(par).household == hh && w.p(par).occupation.is_working() && parent.is_none() {
            parent = Some((par, w.p(par).occupation));
        }
    }
    // A craft needs a master in the settlement; the family's trade is favoured.
    for (i, &occ) in TRADES.iter().enumerate() {
        if occ.is_craft() && have[occ as usize] == 0 {
            needs[i] = 0;
        }
        if let Some((_, pocc)) = parent {
            if pocc == occ {
                needs[i] = if needs[i] > 0 { needs[i] * 3 + 200 } else { 60 };
            }
        }
    }
    let occ = rng.weighted(&needs).map(|i| TRADES[i]).unwrap_or_else(|| default_work(w, s));
    let from_parent = parent.filter(|&(_, pocc)| pocc == occ).map(|(par, _)| par);
    let master = if let Some(par) = from_parent {
        par
    } else if occ.is_craft() {
        // the most skilled practitioner in the settlement
        let mut best = PersonId::NONE;
        for &r in &w.s(s).residents {
            let c = w.p(r);
            if c.occupation == occ && (best.is_none() || c.skill > w.p(best).skill) {
                best = r;
            }
        }
        best
    } else {
        PersonId::NONE
    };
    let skill = 5 + rng.below(8) as u8;
    {
        let p = w.pm(pid);
        p.trade = occ;
        p.occupation = if occ.is_craft() { Occupation::Apprentice } else { occ };
        p.skill = skill;
        p.work_since = day;
    }
    let reason = if from_parent.is_some() { Reason::Kin } else { Reason::Work };
    let sig = if occ.is_craft() { 1 } else { 0 };
    let ev = w.ev(EventKind::TookUpWork, s).actor(pid).third(master).a(occ.code()).b(occ.is_craft() as i32).sig(sig).reason(reason);
    w.commit(ev);
}

pub fn finish_apprenticeship(w: &mut World, pid: PersonId, reason: Reason) {
    let (trade, home, hh) = {
        let p = w.pm(pid);
        p.occupation = p.trade;
        (p.trade, p.home, p.household)
    };
    if w.h(hh).head == pid {
        w.hm(hh).craft = Some(trade);
    }
    // the master they learned under (if still about), and how the years with them went
    let started = w.p(pid).life.iter().rev().map(|&e| &w.log.events[e.ix()]).find(|e| e.kind == EventKind::TookUpWork && e.actor == pid);
    let (master, began) = started.map_or((PersonId::NONE, EventId::NONE), |e| (e.third, e.id));
    let master = if w.present(master) && w.p(master).home == home { master } else { PersonId::NONE };
    let mut bitter = 0;
    // (a parent's workshop is another matter: what passes there is the family's own)
    if master.is_some() && !w.is_kin(pid, master) {
        let (m, a) = (w.p(master).traits, w.p(pid).traits);
        let chance = (200 - m.kind as i32 * 3 - a.diligent as i32 * 2).clamp(40, 600) as u32;
        bitter = Rng::keyed(w.seed, pid.0 as u64, master.0 as i64, P::MASTER_BOND).permille(chance) as i32;
    }
    let ev = w.ev(EventKind::FinishedApprenticeship, home).actor(pid).third(master).a(trade.code()).b(bitter).reason(reason).cause(began);
    w.commit(ev);
}

fn retire(w: &mut World, pid: PersonId, reason: Reason) {
    let p = w.p(pid);
    let former = p.occupation;
    let home = p.home;
    // who carries the trade on under the same roof, if anyone
    let successor = w
        .h(p.household)
        .members
        .iter()
        .copied()
        .filter(|&m| m != pid && w.p(m).trade == former && w.p(m).occupation != Occupation::Elder && w.is_kin(pid, m))
        .min_by_key(|&m| (w.p(m).born, m))
        .unwrap_or(PersonId::NONE);
    {
        let p = w.pm(pid);
        p.trade = former;
        p.occupation = Occupation::Elder;
    }
    let ev = w.ev(EventKind::Retired, home).actor(pid).third(successor).a(former.code()).reason(reason);
    w.commit(ev);
}

// ----- illness, decline, death ------------------------------------------------------------------------

fn fall_ill(w: &mut World, pid: PersonId, age: i32, shortage: bool, cold: bool, fever: bool) {
    let day = w.day;
    let p = w.p(pid);
    let home = p.home;
    let mut rng = Rng::keyed(w.seed, pid.0 as u64, day as i64, P::ILL_SEVERITY);
    let r = rng.below(1000);
    let (mild, middling) = if fever { (300, 750) } else { (550, 880) };
    let severity: u8 = if r < mild {
        1
    } else if r < middling {
        2
    } else {
        3
    };
    let cause = if fever {
        Reason::Plague
    } else if shortage && rng.permille(if w.s(home).famine_event.is_some() { 850 } else { 600 }) {
        Reason::Hunger
    } else if cold && rng.permille(600) {
        Reason::Cold
    } else {
        Reason::Illness
    };
    let was_frail = p.health == Health::Frail;
    // Fatality by age, weighted by severity (the three weights average to one).
    let mut fatal = illness_rate(age).1 as i64
        * match severity {
            1 => 15,
            2 => 130,
            _ => 400,
        }
        / 100;
    fatal = fatal * (1000 + p.frailty as i64 * 6) / 1000;
    if was_frail {
        fatal = fatal * 15 / 10;
    }
    if cause == Reason::Plague {
        // it kills the strong almost as readily as the weak
        fatal = fatal * 13 / 10 + (6 + 20 * virulence(w, home)) * severity as i64;
    } else if cause == Reason::Hunger && w.s(home).famine_event.is_some() {
        fatal = fatal * 22 / 10;
    } else if cause != Reason::Illness {
        fatal = fatal * 14 / 10;
    }
    let outcome = if rng.permille(fatal.clamp(0, 920) as u32) {
        Outcome::Die
    } else if !was_frail && severity >= 2 && rng.permille(if severity == 2 { 50 } else { 180 } + age as u32) {
        Outcome::RecoverFrail
    } else {
        Outcome::Recover
    };
    let length = match (severity, fever) {
        (1, false) => 6 + rng.below(18),
        (2, false) => 14 + rng.below(46),
        (_, false) => 10 + rng.below(90),
        (1, true) => 5 + rng.below(10),
        (_, true) => 6 + rng.below(22),
    } as i32;
    let st = w.s(home);
    let because = match cause {
        Reason::Hunger => {
            if st.famine_event.is_some() {
                st.famine_event
            } else {
                st.shortage_event
            }
        }
        Reason::Cold => st.winter_event,
        Reason::Plague => st.plague_event,
        _ => EventId::NONE,
    };
    let ev = w.ev(EventKind::FellIll, home).actor(pid).a(severity as i32).sig(if severity == 1 { 0 } else { 1 }).reason(cause).cause(because);
    let onset = w.commit(ev);
    w.pm(pid).health = Health::Ill { since: day, severity, cause, outcome, outcome_day: day + length, onset, was_frail };
    w.schedule(day + length, Scheduled::IllnessEnds(pid));
    // the healer of the place goes to the gravely ill
    crate::gift::on_illness(w, pid, onset);
    if !w.present(pid) || !matches!(w.p(pid).health, Health::Ill { .. }) {
        return;
    }
    // A house laid low: when the one who keeps it going is gravely ill, or
    // few hands are left to nurse, a neighbour may come to help.
    let hh = w.h(w.p(pid).household);
    let grave = severity == 3 && age >= 16 && length >= 12;
    if grave && w.log.get(because).map_or(true, |e| e.kind != EventKind::Famine) {
        let hands = hh.members.iter().filter(|&&m| m != pid && w.p(m).age_on(day) >= 15 && w.p(m).health.is_up()).count();
        let need = if hh.head == pid || hands == 0 { 520 } else if hands == 1 { 260 } else { 90 };
        if rng.permille(need) {
            if let Some(helper) = mind::pick_helper(w, pid) {
                mind::help(w, helper, pid, if fever { 3 } else { 1 }, onset);
            }
        }
    }
}

/// The fated end of an illness arrives (from the queue).
pub fn illness_ends(w: &mut World, pid: PersonId) {
    let day = w.day;
    if !w.present(pid) {
        return;
    }
    let Health::Ill { since, severity, cause, outcome, outcome_day, onset, was_frail } = w.p(pid).health else { return };
    if outcome_day != day {
        return;
    }
    let home = w.p(pid).home;
    match outcome {
        Outcome::Die => {
            let dc = match cause {
                Reason::Hunger => DeathCause::Hunger,
                Reason::Cold => DeathCause::Cold,
                Reason::Plague => DeathCause::Plague,
                _ => DeathCause::Illness,
            };
            let second = w.log.events[onset.ix()].causes[0];
            die(w, pid, dc, cause, [onset, second]);
        }
        Outcome::Recover | Outcome::RecoverFrail => {
            let frail = was_frail || outcome == Outcome::RecoverFrail;
            w.pm(pid).health = if frail { Health::Frail } else { Health::Well };
            let left_frail = outcome == Outcome::RecoverFrail;
            // a healer of the place who sat by a grave illness is remembered for it
            let mut healer = PersonId::NONE;
            // one who worked over them in this illness
            if let Some(h) = w.p(pid).life.iter().rev().take(12).map(|&e| &w.log.events[e.ix()]).find(|e| e.kind == EventKind::Working && e.patient == pid && e.id > onset && e.b & 7 == 0).map(|e| e.actor) {
                healer = h;
            } else if severity >= 2 && day - since >= 10 {
                let mut rng = Rng::keyed(w.seed, pid.0 as u64, day as i64, P::HEALER);
                let hs: Vec<PersonId> = w.s(home).residents.iter().copied().filter(|&r| r != pid && w.p(r).occupation == Occupation::Healer && w.p(r).household != w.p(pid).household).collect();
                if let Some(&h) = rng.pick(&hs) {
                    if rng.permille(if severity == 3 { 800 } else { 350 }) {
                        healer = h;
                    }
                }
            }
            // routine recoveries are nobody's news; one pulled back from a grave illness is
            let sig = match severity {
                1 => 0,
                2 => (healer.is_some() || left_frail || day - since >= 14 || cause == Reason::Plague) as u8,
                _ => 1 + healer.is_some() as u8,
            };
            let ev = w.ev(EventKind::Recovered, home).actor(pid).third(healer).a(left_frail as i32).b(day - since).sig(sig).reason(cause).cause(onset);
            w.commit(ev);
        }
    }
}

fn begin_to_fail(w: &mut World, pid: PersonId, age: i32) {
    let day = w.day;
    let home = w.p(pid).home;
    let mut rng = Rng::keyed(w.seed, pid.0 as u64, day as i64, P::DECLINE);
    // Weeks to a couple of years of failing, then days to weeks in bed.
    let failing = 20 + rng.below(90) as i32 + rng.below(400) as i32;
    let in_bed = 5 + rng.below(70) as i32;
    let ev = w.ev(EventKind::BeganToFail, home).actor(pid).a(age).sig(0).reason(Reason::OldAge);
    let onset = w.commit(ev);
    w.pm(pid).health = Health::Failing { since: day, bed_day: day + failing, end_day: day + failing + in_bed, onset };
    w.schedule(day + failing, Scheduled::TakesToBed(pid));
}

pub fn takes_to_bed(w: &mut World, pid: PersonId) {
    let day = w.day;
    if !w.present(pid) {
        return;
    }
    let Health::Failing { bed_day, end_day, onset, .. } = w.p(pid).health else { return };
    if bed_day != day {
        return;
    }
    if w.p(pid).occupation.is_working() {
        retire(w, pid, Reason::OldAge);
    }
    let home = w.p(pid).home;
    let age = w.age(pid);
    let ev = w.ev(EventKind::TookToBed, home).actor(pid).a(age).reason(Reason::OldAge).cause(onset);
    let bed = w.commit(ev);
    w.pm(pid).health = Health::Bedridden { since: day, end_day, onset: bed };
    w.schedule(end_day, Scheduled::DeclineEnds(pid));
}

pub fn decline_ends(w: &mut World, pid: PersonId) {
    if !w.present(pid) {
        return;
    }
    let Health::Bedridden { end_day, onset, .. } = w.p(pid).health else { return };
    if end_day != w.day {
        return;
    }
    die(w, pid, DeathCause::OldAge, Reason::OldAge, [onset, EventId::NONE]);
}

fn accident(w: &mut World, pid: PersonId) {
    let p = w.p(pid);
    let terrain = w.s(p.home).terrain;
    let mut rng = Rng::keyed(w.seed, pid.0 as u64, w.day as i64, P::DEATH_CAUSE);
    let water = match (p.occupation, terrain) {
        (Occupation::Fisher, _) => 8,
        (_, Terrain::Coast) | (_, Terrain::River) => 3,
        _ => 1,
    };
    let fall = match (p.occupation, terrain) {
        (Occupation::Woodcutter, _) | (Occupation::Hunter, _) | (Occupation::Carpenter, _) => 6,
        (_, Terrain::Mountain) | (_, Terrain::Hill) => 3,
        _ => 1,
    };
    let mishap = if p.occupation.is_working() { 3 } else { 1 };
    let cause = match rng.weighted(&[water, fall, mishap]) {
        Some(0) => DeathCause::Drowning,
        Some(1) => DeathCause::Fall,
        _ => DeathCause::Mishap,
    };
    die(w, pid, cause, Reason::Accident, [EventId::NONE; 2]);
}

/// A death and everything that follows from it at once: the widowed spouse,
/// the cancelled wedding, the household's succession, the funeral date.
pub fn die(w: &mut World, pid: PersonId, cause: DeathCause, reason: Reason, causes: [EventId; 2]) -> EventId {
    let day = w.day;
    let age = w.age(pid);
    let p = w.p(pid);
    let home = p.home;
    let hh = p.household;
    let spouse = p.spouse;
    let betrothed = p.betrothed;
    let small_children = p.children.iter().any(|&c| w.present(c) && w.p(c).age_on(day) < 16);
    // clear this person's own pending arcs
    let health = p.health;
    match health {
        Health::Ill { outcome_day, .. } if outcome_day > day => w.unschedule(outcome_day, Scheduled::IllnessEnds(pid)),
        Health::Failing { bed_day, .. } if bed_day > day => w.unschedule(bed_day, Scheduled::TakesToBed(pid)),
        Health::Bedridden { end_day, .. } if end_day > day => w.unschedule(end_day, Scheduled::DeclineEnds(pid)),
        _ => {}
    }
    if let Some(pg) = w.p(pid).pregnancy {
        // She dies with child: the pregnancy stays on her record, the due date is struck.
        if pg.due > day {
            w.unschedule(pg.due, Scheduled::BirthDue(pid));
        }
    }
    let mut sig = if age < 2 { 1 } else { 2 };
    if age >= 2 && (cause.is_accident() || matches!(cause, DeathCause::Childbirth | DeathCause::Hunger) || ((16..=45).contains(&age) && small_children) || age >= 90) {
        sig = 3;
    }
    {
        let p = w.pm(pid);
        p.died = Some(day);
        p.death_cause = Some(cause);
        p.health = Health::Well;
    }
    crate::world::remove_sorted(&mut w.sm(home).residents, pid);
    {
        let st = w.sm(home);
        st.graves.push(pid);
        st.year_deaths += 1;
    }
    let ev = w.ev(EventKind::Died, home).actor(pid).a(cause.code()).b(age).sig(sig).reason(reason).cause(causes[0]).cause(causes[1]);
    let death = w.commit(ev);

    if w.present(spouse) {
        let sp = w.pm(spouse);
        sp.spouse = PersonId::NONE;
        sp.late_spouse = pid;
        sp.widowed = Some(day);
        let ev = w.ev(EventKind::Widowed, w.p(spouse).home).actor(spouse).patient(pid).sig(0).reason(Reason::Death).cause(death);
        w.commit(ev);
    }
    if betrothed.is_some() {
        let (wedding_day, betrothal) = (w.p(pid).wedding_day, w.p(pid).betrothal);
        let (m, f) = if w.p(pid).sex == Sex::Male { (pid, betrothed) } else { (betrothed, pid) };
        w.unschedule(wedding_day, Scheduled::Wedding(m, f));
        for x in [pid, betrothed] {
            let q = w.pm(x);
            q.betrothed = PersonId::NONE;
            q.betrothal = EventId::NONE;
            q.wedding_day = 0;
        }
        if w.present(betrothed) {
            let ev = w.ev(EventKind::WeddingCalledOff, w.p(betrothed).home).actor(betrothed).patient(pid).sig(2).reason(Reason::Death).cause(death).cause(betrothal);
            w.commit(ev);
        }
    }
    households::detach(w, pid);
    if w.h(hh).head == pid {
        households::settle_household(w, hh, pid, Reason::Death, death);
    }
    w.schedule(day + 2, Scheduled::Funeral(pid));
    death
}

/// The funeral, two days after a death (from the queue).
pub fn funeral(w: &mut World, pid: PersonId) {
    let p = w.p(pid);
    let place = p.home;
    let day = w.day;
    let death = p.life.iter().rev().copied().find(|&e| w.log.events[e.ix()].kind == EventKind::Died).unwrap_or(EventId::NONE);
    // chief mourner: the spouse, else the eldest child old enough, else the head of the house, else a parent
    let mut mourner = PersonId::NONE;
    if w.present(p.spouse) {
        mourner = p.spouse;
    }
    if mourner.is_none() {
        let mut kids: Vec<PersonId> = p.children.iter().copied().filter(|&c| w.present(c) && w.p(c).age_on(day) >= 14).collect();
        kids.sort_by_key(|&c| (w.p(c).born, c));
        mourner = kids.first().copied().unwrap_or(PersonId::NONE);
    }
    if mourner.is_none() {
        for cand in [p.father, p.mother, w.h(p.household).head] {
            if mourner.is_none() && w.present(cand) && cand != pid {
                mourner = cand;
            }
        }
    }
    let sig = if p.age_on(p.died.unwrap_or(day)) < 2 { 0 } else { 1 };
    let ev = w.ev(EventKind::Funeral, place).actor(pid).patient(mourner).sig(sig).reason(Reason::Custom).cause(death);
    w.commit(ev);
    mind::mourn(w, pid, death);
}

// ----- courtship ------------------------------------------------------------------------------------------

/// Free to court: unmarried, unpromised, up and about, of marrying age
/// (first marriage: women 17–40, men 18–45; the widowed after a year of mourning).
pub fn eligible_single(p: &Person, age: i32, day: Day) -> bool {
    if p.spouse.is_some() || p.betrothed.is_some() || !p.health.is_up() || !p.present() {
        return false;
    }
    match (p.widowed, p.sex) {
        (Some(since), Sex::Female) => day - since >= 360 && age <= 50,
        (Some(since), Sex::Male) => day - since >= 360 && age <= 60,
        (None, Sex::Female) => (17..=40).contains(&age),
        (None, Sex::Male) => (18..=45).contains(&age),
    }
}

/// How well two people suit each other: a fixed chemistry, likeness of
/// nature, and what has passed between them (childhood friends court each
/// other; people who have quarrelled do not).
pub fn match_score(w: &World, a: PersonId, b: PersonId) -> i32 {
    let (pa, pb) = (w.p(a), w.p(b));
    let (m, f) = if pa.sex == Sex::Male { (pa, pb) } else { (pb, pa) };
    let gap = m.age_on(w.day) - f.age_on(w.day);
    let age_pen = (gap - 2).abs() * 16 + if gap < -2 { (-2 - gap) * 20 } else { 0 };
    let (lo, hi) = (a.0.min(b.0) as u64, a.0.max(b.0) as u64);
    let mut chem = Rng::keyed(w.seed, lo << 32 | hi, 0, P::CHEMISTRY);
    let chemistry = chem.range(-100, 100) + chem.range(-80, 80);
    let (ta, tb) = (pa.traits, pb.traits);
    let d = |x: i8, y: i8| (x as i32 - y as i32).abs();
    let likeness = 50 - (d(ta.kind, tb.kind) + d(ta.honest, tb.honest) + d(ta.traditional, tb.traditional) + d(ta.sociable, tb.sociable)) / 8;
    let warmth = (ta.kind as i32 + tb.kind as i32) / 10;
    let same_culture = if pa.culture == pb.culture { 30 } else { 0 };
    let baggage = if pa.widowed.is_some() || pb.widowed.is_some() { 25 } else { 0 };
    // families are in no hurry to marry off the very young
    let (am, af) = (m.age_on(w.day), f.age_on(w.day));
    let green = (22 - am).max(0) * 20 + (20 - af).max(0) * 25;
    let regard = if pa.ties.is_empty() && pb.ties.is_empty() { 0 } else { mind::mods_sum(w, a, b) + mind::mods_sum(w, b, a) };
    500 + chemistry + likeness + warmth + same_culture - age_pen - baggage - green + regard
}

/// A match must be at least this good to become a betrothal.
pub const MATCH_THRESHOLD: i32 = 590;

/// How hard a person is to please: most are easy enough, a few will hardly
/// ever settle (so that some people stay single for life, as in any village).
pub fn choosiness(w: &World, p: PersonId) -> i32 {
    let mut rng = Rng::keyed(w.seed, p.0 as u64, 0, P::CHOOSY);
    if rng.permille(100) {
        150
    } else {
        rng.range(-30, 60)
    }
}

fn seek_partner(w: &mut World, pid: PersonId) {
    let day = w.day;
    let p = w.p(pid);
    let age = p.age_on(day);
    let home = p.home;
    let mut rng = Rng::keyed(w.seed, pid.0 as u64, day as i64, P::COURT);
    // Mostly at home; sometimes in a neighbouring settlement along a route.
    let mut place = home;
    if rng.permille(180) {
        let ns = w.neighbours(home);
        let weights: Vec<u32> = ns.iter().map(|&(_, d)| 7 - d.min(6) as u32).collect();
        if let Some(i) = rng.weighted(&weights) {
            place = ns[i].0;
        }
    }
    let mut best: [(i32, PersonId); 3] = [(i32::MIN, PersonId::NONE); 3];
    for &c in &w.s(place).residents {
        let q = w.p(c);
        if q.sex == p.sex || q.folk != p.folk {
            continue;
        }
        let qage = q.age_on(day);
        if !eligible_single(q, qage, day) {
            continue;
        }
        let gap = if p.sex == Sex::Male { age - qage } else { qage - age };
        if !(-6..=15).contains(&gap) {
            continue;
        }
        let score = match_score(w, pid, c);
        if score > best[2].0 {
            best[2] = (score, c);
            best.sort_by(|x, y| y.0.cmp(&x.0));
        }
    }
    let own = choosiness(w, pid);
    for (score, c) in best {
        if c.is_none() || score < MATCH_THRESHOLD + own {
            break;
        }
        if score < MATCH_THRESHOLD + choosiness(w, c) || w.too_close(pid, c) {
            continue;
        }
        // nobody asks twice at a door that was shut in their face
        let their_head = w.h(w.p(c).household).head;
        if mind::find_mod(w, pid, their_head, Why::Refused).is_some() || mind::find_mod(w, c, w.h(w.p(pid).household).head, Why::Refused).is_some() {
            continue;
        }
        let (m, f) = if w.p(pid).sex == Sex::Male { (pid, c) } else { (c, pid) };
        // The two houses must consent: bad blood between them, or between a
        // head and the suitor, and the match is refused.
        let (regard, sour, why) = mind::house_regard(w, m, f);
        let refuse = regard < 0 && rng.permille(((-regard - 8) * 30).clamp(0, 1000) as u32);
        let class = if regard <= -15 { 0 } else if regard >= 15 { 1 } else { 2 };
        w.tally.courtships[class][0] += 1;
        if refuse {
            let ev = w.ev(EventKind::SuitRefused, w.p(c).home).actor(pid).patient(c).third(sour).sig(2).reason(Reason::Feud).cause(why);
            w.commit(ev);
            return;
        }
        w.tally.courtships[class][1] += 1;
        let both_first = w.p(m).widowed.is_none() && w.p(f).widowed.is_none();
        let trad = w.p(m).traits.traditional as i32 + w.p(f).traits.traditional as i32;
        let playmates = mind::find_mod(w, m, f, Why::Playmate).or_else(|| mind::find_mod(w, f, m, Why::Playmate)).map_or(EventId::NONE, |x| x.ev);
        let reason = if playmates.is_none() && both_first && rng.permille((350 + trad).clamp(50, 800) as u32) { Reason::Arranged } else { Reason::Love };
        let wedding_day = day + 30 + rng.below(75) as i32;
        // two who were inseparable as children: the whole place has seen this coming
        let sig = if playmates.is_some() { 2 } else { 1 };
        let ev = w.ev(EventKind::Betrothed, w.p(f).home).actor(m).patient(f).a(wedding_day).sig(sig).reason(reason).cause(playmates);
        let betrothal = w.commit(ev);
        for (x, y) in [(m, f), (f, m)] {
            let q = w.pm(x);
            q.betrothed = y;
            q.betrothal = betrothal;
            q.wedding_day = wedding_day;
        }
        w.schedule(wedding_day, Scheduled::Wedding(m, f));
        // Between the promise and the day, the two houses must agree on the
        // terms: sometimes they cannot, the likelier the cooler they are.
        let mut drng = Rng::keyed(w.seed, (m.0 as u64) << 32 | f.0 as u64, day as i64, P::DISPUTE);
        if drng.permille((22 + (-regard).max(0) * 12 - regard.max(0) / 4).clamp(4, 600) as u32) {
            let at = day + 6 + drng.below((wedding_day - day - 10).max(1) as u32) as i32;
            w.schedule(at, Scheduled::Dispute(m, f));
        }
        return;
    }
}

// ----- birth --------------------------------------------------------------------------------------------------

fn conceive(w: &mut World, mother: PersonId, age: i32) {
    let day = w.day;
    let p = w.p(mother);
    let father = p.spouse;
    let home = p.home;
    let mut rng = Rng::keyed(w.seed, mother.0 as u64, day as i64, P::CONCEIVE);
    let due = day + 262 + rng.below(14) as i32;
    let twins = rng.permille(13);
    // Death in childbirth is rare; its shadow falls at conception.
    let mut risk = 4;
    if age > 37 {
        risk += 4;
    }
    if p.frailty > 40 || p.health == Health::Frail {
        risk += 4;
    }
    let fatal = rng.permille(risk);
    let ev = w.ev(EventKind::Conceived, home).actor(mother).patient(father).a(due).sig(0);
    let conceived = w.commit(ev);
    w.pm(mother).pregnancy = Some(Pregnancy { due, father, twins, fatal, conceived });
    w.schedule(due, Scheduled::BirthDue(mother));
}

/// A child's traits: a blend of the parents plus keyed noise.
fn inherit(w: &World, child: PersonId, mother: PersonId, father: PersonId) -> (Traits, i8) {
    let mut rng = Rng::keyed(w.seed, child.0 as u64, 0, P::CHILD_TRAITS);
    let m = w.p(mother).traits.as_array();
    let f = if father.is_some() { w.p(father).traits.as_array() } else { m };
    let mut t = [0i8; 6];
    for i in 0..6 {
        let mid = (m[i] as i32 + f[i] as i32) / 2;
        t[i] = (mid * 7 / 10 + rng.bell(0, 28)).clamp(-100, 100) as i8;
    }
    let fm = w.p(mother).frailty as i32;
    let ff = if father.is_some() { w.p(father).frailty as i32 } else { fm };
    let frailty = ((fm + ff) / 2 * 6 / 10 + rng.bell(0, 24)).clamp(-100, 100) as i8;
    (Traits::from_array(t), frailty)
}

/// The due date arrives (from the queue).
pub fn birth_due(w: &mut World, mother: PersonId) {
    let day = w.day;
    if !w.present(mother) {
        return;
    }
    let Some(pg) = w.p(mother).pregnancy else { return };
    if pg.due != day {
        return;
    }
    let (home, hh, house) = {
        let p = w.p(mother);
        (p.home, p.household, p.house)
    };
    let father = pg.father;
    let culture = if father.is_some() { w.p(father).culture } else { w.p(mother).culture };
    let n = if pg.twins { 2 } else { 1 };
    let mut rng = Rng::keyed(w.seed, mother.0 as u64, day as i64, P::BIRTH);
    let mut kids = Vec::new();
    for _ in 0..n {
        let sex = if rng.permille(512) { Sex::Male } else { Sex::Female };
        let id = PersonId::from_ix(w.persons.len());
        let (traits, frailty) = inherit(w, id, mother, father);
        let given = names::name_child(w, id, sex, mother, father, culture, home, house);
        let child = households::create_person(w, NewPerson { given, house, sex, born: day, mother, father, born_in: home, culture, traits, frailty }, hh);
        w.pm(mother).children.push(child);
        if father.is_some() {
            w.pm(father).children.push(child);
        }
        kids.push(child);
    }
    {
        let p = w.pm(mother);
        p.pregnancy = None;
        p.last_birth = day;
    }
    w.sm(home).year_births += n;
    let mut first = EventId::NONE;
    for (k, &child) in kids.iter().enumerate() {
        let (a, b, sig) = if n == 1 {
            (0, -1, 1)
        } else if k == 0 {
            (1, kids[1].0 as i32, 2)
        } else {
            (2, kids[0].0 as i32, 0)
        };
        let ev = w.ev(EventKind::Born, home).actor(child).patient(mother).third(father).a(a).b(b).sig(sig).cause(pg.conceived);
        let id = w.commit(ev);
        if k == 0 {
            first = id;
        }
    }
    if pg.fatal {
        die(w, mother, DeathCause::Childbirth, Reason::Childbirth, [first, EventId::NONE]);
    }
}
