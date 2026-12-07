//! Households: founding, joining, succession, inheritance, orphans, weddings,
//! branching off, migration within the region, arrivals from and departures
//! to the outside world.

use crate::economy;
use crate::events::*;
use crate::ids::*;
use crate::life;
use crate::mind;
use crate::model::*;
use crate::names;
use crate::purposes as P;
use crate::rng::Rng;
use crate::world::{insert_sorted, remove_sorted, World};

// ----- primitives (no events) ----------------------------------------------------------

pub struct NewPerson {
    pub given: String,
    pub house: u16,
    pub sex: Sex,
    pub born: i32,
    pub mother: PersonId,
    pub father: PersonId,
    pub born_in: SettleId,
    pub culture: u8,
    pub traits: Traits,
    pub frailty: i8,
}

/// Create a person inside a household and enter them in the living lists.
pub fn create_person(w: &mut World, np: NewPerson, h: HouseId) -> PersonId {
    let id = PersonId::from_ix(w.persons.len());
    let home = w.h(h).settle;
    w.persons.push(Person {
        id,
        given: np.given,
        house: np.house,
        born_house: np.house,
        sex: np.sex,
        born: np.born,
        died: None,
        death_cause: None,
        left: None,
        mother: np.mother,
        father: np.father,
        spouse: PersonId::NONE,
        betrothed: PersonId::NONE,
        betrothal: EventId::NONE,
        wedding_day: 0,
        widowed: None,
        children: Vec::new(),
        household: h,
        home,
        born_in: np.born_in,
        occupation: Occupation::Child,
        trade: Occupation::Child,
        work_since: 0,
        skill: 0,
        adult: false,
        traits: np.traits,
        frailty: np.frailty,
        health: Health::Well,
        culture: np.culture,
        pregnancy: None,
        last_birth: i32::MIN / 2,
        life: Vec::new(),
        late_spouse: PersonId::NONE,
        byname: String::new(),
        ties: Vec::new(),
        beliefs: Vec::new(),
        memo: None,
        forgot: Vec::new(),
        folk: crate::folk::folk_of_culture(np.culture),
        gift: None,
    });
    insert_sorted(&mut w.hm(h).members, id);
    w.enlist(id);
    names::ensure_distinct(w, id);
    crate::gift::endow(w, id);
    id
}

/// A new, still empty household (the caller attaches the members).
pub fn new_household(w: &mut World, settle: SettleId, head: PersonId, house: u16) -> HouseId {
    let id = HouseId::from_ix(w.households.len());
    let day = w.day;
    w.households.push(Household { id, settle, head, members: Vec::new(), house, wealth: 0, plots: 0, craft: None, founded: day, dissolved: None, burnt: 0, tales: Vec::new(), goods: Vec::new() });
    insert_sorted(&mut w.sm(settle).households, id);
    id
}

pub fn detach(w: &mut World, p: PersonId) {
    let h = w.p(p).household;
    remove_sorted(&mut w.hm(h).members, p);
}

/// Put a (detached) person into a household, moving them between settlements if needed.
pub fn attach(w: &mut World, p: PersonId, h: HouseId) {
    let to = w.h(h).settle;
    let from = w.p(p).home;
    if from != to {
        remove_sorted(&mut w.sm(from).residents, p);
        insert_sorted(&mut w.sm(to).residents, p);
        w.pm(p).home = to;
        names::ensure_distinct(w, p);
    }
    insert_sorted(&mut w.hm(h).members, p);
    w.pm(p).household = h;
}

fn craft_of(p: &Person) -> Option<Occupation> {
    let t = if p.occupation == Occupation::Apprentice || p.occupation == Occupation::Elder { p.trade } else { p.occupation };
    if t.is_craft() {
        Some(t)
    } else {
        None
    }
}

/// Give a farming household land from the settlement's free fields.
fn grant_plots(w: &mut World, h: HouseId, want: i32) {
    let s = w.h(h).settle;
    let farms = w.h(h).members.iter().any(|&m| w.p(m).occupation == Occupation::Farmer);
    if farms {
        let n = economy::free_plots(w, s).min(want).max(0);
        w.hm(h).plots += n as u16;
    }
}

pub fn dissolve(w: &mut World, h: HouseId, last_head: PersonId, reason: Reason, cause: EventId) {
    let day = w.day;
    let (settle, house) = {
        let hh = w.hm(h);
        hh.dissolved = Some(day);
        hh.plots = 0;
        hh.wealth = 0;
        (hh.settle, hh.house)
    };
    remove_sorted(&mut w.sm(settle).households, h);
    let ev = w.ev(EventKind::HouseholdDissolved, settle).actor(last_head).a(h.0 as i32).b(house as i32).reason(reason).cause(cause);
    w.commit(ev);
}

/// Unmarried children under sixteen of `parent` living in the same household.
fn dependents(w: &World, parent: PersonId) -> Vec<PersonId> {
    let day = w.day;
    let h = w.p(parent).household;
    w.p(parent).children.iter().copied().filter(|&c| w.present(c) && w.p(c).household == h && w.p(c).age_on(day) < 16 && w.p(c).spouse.is_none()).collect()
}

/// Who takes an orphan in, and why: (guardian, reason, the dead parent whose
/// friend the guardian was). Nearest kin first, by custom; among kin of the
/// same degree the one who thought best of the dead parent; failing kin, a
/// friend of the dead; failing that, whichever house has room.
fn find_guardian(w: &World, child: PersonId, gone: PersonId) -> Option<(PersonId, Reason, PersonId)> {
    let day = w.day;
    let here = w.p(child).home;
    let fit = |g: PersonId| w.present(g) && w.p(g).age_on(day) >= 18 && !matches!(w.p(g).health, Health::Bedridden { .. });
    let regard = |g: PersonId| mind::mods_sum(w, g, gone) + mind::mods_sum(w, gone, g);
    // nearest kin first: grown siblings, grandparents, uncles and aunts
    let mut tiers: Vec<Vec<PersonId>> = vec![Vec::new(), Vec::new(), Vec::new()];
    tiers[0] = w.siblings(child);
    for par in w.parents(child) {
        if par.is_some() {
            tiers[1].extend(w.parents(par).into_iter().filter(|g| g.is_some()));
            tiers[2].extend(w.siblings(par));
        }
    }
    let best_of = |tier: &Vec<PersonId>, at_home: bool| -> Option<PersonId> {
        let mut c: Vec<PersonId> = tier.iter().copied().filter(|&g| fit(g) && (w.p(g).home == here) == at_home).collect();
        c.sort_by_key(|&g| (regard(g) <= -20, std::cmp::Reverse(regard(g).max(0) / 15), w.p(g).born, g));
        c.first().copied()
    };
    // those who stood close to the dead parent, here at home
    let mut friends: Vec<(i32, PersonId)> = w.p(gone).ties.iter().map(|t| t.who).filter(|&g| fit(g) && w.p(g).home == here && w.p(g).household != w.p(child).household && !w.is_kin(child, g)).map(|g| (mind::mods_sum(w, g, gone).min(mind::mods_sum(w, gone, g) + 10), g)).filter(|x| x.0 >= 15).collect();
    friends.sort_by_key(|&(v, g)| (std::cmp::Reverse(v), g));
    let friend = |at_least: i32| friends.first().filter(|x| x.0 >= at_least).map(|x| x.1);
    // a grown brother or sister, a grandparent in the same place
    for tier in &tiers[..2] {
        if let Some(g) = best_of(tier, true) {
            return Some((g, Reason::Kin, PersonId::NONE));
        }
    }
    // a close friend of the dead, before an uncle or kin a road away: the child stays among its own
    if let Some(g) = friend(25) {
        return Some((g, Reason::Friendship, gone));
    }
    if let Some(g) = best_of(&tiers[2], true) {
        return Some((g, Reason::Kin, PersonId::NONE));
    }
    for tier in &tiers {
        if let Some(g) = best_of(tier, false) {
            return Some((g, Reason::Kin, PersonId::NONE));
        }
    }
    if let Some(g) = friend(15) {
        return Some((g, Reason::Friendship, gone));
    }
    // otherwise a household of the settlement (then anywhere) takes the child in
    let mut rng = Rng::keyed(w.seed, child.0 as u64, w.day as i64, P::GUARDIAN);
    let salt = rng.next_u32() as usize;
    let pick = |s: &Settlement| -> Option<PersonId> {
        let n = s.households.len();
        let mut best: Option<(usize, PersonId)> = None;
        for k in 0..n {
            let h = w.h(s.households[(k + salt) % n]);
            if fit(h.head) && h.id != w.p(child).household {
                let size = h.members.len();
                if best.map_or(true, |(b, _)| size < b) {
                    best = Some((size, h.head));
                }
            }
        }
        best.map(|(_, g)| g)
    };
    pick(w.s(here)).or_else(|| w.settlements.iter().find_map(pick)).map(|g| (g, Reason::Custom, PersonId::NONE))
}

/// The head `gone` has left the household (died, or moved out on marrying):
/// find a successor, or place the orphans, or dissolve the empty house.
pub fn settle_household(w: &mut World, h: HouseId, gone: PersonId, why: Reason, cause: EventId) {
    let died = why == Reason::Death;
    let day = w.day;
    let settle = w.h(h).settle;
    let members = w.h(h).members.clone();
    let (wealth, plots) = (w.h(h).wealth, w.h(h).plots);
    let reason_gone = why;
    if members.is_empty() {
        if died && (wealth > 0 || plots > 0) {
            // an heir living elsewhere: eldest living child, else eldest sibling
            let mut heirs: Vec<PersonId> = w.p(gone).children.iter().copied().filter(|&c| w.present(c)).collect();
            if heirs.is_empty() {
                heirs = w.siblings(gone).into_iter().filter(|&c| w.present(c)).collect();
            }
            heirs.sort_by_key(|&c| (w.p(c).born, c));
            if let Some(&heir) = heirs.first() {
                let hh = w.p(heir).household;
                let same = w.h(hh).settle == settle;
                let got_plots = if same { plots } else { 0 };
                w.hm(hh).wealth += wealth;
                w.hm(hh).plots += got_plots;
                let ev = w.ev(EventKind::Inherited, w.h(hh).settle).actor(heir).patient(gone).a(wealth).b(got_plots as i32).reason(Reason::Inheritance).cause(cause);
                w.commit(ev);
            }
        }
        dissolve(w, h, gone, reason_gone, cause);
        return;
    }
    let adults: Vec<PersonId> = members.iter().copied().filter(|&m| w.p(m).age_on(day) >= 16).collect();
    if adults.is_empty() {
        // Orphans: taken in by kin (nearest living relative in the region),
        // otherwise by a household of the settlement.
        let mut first = true;
        for &child in &members {
            let Some((g, reason, friend_of)) = find_guardian(w, child, gone) else {
                // Nobody left anywhere to take the child in (a dying world): the eldest keeps the house.
                w.hm(h).head = members[0];
                return;
            };
            let gh = w.p(g).household;
            let to = w.h(gh).settle;
            detach(w, child);
            attach(w, child, gh);
            if first {
                w.hm(gh).wealth += wealth;
                if to == settle {
                    w.hm(gh).plots += plots;
                }
                first = false;
            }
            let ev = w.ev(EventKind::TakenIn, to).actor(child).patient(g).third(friend_of).a(settle.0 as i32).b(to.0 as i32).sig(2).reason(reason).cause(cause);
            w.commit(ev);
        }
        dissolve(w, h, gone, reason_gone, cause);
        return;
    }
    // Succession: the spouse, then the eldest grown child, then the eldest grown kin, then the eldest adult.
    let spouse = w.p(gone).spouse;
    let eldest = |c: &mut Vec<PersonId>| {
        c.sort_by_key(|&x| (w.p(x).born, x));
        c.first().copied()
    };
    let mut passed_over = PersonId::NONE;
    let mut favour = EventId::NONE;
    let heir = if died && adults.contains(&spouse) {
        spouse
    } else {
        let mut kids: Vec<PersonId> = adults.iter().copied().filter(|&a| w.p(gone).children.contains(&a)).collect();
        let mut kin: Vec<PersonId> = adults.iter().copied().filter(|&a| w.is_kin(gone, a)).collect();
        let mut all = adults.clone();
        // how the one who is gone looked on each (their own child's spouse counts for the child)
        let regard = |x: PersonId| {
            let sp = w.p(x).spouse;
            mind::mods_sum(w, gone, x) + if sp.is_some() && w.p(sp).household == h { mind::mods_sum(w, gone, sp) } else { 0 }
        };
        match eldest(&mut kids) {
            Some(first) => {
                // by custom the eldest; but a head may name another child over one they had fallen out with
                let best = kids.iter().copied().max_by_key(|&k| (regard(k), std::cmp::Reverse(w.p(k).born), std::cmp::Reverse(k))).unwrap();
                if died && best != first && regard(best) >= regard(first) + 15 {
                    passed_over = first;
                    favour = mind::tie(w, gone, first).and_then(mind::chief_mod).filter(|m| m.v < 0).or_else(|| mind::tie(w, gone, best).and_then(mind::chief_mod)).map_or(EventId::NONE, |m| m.ev);
                    best
                } else {
                    first
                }
            }
            // then the eldest grown kin; then whoever under the roof stood closest to the one who is gone
            None => eldest(&mut kin).unwrap_or_else(|| {
                all.sort_by_key(|&x| (std::cmp::Reverse(regard(x)), w.p(x).born, x));
                all[0]
            }),
        }
    };
    let craft = craft_of(w.p(heir));
    {
        let hh = w.hm(h);
        hh.head = heir;
        if craft.is_some() {
            hh.craft = craft;
        }
    }
    let sig = if economy::wealth_class(w, h) >= 3 || passed_over.is_some() { 2 } else { 1 };
    let reason = if passed_over.is_some() {
        Reason::Favour
    } else if died {
        Reason::Inheritance
    } else {
        Reason::Custom
    };
    let ev = w.ev(EventKind::Inherited, settle).actor(heir).patient(gone).third(passed_over).a(wealth).b(plots as i32).sig(sig).reason(reason).cause(cause).cause(favour);
    w.commit(ev);
}

/// A person living alone gives up their own hearth and joins a relative's household.
/// `avoided`: the child whose roof custom would have chosen, when bad blood kept `p` from it.
pub fn move_in_with(w: &mut World, p: PersonId, host: PersonId, avoided: PersonId) {
    let old = w.p(p).household;
    let target = w.p(host).household;
    let (from, to) = (w.p(p).home, w.h(target).settle);
    let (wealth, plots) = (w.h(old).wealth, w.h(old).plots);
    detach(w, p);
    attach(w, p, target);
    w.hm(target).wealth += wealth;
    if from == to {
        w.hm(target).plots += plots;
    }
    let (reason, why) = if avoided.is_some() {
        let sp = w.p(avoided).spouse;
        let sore = [avoided, sp].into_iter().filter_map(|x| mind::tie(w, p, x).and_then(mind::chief_mod)).filter(|m| m.v < 0).min_by_key(|m| m.v);
        (Reason::Feud, sore.map_or(EventId::NONE, |m| m.ev))
    } else {
        (Reason::Kin, EventId::NONE)
    };
    let ev = w.ev(EventKind::TakenIn, to).actor(p).patient(host).third(avoided).a(from.0 as i32).b(to.0 as i32).reason(reason).cause(why);
    let id = w.commit(ev);
    dissolve(w, old, p, Reason::Kin, id);
}

// ----- weddings ---------------------------------------------------------------------------

/// Move `mover` (with dependent children) into `target`, citing `cause`.
fn join_household(w: &mut World, mover: PersonId, target: HouseId, follow: PersonId, cause: EventId) {
    let old = w.p(mover).household;
    let from = w.p(mover).home;
    let to = w.h(target).settle;
    let was_head = w.h(old).head == mover;
    let deps = dependents(w, mover);
    let n_old = w.h(old).members.len() as i32;
    let moving = 1 + deps.len() as i32;
    // The mover's portion of the old house's goods goes along.
    let portion = if moving >= n_old { w.h(old).wealth } else { w.h(old).wealth * moving / n_old * 6 / 10 };
    w.hm(old).wealth -= portion;
    w.hm(target).wealth += portion;
    detach(w, mover);
    attach(w, mover, target);
    let house = w.h(target).house;
    w.pm(mover).house = house;
    let mut move_ev = EventId::NONE;
    if from != to {
        let ev = w.ev(EventKind::Moved, to).actor(mover).third(follow).a(from.0 as i32).b(to.0 as i32).reason(Reason::Marriage).cause(cause);
        move_ev = w.commit(ev);
    }
    for d in deps {
        detach(w, d);
        attach(w, d, target);
        if from != to {
            let ev = w.ev(EventKind::Moved, to).actor(d).third(mover).a(from.0 as i32).b(to.0 as i32).sig(0).reason(Reason::Kin).cause(move_ev);
            w.commit(ev);
        }
    }
    if was_head {
        settle_household(w, old, mover, Reason::Marriage, cause);
    }
}

/// Between betrothal and wedding the two houses fall out over the terms
/// (from the queue). Often it is patched up; sometimes the wedding is off.
pub fn dispute(w: &mut World, m: PersonId, f: PersonId) {
    if !(w.present(m) && w.present(f) && w.p(m).betrothed == f && w.p(f).betrothed == m) {
        return;
    }
    let (hm, hf) = (w.h(w.p(m).household).head, w.h(w.p(f).household).head);
    if hm == hf || !w.present(hm) || !w.present(hf) {
        return;
    }
    let day = w.day;
    let betrothal = w.p(m).betrothal;
    let wedding_day = w.p(m).wedding_day;
    let mut rng = Rng::keyed(w.seed, (m.0 as u64) << 32 | f.0 as u64, day as i64, P::DISPUTE);
    let before = mind::mods_sum(w, hm, hf).min(mind::mods_sum(w, hf, hm));
    let place = w.p(f).home;
    let ev = w.ev(EventKind::Quarrel, place).actor(hm).patient(hf).a(8).sig(1).reason(if before < 0 { Reason::Feud } else { Reason::Chance }).cause(betrothal);
    let quarrel = w.commit(ev);
    let after = mind::mods_sum(w, hm, hf).min(mind::mods_sum(w, hf, hm));
    let temper = (w.p(hm).traits.kind as i32 + w.p(hf).traits.kind as i32) / 2;
    if !rng.permille((420 - temper * 3 + (-after - 30).max(0) * 8).clamp(120, 900) as u32) {
        return; // they come to terms after all
    }
    // the prouder house breaks it off
    let m_breaks = if hm == m { false } else if hf == f { true } else { w.p(hm).traits.kind < w.p(hf).traits.kind || rng.permille(300) };
    let (breaker, left, head) = if m_breaks { (m, f, hm) } else { (f, m, hf) };
    w.unschedule(wedding_day, Scheduled::Wedding(m, f));
    for x in [m, f] {
        let q = w.pm(x);
        q.betrothed = PersonId::NONE;
        q.betrothal = EventId::NONE;
        q.wedding_day = 0;
    }
    w.tally.called_off += 1;
    let ev = w.ev(EventKind::WeddingCalledOff, place).actor(breaker).patient(left).third(head).sig(2).reason(Reason::Feud).cause(quarrel).cause(betrothal);
    w.commit(ev);
}

/// The wedding day of a betrothed pair (from the queue).
pub fn wedding(w: &mut World, m: PersonId, f: PersonId) {
    if !(w.present(m) && w.present(f) && w.p(m).betrothed == f && w.p(f).betrothed == m) {
        return; // called off earlier (and logged then)
    }
    let betrothal = w.p(m).betrothal;
    let reason = w.log.get(betrothal).map(|e| e.reason).unwrap_or(Reason::Love);
    for x in [m, f] {
        let p = w.pm(x);
        p.betrothed = PersonId::NONE;
        p.betrothal = EventId::NONE;
        p.wedding_day = 0;
        p.widowed = None;
    }
    let (hm, hf) = (w.p(m).household, w.p(f).household);
    let (sm, sf) = (w.p(m).home, w.p(f).home);
    let m_head = w.h(hm).head == m;
    let f_head = w.h(hf).head == f;
    let mut rng = Rng::keyed(w.seed, m.0 as u64, w.day as i64, P::WEDDING);
    // 0 = new household, 1 = wife joins the husband's house, 2 = husband joins the wife's
    let (code, settle) = if m_head {
        (1, sm)
    } else if f_head {
        (2, sf)
    } else {
        let settle = if sm == sf || rng.permille(750) { sm } else { sf };
        if economy::housing_room(w, settle) && rng.permille(700) {
            (0, settle)
        } else {
            // Under one roof with a family: usually his; hers when she has no brother at home.
            let brother_at_home = w.siblings(f).iter().any(|&b| w.p(b).sex == Sex::Male && w.present(b) && w.p(b).household == hf);
            if settle == sf && (sm != sf || (!brother_at_home && rng.permille(350))) {
                (2, sf)
            } else {
                (1, sm)
            }
        }
    };
    w.pm(m).spouse = f;
    w.pm(f).spouse = m;
    w.sm(settle).year_marriages += 1;
    let ev = w.ev(EventKind::Married, settle).actor(m).patient(f).a(code).b(settle.0 as i32).sig(2).reason(reason).cause(betrothal);
    let married = w.commit(ev);
    match code {
        1 => join_household(w, f, hm, m, married),
        2 => join_household(w, m, hf, f, married),
        _ => {
            let house = w.p(m).house;
            let h = new_household(w, settle, m, house);
            for (x, other) in [(m, f), (f, m)] {
                let old = w.p(x).household;
                let from = w.p(x).home;
                let portion = w.h(old).wealth * 15 / 100;
                w.hm(old).wealth -= portion;
                w.hm(h).wealth += portion;
                let deps = dependents(w, x);
                detach(w, x);
                attach(w, x, h);
                let mut move_ev = EventId::NONE;
                if from != settle {
                    let ev = w.ev(EventKind::Moved, settle).actor(x).third(other).a(from.0 as i32).b(settle.0 as i32).reason(Reason::Marriage).cause(married);
                    move_ev = w.commit(ev);
                }
                for d in deps {
                    detach(w, d);
                    attach(w, d, h);
                    if from != settle {
                        let ev = w.ev(EventKind::Moved, settle).actor(d).third(x).a(from.0 as i32).b(settle.0 as i32).sig(0).reason(Reason::Kin).cause(move_ev);
                        w.commit(ev);
                    }
                }
            }
            w.pm(f).house = house;
            let craft = craft_of(w.p(m));
            w.hm(h).craft = craft;
            grant_plots(w, h, 3);
            let ev = w.ev(EventKind::HouseholdFounded, settle).actor(m).patient(f).a(h.0 as i32).reason(Reason::Marriage).cause(married);
            w.commit(ev);
        }
    }
}

/// A married couple living under a relative's roof sets up a hearth of its own.
pub fn branch_off(w: &mut World, m: PersonId) {
    let f = w.p(m).spouse;
    let old = w.p(m).household;
    let settle = w.p(m).home;
    let old_head = w.h(old).head;
    let size = w.h(old).members.len() as i32;
    let house = w.p(m).house;
    let h = new_household(w, settle, m, house);
    let mut movers = vec![m, f];
    for parent in [m, f] {
        for &c in &w.p(parent).children {
            if c != old_head && w.present(c) && w.p(c).household == old && w.p(c).spouse.is_none() && !movers.contains(&c) {
                movers.push(c);
            }
        }
    }
    let portion = w.h(old).wealth * movers.len() as i32 / size.max(1) * 6 / 10;
    w.hm(old).wealth -= portion;
    w.hm(h).wealth += portion;
    for &x in &movers {
        detach(w, x);
        attach(w, x, h);
    }
    w.pm(f).house = house;
    let craft = craft_of(w.p(m));
    w.hm(h).craft = craft;
    grant_plots(w, h, 3);
    if w.h(h).plots == 0 && w.h(old).plots >= 4 && w.h(h).members.iter().any(|&x| w.p(x).occupation == Occupation::Farmer) {
        let share = w.h(old).plots / 3;
        w.hm(old).plots -= share;
        w.hm(h).plots += share;
    }
    let reason = if size >= 7 { Reason::Crowding } else { Reason::Custom };
    let ev = w.ev(EventKind::HouseholdFounded, settle).actor(m).patient(f).third(old_head).a(h.0 as i32).reason(reason);
    w.commit(ev);
}

// ----- migration ------------------------------------------------------------------------------

/// Where someone leaving `from` would go: a settlement within a few days with
/// room (kin there count for much), or `None` when nowhere beckons.
pub fn destination(w: &World, who: PersonId, from: SettleId, rng: &mut Rng) -> Option<(SettleId, PersonId)> {
    let mut best: Option<(i32, SettleId, PersonId)> = None;
    for t in &w.settlements {
        let days = w.travel_days[from.ix()][t.id.ix()] as i32;
        if t.id == from || days > 6 || t.shortage_since.is_some() {
            continue;
        }
        let p = economy::pressure(w, t.id);
        if p >= 880 {
            continue;
        }
        let kin = t.residents.iter().copied().find(|&r| w.is_kin(who, r) && w.p(r).age_on(w.day) >= 18);
        // people mostly stay among their own: a road across a border is a bigger step
        let own = if t.realm == w.s(from).realm { 120 } else { 0 };
        let score = (1000 - p) + t.prosperity as i32 / 4 + if kin.is_some() { 400 } else { 0 } + own - days * 45 + rng.below(160) as i32;
        if best.map_or(true, |(b, _, _)| score > b) {
            best = Some((score, t.id, kin.unwrap_or(PersonId::NONE)));
        }
    }
    best.map(|(_, s, k)| (s, k))
}

/// An unattached person moves to another settlement, or leaves the region.
/// With `Reason::Feud`: `foe` is whom they cannot live beside, `why` the event behind it.
pub fn migrate_single(w: &mut World, p: PersonId, reason: Reason, foe: PersonId, why: EventId) {
    let from = w.p(p).home;
    let old = w.p(p).household;
    let feud = reason == Reason::Feud;
    let cause = if reason == Reason::Shortage { w.s(from).shortage_event } else { why };
    let mut rng = Rng::keyed(w.seed, p.0 as u64, w.day as i64, P::MIGRATE);
    let dest = destination(w, p, from, &mut rng);
    let was_head = w.h(old).head == p;
    let Some((to, kin)) = dest else {
        // Nowhere in the region has room: out into the wider world.
        if (reason == Reason::Work || feud) && !rng.permille(400) {
            return;
        }
        leave_region(w, p, foe, reason, cause, if feud { 2 } else { 1 });
        if was_head {
            settle_household(w, old, p, reason, EventId::NONE);
        }
        return;
    };
    let reason = if kin.is_some() && !feud { Reason::Kin } else { reason };
    let portion = w.h(old).wealth / (w.h(old).members.len() as i32 + 3);
    w.hm(old).wealth -= portion;
    detach(w, p);
    let founded = if kin.is_some() {
        attach(w, p, w.p(kin).household);
        None
    } else if (economy::housing_room(w, to) && rng.permille(350)) || w.s(to).households.is_empty() {
        let house = w.p(p).house;
        let h = new_household(w, to, p, house);
        attach(w, p, h);
        let craft = craft_of(w.p(p));
        w.hm(h).craft = craft;
        grant_plots(w, h, 2);
        Some(h)
    } else {
        // lodge with a household that has room at its table
        let hs = &w.s(to).households;
        let n = hs.len().max(1);
        let start = rng.below(n as u32) as usize;
        let h = (0..n).map(|k| hs[(k + start) % n]).min_by_key(|&h| w.h(h).members.len()).unwrap();
        attach(w, p, h);
        None
    };
    let target = w.p(p).household;
    w.hm(target).wealth += portion;
    let ev = w.ev(EventKind::Moved, to).actor(p).third(if feud { foe } else { kin }).a(from.0 as i32).b(to.0 as i32).sig(if feud { 2 } else { 1 }).reason(reason).cause(cause);
    let moved = w.commit(ev);
    if let Some(h) = founded {
        let ev = w.ev(EventKind::HouseholdFounded, to).actor(p).a(h.0 as i32).sig(0).reason(Reason::Work).cause(moved);
        w.commit(ev);
    }
    if was_head {
        settle_household(w, old, p, reason, moved);
    }
}

/// A whole household moves to another settlement, or leaves the region.
pub fn migrate_family(w: &mut World, head: PersonId, reason: Reason, foe: PersonId, why: EventId) {
    let h = w.p(head).household;
    let from = w.h(h).settle;
    let cause = if reason == Reason::Shortage { w.s(from).shortage_event } else { why };
    let mut rng = Rng::keyed(w.seed, head.0 as u64, w.day as i64, P::FAMILY_MOVE);
    let members = w.h(h).members.clone();
    match destination(w, head, from, &mut rng) {
        Some((to, _)) => {
            remove_sorted(&mut w.sm(from).households, h);
            insert_sorted(&mut w.sm(to).households, h);
            {
                let hh = w.hm(h);
                hh.settle = to;
                hh.plots = 0;
            }
            for &m in &members {
                remove_sorted(&mut w.sm(from).residents, m);
                insert_sorted(&mut w.sm(to).residents, m);
                w.pm(m).home = to;
                names::ensure_distinct(w, m);
            }
            grant_plots(w, h, 3);
            let ev = w.ev(EventKind::Moved, to).actor(head).third(foe).a(from.0 as i32).b(to.0 as i32).sig(2).reason(reason).cause(cause);
            let moved = w.commit(ev);
            for &m in &members {
                if m != head {
                    let ev = w.ev(EventKind::Moved, to).actor(m).third(head).a(from.0 as i32).b(to.0 as i32).sig(0).reason(Reason::Kin).cause(moved);
                    w.commit(ev);
                }
            }
        }
        None => {
            // Only leave the region with everyone fit to travel and nothing pending.
            let free = members.iter().all(|&m| {
                let p = w.p(m);
                p.health.is_up() && p.betrothed.is_none() && p.pregnancy.is_none()
            });
            if !free || (reason != Reason::Shortage && !rng.permille(500)) {
                return;
            }
            let left = leave_region(w, head, foe, reason, cause, 2);
            for &m in &members {
                if m != head {
                    leave_region(w, m, head, Reason::Kin, left, 0);
                }
            }
            dissolve(w, h, head, reason, left);
        }
    }
}

/// Mark a person as gone to the outside world.
pub fn leave_region(w: &mut World, p: PersonId, follow: PersonId, reason: Reason, cause: EventId, sig: u8) -> EventId {
    let day = w.day;
    let home = w.p(p).home;
    let spouse = w.p(p).spouse;
    detach(w, p);
    remove_sorted(&mut w.sm(home).residents, p);
    w.pm(p).left = Some(day);
    // A spouse who stays behind would be a bug elsewhere; families leave together.
    debug_assert!(spouse.is_none() || follow.is_some() || !w.present(spouse) || w.p(spouse).household == w.p(p).household);
    w.pm(p).ties.clear();
    w.pm(p).beliefs.clear();
    let ev = w.ev(EventKind::Left, home).actor(p).third(follow).sig(sig).reason(reason).cause(cause);
    w.commit(ev)
}

/// People arrive from beyond the map: a single adult or a family, generated
/// on arrival (they were unobserved until then). With `trade`, a master
/// invited to fill a vacancy.
pub fn arrive(w: &mut World, s: SettleId, trade: Option<Occupation>, family: bool, reason: Reason) {
    let day = w.day;
    let key = (s.0 as u64) << 8 | trade.map_or(0, |t| t as u64 + 1);
    let mut rng = Rng::keyed(w.seed, key, day as i64, P::IMMIGRANT);
    let culture = if rng.permille(750) || w.s(s).culture == crate::folk::ELF_CULTURE { w.s(s).culture } else { rng.below(3) as u8 };
    let house = names::pick_house(w, &mut rng, culture);
    let invited = trade.is_some();
    let sex = if family || rng.permille(if invited { 750 } else { 550 }) { Sex::Male } else { Sex::Female };
    let age = if invited {
        rng.range(26, 44)
    } else if family {
        rng.range(24, 40)
    } else {
        rng.range(18, 32)
    };
    let occ = trade.unwrap_or_else(|| life::newcomer_trade(w, s, &mut rng));
    let h = new_household(w, s, PersonId::NONE, house);
    let mk = |w: &mut World, rng: &mut Rng, sex: Sex, age: i32, mother: PersonId, father: PersonId| -> PersonId {
        let given = names::pick_given(w, rng, culture, sex, s, house);
        let traits = life::random_traits(rng);
        let frailty = rng.bell(0, 30).clamp(-100, 100) as i8;
        let born = day - age * 360 - rng.below(360) as i32;
        let id = create_person(w, NewPerson { given, house, sex, born, mother, father, born_in: SettleId::NONE, culture, traits, frailty }, h);
        w.pm(id).adult = age >= 16;
        id
    };
    let head = mk(w, &mut rng, sex, age, PersonId::NONE, PersonId::NONE);
    w.hm(h).head = head;
    {
        let skill = if invited { rng.range(55, 85) } else { (25 + (age - 16) * 2 + rng.range(0, 15)).min(80) } as u8;
        let p = w.pm(head);
        p.occupation = occ;
        p.trade = occ;
        p.skill = skill;
        p.work_since = day;
    }
    let mut others: Vec<PersonId> = Vec::new();
    if family {
        let wife_age = (age - rng.range(0, 6)).max(19);
        let wife = mk(w, &mut rng, Sex::Female, wife_age, PersonId::NONE, PersonId::NONE);
        let wocc = life::default_work(w, s);
        {
            let p = w.pm(wife);
            p.occupation = wocc;
            p.trade = wocc;
            p.skill = (20 + (wife_age - 16) * 2).min(70) as u8;
            p.work_since = day;
            p.spouse = head;
        }
        w.pm(head).spouse = wife;
        others.push(wife);
        let mut child_age = (wife_age - 19 - rng.range(0, 3)).min(11);
        let mut n = 0;
        while child_age >= 0 && n < 3 {
            let csex = if rng.permille(500) { Sex::Male } else { Sex::Female };
            let c = mk(w, &mut rng, csex, child_age, wife, head);
            w.pm(wife).children.push(c);
            w.pm(head).children.push(c);
            let born = w.p(c).born;
            let lb = w.p(wife).last_birth.max(born);
            w.pm(wife).last_birth = lb;
            others.push(c);
            child_age -= rng.range(2, 5);
            n += 1;
        }
    }
    w.hm(h).wealth = rng.range(10, 50) * (1 + others.len() as i32) / 2;
    w.hm(h).craft = if occ.is_craft() { Some(occ) } else { None };
    grant_plots(w, h, 3);
    let sig = if family || invited { 2 } else { 1 };
    let ev = w.ev(EventKind::Arrived, s).actor(head).a(occ.code()).b(occ.code()).sig(sig).reason(reason);
    let arrived = w.commit(ev);
    for &o in &others {
        let p = w.p(o);
        let ev = w.ev(EventKind::Arrived, s).actor(o).third(head).a(p.occupation.code()).b(p.trade.code()).sig(0).reason(Reason::Kin).cause(arrived);
        w.commit(ev);
    }
    let spouse = w.p(head).spouse;
    let ev = w.ev(EventKind::HouseholdFounded, s).actor(head).patient(spouse).a(h.0 as i32).sig(0).reason(Reason::Work).cause(arrived);
    w.commit(ev);
}
