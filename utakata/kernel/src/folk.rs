//! Peoples. Humans, and the elves: a people with their own settlement in the
//! old forest, kin and houses, lives of five to seven centuries, few children.
//!
//! A person's *stage* of life (child, of age, in their prime, old) is what the
//! rest of the kernel reckons with; for humans it is their age in years. An
//! elf is a child for forty years, comes of age then, and after that ages one
//! stage-year for every nine. Everything that happens to a person by the year
//! (illness, accident, the decline, courtship, conception, moving away) is
//! reckoned per stage-year for an elf, so an elf meets in six hundred years
//! roughly what a human meets in seventy; and elves bear fewer children than
//! that would give. (Elves leaving their settlement for good is rarer still.)

use crate::ids::*;
use crate::model::*;
use crate::time::*;

pub const HUMAN: u8 = 0;
pub const ELF: u8 = 1;
/// Culture index of the elvish settlement's names and ways.
pub const ELF_CULTURE: u8 = 3;

pub const FOLKS: [&str; 2] = ["人", "エルフ"];

pub fn folk_of_culture(culture: u8) -> u8 {
    if culture == ELF_CULTURE {
        ELF
    } else {
        HUMAN
    }
}

/// Stage of life from years lived.
#[inline]
pub fn stage(folk: u8, years: i32) -> i32 {
    if folk == ELF {
        if years < 40 {
            years * 2 / 5
        } else {
            16 + (years - 40) / 9
        }
    } else {
        years
    }
}

/// Years lived for a stage of life (the inverse, for founders).
pub fn years_for(folk: u8, stage: i32) -> i32 {
    if folk == ELF {
        if stage < 16 {
            stage * 5 / 2
        } else {
            40 + (stage - 16) * 9
        }
    } else {
        stage
    }
}

pub fn stage_age(p: &Person, day: Day) -> i32 {
    p.age_on(day)
}

/// How fast the year's hazards and turns come per day (permille), by folk and stage.
#[inline]
pub fn pace(folk: u8, stage: i32) -> u64 {
    if folk == ELF {
        if stage < 16 {
            400
        } else {
            111
        }
    } else {
        1000
    }
}

/// Elves bear about half the children per stage-year that humans would.
pub fn fertility(folk: u8) -> u64 {
    if folk == ELF {
        500
    } else {
        1000
    }
}

/// Kin of the traveller, by role (index into `Player::kin`).
pub const KIN_ROLES: [&str; 6] = ["母", "父", "姉", "弟", "姪", "幼なじみ"];

pub fn is_elf(w: &crate::world::World, p: PersonId) -> bool {
    w.persons.get(p.ix()).map_or(false, |x| x.folk == ELF)
}

/// The traveller's own people: born in the elves' settlement some four
/// centuries ago into a house that is still there. Their mother, their
/// sister and brother, a niece born while they were away, a friend of their
/// childhood: all living people of the world, who remember them.
pub fn place_kin(w: &mut crate::world::World) {
    use crate::mage::PLAYER;
    let day = w.day;
    let Some(home) = w.settlements.iter().find(|s| s.culture == ELF_CULTURE).map(|s| s.id) else { return };
    w.player.born_in = home;
    let mut rng = crate::rng::Rng::keyed(w.seed, 0, 0, crate::purposes::ELF);
    let elves: Vec<PersonId> = w.s(home).residents.clone();
    // a mother: the eldest woman of the settlement with living children; the
    // traveller is her first-born, older than the children who stayed
    let mother = elves.iter().copied().filter(|&p| w.p(p).sex == Sex::Female && w.p(p).children.iter().any(|&c| w.present(c))).min_by_key(|&p| (w.p(p).born, p));
    let eldest_child = mother.and_then(|m| w.p(m).children.iter().copied().filter(|&c| w.present(c)).min_by_key(|&c| (w.p(c).born, c)));
    let born = match (mother, eldest_child) {
        (Some(m), Some(c)) => (w.p(c).born - (15 + rng.below(40) as i32) * DAYS_PER_YEAR).max(w.p(m).born + 60 * DAYS_PER_YEAR),
        _ => day - (360 + rng.below(80) as i32) * DAYS_PER_YEAR,
    };
    w.player.born = born.min(day - 200 * DAYS_PER_YEAR);
    let mut kin: Vec<(u8, PersonId)> = Vec::new();
    if let Some(m) = mother {
        kin.push((0, m));
        w.player.house = w.p(m).house;
        let f = if w.present(w.p(m).spouse) { w.p(m).spouse } else { PersonId::NONE };
        if w.present(f) && f != m {
            kin.push((1, f));
        }
        let mut ch: Vec<PersonId> = w.p(m).children.iter().copied().filter(|&c| w.present(c)).collect();
        ch.sort_by_key(|&c| (w.p(c).born, c));
        if let Some(&s) = ch.iter().find(|&&c| w.p(c).sex == Sex::Female) {
            kin.push((2, s));
            let mut gk: Vec<PersonId> = w.p(s).children.iter().copied().filter(|&c| w.present(c)).collect();
            gk.sort_by_key(|&c| (std::cmp::Reverse(w.p(c).born), c));
            if let Some(&n) = gk.first() {
                kin.push((4, n));
            }
        }
        if let Some(&b) = ch.iter().rev().find(|&&c| w.p(c).sex == Sex::Male) {
            kin.push((3, b));
        }
    }
    // a friend of the traveller's childhood: an elf born within a few decades of them
    let friend = elves.iter().copied().filter(|&p| !kin.iter().any(|k| k.1 == p) && (w.p(p).born - w.player.born).abs() <= 60 * DAYS_PER_YEAR).min_by_key(|&p| ((w.p(p).born - w.player.born).abs(), p));
    if let Some(f) = friend {
        kin.push((5, f));
    }
    // they last saw the traveller when the traveller left, decades ago
    let left = day - (25 + rng.below(30) as i32) * DAYS_PER_YEAR;
    w.player.left_home = left;
    for &(role, p) in &kin {
        let born = w.p(p).born;
        let first = w.player.born.max(born);
        let m = w.pm(p).memo.get_or_insert_with(|| Box::new(Memo::new(first, 0)));
        m.first = first;
        m.last = left.max(first);
        m.named = true;
        m.meetings = 60;
        m.regard = if role == 5 { 50 } else { 70 };
        m.awe = 10;
        crate::world::insert_sorted(&mut w.player.met, p);
    }
    w.player.kin = kin;
    let _ = PLAYER;
}

/// Before play the traveller has passed through the world many times. The
/// last time through a human village was some sixty years ago; a child who
/// was there then is old now, and remembers.
pub fn past_visit(w: &mut crate::world::World) {
    let day = w.day;
    let here = w.player.loc;
    let mut rng = crate::rng::Rng::keyed(w.seed, 0, 0, crate::purposes::PAST);
    let ago = 55 + rng.below(15) as i32;
    let then = day - ago * DAYS_PER_YEAR;
    // a village other than this one, within a few days
    let mut places: Vec<SettleId> = w.settlements.iter().filter(|s| s.culture != ELF_CULTURE && s.id != here && s.kind == SettleKind::Village && w.travel_days[here.ix()][s.id.ix()] <= 6).map(|s| s.id).collect();
    places.sort_by_key(|&s| (w.travel_days[here.ix()][s.ix()], s));
    let Some(&s) = places.first() else { return };
    let olds: Vec<PersonId> = w.s(s).residents.iter().copied().filter(|&p| {
        let born = w.p(p).born;
        let age_then = (then - born) / DAYS_PER_YEAR;
        (7..=14).contains(&age_then) && w.p(p).folk == HUMAN && w.p(p).born_in == s
    }).collect();
    for (i, &p) in olds.iter().take(2).enumerate() {
        let m = w.pm(p).memo.get_or_insert_with(|| Box::new(Memo::new(then, 0)));
        m.first = then;
        m.last = then + 20;
        m.named = i == 0;
        m.meetings = 3;
        m.regard = 40;
        m.awe = 35;
        crate::world::insert_sorted(&mut w.player.met, p);
    }
}
