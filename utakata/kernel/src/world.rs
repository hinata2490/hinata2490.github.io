//! The world: all state in one plain struct, the single writer of the event
//! log (`commit`), the dated queue, and the day step.

use crate::events::*;
use crate::ids::*;
use crate::model::*;
use crate::purposes as P;
use crate::rng::Rng;
use crate::time::*;
use crate::{economy, households, life, lore, mind};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Years of history simulated before play starts.
pub const PREROLL_YEARS: i32 = 150;
/// Displayed year = `year_of(day) + ERA_OFFSET` (the founders came in the year 301 of the era).
pub const ERA_OFFSET: i32 = 301;
/// A week is six days: every person has one life tick per week.
pub const WEEK: i32 = 6;

/// Running counts of decisions that ties took part in. Not saved, never read
/// by the simulation: the behavioural tests and the soak report read them.
#[derive(Clone, Debug, Default)]
pub struct Tally {
    /// Courtships that came to the question of consent, by how the two houses
    /// stood (0 at odds, 1 on good terms, 2 nothing between them): [asked, betrothed].
    pub courtships: [[u32; 2]; 3],
    pub called_off: u32,
    /// Times a helper was chosen; how often they already thought well of the
    /// one in need; candidates looked at, and how many of those thought well.
    pub help_picks: u32,
    pub help_warm: u32,
    pub help_cands: u32,
    pub help_cands_warm: u32,
    /// Opinion modifiers written, by `Why` (index = position in `Why::ALL`).
    pub why: [u32; 20],
    /// Retellings that changed a story, by `VarOp` (index = position in `VarOp::ALL`).
    pub ops: [u32; 6],
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct World {
    pub seed: u64,
    pub day: Day,
    pub play_start: Day,
    pub persons: Vec<Person>,
    pub households: Vec<Household>,
    pub settlements: Vec<Settlement>,
    pub routes: Vec<Route>,
    pub realms: Vec<Realm>,
    pub cultures: Vec<Culture>,
    pub house_names: Vec<String>,
    /// Shortest travel time in days between settlements (`[a][b]`).
    pub travel_days: Vec<Vec<u8>>,
    pub log: EventLog,
    /// Fated ends of arcs and the public calendar, by day.
    pub queue: BTreeMap<Day, Vec<Scheduled>>,
    /// Living residents by life-tick phase (`id % 6`), ascending ids.
    pub phase: Vec<Vec<PersonId>>,
    pub player: Player,
    #[serde(default)]
    pub laws: Laws,
    #[serde(default)]
    pub substances: Vec<Substance>,
    /// Named workings people know (taught, watched, lost).
    #[serde(default)]
    pub workings: Vec<Working>,
    /// The powers behind the shrines.
    #[serde(default)]
    pub powers: Vec<Power>,
    #[serde(skip)]
    pub tally: Tally,
}

impl World {
    // ----- plain accessors ---------------------------------------------------

    #[inline]
    pub fn p(&self, id: PersonId) -> &Person {
        &self.persons[id.ix()]
    }
    #[inline]
    pub fn pm(&mut self, id: PersonId) -> &mut Person {
        &mut self.persons[id.ix()]
    }
    #[inline]
    pub fn h(&self, id: HouseId) -> &Household {
        &self.households[id.ix()]
    }
    #[inline]
    pub fn hm(&mut self, id: HouseId) -> &mut Household {
        &mut self.households[id.ix()]
    }
    #[inline]
    pub fn s(&self, id: SettleId) -> &Settlement {
        &self.settlements[id.ix()]
    }
    #[inline]
    pub fn sm(&mut self, id: SettleId) -> &mut Settlement {
        &mut self.settlements[id.ix()]
    }
    /// Alive and in the region.
    #[inline]
    pub fn present(&self, id: PersonId) -> bool {
        // (an id with no record behind it — `lore::UNKNOWN_TRAVELLER` — is nobody present)
        self.persons.get(id.ix()).map_or(false, |p| p.present())
    }
    /// Age in whole years today (or at death).
    pub fn age(&self, id: PersonId) -> i32 {
        let p = self.p(id);
        p.age_on(p.died.unwrap_or(self.day))
    }
    pub fn pop(&self, s: SettleId) -> i32 {
        self.s(s).residents.len() as i32
    }
    pub fn population(&self) -> i32 {
        self.settlements.iter().map(|s| s.residents.len() as i32).sum()
    }
    /// Displayed year of the era for a day.
    pub fn era_year(day: Day) -> i32 {
        year_of(day) + ERA_OFFSET
    }

    // ----- the single writer of history -------------------------------------------

    /// A blank event dated today.
    pub fn ev(&self, kind: EventKind, place: SettleId) -> Event {
        Event::new(kind, self.day, place)
    }

    /// The ONLY way to append to the log: assigns the id, checks the causes,
    /// picks a time of day, notes who saw it, appends, and pushes the id onto
    /// the life trace of everyone taking part. Then those who know of it at
    /// once make of it what they will (`mind::react`), the place takes it into
    /// its lore if it is worth telling (`lore::note`), and somebody who has
    /// just moved tells the news of where they came from.
    pub fn commit(&mut self, mut ev: Event) -> EventId {
        let id = EventId::from_ix(self.log.events.len());
        ev.id = id;
        assert!(ev.day == self.day, "events are dated today");
        for c in ev.causes {
            if c.is_some() {
                let cause = self.log.get(c).expect("cause must exist");
                assert!(cause.day <= ev.day, "cause later than effect");
            }
        }
        if ev.slot == SLOT_AUTO {
            ev.slot = default_slot(self.seed, &ev);
        }
        let rarity = lore::rarity(self, &ev);
        lore::promote(self, &mut ev, rarity);
        if ev.witnesses.is_empty() {
            ev.witnesses = mind::witnesses_for(self, &ev, id.ix());
        }
        let people = [ev.actor, ev.patient, ev.third];
        for (i, &p) in people.iter().enumerate() {
            if p.is_some() && p.ix() < self.persons.len() && !people[..i].contains(&p) {
                self.persons[p.ix()].life.push(id);
            }
        }
        let moved = if ev.kind == EventKind::Moved && ev.sig >= 1 && ev.a >= 0 { Some((ev.actor, SettleId(ev.a as u16), ev.place)) } else { None };
        self.log.push(ev);
        mind::react(self, id);
        lore::note(self, id, rarity);
        if let Some((who, from, to)) = moved {
            lore::mover_brings(self, who, from, to);
        }
        id
    }

    // ----- the dated queue ----------------------------------------------------------

    pub fn schedule(&mut self, day: Day, item: Scheduled) {
        assert!(day > self.day, "the queue only holds the future");
        self.queue.entry(day).or_default().push(item);
    }

    /// Remove a pending item (when what it waited for can no longer happen).
    pub fn unschedule(&mut self, day: Day, item: Scheduled) {
        if let Some(items) = self.queue.get_mut(&day) {
            items.retain(|&it| it != item);
            if items.is_empty() {
                self.queue.remove(&day);
            }
        }
    }

    fn run_queue(&mut self) {
        if let Some(items) = self.queue.remove(&self.day) {
            for item in items {
                match item {
                    Scheduled::IllnessEnds(p) => life::illness_ends(self, p),
                    Scheduled::TakesToBed(p) => life::takes_to_bed(self, p),
                    Scheduled::DeclineEnds(p) => life::decline_ends(self, p),
                    Scheduled::BirthDue(m) => life::birth_due(self, m),
                    Scheduled::Wedding(m, f) => households::wedding(self, m, f),
                    Scheduled::Funeral(p) => life::funeral(self, p),
                    Scheduled::WeatherShows(s) => economy::weather_shows(self, s),
                    Scheduled::WinterBites(s) => economy::winter_bites(self, s),
                    Scheduled::Fire(s) => economy::fire(self, s),
                    Scheduled::TripOut(home, dest, kind) => lore::trip_out(self, home, dest, kind),
                    Scheduled::TripBack(c, home, from) => lore::trip_back(self, c, home, from),
                    Scheduled::KinVisit(s) => lore::kin_visit(self, s),
                    Scheduled::VisitArrives(v, host) => lore::visit_arrives(self, v, host),
                    Scheduled::Outbreak(s) => lore::outbreak(self, s),
                    Scheduled::EpidemicEnds(s) => lore::epidemic_ends(self, s),
                    Scheduled::RoadReopens(s) => lore::road_reopens(self, s),
                    Scheduled::Dispute(m, f) => households::dispute(self, m, f),
                }
            }
        }
    }

    // ----- time -------------------------------------------------------------------------

    /// Advance exactly one day. The same code runs in pre-roll, in play and in
    /// a hundred-year skip: there are no level-of-detail tiers.
    pub fn step_day(&mut self) {
        self.day += 1;
        let doy = day_of_year(self.day);
        if doy == 0 {
            economy::new_year(self);
        }
        economy::daily(self);
        self.run_queue();
        crate::mage::daily(self);
        crate::gift::daily(self);
        crate::powers::daily(self);
        self.tick_people();
        if doy == DAYS_PER_YEAR - 1 {
            economy::year_end(self);
        }
    }

    /// Days pass. A new day begins in the morning, and whatever was being said is over.
    pub fn step(&mut self, days: i32) {
        for _ in 0..days {
            self.step_day();
        }
        if days > 0 {
            self.player.slot = 0;
            self.player.conv = None;
        }
    }

    /// Person `p` has a life tick on day `d` iff `(d + p.id) % 6 == 0`.
    fn tick_people(&mut self) {
        let b = ((WEEK - self.day.rem_euclid(WEEK)) % WEEK) as usize;
        let mut ids = std::mem::take(&mut self.phase[b]);
        for &pid in &ids {
            if self.persons[pid.ix()].present() {
                life::life_tick(self, pid);
                if self.persons[pid.ix()].present() {
                    mind::social_tick(self, pid);
                }
            }
        }
        ids.retain(|&pid| self.persons[pid.ix()].present());
        // People who appeared during the tick have larger ids: order stays ascending.
        ids.append(&mut self.phase[b]);
        self.phase[b] = ids;
    }

    /// Register a newly created person in the living lists.
    pub fn enlist(&mut self, pid: PersonId) {
        let home = self.p(pid).home;
        self.phase[pid.ix() % WEEK as usize].push(pid);
        insert_sorted(&mut self.sm(home).residents, pid);
    }

    // ----- kinship ------------------------------------------------------------------------

    pub fn parents(&self, p: PersonId) -> [PersonId; 2] {
        let x = self.p(p);
        [x.mother, x.father]
    }

    fn grandparents(&self, p: PersonId) -> [PersonId; 4] {
        let mut out = [PersonId::NONE; 4];
        for (i, par) in self.parents(p).into_iter().enumerate() {
            if par.is_some() {
                let gp = self.parents(par);
                out[i * 2] = gp[0];
                out[i * 2 + 1] = gp[1];
            }
        }
        out
    }

    /// Prohibited degrees: ancestors/descendants (to great-grandparents),
    /// siblings and half-siblings, uncles/aunts, first cousins.
    pub fn too_close(&self, a: PersonId, b: PersonId) -> bool {
        if a == b {
            return true;
        }
        let (pa, pb) = (self.parents(a), self.parents(b));
        let (ga, gb) = (self.grandparents(a), self.grandparents(b));
        let near_a: Vec<PersonId> = pa.iter().chain(ga.iter()).copied().filter(|x| x.is_some()).collect();
        let near_b: Vec<PersonId> = pb.iter().chain(gb.iter()).copied().filter(|x| x.is_some()).collect();
        if near_a.contains(&b) || near_b.contains(&a) {
            return true;
        }
        if near_a.iter().any(|x| near_b.contains(x)) {
            return true;
        }
        // great-grandparents
        let great = |gs: &[PersonId; 4], who: PersonId| gs.iter().any(|&g| g.is_some() && self.parents(g).contains(&who));
        great(&ga, b) || great(&gb, a)
    }

    pub fn siblings(&self, p: PersonId) -> Vec<PersonId> {
        let mut out = Vec::new();
        for par in self.parents(p) {
            if par.is_some() {
                for &c in &self.p(par).children {
                    if c != p && !out.contains(&c) {
                        out.push(c);
                    }
                }
            }
        }
        out.sort_unstable();
        out
    }

    /// Whether `who` is close family of `of` (parent, child, sibling, grandparent,
    /// grandchild, uncle/aunt, nephew/niece).
    pub fn is_kin(&self, of: PersonId, who: PersonId) -> bool {
        if of == who || who.is_none() {
            return false;
        }
        let po = self.parents(of);
        let pw = self.parents(who);
        if po.contains(&who) || pw.contains(&of) {
            return true;
        }
        if po.iter().any(|&x| x.is_some() && pw.contains(&x)) {
            return true;
        }
        let go = self.grandparents(of);
        let gw = self.grandparents(who);
        go.contains(&who) || gw.contains(&of) || po.iter().any(|&x| x.is_some() && gw.contains(&x)) || pw.iter().any(|&x| x.is_some() && go.contains(&x))
    }

    /// Whether a pregnancy is common knowledge by now (about four months in).
    pub fn showing(&self, pg: &Pregnancy) -> bool {
        self.log.get(pg.conceived).map_or(true, |e| self.day - e.day >= 120)
    }

    pub fn house_name(&self, ix: u16) -> &str {
        self.house_names.get(ix as usize).map(|s| s.as_str()).unwrap_or("")
    }

    /// Route neighbours of a settlement with travel days, ascending by id.
    pub fn neighbours(&self, s: SettleId) -> Vec<(SettleId, u8)> {
        let mut out: Vec<(SettleId, u8)> = Vec::new();
        for r in &self.routes {
            if r.a == s {
                out.push((r.b, r.days));
            } else if r.b == s {
                out.push((r.a, r.days));
            }
        }
        out.sort_unstable();
        out
    }

    /// Rebuild what is not saved (query indexes).
    pub fn after_load(&mut self) {
        let n = self.settlements.len();
        self.log.rebuild_indexes(n);
    }
}

/// A plausible time of day per kind, keyed so that it is stable.
/// The part of the day a hailstorm over `s` on `day` falls in, when nothing
/// else set it: 0 morning, 1 midday, 2 evening. Hail comes out of the heat
/// that builds through the day, so midday and evening are likelier.
pub fn hail_slot_of(seed: u64, s: SettleId, day: Day) -> u8 {
    [0, 1, 1, 1, 2, 2][Rng::keyed(seed, s.0 as u64, day as i64, P::HAIL_SLOT).below(6) as usize]
}

fn default_slot(seed: u64, ev: &Event) -> u8 {
    use EventKind::*;
    let r = Rng::keyed(seed, ev.id.0 as u64, ev.day as i64, P::EVENT_SLOT).below(100);
    let pick = |w: [u32; 4]| -> u8 {
        let mut acc = 0;
        for (i, &x) in w.iter().enumerate() {
            acc += x;
            if r < acc {
                return i as u8;
            }
        }
        3
    };
    match ev.kind {
        Born | Died => pick([25, 15, 20, 40]),
        Hail => hail_slot_of(seed, ev.place, ev.day),
        Funeral | Harvest | Cleared | Moved | Left | TookUpWork => pick([55, 35, 10, 0]),
        Married | CameOfAge | Betrothed | FinishedApprenticeship | Arrived => pick([10, 55, 35, 0]),
        FellIll | TookToBed | Recovered | BeganToFail => pick([35, 20, 30, 15]),
        Fire | Flood => pick([10, 10, 30, 50]),
        Visited | KinVisit | Reconciled | WordCame => pick([15, 40, 40, 5]),
        Gift | Taught | Inseparable | SuitRefused => pick([20, 50, 30, 0]),
        LentHand | MerchantCame | RoadClosed | RoadReopened => pick([60, 35, 5, 0]),
        Quarrel => pick([25, 35, 35, 5]),
        Frost => 0,
        _ => pick([40, 40, 20, 0]),
    }
}

pub fn insert_sorted<T: Ord + Copy>(v: &mut Vec<T>, x: T) {
    if let Err(i) = v.binary_search(&x) {
        v.insert(i, x);
    }
}

pub fn remove_sorted<T: Ord + Copy>(v: &mut Vec<T>, x: T) {
    if let Ok(i) = v.binary_search(&x) {
        v.remove(i);
    }
}
