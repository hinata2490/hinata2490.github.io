//! Compositional magic.
//!
//! A working is `operation x quantity x scope x duration` (+ power, + the share
//! of many it falls on). One interpreter (`effects`) turns any composition into
//! concrete changes of kernel state; nothing is a special case.
//!
//! * Mana is the cost. It lives in the caster (a reserve that comes back over
//!   days) and in the land (a level per place that large workings draw down and
//!   that comes back slowly). Water, fire, warmth, growth and matter can be made
//!   from mana; `move` is cheaper and really takes from somewhere else.
//! * The true laws are world state (`World::laws`: a global table and local
//!   overrides). The mage holds a theory of them (`Player::theory`); previews
//!   are computed from the theory and can be wrong.
//! * A working that does not hold is still cast. The world never says why: the
//!   caster sees only what happened (nothing; the mana went out and touched
//!   nothing; it guttered as the caster ran dry; it formed and came apart; it
//!   landed elsewhere; it struck back). Which of these happens follows from the
//!   true cause, which is kept only in the omniscient `Observation::truth`.
//! * Some things are beyond mortal craft (the star, time, the dead and the
//!   thread of age, the order of the laws). Only a power that holds the domain
//!   can lend it (`Dispensation`); none are built yet.
//! * Matter is a bundle of properties; a working can make a substance the world
//!   never had, which people then name, work, price, sell and hand on.

use crate::events::*;
use crate::ids::*;
use crate::mage::{self, PLAYER, SHRINE};
use crate::mind;
use crate::model::*;
use crate::names;
use crate::purposes as P;
use crate::rng::{hash4, Rng};
use crate::time::*;
use crate::world::World;

// ----- the space of workings -----------------------------------------------------------------------

pub const Q_WATER: u8 = 0;
pub const Q_FIRE: u8 = 1;
pub const Q_WARMTH: u8 = 2;
pub const Q_GROWTH: u8 = 3;
pub const Q_LIFE: u8 = 4;
pub const Q_FEVER: u8 = 5;
pub const Q_MATTER: u8 = 6;
pub const Q_MEMORY: u8 = 7;
pub const Q_FEELING: u8 = 8;
pub const Q_GROUND: u8 = 9;
pub const Q_MANA: u8 = 10;
pub const Q_STAR: u8 = 11;
pub const Q_TIME: u8 = 12;
pub const QN: usize = 13;

/// (key, name)
pub const QUANTITIES: [(&str, &str); QN] = [
    ("water", "水"),
    ("fire", "火"),
    ("warmth", "温み"),
    ("growth", "実り"),
    ("life", "命"),
    ("fever", "病"),
    ("matter", "物"),
    ("memory", "記憶"),
    ("feeling", "心"),
    ("ground", "大地"),
    ("mana", "気"),
    ("star", "星"),
    ("time", "時"),
];

pub const O_KNOW: u8 = 0;
pub const O_ADD: u8 = 1;
pub const O_REMOVE: u8 = 2;
pub const O_MOVE: u8 = 3;
pub const O_HOLD: u8 = 4;
pub const O_CHANGE: u8 = 5;

pub const OPS: [(&str, &str); 6] = [("know", "知る"), ("add", "生む"), ("remove", "除く"), ("move", "移す"), ("hold", "留める"), ("change", "変える")];

pub const S_THING: u8 = 0;
pub const S_PERSON: u8 = 1;
pub const S_HOUSE: u8 = 2;
pub const S_PLACE: u8 = 3;
pub const S_REGION: u8 = 4;

pub const SCOPES: [(&str, &str); 5] = [("thing", "物ひとつ"), ("person", "ひとり"), ("house", "一軒"), ("place", "土地ひとつ"), ("region", "一帯")];

pub const D_INSTANT: u8 = 0;
pub const D_DAY: u8 = 1;
pub const D_SEASON: u8 = 2;
pub const D_YEAR: u8 = 3;
pub const D_LASTING: u8 = 4;

/// (key, name, days)
pub const DURATIONS: [(&str, &str, i32); 5] = [("instant", "いま", 0), ("day", "一日", 1), ("season", "ひと季節", 90), ("year", "一年", 360), ("lasting", "長く", 3600)];

pub const POWERS: [(&str, &str); 3] = [("faint", "かすかに"), ("firm", "しっかりと"), ("overwhelming", "圧倒的に")];

/// Domains beyond mortal craft, held by powers (none built yet): (key, name).
pub const DOMAINS: [(&str, &str); 4] = [("star", "星"), ("time", "時"), ("death", "死"), ("order", "理")];
pub const DOM_STAR: u8 = 0;
pub const DOM_TIME: u8 = 1;
pub const DOM_DEATH: u8 = 2;
pub const DOM_ORDER: u8 = 3;

/// What a power may take for a dispensation: (key, name).
pub const PRICES: [(&str, &str); 3] = [("mana_max", "器の一部"), ("years", "仕える年月"), ("memory", "ひとつの記憶")];

/// Natural substances the world always had: (word, props).
/// props: [density, hardness, lustre, colour, melting ease, corrosion resistance, workability, abundance]
/// colour: 0 grey 1 white 2 black 3 red 4 yellow 5 green 6 blue 7 clear 8 brown
pub const NATURAL: [(&str, [u8; 8]); 6] = [
    ("木", [15, 20, 5, 8, 0, 25, 80, 95]),
    ("石", [50, 70, 10, 0, 5, 90, 20, 95]),
    ("鉄", [75, 75, 40, 2, 25, 20, 55, 60]),
    ("銅", [85, 45, 60, 3, 45, 55, 80, 40]),
    ("塩", [20, 10, 20, 1, 30, 5, 30, 70]),
    ("粘土", [30, 10, 0, 8, 60, 60, 95, 90]),
];

pub const COLOURS: [&str; 9] = ["灰色", "白", "黒", "赤", "黄色", "緑", "青", "透き通った色", "茶色"];

pub fn qkey(q: u8) -> &'static str {
    QUANTITIES.get(q as usize).map_or("water", |x| x.0)
}
pub fn qname(q: u8) -> &'static str {
    QUANTITIES.get(q as usize).map_or("水", |x| x.1)
}
fn find(keys: &[(&str, &str)], k: &str) -> Option<u8> {
    keys.iter().position(|x| x.0 == k).map(|i| i as u8)
}
pub fn q_by_key(k: &str) -> Option<u8> {
    find(&QUANTITIES, k)
}
pub fn op_by_key(k: &str) -> Option<u8> {
    find(&OPS, k)
}
pub fn scope_by_key(k: &str) -> Option<u8> {
    find(&SCOPES, k)
}
pub fn dur_by_key(k: &str) -> Option<u8> {
    DURATIONS.iter().position(|x| x.0 == k).map(|i| i as u8)
}
pub fn power_by_key(k: &str) -> Option<u8> {
    find(&POWERS, k).map(|i| i + 1)
}

impl Comp {
    pub fn new(op: u8, quantity: u8, scope: u8, duration: u8, power: u8) -> Comp {
        Comp { op, quantity, scope, duration, power: power.clamp(1, 3), share: 0 }
    }
    pub fn share(mut self, s: u8) -> Comp {
        self.share = s.min(100);
        self
    }
    /// 23 bits: op 3, quantity 4, scope 3, duration 3, power 2, share 7.
    pub fn pack(self) -> i32 {
        self.op as i32 | (self.quantity as i32) << 3 | (self.scope as i32) << 7 | (self.duration as i32) << 10 | (self.power as i32) << 13 | ((self.share.min(100)) as i32) << 15
    }
    pub fn unpack(x: i32) -> Comp {
        Comp { op: (x & 7) as u8, quantity: ((x >> 3) & 15) as u8, scope: ((x >> 7) & 7) as u8, duration: ((x >> 10) & 7) as u8, power: (((x >> 13) & 3) as u8).max(1), share: ((x >> 15) & 127) as u8 }
    }
    pub fn valid(&self) -> bool {
        (self.op as usize) < OPS.len() && (self.quantity as usize) < QN && (self.scope as usize) < SCOPES.len() && (self.duration as usize) < DURATIONS.len() && (1..=3).contains(&self.power) && self.share <= 100
    }
    pub fn person_level(&self) -> bool {
        matches!(self.scope, S_THING | S_PERSON | S_HOUSE)
    }
}

/// 「水を・生む・土地ひとつ・ひと季節・しっかりと」
pub fn comp_words(c: &Comp) -> String {
    let share = if c.share > 0 && c.share < 100 { format!("・{}割", (c.share as i32 + 5) / 10) } else { String::new() };
    format!("{}を{}・{}・{}・{}{share}", qname(c.quantity), OPS[c.op as usize].1, SCOPES[c.scope as usize].1, DURATIONS[c.duration as usize].1, POWERS[(c.power - 1) as usize].1)
}

// ----- the laws --------------------------------------------------------------------------------------

/// The laws as they truly are, everywhere unless a place says otherwise.
pub fn actual_law() -> LawParams {
    LawParams {
        // tenths of a hundredth of a unit (see `cost_under` and docs/mana.md)
        base: vec![167, 70, 33, 167, 1100, 1500, 30, 200, 120, 600, 30, 3000, 9000],
        scope: [1, 3, 15, 300, 16_000],
        dur: [1, 2, 13, 30, 100],
        power: [1, 3, 9],
        op: [10, 1000, 700, 250, 500, 1500],
        season: [90, 115, 100, 95],
        grip: (1u32 << QN) - 1 & !(1 << Q_STAR) & !(1 << Q_TIME),
        regen_self: crate::mana::VESSEL_DAILY as u16,
        regen_land: 20,
        draw: 500,
    }
}

/// What a learned mage believes when play begins: the same, except that
/// costs are thought not to change with the season.
pub fn first_theory() -> LawParams {
    LawParams { season: [100; 4], ..actual_law() }
}

impl Default for LawParams {
    fn default() -> Self {
        actual_law()
    }
}

/// The true law at a place today.
pub fn law_at(w: &World, s: SettleId) -> &LawParams {
    w.laws.local.iter().find(|l| l.place == s && (l.until == 0 || l.until >= w.day)).map_or(&w.laws.global, |l| &l.params)
}

/// The law at a place as the mage believes it.
pub fn theory_at(w: &World, s: SettleId) -> &LawParams {
    w.player.theory_local.iter().find(|l| l.0 == s).map_or(&w.player.theory, |l| &l.1)
}

pub fn law_gripped(l: &LawParams, q: u8) -> bool {
    gripped(l, q)
}

fn gripped(l: &LawParams, q: u8) -> bool {
    l.grip & (1 << q) != 0
}

/// Before play: the land's mana, the substances the world always had, and the
/// one place where the laws are otherwise for no reason anyone living knows.
pub fn seed_world(w: &mut World) {
    w.laws = Laws { global: actual_law(), local: Vec::new() };
    crate::mana::seed_land(w);
    w.substances = NATURAL.iter().map(|(n, p)| Substance { name: n.to_string(), props: *p, made: EventId::NONE, place: SettleId::NONE, price: 0, worked: 1, steps: 0 }).collect();
    if !w.settlements.is_empty() {
        let mut rng = Rng::keyed(w.seed, 0, 0, P::ANOMALY);
        let s = SettleId::from_ix(rng.below(w.settlements.len() as u32) as usize);
        // here mana does not take hold of fire, and the land fills four times as fast
        let mut params = actual_law();
        params.grip &= !(1 << Q_FIRE);
        params.regen_land *= 4;
        w.laws.local.push(LocalLaw { place: s, params, until: 0 });
    }
}

/// The place where the laws are otherwise (for tests and the developer view).
pub fn anomaly(w: &World) -> Option<SettleId> {
    w.laws.local.iter().find(|l| l.until == 0).map(|l| l.place)
}

// ----- understanding ---------------------------------------------------------------------------------

pub const T_SCALE: u8 = 20;
pub const T_PRECISION: u8 = 21;
/// Operations as study topics: `T_OP + op` (clear of the quantity codes).
pub const T_OP: u8 = 30;

/// Study topics: quantities, operations (`T_OP + op`), scale, precision.
pub fn topic_by_key(k: &str) -> Option<u8> {
    if let Some(q) = q_by_key(k) {
        return Some(q);
    }
    if let Some(o) = op_by_key(k) {
        return Some(T_OP + o);
    }
    match k {
        "scale" => Some(T_SCALE),
        "precision" => Some(T_PRECISION),
        _ => None,
    }
}

pub fn topic_key(t: u8) -> &'static str {
    match t {
        T_SCALE => "scale",
        T_PRECISION => "precision",
        30..=35 => OPS[(t - T_OP) as usize].0,
        q => qkey(q),
    }
}

pub fn topic_name(t: u8) -> &'static str {
    match t {
        T_SCALE => "大きさ",
        T_PRECISION => "細やかさ",
        30..=35 => OPS[(t - T_OP) as usize].1,
        q => qname(q),
    }
}

fn level(points: u16) -> u8 {
    (points / 1000).min(5) as u8
}

pub fn grasp_of(g: &Grasp, topic: u8) -> u8 {
    match topic {
        T_SCALE => level(g.scale),
        T_PRECISION => level(g.precision),
        30..=35 => level(*g.op.get((topic - T_OP) as usize).unwrap_or(&0)),
        q => level(*g.quantity.get(q as usize).unwrap_or(&0)),
    }
}

fn points_mut(g: &mut Grasp, topic: u8) -> &mut u16 {
    match topic {
        T_SCALE => &mut g.scale,
        T_PRECISION => &mut g.precision,
        30..=35 => &mut g.op[(topic - T_OP) as usize],
        q => &mut g.quantity[q as usize],
    }
}

/// A genius at the start: wide and deep, with frontiers (precision, the
/// region, memory and feeling, what matter is made of, the star).
pub fn first_grasp() -> Grasp {
    let q = [4, 4, 4, 4, 4, 4, 2, 2, 2, 3, 3, 0, 0];
    Grasp { quantity: q.iter().map(|&l| l * 1000 + 200).collect(), op: [4, 4, 4, 4, 3, 3].iter().map(|&l| l * 1000 + 200).collect(), scale: 3200, precision: 3200 }
}

/// What understanding a composition asks for: (topic, level) pairs.
pub fn needs(c: &Comp, novelty: i32) -> Vec<(u8, u8)> {
    let lasting = (c.duration == D_LASTING) as u8;
    let mut v = vec![
        (c.quantity, [1, 2, 2, 3, 3, 4][c.op as usize] + lasting),
        (T_OP + c.op, [1, 2, 2, 2, 3, 3][c.op as usize]),
        (T_SCALE, ([0, 0, 1, 2, 4][c.scope as usize] + (c.duration >= D_YEAR) as u8).min(5)),
    ];
    let fine = match (c.quantity, c.scope) {
        (Q_MEMORY | Q_FEELING, S_PERSON | S_THING) => 4,
        (Q_LIFE, S_PERSON | S_THING) => 3,
        (Q_WATER | Q_GROWTH | Q_MANA | Q_WARMTH, S_THING) => 5,
        (Q_WATER | Q_GROWTH | Q_MANA, S_PERSON | S_HOUSE) => 5,
        _ => 0,
    };
    if fine > 0 {
        v.push((T_PRECISION, fine));
    }
    if c.quantity == Q_MATTER && c.op == O_CHANGE {
        // rearranging what matter is made of
        let deep = if novelty <= 120 { 3 } else if novelty <= 250 { 4 } else { 5 };
        v.push((Q_MATTER, deep.max(4)));
        v.push((T_PRECISION, deep));
    }
    v
}

// ----- outcomes and causes ---------------------------------------------------------------------------

/// What the caster sees.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Took = 0,
    /// Nothing happened at all; no mana left the caster.
    Nothing = 1,
    /// The mana went out and touched nothing.
    Dispersed = 2,
    /// It began and guttered: the caster ran dry.
    Faltered = 3,
    /// It formed, for a moment, and came apart.
    Collapsed = 4,
    /// It landed on something else.
    Spilled = 5,
    /// It struck back at the caster.
    Rebound = 6,
}

pub const OUTCOME_KEYS: [&str; 7] = ["took", "nothing", "dispersed", "faltered", "collapsed", "spilled", "rebound"];

impl Outcome {
    pub fn from_code(c: i32) -> Outcome {
        match c {
            1 => Outcome::Nothing,
            2 => Outcome::Dispersed,
            3 => Outcome::Faltered,
            4 => Outcome::Collapsed,
            5 => Outcome::Spilled,
            6 => Outcome::Rebound,
            _ => Outcome::Took,
        }
    }
    pub fn key(self) -> &'static str {
        OUTCOME_KEYS[self as usize]
    }
}

/// The true reason (omniscient only).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    Held = 0,
    NothingThere = 1,
    Understanding = 2,
    Mana = 3,
    Precision = 4,
    /// Beyond mortal craft; the domain is kept beside it.
    Law = 5,
    /// The place's own law does not let mana take hold.
    LocalLaw = 6,
}

pub const CAUSE_KEYS: [&str; 7] = ["held", "nothing_there", "understanding", "mana", "precision", "law", "local_law"];

pub fn outcome_of(c: Cause) -> Outcome {
    match c {
        Cause::Held => Outcome::Took,
        Cause::NothingThere => Outcome::Nothing,
        Cause::Understanding => Outcome::Collapsed,
        Cause::Mana => Outcome::Faltered,
        Cause::Precision => Outcome::Spilled,
        Cause::Law => Outcome::Rebound,
        Cause::LocalLaw => Outcome::Dispersed,
    }
}

// ----- concrete changes ------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    /// This year's sky over a place (before its harvest).
    Weather { s: SettleId, to: Weather },
    /// A sky held for the years up to `until_year`.
    HoldWeather { s: SettleId, to: Weather, until_year: i32 },
    Fertility { s: SettleId, by: i32 },
    PlotsMax { s: SettleId, by: i32 },
    Food { s: SettleId, by: i32 },
    Fire { h: HouseId, loss_pm: i32, deaths: Vec<PersonId> },
    Quench { fire: EventId },
    Ward { s: SettleId, until: Day },
    Mild { s: SettleId, until: Day },
    Winter { s: SettleId, until: Day },
    Illness { p: PersonId, severity: u8, outcome: Outcome2, days: i32 },
    /// 0 ease, 1 cure, 2 restore the frail, 3 avert a death in childbirth, 4 soften a fatal illness.
    Heal { p: PersonId, kind: u8 },
    Postpone { p: PersonId, days: i32 },
    Weaken { p: PersonId, failing: bool },
    Kill { p: PersonId, cause: DeathCause },
    Plague { s: SettleId },
    PlagueEnd { s: SettleId, avert: bool },
    PlagueSoften { s: SettleId },
    Immune { s: SettleId, until: Day },
    MoveIllness { from: PersonId, to: PersonId },
    Wealth { h: HouseId, by: i32 },
    Substance { h: HouseId, props: [u8; 8], qty: i32 },
    Forget { p: PersonId },
    ForgetPlace { s: SettleId },
    Remember { p: PersonId },
    LoreStrength { s: SettleId, to: i32 },
    LoreCredit { s: SettleId },
    Dream { p: PersonId },
    MemoMove { from: PersonId, to: PersonId },
    Regard { p: PersonId, by: i32 },
    Calm { p: PersonId, all: bool },
    Invert { p: PersonId },
    LandMana { s: SettleId, by: i32 },
    SelfMana { by: i32 },
    Steady { s: SettleId },
    Law { s: SettleId, until: Day },
    Insight { q: u8, subject: u32, a: i32, b: i32 },
}

/// `Outcome` of an illness (re-exported name, to keep the two apart).
pub type Outcome2 = crate::model::Outcome;

/// What a composition would do here today, as data.
#[derive(Clone, Debug, Default)]
pub struct Effects {
    pub changes: Vec<Change>,
    /// People whose lives it changes, and of those, deaths it averts or brings.
    pub lives: i32,
    pub averted: i32,
    pub deaths: i32,
    pub harm: bool,
    /// Who notices the effect itself: 0 no one, 1 the one it is done to, 2 their house, 3 the whole place.
    pub perceived: u8,
    /// Distance of a new substance from everything the world has (0 for other workings).
    pub novelty: i32,
    /// Someone it is done to, to stand beside.
    pub anchor: PersonId,
    /// Domain, when it is beyond mortal craft.
    pub beyond: Option<u8>,
}

/// Arguments of a working besides the composition.
#[derive(Clone, Debug, Default)]
pub struct Args {
    pub target: PersonId,
    pub source: PersonId,
    pub props: Option<[u8; 8]>,
}

fn wet_ix(x: Weather) -> Option<i32> {
    match x {
        Weather::Drought => Some(-2),
        Weather::Poor => Some(-1),
        Weather::Normal => Some(0),
        Weather::Good => Some(1),
        Weather::LongRain => Some(2),
        Weather::Flood => Some(3),
        _ => None,
    }
}

fn from_wet(i: i32) -> Weather {
    match i.clamp(-2, 3) {
        -2 => Weather::Drought,
        -1 => Weather::Poor,
        0 => Weather::Normal,
        1 => Weather::Good,
        2 => Weather::LongRain,
        _ => Weather::Flood,
    }
}

/// How bad a year's sky is for the fields.
pub fn badness(x: Weather) -> i32 {
    match x {
        Weather::Good => 0,
        Weather::Normal => 1,
        Weather::Poor => 2,
        Weather::Flood => 5,
        _ => 4,
    }
}

fn damaged(x: Weather) -> bool {
    matches!(x, Weather::Blight | Weather::Frost | Weather::Hail | Weather::Poor)
}

pub fn before_harvest(w: &World, s: SettleId) -> i32 {
    year_start(year_of(w.day)) + crate::economy::harvest_doy(s) - w.day
}

/// The places a working by the player reaches.
pub fn places(w: &World, scope: u8) -> Vec<SettleId> {
    places_at(w, w.player.loc, scope)
}

/// The places a working cast at `here` reaches.
pub fn places_at(w: &World, here: SettleId, scope: u8) -> Vec<SettleId> {
    let mut v = vec![here];
    if scope == S_REGION {
        for (n, _) in w.neighbours(here) {
            if !v.contains(&n) {
                v.push(n);
            }
        }
    }
    v
}

/// The people a person-level working reaches.
fn people(w: &World, here: SettleId, c: &Comp, a: &Args) -> Vec<PersonId> {
    match c.scope {
        S_THING | S_PERSON => {
            if a.target.is_some() && a.target.ix() < w.persons.len() && w.present(a.target) {
                vec![a.target]
            } else {
                Vec::new()
            }
        }
        S_HOUSE => {
            if a.target.is_some() && a.target.ix() < w.persons.len() && w.present(a.target) {
                w.h(w.p(a.target).household).members.iter().copied().filter(|&m| w.present(m)).collect()
            } else {
                Vec::new()
            }
        }
        _ => places_at(w, here, c.scope).iter().flat_map(|&s| w.s(s).residents.iter().copied()).filter(|&r| w.present(r)).collect(),
    }
}

/// Of many, the share a working falls on (`share` 0 or 100: all).
fn pick_share(w: &World, mut v: Vec<PersonId>, share: u8, salt: u64) -> Vec<PersonId> {
    if share == 0 || share >= 100 || v.len() <= 1 {
        return v;
    }
    let mut order: Vec<(u64, PersonId)> = v.drain(..).map(|r| (hash4(w.seed, r.0 as u64, w.day as u64, P::HARM_PICK as u64 ^ salt), r)).collect();
    order.sort();
    let n = ((order.len() as i32 * share as i32 + 50) / 100).max(1) as usize;
    let mut out: Vec<PersonId> = order.into_iter().take(n).map(|x| x.1).collect();
    out.sort();
    out
}

fn houses_of(w: &World, here: SettleId, c: &Comp, a: &Args) -> Vec<HouseId> {
    match c.scope {
        S_THING | S_PERSON | S_HOUSE => {
            if a.target.is_some() && a.target.ix() < w.persons.len() && w.present(a.target) {
                vec![w.p(a.target).household]
            } else {
                Vec::new()
            }
        }
        _ => places_at(w, here, c.scope).iter().flat_map(|&s| w.s(s).households.iter().copied()).collect(),
    }
}

fn pick_houses(w: &World, hs: Vec<HouseId>, share: u8, salt: u64) -> Vec<HouseId> {
    if share == 0 || share >= 100 || hs.len() <= 1 {
        return hs;
    }
    let mut order: Vec<(u64, HouseId)> = hs.into_iter().map(|h| (hash4(w.seed, h.0 as u64 | 1 << 40, w.day as u64, P::HARM_PICK as u64 ^ salt), h)).collect();
    order.sort();
    let n = ((order.len() as i32 * share as i32 + 50) / 100).max(1) as usize;
    let mut out: Vec<HouseId> = order.into_iter().take(n).map(|x| x.1).collect();
    out.sort();
    out
}

fn dur_days(c: &Comp) -> i32 {
    DURATIONS[c.duration as usize].2
}

/// A fire burning today in one of these places.
fn burning(w: &World, ps: &[SettleId]) -> Option<EventId> {
    ps.iter().filter_map(|&s| w.log.get(w.s(s).fire_event)).find(|e| e.day == w.day && !w.player.deeds.iter().any(|&d| w.log.events[d.ix()].causes.contains(&e.id))).map(|e| e.id)
}

fn has_deed_lore(w: &World, s: SettleId) -> bool {
    w.s(s).lore.iter().any(|l| w.log.events[l.event.ix()].kind == EventKind::Deed)
}

fn knows_player(w: &World, p: PersonId) -> bool {
    w.p(p).memo.is_some() || w.player.deeds.iter().any(|&d| crate::lore::knows(w, p, d))
}

fn distance(a: &[u8; 8], b: &[u8; 8]) -> i32 {
    (0..8).filter(|&i| i != 7).map(|i| if i == 3 { if a[3] == b[3] { 0 } else { 30 } } else { (a[i] as i32 - b[i] as i32).abs() }).sum()
}

/// How far a set of properties is from every substance the world has.
pub fn novelty(w: &World, props: &[u8; 8]) -> i32 {
    w.substances.iter().map(|s| distance(&s.props, props)).min().unwrap_or(999)
}

/// The interpreter: what a composition does here today. `Err` only when it
/// would have nothing to act on (then nothing happens).
pub fn effects(w: &World, c: &Comp, a: &Args) -> Result<Effects, ()> {
    effects_at(w, w.player.loc, c, a)
}

/// The same interpreter for a working cast at any place, by anyone.
pub fn effects_at(w: &World, here: SettleId, c: &Comp, a: &Args) -> Result<Effects, ()> {
    let mut e = Effects { anchor: a.target, ..Effects::default() };
    let day = w.day;
    let ps = places_at(w, here, c.scope);
    let p = c.power as i32;
    let dd = dur_days(c);
    let year = year_of(day);
    let place_wide = !c.person_level();
    // the domains of powers
    match c.quantity {
        Q_STAR => e.beyond = Some(DOM_STAR),
        Q_TIME => e.beyond = Some(DOM_TIME),
        Q_MANA if c.op == O_CHANGE => e.beyond = Some(DOM_ORDER),
        Q_LIFE if matches!(c.op, O_ADD | O_HOLD) => {
            if a.target.is_some() && a.target.ix() < w.persons.len() && !w.present(a.target) && w.p(a.target).died.is_some() {
                e.beyond = Some(DOM_DEATH);
            } else if c.person_level() && people(w, here, c, a).iter().any(|&t| matches!(w.p(t).health, Health::Failing { .. } | Health::Bedridden { .. })) {
                e.beyond = Some(DOM_DEATH);
            }
        }
        _ => {}
    }
    if let Some(d) = e.beyond {
        // what a power lets happen when it lends its domain
        match d {
            DOM_STAR => e.changes.push(Change::Insight { q: Q_STAR, subject: here.0 as u32, a: 0, b: 0 }),
            DOM_TIME => e.changes.push(Change::Insight { q: Q_TIME, subject: here.0 as u32, a: 0, b: 0 }),
            DOM_ORDER => {
                e.changes.push(Change::Law { s: here, until: if dd == 0 { day + 1 } else { day + dd } });
                e.perceived = 0;
            }
            _ => {
                for t in people(w, here, c, a) {
                    if matches!(w.p(t).health, Health::Failing { .. } | Health::Bedridden { .. }) {
                        e.changes.push(Change::Postpone { p: t, days: dd.max(30) });
                        e.lives += 1;
                        e.averted += 1;
                    }
                }
                e.perceived = 2;
            }
        }
        return Ok(e);
    }
    if c.op == O_KNOW {
        // knowing changes nothing in the world but what the caster holds
        let subject = if c.person_level() && a.target.is_some() { a.target.0 | PERSON_BIT } else { here.0 as u32 };
        let (x, y) = know(w, c.quantity, c.person_level(), a.target, here);
        e.changes.push(Change::Insight { q: c.quantity, subject, a: x, b: y });
        return Ok(e);
    }
    // place quantities aimed at one person or house act on the house's own small share
    let small = c.person_level() && matches!(c.quantity, Q_WATER | Q_GROWTH | Q_MANA) || (c.scope == S_THING && !matches!(c.quantity, Q_MATTER | Q_LIFE | Q_FEVER | Q_WARMTH | Q_MEMORY | Q_FEELING | Q_FIRE | Q_GROUND));
    if small {
        let hs = houses_of(w, here, c, a);
        let Some(&h) = hs.first() else { return Err(()) };
        let by = match c.op {
            O_ADD | O_HOLD => p * 3,
            O_REMOVE => -(p * 3).min(w.h(h).wealth),
            O_MOVE => p * 2,
            _ => if w.h(h).wealth > 0 { -p } else { p },
        };
        if by == 0 {
            return Err(());
        }
        e.changes.push(Change::Wealth { h, by });
        e.lives = w.h(h).members.len() as i32;
        e.harm = by < 0;
        e.perceived = 2;
        return Ok(e);
    }
    match c.quantity {
        Q_WATER | Q_GROWTH => {
            for &s in &ps {
                let st = w.s(s);
                let this_year = before_harvest(w, s) > 0;
                let cur = if this_year { st.weather } else { st.held_weather.filter(|x| x.1 >= year + 1).map_or(Weather::Normal, |x| x.0) };
                let mut to: Option<Weather> = None;
                let mut extra: Vec<Change> = Vec::new();
                if c.quantity == Q_WATER {
                    let Some(wi) = wet_ix(cur) else { continue };
                    match c.op {
                        O_ADD | O_REMOVE => {
                            let steps = if c.duration <= D_DAY { 1 } else { p };
                            to = Some(from_wet(wi + if c.op == O_ADD { steps } else { -steps }));
                        }
                        O_MOVE => {
                            let donor = w.neighbours(s).into_iter().map(|(n, _)| n).filter(|n| !ps.contains(n)).filter_map(|n| wet_ix(w.s(n).weather).filter(|&x| x > -2 && before_harvest(w, n) > 0).map(|x| (x, n))).max();
                            if let Some((dw, n)) = donor {
                                let steps = p.min(dw + 2);
                                to = Some(from_wet(wi + steps));
                                extra.push(Change::Weather { s: n, to: from_wet(dw - steps) });
                            }
                        }
                        O_HOLD if c.duration >= D_YEAR => {
                            let until = year + if c.duration == D_LASTING { 30 } else { 1 };
                            e.changes.push(Change::HoldWeather { s, to: cur, until_year: until });
                            e.lives += st.residents.len() as i32;
                            continue;
                        }
                        O_CHANGE => {
                            let inv = match cur {
                                Weather::Drought => Weather::LongRain,
                                Weather::LongRain => Weather::Drought,
                                Weather::Poor => Weather::Good,
                                Weather::Good => Weather::Poor,
                                Weather::Flood => Weather::Drought,
                                x => x,
                            };
                            to = Some(inv);
                        }
                        _ => {}
                    }
                    if c.duration == D_LASTING && matches!(c.op, O_ADD | O_REMOVE) {
                        extra.push(Change::Fertility { s, by: if c.op == O_ADD { p * 25 } else { -p * 40 } });
                    }
                } else {
                    match c.op {
                        O_ADD if this_year => {
                            to = Some(if damaged(cur) { if p >= 3 { Weather::Good } else { Weather::Normal } } else if cur == Weather::Normal && p >= 2 { Weather::Good } else { cur });
                        }
                        O_ADD => {
                            let by = st.residents.len() as i32 * p * 4;
                            if by > 0 {
                                extra.push(Change::Food { s, by });
                            }
                        }
                        O_REMOVE if this_year => to = Some(if p >= 2 { Weather::Blight } else if cur == Weather::Good { Weather::Normal } else { Weather::Poor }),
                        O_REMOVE => {
                            let by = -(st.food.max(0) * p / 4);
                            if by < 0 {
                                extra.push(Change::Food { s, by });
                            }
                        }
                        O_MOVE => {
                            let donor = w.neighbours(s).into_iter().map(|(n, _)| n).filter(|n| !ps.contains(n)).map(|n| (w.s(n).food, n)).filter(|x| x.0 > 0).max();
                            if let Some((f, n)) = donor {
                                let by = (f / 3).min(st.residents.len() as i32 * p * 10).max(1);
                                extra.push(Change::Food { s, by });
                                extra.push(Change::Food { s: n, by: -by });
                            }
                        }
                        O_HOLD if c.duration >= D_YEAR && matches!(cur, Weather::Good | Weather::Normal) => {
                            let until = year + if c.duration == D_LASTING { 30 } else { 1 };
                            e.changes.push(Change::HoldWeather { s, to: cur, until_year: until });
                            e.lives += st.residents.len() as i32;
                            continue;
                        }
                        O_CHANGE if this_year => to = Some(if damaged(cur) || matches!(cur, Weather::Drought | Weather::LongRain | Weather::Flood) { Weather::Good } else { Weather::Blight }),
                        _ => {}
                    }
                    if c.duration == D_LASTING && matches!(c.op, O_ADD | O_REMOVE | O_CHANGE) {
                        extra.push(Change::Fertility { s, by: if c.op == O_REMOVE { -p * 40 } else { p * 20 } });
                    }
                }
                if let Some(t) = to {
                    if t != cur {
                        if this_year && c.duration >= D_SEASON || this_year && c.duration <= D_DAY {
                            e.changes.push(Change::Weather { s, to: t });
                        }
                        if !this_year && c.duration >= D_SEASON {
                            e.changes.push(Change::HoldWeather { s, to: t, until_year: year + 1 });
                        }
                        if c.duration >= D_YEAR && this_year {
                            e.changes.push(Change::HoldWeather { s, to: t, until_year: year + if c.duration == D_LASTING { 30 } else { 1 } });
                        }
                        if badness(t) > badness(cur) {
                            e.harm = true;
                        }
                        if badness(t) != badness(cur) {
                            e.lives += st.residents.len() as i32;
                        }
                    }
                }
                for x in extra {
                    if let Change::Weather { to, s: n } = &x {
                        if badness(*to) > badness(w.s(*n).weather) {
                            e.lives += w.s(*n).residents.len() as i32;
                        }
                    }
                    if let Change::Food { by, .. } | Change::Fertility { by, .. } = &x {
                        if *by < 0 {
                            e.harm = true;
                        }
                    }
                    e.changes.push(x);
                }
            }
            e.perceived = 3;
        }
        Q_WARMTH => {
            if c.person_level() {
                for t in people(w, here, c, a) {
                    let h = w.p(t).health;
                    let ill = matches!(h, Health::Ill { .. });
                    let ch = match c.op {
                        O_REMOVE | O_CHANGE if ill => Some(Change::Heal { p: t, kind: 0 }),
                        O_REMOVE if p >= 3 && c.duration == D_INSTANT => Some(Change::Kill { p: t, cause: DeathCause::Cold }),
                        O_REMOVE if p >= 2 => Some(Change::Illness { p: t, severity: p as u8, outcome: if p >= 3 { Outcome2::RecoverFrail } else { Outcome2::Recover }, days: 15 * p }),
                        O_CHANGE => Some(Change::Illness { p: t, severity: 1, outcome: Outcome2::Recover, days: 12 }),
                        O_ADD if matches!(h, Health::Failing { .. } | Health::Bedridden { .. }) => Some(Change::Postpone { p: t, days: 20 }),
                        O_ADD if !ill && p >= 3 => Some(Change::Illness { p: t, severity: 2, outcome: Outcome2::Recover, days: 20 }),
                        O_HOLD if ill => Some(Change::Postpone { p: t, days: dd.max(1) }),
                        O_MOVE if ill && a.source.is_some() && a.source.ix() < w.persons.len() && w.present(a.source) && a.source != t => {
                            e.changes.push(Change::Illness { p: a.source, severity: 1, outcome: Outcome2::Recover, days: 12 });
                            Some(Change::Heal { p: t, kind: 0 })
                        }
                        _ => None,
                    };
                    if let Some(ch) = ch {
                        if matches!(ch, Change::Illness { .. } | Change::Kill { .. }) {
                            e.harm = true;
                        }
                        if matches!(ch, Change::Kill { .. }) {
                            e.deaths += 1;
                        }
                        e.lives += 1;
                        e.changes.push(ch);
                    }
                }
                e.perceived = 2;
            } else {
                for &s in &ps {
                    let st = w.s(s);
                    let hard = st.hard_winter_until >= day;
                    let until = if dd == 0 { day + 1 } else { day + dd };
                    match c.op {
                        O_ADD | O_CHANGE if hard => e.changes.push(Change::Mild { s, until: until.max(st.hard_winter_until) }),
                        O_HOLD if dd > 0 => e.changes.push(Change::Mild { s, until }),
                        O_REMOVE | O_CHANGE => {
                            e.changes.push(Change::Winter { s, until: day + 30 * p });
                            if p >= 2 && before_harvest(w, s) > 0 && !damaged(st.weather) {
                                e.changes.push(Change::Weather { s, to: Weather::Frost });
                            }
                            e.harm = true;
                        }
                        O_MOVE if hard => {
                            if let Some((n, _)) = w.neighbours(s).into_iter().find(|(n, _)| !ps.contains(n)) {
                                e.changes.push(Change::Mild { s, until: st.hard_winter_until });
                                e.changes.push(Change::Winter { s: n, until: day + 20 });
                            }
                        }
                        _ => continue,
                    }
                    e.lives += st.residents.len() as i32;
                }
                e.perceived = 3;
            }
        }
        Q_FIRE => {
            let fire_now = burning(w, &ps);
            match c.op {
                O_ADD => {
                    if c.scope == S_PERSON {
                        for t in people(w, here, c, a) {
                            if p >= 3 {
                                e.changes.push(Change::Kill { p: t, cause: DeathCause::Calamity });
                                e.deaths += 1;
                            } else {
                                e.changes.push(Change::Illness { p: t, severity: 2, outcome: if p >= 2 { Outcome2::RecoverFrail } else { Outcome2::Recover }, days: 25 });
                            }
                            e.lives += 1;
                        }
                    } else {
                        let hs = houses_of(w, here, c, a);
                        let share = if c.person_level() { 100 } else if c.share > 0 { c.share } else { [0, 10, 25, 50][p as usize] };
                        let hs = pick_houses(w, hs, share, 1);
                        for h in hs {
                            let mem: Vec<PersonId> = w.h(h).members.iter().copied().filter(|&m| w.present(m)).collect();
                            let deaths = if p >= 3 { mem.iter().copied().take(if c.share > 0 { mem.len() } else { 1 }).collect() } else { Vec::new() };
                            e.deaths += deaths.len() as i32;
                            e.lives += mem.len() as i32;
                            e.changes.push(Change::Fire { h, loss_pm: [500, 800, 950][(p - 1) as usize], deaths });
                        }
                    }
                    e.harm = true;
                    e.perceived = if c.person_level() { 2 } else { 3 };
                }
                O_REMOVE | O_HOLD | O_CHANGE => {
                    if let (Some(f), true) = (fire_now, c.op != O_HOLD) {
                        e.changes.push(Change::Quench { fire: f });
                        let ev = &w.log.events[f.ix()];
                        e.lives += w.h(HouseId(ev.b.max(0) as u32)).members.len() as i32;
                        e.anchor = ev.actor;
                        if c.op == O_CHANGE {
                            e.changes.push(Change::Mild { s: ev.place, until: day + 30 });
                        }
                    }
                    if dd >= 1 && c.op != O_CHANGE && !c.person_level() {
                        for &s in &ps {
                            e.changes.push(Change::Ward { s, until: day + dd });
                        }
                    }
                    e.perceived = 3;
                }
                O_MOVE => {
                    if let Some(f) = fire_now {
                        let hs = houses_of(w, here, c, a);
                        let src = HouseId(w.log.events[f.ix()].b.max(0) as u32);
                        let to = if c.person_level() { hs.first().copied() } else { hs.iter().copied().find(|&h| h != src) };
                        if let Some(h) = to.filter(|&h| h != src) {
                            e.changes.push(Change::Quench { fire: f });
                            e.changes.push(Change::Fire { h, loss_pm: 600, deaths: Vec::new() });
                            e.lives += w.h(h).members.len() as i32 + w.h(src).members.len() as i32;
                            e.harm = true;
                        }
                    }
                    e.perceived = 3;
                }
                _ => {}
            }
        }
        Q_FEVER => {
            if c.person_level() {
                let ts = people(w, here, c, a);
                for &t in &ts {
                    let h = w.p(t).health;
                    let ill = matches!(h, Health::Ill { .. });
                    let fatal = matches!(h, Health::Ill { outcome: Outcome2::Die, .. });
                    let ch = match c.op {
                        O_ADD if h.is_up() => {
                            e.harm = true;
                            if p >= 3 {
                                e.deaths += 1;
                            }
                            Some(Change::Illness { p: t, severity: p as u8, outcome: [Outcome2::Recover, Outcome2::RecoverFrail, Outcome2::Die][(p - 1) as usize], days: [20, 40, 25][(p - 1) as usize] })
                        }
                        O_REMOVE if fatal && p >= 2 => {
                            e.averted += 1;
                            Some(Change::Heal { p: t, kind: 1 })
                        }
                        O_REMOVE if ill => Some(Change::Heal { p: t, kind: if fatal { 0 } else { 1 } }),
                        O_HOLD if ill => Some(Change::Postpone { p: t, days: dd.max(1) }),
                        O_CHANGE if fatal => {
                            e.averted += 1;
                            Some(Change::Heal { p: t, kind: 4 })
                        }
                        O_MOVE if ill => {
                            let other = if a.source.is_some() && a.source.ix() < w.persons.len() && w.present(a.source) && a.source != t {
                                Some(a.source)
                            } else {
                                w.h(w.p(t).household).members.iter().copied().find(|&m| m != t && w.present(m) && w.p(m).health.is_up())
                            };
                            other.map(|o| {
                                e.harm = true;
                                Change::MoveIllness { from: t, to: o }
                            })
                        }
                        _ => None,
                    };
                    if let Some(ch) = ch {
                        e.lives += 1;
                        e.changes.push(ch);
                    }
                }
                e.perceived = 2;
            } else {
                for &s in &ps {
                    let st = w.s(s);
                    let plague = st.plague_until >= day && st.plague_event.is_some();
                    let n = st.residents.len() as i32;
                    match c.op {
                        O_ADD if !plague => {
                            e.changes.push(Change::Plague { s });
                            e.harm = true;
                        }
                        O_REMOVE if plague => {
                            e.changes.push(Change::PlagueEnd { s, avert: p >= 2 });
                            if p >= 2 {
                                e.averted += st.residents.iter().filter(|&&r| matches!(w.p(r).health, Health::Ill { cause: Reason::Plague, outcome: Outcome2::Die, .. })).count() as i32;
                            }
                        }
                        O_CHANGE if plague => e.changes.push(Change::PlagueSoften { s }),
                        O_HOLD if dd > 0 => e.changes.push(Change::Immune { s, until: day + dd }),
                        O_MOVE if plague => {
                            if let Some((nb, _)) = w.neighbours(s).into_iter().find(|(nb, _)| !ps.contains(nb) && w.s(*nb).plague_until < day) {
                                e.changes.push(Change::PlagueEnd { s, avert: false });
                                e.changes.push(Change::Plague { s: nb });
                                e.harm = true;
                                e.lives += w.s(nb).residents.len() as i32;
                            } else {
                                continue;
                            }
                        }
                        _ => continue,
                    }
                    e.lives += n;
                }
                e.perceived = 3;
            }
        }
        Q_LIFE => {
            let ts = people(w, here, c, a);
            let ts = if c.op == O_REMOVE && !c.person_level() { pick_share(w, ts, c.share, 2) } else { ts };
            for &t in &ts {
                let h = w.p(t).health;
                let fatal = matches!(h, Health::Ill { outcome: Outcome2::Die, .. });
                let ill = matches!(h, Health::Ill { .. });
                let birth = w.p(t).pregnancy.map_or(false, |pg| pg.fatal);
                let ch = match c.op {
                    O_ADD if birth => {
                        e.averted += 1;
                        Some(Change::Heal { p: t, kind: 3 })
                    }
                    // tying a thread that is coming undone takes a firm hand; a faint one only eases
                    O_ADD if fatal && p >= 2 => {
                        e.averted += 1;
                        Some(Change::Heal { p: t, kind: 1 })
                    }
                    O_ADD if fatal => Some(Change::Heal { p: t, kind: 0 }),
                    O_ADD if ill => Some(Change::Heal { p: t, kind: 1 }),
                    O_ADD if h == Health::Frail => Some(Change::Heal { p: t, kind: 2 }),
                    O_REMOVE => {
                        e.harm = true;
                        match p {
                            1 if h.is_up() && h != Health::Frail => Some(Change::Weaken { p: t, failing: false }),
                            2 if !matches!(h, Health::Failing { .. } | Health::Bedridden { .. }) => Some(Change::Weaken { p: t, failing: true }),
                            3 => {
                                e.deaths += 1;
                                Some(Change::Kill { p: t, cause: DeathCause::Withered })
                            }
                            _ => None,
                        }
                    }
                    O_HOLD if ill => Some(Change::Postpone { p: t, days: dd.max(1) }),
                    O_CHANGE if fatal => {
                        e.averted += 1;
                        Some(Change::Heal { p: t, kind: 4 })
                    }
                    O_CHANGE if h == Health::Frail => Some(Change::Heal { p: t, kind: 2 }),
                    O_MOVE if (fatal || ill || h == Health::Frail || birth) && a.source.is_some() && a.source.ix() < w.persons.len() && w.present(a.source) && a.source != t => {
                        e.harm = true;
                        if fatal || birth {
                            e.averted += 1;
                        }
                        e.changes.push(if p >= 3 { Change::Kill { p: a.source, cause: DeathCause::Withered } } else { Change::Weaken { p: a.source, failing: p >= 2 } });
                        if p >= 3 {
                            e.deaths += 1;
                        }
                        Some(Change::Heal { p: t, kind: if birth { 3 } else if ill { 1 } else { 2 } })
                    }
                    _ => None,
                };
                if let Some(ch) = ch {
                    e.lives += 1;
                    e.changes.push(ch);
                }
            }
            e.perceived = if c.person_level() { 2 } else { 3 };
        }
        Q_MATTER => {
            let hs = houses_of(w, here, c, a);
            for &h in &hs {
                let wealth = w.h(h).wealth;
                let k = match c.scope {
                    S_THING => 3,
                    S_PERSON | S_HOUSE => 15,
                    _ => 5,
                };
                let ch = match c.op {
                    O_ADD => Some(Change::Wealth { h, by: k * p }),
                    O_REMOVE if wealth > 0 => {
                        e.harm = true;
                        Some(Change::Wealth { h, by: -(if c.scope == S_THING { (3 * p).min(wealth) } else { wealth * [300, 600, 900][(p - 1) as usize] / 1000 }).max(1) })
                    }
                    O_MOVE => {
                        let src = if a.source.is_some() && a.source.ix() < w.persons.len() && w.present(a.source) {
                            Some(w.p(a.source).household)
                        } else {
                            w.s(w.h(h).settle).households.iter().copied().filter(|&o| o != h && !hs.contains(&o)).max_by_key(|&o| (w.h(o).wealth, o))
                        };
                        match src.filter(|&o| o != h && w.h(o).wealth > 0) {
                            Some(o) => {
                                let by = (if c.scope == S_THING { 3 * p } else { w.h(o).wealth * p / 4 }).clamp(1, w.h(o).wealth);
                                e.changes.push(Change::Wealth { h: o, by: -by });
                                e.harm = true;
                                Some(Change::Wealth { h, by })
                            }
                            None => None,
                        }
                    }
                    O_CHANGE => a.props.map(|props| {
                        e.novelty = novelty(w, &props);
                        Change::Substance { h, props, qty: match c.scope {
                            S_THING => 1,
                            S_PERSON | S_HOUSE => 5 * p,
                            _ => 2 * p,
                        } }
                    }),
                    _ => None,
                };
                if let Some(ch) = ch {
                    e.lives += w.h(h).members.len() as i32;
                    e.changes.push(ch);
                }
            }
            e.perceived = 2;
        }
        Q_MEMORY => {
            if c.person_level() {
                for t in people(w, here, c, a) {
                    let knows = knows_player(w, t);
                    let ch = match c.op {
                        O_REMOVE if knows => Some(Change::Forget { p: t }),
                        O_ADD if !w.p(t).forgot.is_empty() => Some(Change::Remember { p: t }),
                        O_CHANGE if w.p(t).memo.is_some() => Some(Change::Dream { p: t }),
                        O_MOVE if w.p(t).memo.is_none() && a.source.is_some() && a.source.ix() < w.persons.len() && w.present(a.source) && w.p(a.source).memo.is_some() => Some(Change::MemoMove { from: a.source, to: t }),
                        _ => None,
                    };
                    if let Some(ch) = ch {
                        e.lives += 1;
                        e.changes.push(ch);
                    }
                }
            } else {
                for &s in &ps {
                    let told = has_deed_lore(w, s);
                    let met = w.s(s).residents.iter().any(|&r| knows_player(w, r));
                    let ch = match c.op {
                        O_REMOVE if told || met => Some(Change::ForgetPlace { s }),
                        O_ADD if told => Some(Change::LoreStrength { s, to: 40 * p }),
                        O_HOLD if told && dd > 0 => Some(Change::LoreStrength { s, to: 250 }),
                        O_CHANGE if told => Some(Change::LoreCredit { s }),
                        _ => None,
                    };
                    if let Some(ch) = ch {
                        e.lives += w.s(s).residents.len() as i32;
                        e.changes.push(ch);
                    }
                }
            }
            e.perceived = 0;
        }
        Q_FEELING => {
            for t in people(w, here, c, a) {
                let m = w.p(t).memo.as_deref();
                let ch = match c.op {
                    O_ADD => Some(Change::Regard { p: t, by: 15 * p }),
                    O_REMOVE if m.map_or(false, |m| m.fear > 0 || m.regard < 0) || w.p(t).ties.iter().any(|x| x.mods.iter().any(|md| md.v < 0)) => Some(Change::Calm { p: t, all: p >= 3 }),
                    O_CHANGE if m.is_some() => Some(Change::Invert { p: t }),
                    O_MOVE if a.source.is_some() && a.source.ix() < w.persons.len() && w.present(a.source) && a.source != t && w.p(a.source).memo.as_deref().map_or(false, |m| m.regard > 0) => {
                        let r = w.p(a.source).memo.as_deref().map_or(0, |m| m.regard as i32);
                        e.changes.push(Change::Regard { p: a.source, by: -r });
                        Some(Change::Regard { p: t, by: r })
                    }
                    _ => None,
                };
                if let Some(ch) = ch {
                    e.lives += 1;
                    e.changes.push(ch);
                }
            }
            e.perceived = 0;
        }
        Q_GROUND => {
            match (c.op, c.person_level()) {
                (O_REMOVE, true) => {
                    if c.scope == S_PERSON {
                        for t in people(w, here, c, a) {
                            e.changes.push(if p >= 3 { Change::Kill { p: t, cause: DeathCause::Calamity } } else { Change::Illness { p: t, severity: 2, outcome: Outcome2::RecoverFrail, days: 30 } });
                            e.deaths += (p >= 3) as i32;
                            e.lives += 1;
                        }
                    } else {
                        for h in houses_of(w, here, c, a) {
                            e.changes.push(Change::Wealth { h, by: -(w.h(h).wealth * 7 / 10).max(1) });
                            let mem: Vec<PersonId> = w.h(h).members.iter().copied().filter(|&m| w.present(m)).collect();
                            if p >= 2 {
                                for v in pick_share(w, mem.clone(), if p >= 3 { c.share.max(50) } else { 25 }, 3) {
                                    e.changes.push(Change::Kill { p: v, cause: DeathCause::Calamity });
                                    e.deaths += 1;
                                }
                            }
                            e.lives += mem.len() as i32;
                        }
                    }
                    e.harm = true;
                    e.perceived = 2;
                }
                (O_REMOVE | O_CHANGE, false) if c.op == O_REMOVE || c.duration != D_LASTING => {
                    let share = if c.share > 0 { c.share } else { 100 };
                    let victims = pick_share(w, people(w, here, c, a), share, 4);
                    let mut hs: Vec<HouseId> = victims.iter().map(|&v| w.p(v).household).collect();
                    hs.sort();
                    hs.dedup();
                    for &h in &hs {
                        e.changes.push(Change::Wealth { h, by: -(w.h(h).wealth * [300, 700, 700][(p - 1) as usize] / 1000).max(1) });
                    }
                    let dead: Vec<PersonId> = match p {
                        1 => Vec::new(),
                        2 => victims.iter().copied().enumerate().filter(|(i, _)| i % 2 == 0).map(|x| x.1).collect(),
                        _ => victims.clone(),
                    };
                    for &v in &dead {
                        e.changes.push(Change::Kill { p: v, cause: DeathCause::Calamity });
                    }
                    e.deaths += dead.len() as i32;
                    e.lives += victims.len() as i32;
                    e.harm = true;
                    e.perceived = 3;
                }
                (O_CHANGE, false) => {
                    for &s in &ps {
                        if w.s(s).fertility < 950 {
                            e.changes.push(Change::Fertility { s, by: 30 * p });
                            e.lives += w.s(s).residents.len() as i32;
                        }
                    }
                    e.perceived = 3;
                }
                (O_ADD | O_HOLD, false) => {
                    for &s in &ps {
                        if before_harvest(w, s) > 0 && w.s(s).weather == Weather::Flood {
                            e.changes.push(Change::Weather { s, to: Weather::Normal });
                            e.lives += w.s(s).residents.len() as i32;
                        } else if c.op == O_ADD && c.duration == D_LASTING {
                            e.changes.push(Change::PlotsMax { s, by: 5 * p });
                            e.lives += w.s(s).residents.len() as i32;
                        }
                    }
                    e.perceived = 3;
                }
                (O_ADD, true) => {
                    for h in houses_of(w, here, c, a) {
                        e.changes.push(Change::Wealth { h, by: 4 * p });
                        e.lives += w.h(h).members.len() as i32;
                    }
                    e.perceived = 2;
                }
                (O_MOVE, false) => {
                    for &s in &ps {
                        let k = 3 * p;
                        if let Some((n, _)) = w.neighbours(s).into_iter().find(|(n, _)| !ps.contains(n) && w.s(*n).plots_max as i32 - w.s(*n).plots_total as i32 >= k) {
                            e.changes.push(Change::PlotsMax { s, by: k });
                            e.changes.push(Change::PlotsMax { s: n, by: -k });
                            e.lives += w.s(s).residents.len() as i32;
                        }
                    }
                    e.perceived = 3;
                }
                _ => {}
            }
        }
        Q_MANA => {
            for &s in &ps {
                let st = w.s(s);
                match c.op {
                    O_ADD => e.changes.push(Change::LandMana { s, by: p * st.mana_base / 20 }),
                    O_REMOVE if st.mana > 0 => {
                        e.changes.push(Change::LandMana { s, by: -st.mana });
                        e.harm = true;
                    }
                    O_MOVE if st.mana > 0 => {
                        let take = (st.mana as i64 * law_at(w, s).draw as i64 / 1000).min(p as i64 * st.mana_base as i64 / 10) as i32;
                        if take > 0 {
                            e.changes.push(Change::LandMana { s, by: -take });
                            e.changes.push(Change::SelfMana { by: take });
                        }
                    }
                    O_HOLD if st.mana < st.mana_base => e.changes.push(Change::Steady { s }),
                    _ => {}
                }
            }
            e.perceived = 0;
        }
        _ => {}
    }
    if e.changes.is_empty() {
        return Err(());
    }
    if place_wide && e.anchor.is_none() {
        e.anchor = PersonId::NONE;
    }
    Ok(e)
}

/// Marks an insight's subject as a person (not a place).
pub const PERSON_BIT: u32 = 1 << 31;

/// What a working of knowing shows: two numbers (see `insight_text`).
fn know(w: &World, q: u8, person: bool, target: PersonId, here: SettleId) -> (i32, i32) {
    let t_ok = target.is_some() && target.ix() < w.persons.len();
    let st = w.s(here);
    match q {
        Q_WATER | Q_GROWTH => (st.weather as i32, before_harvest(w, here)),
        Q_FIRE => ((w.log.get(st.fire_event).map_or(false, |e| e.day == w.day)) as i32, (st.ward_until - w.day).max(0)),
        Q_WARMTH => ((st.hard_winter_until >= w.day) as i32, if person && t_ok { matches!(w.p(target).health, Health::Ill { .. }) as i32 } else { 0 }),
        Q_LIFE | Q_FEVER if person && t_ok => match w.p(target).health {
            Health::Ill { outcome, outcome_day, .. } => (if outcome == Outcome2::Die { 2 } else { 1 }, outcome_day - w.day),
            Health::Failing { end_day, .. } | Health::Bedridden { end_day, .. } => (3, end_day - w.day),
            Health::Frail => (4, 0),
            _ => (0, w.p(target).pregnancy.map_or(0, |pg| pg.fatal as i32)),
        },
        Q_FEVER | Q_LIFE => ((st.plague_until >= w.day) as i32, st.residents.iter().filter(|&&r| matches!(w.p(r).health, Health::Ill { .. })).count() as i32),
        Q_MATTER if t_ok => (w.h(w.p(target).household).wealth, w.h(w.p(target).household).goods.len() as i32),
        Q_MEMORY | Q_FEELING if person && t_ok => w.p(target).memo.as_deref().map_or((-1, 0), |m| (m.regard as i32, m.fear as i32)),
        Q_MEMORY => (st.lore.iter().filter(|l| w.log.events[l.event.ix()].kind == EventKind::Deed).count() as i32, st.lore.len() as i32),
        Q_GROUND => (st.plots_total as i32, st.plots_max as i32),
        Q_MANA => (st.mana, (law_at(w, here) != theory_at(w, here)) as i32),
        _ => (st.residents.len() as i32, 0),
    }
}

// ----- cost ------------------------------------------------------------------------------------------

/// Mana a composition costs under a set of laws (the true ones, or the theory).
/// Mana a composition costs an ordinary practitioner on rested ordinary
/// land, under a set of laws (the true ones, or the theory). Hundredths of a unit.
pub fn cost_under(l: &LawParams, c: &Comp, e: &Effects, day: Day) -> i32 {
    if c.quantity == Q_MANA {
        match c.op {
            O_ADD => return e.changes.iter().map(|x| if let Change::LandMana { by, .. } = x { (*by).max(0) } else { 0 }).sum::<i32>().max(1),
            O_MOVE => return 500 * c.power as i32,
            _ => {}
        }
    }
    let base = *l.base.get(c.quantity as usize).unwrap_or(&50) as i64;
    let x = base * l.scope[c.scope as usize] as i64 * l.dur[c.duration as usize] as i64 * l.power[(c.power - 1).min(2) as usize] as i64 * l.op[c.op as usize] as i64 / 10_000;
    let season = l.season[(day.rem_euclid(DAYS_PER_YEAR) / DAYS_PER_SEASON) as usize % 4] as i64;
    let novelty = 100 + e.novelty.max(0) as i64;
    (x * season / 100 * novelty / 100).clamp(1, 1_500_000_000) as i32
}

// ----- casters -----------------------------------------------------------------------------------------

/// Who casts: the player, a person of the world, or a power behind a shrine.
/// All go through the same interpreter and the same laws; they differ in
/// what they understand, how finely they perceive, and what they hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Caster {
    Player,
    Npc(PersonId),
    Power(u16),
}

/// The caster's level (0..=5) in a topic.
pub fn level_of(w: &World, k: Caster, topic: u8) -> u8 {
    match k {
        Caster::Player => grasp_of(&w.player.grasp, topic),
        Caster::Npc(p) => w.p(p).gift.as_deref().map_or(0, |g| {
            let u = (g.understanding / 1000).min(5) as u8;
            if topic == T_PRECISION {
                (((g.sight as u16 + g.understanding / 100) / 25).min(5)) as u8
            } else {
                u
            }
        }),
        Caster::Power(_) => 5,
    }
}

pub fn sight_of(w: &World, k: Caster) -> u8 {
    match k {
        Caster::Player => w.player.sight,
        Caster::Npc(p) => w.p(p).gift.as_deref().map_or(0, |g| g.sight),
        Caster::Power(_) => 100,
    }
}

pub fn mana_of(w: &World, k: Caster) -> i32 {
    match k {
        Caster::Player => w.player.mana,
        Caster::Npc(p) => w.p(p).gift.as_deref().map_or(0, |g| g.mana),
        Caster::Power(i) => w.powers.get(i as usize).map_or(0, |x| x.store),
    }
}

pub fn set_mana_of(w: &mut World, k: Caster, v: i32) {
    set_mana(w, k, v)
}

fn set_mana(w: &mut World, k: Caster, v: i32) {
    match k {
        Caster::Player => w.player.mana = v.max(0),
        Caster::Npc(p) => {
            if let Some(g) = w.pm(p).gift.as_mut() {
                g.mana = v.max(0);
            }
        }
        Caster::Power(i) => {
            if let Some(x) = w.powers.get_mut(i as usize) {
                x.store = v.max(0);
            }
        }
    }
}

/// The most the caster can hold (gathered mana may fill them to twice that).
pub fn vessel_of(w: &World, k: Caster) -> i32 {
    match k {
        Caster::Player => w.player.mana_max,
        Caster::Npc(p) => w.p(p).gift.as_deref().map_or(0, |g| g.vessel),
        Caster::Power(i) => w.powers.get(i as usize).map_or(0, |x| x.store.max(1)),
    }
}

/// Permille of the ordinary cost this caster pays for this composition.
pub fn efficiency_for(w: &World, k: Caster, c: &Comp) -> i32 {
    let lvl = level_of(w, k, c.quantity).min(level_of(w, k, T_OP + c.op));
    crate::mana::efficiency(lvl, sight_of(w, k))
}

/// What this caster pays for this working here (from the laws they reckon with).
pub fn cost_for(w: &World, k: Caster, here: SettleId, l: &LawParams, c: &Comp, e: &Effects) -> i32 {
    let base = cost_under(l, c, e, w.day) as i64;
    if c.quantity == Q_MANA && matches!(c.op, O_ADD | O_MOVE) {
        return base as i32;
    }
    (base * efficiency_for(w, k, c) as i64 / 1000 * crate::mana::cost_factor(w, here) as i64 / 1000).clamp(1, 1_500_000_000) as i32
}

/// What the caster can draw from the land for one working (per place):
/// drawing is a craft of its own (one who knows nothing of mana draws nothing).
fn land_draw(w: &World, k: Caster, ps: &[SettleId], truth: bool) -> Vec<(SettleId, i32)> {
    let lvl = level_of(w, k, Q_MANA) as i64;
    ps.iter()
        .map(|&s| {
            let l = if truth { law_at(w, s) } else { theory_at(w, s) };
            (s, if lvl == 0 { 0 } else { (w.s(s).mana.max(0) as i64 * l.draw as i64 / 1000 * (5 + lvl) / 10) as i32 })
        })
        .collect()
}

/// How the cost would be paid: (from the caster, from each place's land).
/// The vessel pays first; only what it cannot hold is drawn from the land
/// (a small working never touches the well). `lean` (hiding) draws the land
/// as an ordinary practitioner would have had to. None if it cannot be paid.
fn pay_by(w: &World, k: Caster, here: SettleId, c: &Comp, cost: i32, lean: i32, truth: bool) -> Option<(i32, Vec<(SettleId, i32)>)> {
    let ps = places_at(w, here, c.scope);
    let avail = land_draw(w, k, &ps, truth);
    let land_total: i32 = avail.iter().map(|x| x.1).sum();
    let mine = mana_of(w, k).max(0);
    if (mine as i64 + land_total as i64) < (cost as i64) || c.quantity == Q_MANA && c.op == O_MOVE && mine < cost {
        return None;
    }
    let mut self_part = cost.min(mine);
    let mut land_part = cost - self_part;
    if lean > land_part {
        land_part = lean.min(land_total);
        self_part = (cost - land_part).max(0);
    }
    if land_part > land_total {
        land_part = land_total;
        self_part = cost - land_part;
    }
    let mut out = Vec::new();
    let mut left = land_part;
    for (i, &(s, a)) in avail.iter().enumerate() {
        if left <= 0 {
            break;
        }
        let share = if i + 1 == avail.len() { left } else { ((land_part as i64 * a as i64) / land_total.max(1) as i64) as i32 };
        let take = share.min(a).min(left);
        if take > 0 {
            out.push((s, take));
            left -= take;
        }
    }
    if left > 0 {
        // rounding: the rest from whichever place still has it
        for (s, a) in &avail {
            let used: i32 = out.iter().filter(|x| x.0 == *s).map(|x| x.1).sum();
            let more = (a - used).min(left);
            if more > 0 {
                if let Some(x) = out.iter_mut().find(|x| x.0 == *s) {
                    x.1 += more;
                } else {
                    out.push((*s, more));
                }
                left -= more;
            }
        }
    }
    Some((self_part, out))
}

fn pay(w: &World, c: &Comp, cost: i32, truth: bool) -> Option<(i32, Vec<(SettleId, i32)>)> {
    pay_by(w, Caster::Player, w.player.loc, c, cost, 0, truth)
}

// ----- the mage's own expectation -------------------------------------------------------------------

/// What the mage expects before casting: from their theory, not the truth.
#[derive(Clone, Debug)]
pub struct Expectation {
    pub effects: Option<Effects>,
    pub cost: i32,
    /// 0 it should hold, 1 unsure (never seen it hold), 2 nothing to act on, 3 more than the mage can gather.
    pub sense: u8,
    pub from_self: i32,
    pub from_land: i32,
}

pub fn expect(w: &World, c: &Comp, a: &Args) -> Expectation {
    let here = w.player.loc;
    let th = theory_at(w, here);
    let Ok(e) = effects(w, c, a) else { return Expectation { effects: None, cost: 0, sense: 2, from_self: 0, from_land: 0 } };
    let cost = cost_for(w, Caster::Player, here, th, c, &e);
    let seen = w.player.notebook.iter().any(|o| o.kind == 0 && o.outcome == 0 && o.comp.op == c.op && o.comp.quantity == c.quantity && o.comp.scope == c.scope) || w.player.grimoire.iter().any(|s| s.comp.op == c.op && s.comp.quantity == c.quantity && s.comp.scope == c.scope);
    let grip = gripped(th, c.quantity) || e.beyond.is_some();
    let (sense, fs, fl) = match pay(w, c, cost, false) {
        None => (3, 0, 0),
        Some((s, l)) => (if seen && grip { 0 } else { 1 }, s, l.iter().map(|x| x.1).sum()),
    };
    Expectation { effects: Some(e), cost, sense, from_self: fs, from_land: fl }
}

// ----- casting ---------------------------------------------------------------------------------------

/// How the working is done: where, when, from how far, and what the caster did first.
#[derive(Clone, Debug, Default)]
pub struct How {
    /// 0 beside them (among the people it is for), 1 inside the house, 2 in the fields,
    /// 3 at the shrine, 4 on the road, 5 outside the settlement.
    pub venue: u8,
    /// Hour: 0 morning, 1 midday, 2 evening, 3 night.
    pub slot: u8,
    /// Sent the household out on a pretext first.
    pub send_away: bool,
    /// Worked through a thing the caster left in the house earlier.
    pub proxy: bool,
    /// Hiding the degree: 0 not at all, 1 draw the land as an ordinary mage
    /// would have had to (the land pays for it), 2 a long rite over three days.
    pub hide: u8,
}

pub const HIDES: [(&str, &str); 3] = [("none", "隠さない"), ("land", "土地から汲んで帳尻を合わせる"), ("slow", "三日がかりの儀式に見せる")];

pub const VENUES: [(&str, &str); 6] = [("beside", "その人のそば"), ("house", "家の中"), ("field", "畑"), ("shrine", "祠"), ("road", "道端"), ("outside", "村の外")];

pub fn venue_by_key(k: &str) -> Option<u8> {
    find(&VENUES, k)
}

pub struct Cast {
    pub event: EventId,
    pub outcome: Outcome,
    pub cause: Cause,
    pub drawn: i32,
    pub land_drawn: i32,
    pub expected: Expectation,
    /// Where a working that slipped fell instead.
    pub spilled_on: PersonId,
}

/// Whether a held dispensation lets this working through (and which).
fn dispensation_for(w: &World, c: &Comp, domain: u8) -> Option<usize> {
    // leave to unravel time is used by unravelling (`api` unravel), not by a working
    w.player.dispensations.iter().position(|d| d.state == 1 && d.domain == domain && d.domain != DOM_TIME && (d.quantity == 255 || d.quantity == c.quantity) && (d.op == 255 || d.op == c.op) && c.scope <= d.scope && (d.until == 0 || d.until >= w.day) && d.uses > 0)
}

/// The true cause, checked in the order the world checks it.
pub fn true_cause(w: &World, c: &Comp, a: &Args, how: &How) -> (Cause, Option<Effects>, i32, Option<usize>) {
    let here = w.player.loc;
    let law = law_at(w, here);
    let eff = effects(w, c, a);
    let mut disp = None;
    if let Ok(e) = &eff {
        if let Some(d) = e.beyond {
            match dispensation_for(w, c, d) {
                // lent the domain, and still nothing here for it to act on
                Some(_) if e.changes.is_empty() => return (Cause::NothingThere, None, 0, None),
                Some(i) => disp = Some(i),
                None => return (Cause::Law, Some(e.clone()), cost_for(w, Caster::Player, here, law, c, e), None),
            }
        }
    }
    let Ok(e) = eff else { return (Cause::NothingThere, None, 0, None) };
    if c.quantity == Q_MANA && c.op == O_MOVE && w.player.mana >= w.player.mana_max * 2 {
        // what can be gathered is bounded by what the caster can hold
        return (Cause::NothingThere, None, 0, None);
    }
    let mut cost = cost_for(w, Caster::Player, here, law, c, &e);
    if how.proxy || how.venue == 5 {
        cost = cost * 3 / 2;
    }
    if e.beyond.is_none() && !gripped(law, c.quantity) {
        return (Cause::LocalLaw, Some(e), cost, None);
    }
    let g = &w.player.grasp;
    let mut prec_short = false;
    for (t, need) in needs(c, e.novelty) {
        let need = need + (t == T_PRECISION && how.venue == 5 && c.person_level()) as u8;
        if grasp_of(g, t) < need.min(5) {
            if t == T_PRECISION {
                prec_short = true;
            } else if disp.is_none() {
                return (Cause::Understanding, Some(e), cost, None);
            }
        }
    }
    if prec_short && disp.is_none() {
        return (Cause::Precision, Some(e), cost, None);
    }
    if pay(w, c, cost, true).is_none() {
        return (Cause::Mana, Some(e), cost, disp);
    }
    (Cause::Held, Some(e), cost, disp)
}

/// Cast a composition. Always cast: the result is what happened.
/// `Err` only for what is not a working at all (on the road, no such person here).
pub fn cast(w: &mut World, c: Comp, a: Args, how: How) -> Result<Cast, String> {
    if w.player.travelling.is_some() {
        return Err("on the road".to_string());
    }
    if !c.valid() {
        return Err("not a composition".to_string());
    }
    for p in [a.target, a.source] {
        if p.is_some() && (p.ix() >= w.persons.len() || (!w.present(p) && !(c.quantity == Q_LIFE && w.p(p).died.is_some())) || (w.present(p) && w.p(p).home != w.player.loc)) {
            return Err("that person is not here".to_string());
        }
    }
    if c.person_level() && a.target.is_none() && !(c.scope == S_THING && c.quantity == Q_MATTER && a.target.is_none() && false) {
        return Err("a working on one person or house needs someone to work on".to_string());
    }
    let here = w.player.loc;
    let expected = expect(w, &c, &a);
    let (cause, eff, cost, disp) = true_cause(w, &c, &a, &how);
    let outcome = outcome_of(cause);
    let slot = how.slot.min(3);
    w.player.slot = slot;
    // what an ordinary practitioner would have had to spend, here
    let ordinary = eff.as_ref().map_or(0, |e| (cost_under(law_at(w, here), &c, e, w.day) as i64 * crate::mana::cost_factor(w, here) as i64 / 1000) as i32);
    let lean = if how.hide == 1 { ordinary } else { 0 };
    if how.hide == 2 && outcome == Outcome::Took {
        // the long rite: two days of it before the working itself
        w.step(2);
        w.player.slot = slot;
    }
    let mut drawn = 0;
    let mut land = 0;
    let mut spilled_on = PersonId::NONE;
    let take = |w: &mut World, amount: i32| -> (i32, i32) {
        // draw up to `amount`, from the caster and the land as `pay` would
        let amount = amount.max(0);
        let (sp, lp) = match pay_by(w, Caster::Player, here, &c, amount, lean, true) {
            Some(x) => x,
            None => {
                let ps = places(w, c.scope);
                let avail = land_draw(w, Caster::Player, &ps, true);
                (w.player.mana.max(0), avail)
            }
        };
        w.player.mana = (w.player.mana - sp).max(0);
        let mut l = 0;
        for (s, x) in lp {
            let st = w.sm(s);
            let t = x.min(st.mana.max(0));
            st.mana -= t;
            l += t;
        }
        (sp, l)
    };
    let id;
    match outcome {
        Outcome::Took => {
            let e = eff.expect("held workings have effects");
            let (sp, l) = take(w, cost);
            drawn = sp;
            land = l;
            id = mage::deed(w, &c, &a, &e, &how);
            apply(w, id, &c, &e);
            if let Some(i) = disp {
                spend_dispensation(w, i, id);
            }
            crate::gift::peers_notice(w, id, &c, sp, l, ordinary, &how);
        }
        Outcome::Nothing => {
            id = attempt(w, &c, &a, outcome, &how, PersonId::NONE);
        }
        Outcome::Dispersed | Outcome::Collapsed | Outcome::Rebound => {
            let amount = if outcome == Outcome::Collapsed { cost / 2 } else { cost };
            let (sp, l) = take(w, amount);
            drawn = sp;
            land = l;
            if outcome == Outcome::Rebound {
                // it strikes back: emptied, and something does not come back
                drawn += w.player.mana;
                w.player.mana = 0;
                w.player.mana_max = (w.player.mana_max - w.player.mana_max / 100).max(1000);
            }
            id = attempt(w, &c, &a, outcome, &how, PersonId::NONE);
        }
        Outcome::Faltered => {
            let (sp, l) = take(w, cost);
            drawn = sp;
            land = l;
            id = attempt(w, &c, &a, outcome, &how, PersonId::NONE);
        }
        Outcome::Spilled => {
            let (sp, l) = take(w, cost);
            drawn = sp;
            land = l;
            // it lands on someone else in the place, faintly
            let others: Vec<PersonId> = w.s(here).residents.iter().copied().filter(|&r| r != a.target && w.present(r)).collect();
            if !others.is_empty() {
                let mut rng = Rng::keyed(w.seed, c.pack() as u64, w.day as i64, P::SPILL);
                spilled_on = others[rng.below(others.len() as u32) as usize];
            }
            let c2 = Comp { power: 1, scope: if c.scope == S_THING { S_HOUSE } else { c.scope.max(S_PERSON) }, ..c };
            let a2 = Args { target: spilled_on, ..a.clone() };
            id = attempt(w, &c, &a, outcome, &how, spilled_on);
            if spilled_on.is_some() {
                if let Ok(e2) = effects(w, &c2, &a2) {
                    if e2.beyond.is_none() {
                        apply(w, id, &c2, &e2);
                    }
                }
            }
        }
    }
    let ob = Observation {
        day: w.day,
        place: here,
        kind: 0,
        comp: c,
        target: a.target,
        expected: expected.sense,
        expected_cost: expected.cost,
        outcome: outcome as u8,
        drawn,
        land_drawn: land,
        event: id,
        topic: 0,
        days: 0,
        truth: cause as u8,
    };
    note(w, ob);
    // the mage revises what they expect of the place from what it cost
    if outcome == Outcome::Took && expected.cost > 0 && (drawn + land - expected.cost).abs() * 10 > expected.cost {
        learn_cost(w, here);
    }
    if outcome == Outcome::Dispersed && !w.player.theory_local.iter().any(|x| x.0 == here) {
        // the mage keeps a note that here mana went out and took no hold (their theory, not a law)
        let mut t = w.player.theory.clone();
        t.grip &= !(1 << c.quantity);
        if w.player.notebook.iter().filter(|o| o.place == here && o.outcome == Outcome::Dispersed as u8 && o.comp.quantity == c.quantity).count() >= 2 {
            w.player.theory_local.push((here, t));
        }
    }
    Ok(Cast { event: id, outcome, cause, drawn, land_drawn: land, expected, spilled_on })
}

fn learn_cost(w: &mut World, here: SettleId) {
    let actual = law_at(w, here).clone();
    let season = (w.day.rem_euclid(DAYS_PER_YEAR) / DAYS_PER_SEASON) as usize % 4;
    if actual.season[season] != w.player.theory.season[season] && actual.base == w.laws.global.base {
        w.player.theory.season[season] = actual.season[season];
    }
}

fn note(w: &mut World, ob: Observation) {
    let nb = &mut w.player.notebook;
    if nb.len() >= 400 {
        nb.remove(0);
    }
    nb.push(ob);
}

/// A working that did not hold: logged as what was seen.
fn attempt(w: &mut World, c: &Comp, a: &Args, outcome: Outcome, how: &How, spilled_on: PersonId) -> EventId {
    let here = w.player.loc;
    let visible = matches!(outcome, Outcome::Collapsed | Outcome::Rebound | Outcome::Spilled) && !matches!(c.quantity, Q_MEMORY | Q_FEELING | Q_MANA);
    let wit = if visible { mage::witnesses(w, c, a.target, how, if c.person_level() { 2 } else { 3 }, outcome as u64) } else { Vec::new() };
    let mut ev = w.ev(EventKind::Attempt, here).actor(PLAYER).patient(a.target).third(spilled_on).a(c.pack()).b(outcome as i32).sig(if wit.is_empty() { 0 } else { 1 }).reason(Reason::Magic);
    ev.slot = how.slot.min(3);
    ev.witnesses = wit;
    let id = w.commit(ev);
    for q in w.log.events[id.ix()].witnesses.clone() {
        let m = mage::meet(w, q);
        m.fear = m.fear.saturating_add(5).min(100);
        m.awe = m.awe.saturating_add(3).min(100);
    }
    id
}

pub fn spend_dispensation(w: &mut World, i: usize, deed: EventId) {
    let d = &mut w.player.dispensations[i];
    d.uses = d.uses.saturating_sub(1);
    if d.uses == 0 {
        d.state = 2;
    }
    let (price, amount, state) = (d.price, d.amount, d.state);
    if price == 0 {
        w.player.mana_max = (w.player.mana_max - amount).max(1000);
        w.player.mana = w.player.mana.min(w.player.mana_max * 2);
    }
    if price == 2 {
        // one thing remembered is taken; the power chooses which
        let mut rng = Rng::keyed(w.seed, i as u64, w.day as i64, P::MEMORY_PRICE);
        let p = &mut w.player;
        if !p.insights.is_empty() {
            let k = rng.below(p.insights.len() as u32) as usize;
            p.insights.remove(k);
        } else if !p.grimoire.is_empty() {
            let k = rng.below(p.grimoire.len() as u32) as usize;
            p.grimoire.remove(k);
        } else if !p.notebook.is_empty() {
            let k = rng.below(p.notebook.len() as u32) as usize;
            p.notebook.remove(k);
        }
    }
    let ev = w.ev(EventKind::Pact, w.player.loc).actor(PLAYER).a(i as i32).b(state as i32).sig(1).reason(Reason::Magic).cause(deed);
    w.commit(ev);
}

/// Change the world: one primitive at a time, with the deed as the cause of what follows.
pub fn apply(w: &mut World, deed: EventId, c: &Comp, e: &Effects) {
    apply_by(w, Caster::Player, deed, c, e)
}

/// The same, for any caster (gathered mana goes to the one who gathered it).
pub fn apply_by(w: &mut World, k: Caster, deed: EventId, c: &Comp, e: &Effects) {
    let day = w.day;
    for ch in &e.changes {
        match ch {
            Change::Weather { s, to } => set_weather(w, *s, *to, deed),
            Change::HoldWeather { s, to, until_year } => w.sm(*s).held_weather = Some((*to, *until_year)),
            Change::Fertility { s, by } => {
                let st = w.sm(*s);
                st.fertility = (st.fertility as i32 + by).clamp(100, 1000) as u16;
            }
            Change::PlotsMax { s, by } => {
                let st = w.sm(*s);
                st.plots_max = (st.plots_max as i32 + by).max(st.plots_total as i32) as u16;
            }
            Change::Food { s, by } => {
                let st = w.sm(*s);
                st.food = (st.food + by).max(0);
            }
            Change::Fire { h, loss_pm, deaths } => {
                if w.h(*h).dissolved.is_some() {
                    continue;
                }
                let s = w.h(*h).settle;
                let head = w.h(*h).head;
                let loss = w.h(*h).wealth.max(0) * loss_pm / 1000;
                w.hm(*h).wealth -= loss;
                let ev = w.ev(EventKind::Fire, s).sig(3).actor(head).a(loss).b(h.0 as i32).reason(Reason::Magic).cause(deed);
                let fire = w.commit(ev);
                w.sm(s).fire_event = fire;
                w.hm(*h).burnt = w.day;
                for &d in deaths {
                    if w.present(d) {
                        crate::life::die(w, d, DeathCause::Calamity, Reason::Magic, [fire, deed]);
                    }
                }
                if w.present(head) {
                    if let Some(helper) = mind::pick_helper(w, head) {
                        mind::help(w, helper, head, 0, fire);
                    }
                }
            }
            Change::Quench { fire } => {
                let ev = w.log.events[fire.ix()].clone();
                let h = HouseId(ev.b.max(0) as u32);
                if w.h(h).dissolved.is_none() {
                    w.hm(h).wealth += ev.a * 2 / 3;
                }
                let d = &mut w.log.events[deed.ix()];
                if !d.causes.contains(fire) {
                    if d.causes[0].is_none() {
                        d.causes[0] = *fire;
                    } else {
                        d.causes[1] = *fire;
                    }
                }
            }
            Change::Ward { s, until } => w.sm(*s).ward_until = (*until).max(w.s(*s).ward_until),
            Change::Mild { s, until } => {
                let st = w.sm(*s);
                st.mild_until = (*until).max(st.mild_until);
                if st.hard_winter_until >= day {
                    st.hard_winter_until = day - 1;
                }
            }
            Change::Winter { s, until } => {
                let ev = w.ev(EventKind::HardWinter, *s).sig(3).reason(Reason::Magic).cause(deed);
                let id = w.commit(ev);
                let st = w.sm(*s);
                st.winter_event = id;
                st.hard_winter_until = (*until).max(st.hard_winter_until);
                st.mild_until = 0;
            }
            Change::Illness { p, severity, outcome, days } => sicken(w, *p, *severity, *outcome, *days, deed),
            Change::Heal { p, kind } => heal(w, *p, *kind),
            Change::Postpone { p, days } => postpone(w, *p, *days),
            Change::Weaken { p, failing } => weaken(w, *p, *failing, deed),
            Change::Kill { p, cause } => {
                if w.present(*p) {
                    crate::life::die(w, *p, *cause, Reason::Magic, [deed, EventId::NONE]);
                }
            }
            Change::Plague { s } => {
                if w.s(*s).plague_until < day {
                    let carrier = w.s(*s).residents.first().copied().unwrap_or(PersonId::NONE);
                    crate::lore::begin_fever(w, *s, carrier, SettleId::NONE);
                }
            }
            Change::PlagueEnd { s, avert } => {
                let until = w.s(*s).plague_until;
                if until >= day {
                    reschedule(w, until + 1, day + 1, Scheduled::EpidemicEnds(*s));
                    w.sm(*s).plague_until = day;
                }
                if *avert {
                    for r in w.s(*s).residents.clone() {
                        if let Health::Ill { cause: Reason::Plague, outcome, .. } = &mut w.pm(r).health {
                            if *outcome == Outcome2::Die {
                                *outcome = Outcome2::Recover;
                            }
                        }
                    }
                }
            }
            Change::PlagueSoften { s } => {
                for r in w.s(*s).residents.clone() {
                    if let Health::Ill { cause: Reason::Plague, outcome, .. } = &mut w.pm(r).health {
                        if *outcome == Outcome2::Die {
                            *outcome = Outcome2::RecoverFrail;
                        }
                    }
                }
            }
            Change::Immune { s, until } => {
                let st = w.sm(*s);
                st.plague_immune_until = (*until).max(st.plague_immune_until);
            }
            Change::MoveIllness { from, to } => {
                if let Health::Ill { severity, outcome, outcome_day, .. } = w.p(*from).health {
                    heal(w, *from, 1);
                    sicken(w, *to, severity, outcome, (outcome_day - day).max(3), deed);
                }
            }
            Change::Wealth { h, by } => {
                if w.h(*h).dissolved.is_none() {
                    w.hm(*h).wealth += by;
                }
            }
            Change::Substance { h, props, qty } => make_substance(w, *h, *props, *qty, deed),
            Change::Forget { p } => forget(w, *p),
            Change::ForgetPlace { s } => {
                let ds: Vec<EventId> = w.player.deeds.clone();
                w.sm(*s).lore.retain(|l| !ds.contains(&l.event));
                w.sm(*s).feasts.retain(|f| !ds.contains(&f.event));
                for r in w.s(*s).residents.clone() {
                    forget(w, r);
                }
                // and what each house tells its children
                for h in w.households.iter_mut().filter(|h| h.settle == *s) {
                    h.tales.retain(|d| !ds.contains(d));
                }
            }
            Change::Remember { p } => w.pm(*p).forgot.clear(),
            Change::LoreStrength { s, to } => {
                let ds: Vec<EventId> = w.player.deeds.clone();
                for l in w.sm(*s).lore.iter_mut().filter(|l| ds.contains(&l.event)) {
                    l.strength = if *to >= 250 { 250 } else { (l.strength as i32 + to).min(250) as u8 };
                }
            }
            Change::LoreCredit { s } => {
                let ds: Vec<EventId> = w.player.deeds.clone();
                for l in w.sm(*s).lore.iter_mut().filter(|l| ds.contains(&l.event)) {
                    l.var = Variant { op: VarOp::WhoSwap, n: 0, who: SHRINE };
                }
            }
            Change::Dream { p } => {
                if let Some(m) = w.pm(*p).memo.as_mut() {
                    m.saw.clear();
                    m.fear = 0;
                    m.secret = false;
                }
            }
            Change::MemoMove { from, to } => {
                let m = w.pm(*from).memo.take();
                w.pm(*to).memo = m;
                crate::world::insert_sorted(&mut w.player.met, *to);
            }
            Change::Regard { p, by } => {
                let m = mage::meet(w, *p);
                m.regard = (m.regard as i32 + by).clamp(-100, 100) as i8;
            }
            Change::Calm { p, all } => {
                if let Some(m) = w.pm(*p).memo.as_mut() {
                    m.fear = 0;
                    if m.regard < 0 {
                        m.regard /= 2;
                    }
                    if *all {
                        m.regard = 0;
                        m.awe = 0;
                    }
                }
                let foes: Vec<PersonId> = w.p(*p).ties.iter().filter(|t| t.mods.iter().any(|m| m.v < 0)).map(|t| t.who).collect();
                for f in foes {
                    mind::soften(w, *p, f);
                }
            }
            Change::Invert { p } => {
                if let Some(m) = w.pm(*p).memo.as_mut() {
                    m.regard = (-(m.regard as i32)).clamp(-100, 100) as i8;
                    std::mem::swap(&mut m.fear, &mut m.awe);
                }
            }
            Change::LandMana { s, by } => {
                let st = w.sm(*s);
                st.mana = (st.mana as i64 + *by as i64).clamp(0, st.mana_base as i64 * 2) as i32;
            }
            Change::SelfMana { by } => {
                let cap = vessel_of(w, k).saturating_mul(2);
                let now = mana_of(w, k);
                set_mana(w, k, (now.saturating_add(*by)).clamp(0, cap));
            }
            Change::Steady { s } => {
                let st = w.sm(*s);
                st.mana = st.mana.max(st.mana_base);
            }
            Change::Law { s, until } => {
                let mut params = law_at(w, *s).clone();
                for b in params.base.iter_mut() {
                    *b = (*b / 2).max(1);
                }
                w.laws.local.retain(|l| !(l.place == *s && l.until != 0));
                w.laws.local.insert(0, LocalLaw { place: *s, params, until: *until });
            }
            // what a working of knowing shows goes to the one who worked it: only the traveller's are kept here
            Change::Insight { .. } if matches!(k, Caster::Npc(_)) => {}
            Change::Insight { q, subject, a, b } => {
                let ins = &mut w.player.insights;
                if ins.len() >= 40 {
                    ins.remove(0);
                }
                ins.push(Insight { day, quantity: *q, subject: *subject, a: *a, b: *b });
            }
        }
    }
    let _ = c;
}

fn reschedule(w: &mut World, from: Day, to: Day, item: Scheduled) {
    if from > w.day {
        w.unschedule(from, item);
    }
    if to > w.day {
        w.schedule(to, item);
    }
}

fn set_weather(w: &mut World, s: SettleId, to: Weather, deed: EventId) {
    let old = w.s(s).weather;
    w.sm(s).weather = to;
    let kind = match to {
        Weather::Drought => Some(EventKind::Drought),
        Weather::LongRain => Some(EventKind::LongRain),
        Weather::Flood => Some(EventKind::Flood),
        Weather::Blight => Some(EventKind::Blight),
        Weather::Frost => Some(EventKind::Frost),
        Weather::Hail => Some(EventKind::Hail),
        _ => None,
    };
    match kind {
        Some(k) if old != to => {
            let mut ev = w.ev(k, s).sig(3).reason(Reason::Magic).cause(deed);
            // brought on by a working: it comes when the working was done
            if let Some(d) = w.log.get(deed) {
                if d.slot <= 3 {
                    ev.slot = d.slot;
                }
            }
            let id = w.commit(ev);
            w.sm(s).weather_event = id;
        }
        Some(_) => {}
        None => w.sm(s).weather_event = EventId::NONE,
    }
}

fn sicken(w: &mut World, p: PersonId, severity: u8, outcome: Outcome2, days: i32, deed: EventId) {
    if !w.present(p) || !matches!(w.p(p).health, Health::Well | Health::Frail) {
        return;
    }
    let day = w.day;
    let was_frail = w.p(p).health == Health::Frail;
    let ev = w.ev(EventKind::FellIll, w.p(p).home).actor(p).a(severity as i32).sig(1).reason(Reason::Magic).cause(deed);
    let onset = w.commit(ev);
    let days = days.max(2);
    w.pm(p).health = Health::Ill { since: day, severity, cause: Reason::Illness, outcome, outcome_day: day + days, onset, was_frail };
    w.schedule(day + days, Scheduled::IllnessEnds(p));
}

fn heal(w: &mut World, p: PersonId, kind: u8) {
    let day = w.day;
    if kind == 3 {
        if let Some(pg) = w.p(p).pregnancy {
            w.pm(p).pregnancy = Some(Pregnancy { fatal: false, ..pg });
        }
        return;
    }
    if kind == 2 {
        if w.p(p).health == Health::Frail {
            w.pm(p).health = Health::Well;
        }
        return;
    }
    let Health::Ill { outcome, outcome_day, severity, .. } = w.p(p).health else { return };
    // eased, a body near its end gets a second chance: the crisis is put off,
    // and sometimes it turns (the worse the illness, the less often)
    let turns = outcome == Outcome2::Die && kind == 0 && Rng::keyed(w.seed, p.0 as u64, day as i64, P::EASE).permille(if severity >= 3 { 180 } else { 350 });
    let (o, d) = match kind {
        0 if turns => (Outcome2::RecoverFrail, outcome_day.max(day + 3)),
        0 => (if outcome == Outcome2::RecoverFrail { Outcome2::Recover } else { outcome }, if outcome == Outcome2::Die { outcome_day + 8 } else { (day + 1).min(outcome_day) }),
        4 => (Outcome2::RecoverFrail, outcome_day),
        _ => (Outcome2::Recover, if outcome == Outcome2::Die { (day + 3).min(outcome_day.max(day + 1)) } else { (day + 1).min(outcome_day) }),
    };
    reschedule(w, outcome_day, d, Scheduled::IllnessEnds(p));
    if let Health::Ill { outcome: oo, outcome_day: od, .. } = &mut w.pm(p).health {
        *oo = o;
        *od = d;
    }
}

fn postpone(w: &mut World, p: PersonId, days: i32) {
    match w.p(p).health {
        Health::Ill { outcome_day, .. } => {
            reschedule(w, outcome_day, outcome_day + days, Scheduled::IllnessEnds(p));
            if let Health::Ill { outcome_day: od, .. } = &mut w.pm(p).health {
                *od += days;
            }
        }
        Health::Failing { since, bed_day, end_day, onset } => {
            reschedule(w, bed_day, bed_day + days, Scheduled::TakesToBed(p));
            w.pm(p).health = Health::Failing { since, bed_day: bed_day + days, end_day: end_day + days, onset };
        }
        Health::Bedridden { since, end_day, onset } => {
            reschedule(w, end_day, end_day + days, Scheduled::DeclineEnds(p));
            w.pm(p).health = Health::Bedridden { since, end_day: end_day + days, onset };
        }
        _ => {}
    }
}

fn weaken(w: &mut World, p: PersonId, failing: bool, deed: EventId) {
    if !w.present(p) {
        return;
    }
    let day = w.day;
    if !failing {
        if matches!(w.p(p).health, Health::Well) {
            w.pm(p).health = Health::Frail;
        }
        return;
    }
    if matches!(w.p(p).health, Health::Failing { .. } | Health::Bedridden { .. }) {
        return;
    }
    if let Health::Ill { outcome_day, .. } = w.p(p).health {
        w.unschedule(outcome_day, Scheduled::IllnessEnds(p));
    }
    let ev = w.ev(EventKind::FellIll, w.p(p).home).actor(p).a(3).sig(1).reason(Reason::Magic).cause(deed);
    let onset = w.commit(ev);
    let (bed, end) = (day + 40, day + 70);
    w.pm(p).health = Health::Failing { since: day, bed_day: bed, end_day: end, onset };
    w.schedule(bed, Scheduled::TakesToBed(p));
}

fn forget(w: &mut World, p: PersonId) {
    if !w.present(p) {
        return;
    }
    let ds: Vec<EventId> = w.player.deeds.iter().copied().filter(|&d| crate::lore::knows(w, p, d) || w.p(p).memo.as_deref().map_or(false, |m| m.saw.contains(&d))).collect();
    let all = w.player.deeds.clone();
    let x = w.pm(p);
    x.memo = None;
    for d in ds {
        if !x.forgot.contains(&d) {
            x.forgot.push(d);
        }
    }
    x.beliefs.retain(|b| !all.contains(&b.event));
}

// ----- substances ------------------------------------------------------------------------------------

fn make_substance(w: &mut World, h: HouseId, props: [u8; 8], qty: i32, deed: EventId) {
    if w.h(h).dissolved.is_some() {
        return;
    }
    let props = [props[0].min(100), props[1].min(100), props[2].min(100), props[3].min(8), props[4].min(100), props[5].min(100), props[6].min(100), 0];
    // the nearest the world already has; if close enough, it is that
    let (best, d) = w.substances.iter().enumerate().map(|(i, s)| (i, distance(&s.props, &props))).min_by_key(|x| (x.1, x.0)).unwrap_or((0, 999));
    let sub = if d <= 40 {
        best
    } else {
        w.substances.push(Substance { name: String::new(), props, made: deed, place: w.h(h).settle, price: 0, worked: 0, steps: 0 });
        w.substances.len() - 1
    };
    hold(w, h, sub as u16, qty);
}

fn hold(w: &mut World, h: HouseId, sub: u16, qty: i32) {
    let g = &mut w.hm(h).goods;
    match g.iter_mut().find(|x| x.sub == sub) {
        Some(x) => x.qty += qty,
        None => g.push(Holding { sub, qty }),
    }
    g.retain(|x| x.qty > 0);
}

/// Steps of a new substance's first year: named, tried by a smith, priced by a
/// merchant, sold on, handed to kin. 0 named, 1 smith (b: 2 took / 3 would not), 2 priced, 3 sold, 4 given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatterStep {
    Named = 1,
    Worked = 2,
    Refused = 3,
    Priced = 4,
    Sold = 5,
    Given = 6,
    /// The house that held it was gone; it passed to kin (or to the shrine).
    Inherited = 7,
}

/// A new substance outlives the year it was made: once a month, what a house
/// that is no more held passes to the old head's child (else the shrine
/// keeper); and once a year, where it is kept, the story of how it came is
/// told again over it.
fn matter_after(w: &mut World) {
    let day = w.day;
    if day % 30 != 0 {
        return;
    }
    for i in NATURAL.len()..w.substances.len() {
        let sub = i as u16;
        let Some(made) = w.log.get(w.substances[i].made).map(|e| (e.id, e.day)) else { continue };
        let gone: Vec<HouseId> = w.households.iter().filter(|h| h.dissolved.is_some() && h.goods.iter().any(|g| g.sub == sub && g.qty > 0)).map(|h| h.id).collect();
        for h in gone {
            let qty = w.h(h).goods.iter().find(|g| g.sub == sub).map_or(0, |g| g.qty);
            let head = w.h(h).head;
            let at = w.h(h).settle;
            let kin = if head.is_some() { w.p(head).children.iter().copied().filter(|&c| w.present(c)).min() } else { None };
            let to = kin.or_else(|| of_trade(w, at, Occupation::ShrineKeeper));
            let Some(to) = to else { continue };
            let th = w.p(to).household;
            hold(w, h, sub, -qty);
            hold(w, th, sub, qty);
            let ev = w.ev(EventKind::Matter, w.p(to).home).actor(to).patient(head).a(i as i32).b(MatterStep::Inherited as i32).sig(1).reason(Reason::Custom).cause(made.0);
            w.commit(ev);
        }
        if (day - made.1) % DAYS_PER_YEAR < 30 && day > made.1 + 30 {
            let mut places: Vec<SettleId> = holders(w, sub).into_iter().map(|h| w.h(h).settle).collect();
            places.sort();
            places.dedup();
            for s in places {
                for l in w.sm(s).lore.iter_mut().filter(|l| l.event == made.0) {
                    l.strength = (l.strength as i32 + 25).min(250) as u8;
                }
            }
        }
    }
}

/// What a merchant would ask per unit: by how it shines, lasts, weighs, its colour and how rare it is.
pub fn value(p: &[u8; 8], worked: u8) -> i32 {
    let mut v = 1 + p[2] as i32 / 8 + p[5] as i32 / 12 + p[0] as i32 / 25 + if matches!(p[3], 4 | 1) { 4 } else { 0 };
    if p[7] < 10 {
        v = v * 3;
    }
    if worked == 2 {
        v /= 2;
    }
    v.max(1)
}

fn holders(w: &World, sub: u16) -> Vec<HouseId> {
    let mut v: Vec<HouseId> = w.households.iter().filter(|h| h.dissolved.is_none() && h.goods.iter().any(|g| g.sub == sub && g.qty > 0)).map(|h| h.id).collect();
    v.sort();
    v
}

fn of_trade(w: &World, s: SettleId, o: Occupation) -> Option<PersonId> {
    w.s(s).residents.iter().copied().filter(|&r| w.present(r) && w.p(r).occupation == o).min_by_key(|&r| (w.p(r).born, r))
}

/// Once a day: new substances go through people's hands.
fn matter_daily(w: &mut World) {
    matter_after(w);
    let day = w.day;
    for i in NATURAL.len()..w.substances.len() {
        let sub = &w.substances[i];
        let Some(made) = w.log.get(sub.made) else { continue };
        let age = day - made.day;
        if !(1..=420).contains(&age) {
            continue;
        }
        let h0 = hash4(w.seed, i as u64, made.day as u64, P::MATTER as u64);
        let due = |k: u64, lo: i32, span: u64| lo + ((h0 >> (k * 8)) % span) as i32;
        let steps = sub.steps;
        let place = sub.place;
        let hs = holders(w, i as u16);
        let Some(&holder) = hs.first() else { continue };
        let hs_place = w.h(holder).settle;
        let market = if w.s(hs_place).market.is_some() { w.s(hs_place).market } else { hs_place };
        let mut rng = Rng::keyed(w.seed, i as u64, day as i64, P::MATTER);
        let ev_of = |w: &World, actor: PersonId, step: MatterStep, at: SettleId| w.ev(EventKind::Matter, at).actor(actor).a(i as i32).b(step as i32).sig(2).reason(Reason::Custom).cause(w.substances[i].made);
        if steps & 1 == 0 && age >= due(0, 2, 8) {
            // the first to handle it name it, in their own sounds
            let namer = w.h(holder).members.iter().copied().filter(|&m| w.present(m) && w.p(m).age_on(day) >= 12).max_by_key(|&m| (w.p(m).traits.bold as i32, m));
            let Some(namer) = namer else { continue };
            let culture = w.s(hs_place).culture;
            let mut name = names::make_place(&mut rng, culture);
            for _ in 0..10 {
                if !w.substances.iter().any(|s| s.name == name) {
                    break;
                }
                name = names::make_place(&mut rng, culture);
            }
            w.substances[i].name = name;
            w.substances[i].steps |= 1;
            let ev = ev_of(w, namer, MatterStep::Named, hs_place);
            w.commit(ev);
        } else if steps & 1 != 0 && steps & 2 == 0 && age >= due(1, 12, 30) {
            let smith = of_trade(w, hs_place, Occupation::Smith).or_else(|| of_trade(w, market, Occupation::Smith));
            w.substances[i].steps |= 2;
            let Some(smith) = smith else { continue };
            let p = w.substances[i].props;
            let took = p[6] >= 35 && p[1] <= 85;
            w.substances[i].worked = if took { 1 } else { 2 };
            if took {
                w.hm(holder).wealth += 4;
            }
            let at = w.p(smith).home;
            let ev = ev_of(w, smith, if took { MatterStep::Worked } else { MatterStep::Refused }, at).patient(w.h(holder).head);
            w.commit(ev);
        } else if steps & 2 != 0 && steps & 4 == 0 && age >= due(2, 25, 60) {
            let merchant = of_trade(w, market, Occupation::Merchant).or_else(|| of_trade(w, hs_place, Occupation::Merchant));
            w.substances[i].steps |= 4;
            let Some(m) = merchant else { continue };
            let price = value(&w.substances[i].props, w.substances[i].worked);
            w.substances[i].price = price;
            let at = w.p(m).home;
            let ev = ev_of(w, m, MatterStep::Priced, at).patient(w.h(holder).head);
            w.commit(ev);
        } else if steps & 4 != 0 && steps & 8 == 0 && age >= due(3, 90, 120) {
            w.substances[i].steps |= 8;
            let merchant = of_trade(w, market, Occupation::Merchant).or_else(|| of_trade(w, hs_place, Occupation::Merchant));
            let Some(m) = merchant else { continue };
            let qty = w.h(holder).goods.iter().find(|g| g.sub == i as u16).map_or(0, |g| g.qty);
            let sell = qty / 2;
            if sell <= 0 {
                continue;
            }
            let price = w.substances[i].price.max(1);
            w.hm(holder).wealth += sell * price;
            hold(w, holder, i as u16, -sell);
            let mh = w.p(m).household;
            if mh != holder {
                hold(w, mh, i as u16, sell);
            }
            let at = w.p(m).home;
            let ev = ev_of(w, m, MatterStep::Sold, at).patient(w.h(holder).head);
            w.commit(ev);
        } else if steps & 8 != 0 && steps & 16 == 0 && age >= due(4, 200, 150) {
            w.substances[i].steps |= 16;
            // handed on: to a child married into another house, else a gift to the shrine keeper
            let head = w.h(holder).head;
            if !w.present(head) {
                continue;
            }
            let kin = w.p(head).children.iter().copied().filter(|&c| w.present(c) && w.p(c).household != holder).min();
            let to = kin.or_else(|| of_trade(w, hs_place, Occupation::ShrineKeeper).filter(|&k| w.p(k).household != holder));
            let Some(to) = to else { continue };
            let qty = w.h(holder).goods.iter().find(|g| g.sub == i as u16).map_or(0, |g| g.qty);
            if qty <= 0 {
                continue;
            }
            hold(w, holder, i as u16, -1);
            let th = w.p(to).household;
            hold(w, th, i as u16, 1);
            let ev = ev_of(w, head, MatterStep::Given, hs_place).patient(to);
            w.commit(ev);
        }
        let _ = place;
    }
}

/// A substance in words: 「重く、柔らかく、黄色く光る、錆びない金属」
pub fn substance_words(s: &Substance) -> String {
    let p = &s.props;
    let mut v: Vec<String> = Vec::new();
    if p[0] >= 80 {
        v.push("ひどく重い".into());
    } else if p[0] <= 20 {
        v.push("軽い".into());
    }
    if p[1] <= 30 {
        v.push("爪で跡がつくほど柔らかい".into());
    } else if p[1] >= 85 {
        v.push("刃も通らないほど硬い".into());
    }
    let colour = COLOURS[(p[3] as usize).min(8)];
    if p[2] >= 60 {
        v.push(format!("{colour}に光る"));
    } else {
        v.push(format!("{colour}の"));
    }
    if p[5] >= 90 {
        v.push("錆も曇りも寄せつけない".into());
    }
    let what = if p[2] >= 40 && p[0] >= 60 { "金属" } else if p[1] >= 60 { "石" } else { "塊" };
    format!("{}{what}", v.join("、"))
}

/// The same, short, as people say it after the first telling: 「黄色に光る重い金属」
pub fn substance_short(s: &Substance) -> String {
    let p = &s.props;
    let colour = COLOURS[(p[3] as usize).min(8)];
    let look = if p[2] >= 60 { format!("{colour}に光る") } else { format!("{colour}の") };
    let heft = if p[0] >= 80 { "重い" } else if p[0] <= 20 { "軽い" } else { "" };
    let what = if p[2] >= 40 && p[0] >= 60 { "金属" } else if p[1] >= 60 { "石" } else { "塊" };
    format!("{look}{heft}{what}")
}

// ----- the land's mana -------------------------------------------------------------------------------

/// Once a day: mana comes back to the caster and to the land.
pub fn daily(w: &mut World) {
    let day = w.day;
    crate::mana::daily(w);
    w.laws.local.retain(|l| l.until == 0 || l.until >= day);
    if w.substances.len() > NATURAL.len() {
        matter_daily(w);
    }
}

/// The land's mana, as the caster feels it standing there.
pub fn land_words(w: &World, s: SettleId) -> &'static str {
    crate::mana::land_felt(w, s, w.player.sight.max(60))
}

/// The caster's own reserve, as they feel it.
pub fn self_words(w: &World) -> &'static str {
    let p = &w.player;
    let r = p.mana * 100 / p.mana_max.max(1);
    match r {
        x if x > 110 => "身の内に、溜めこんだ気が張りつめている。",
        90..=110 => "身の内の泉は満ちている。",
        50..=89 => "身の内の泉は、底が見えるほどではない。",
        15..=49 => "身の内の泉が浅い。少し歩くと息が切れる。",
        _ => "身の内の泉が涸れかけている。指先が冷たい。",
    }
}

// ----- study and experiment --------------------------------------------------------------------------

/// What an experiment can do when it slips, by topic (all real, all logged):
/// 0 a well overflows (a house's stores spoil), 1 a shed catches (a small fire),
/// 2 a frost on the gardens (food), 3 a patch of weeds runs wild (food, the other way),
/// 4 the caster is drained, 5 a neighbour runs a light fever, 6 a pot turns strange,
/// 7 a neighbour loses a morning from memory, 8 a neighbour takes against the caster,
/// 9 a wall cracks, 10 the land around dims, 11 nothing grips; only the star is seen.
pub const MISHAPS: [&str; 12] = ["well", "shed", "frost", "weeds", "drained", "fever", "pot", "morning", "dislike", "wall", "dim", "star"];

pub struct StudyResult {
    pub days: i32,
    pub observations: Vec<usize>,
}

/// Spend days on a topic: the world goes on; understanding grows (unseen);
/// what is seen goes in the notebook.
pub fn study(w: &mut World, topic: u8, days: i32) -> Result<StudyResult, String> {
    if w.player.travelling.is_some() {
        return Err("on the road".to_string());
    }
    if !(1..=360).contains(&days) {
        return Err("days must be 1..=360".to_string());
    }
    let here = w.player.loc;
    let start = w.player.notebook.len();
    let from = w.day;
    for k in 0..days {
        let lvl = grasp_of(&w.player.grasp, topic) as i32;
        let mut rng = Rng::keyed(w.seed, topic as u64, w.day as i64, P::STUDY);
        let gain = if lvl >= 5 { 0 } else { 150 / (lvl + 1) + rng.below(20) as i32 };
        let pts = points_mut(&mut w.player.grasp, topic);
        *pts = (*pts as i32 + gain).min(5999) as u16;
        if rng.permille(140) {
            experiment(w, topic, lvl, &mut rng);
        }
        if k + 1 < days {
            w.step_day();
        }
    }
    let ob = Observation { day: from, place: here, kind: 1, comp: Comp::new(0, 0, 0, 0, 1), target: PersonId::NONE, expected: 0, expected_cost: 0, outcome: 0, drawn: 0, land_drawn: 0, event: EventId::NONE, topic, days: days as u16, truth: 0 };
    note(w, ob);
    let end = w.player.notebook.len();
    Ok(StudyResult { days, observations: (start.min(end)..end).collect() })
}

fn experiment(w: &mut World, topic: u8, lvl: i32, rng: &mut Rng) {
    let here = w.player.loc;
    let slip = rng.permille((420 - lvl * 70).max(40) as u32);
    let q = if topic < QN as u8 { topic } else if topic == T_SCALE { Q_MANA } else if topic == T_PRECISION { Q_MEMORY } else { [Q_WATER, Q_GROWTH, Q_MANA, Q_WATER, Q_FIRE, Q_MATTER][((topic - T_OP) % 6) as usize] };
    let mishap = match q {
        Q_WATER => 0,
        Q_FIRE => 1,
        Q_WARMTH => 2,
        Q_GROWTH => 3,
        Q_LIFE => 4,
        Q_FEVER => 5,
        Q_MATTER => 6,
        Q_MEMORY => 7,
        Q_FEELING => 8,
        Q_GROUND => 9,
        Q_MANA => 10,
        _ => 11,
    };
    let rs: Vec<PersonId> = w.s(here).residents.iter().copied().filter(|&r| w.present(r) && w.p(r).age_on(w.day) >= 6).collect();
    let near = if rs.is_empty() { PersonId::NONE } else { rs[rng.below(rs.len() as u32) as usize] };
    let mut patient = PersonId::NONE;
    let mut wit: Vec<PersonId> = Vec::new();
    if slip {
        match mishap {
            0 | 6 | 9 if near.is_some() => {
                let h = w.p(near).household;
                let by = [2, 0, 0, 0, 0, 0, 1, 0, 0, 3][mishap];
                w.hm(h).wealth -= by.min(w.h(h).wealth.max(0));
                patient = near;
            }
            1 if near.is_some() => {
                let h = w.p(near).household;
                let loss = (w.h(h).wealth.max(0) / 10).max(1).min(w.h(h).wealth.max(0));
                w.hm(h).wealth -= loss;
                patient = near;
                let ev = w.ev(EventKind::Fire, here).sig(2).actor(w.h(h).head).a(loss).b(h.0 as i32).reason(Reason::Magic);
                let f = w.commit(ev);
                w.sm(here).fire_event = f;
            }
            2 => {
                let st = w.sm(here);
                st.food = (st.food - 5).max(0);
            }
            3 => w.sm(here).food += 3,
            4 => w.player.mana = w.player.mana * 7 / 10,
            5 if near.is_some() && w.p(near).health == Health::Well => {
                sicken(w, near, 1, Outcome2::Recover, 6, EventId::NONE);
                patient = near;
            }
            7 if near.is_some() => {
                patient = near;
                if let Some(&last) = w.p(near).life.last() {
                    let x = w.pm(near);
                    if !x.forgot.contains(&last) {
                        x.forgot.push(last);
                    }
                }
            }
            8 if near.is_some() => {
                patient = near;
                let m = mage::meet(w, near);
                m.regard = (m.regard as i32 - 10).max(-100) as i8;
            }
            10 => {
                let st = w.sm(here);
                st.mana -= st.mana_base / 5;
                st.mana = st.mana.max(0);
            }
            _ => {}
        }
        if patient.is_some() && mishap != 7 {
            let mut r2 = Rng::keyed(w.seed, patient.0 as u64, w.day as i64, P::STUDY + 1);
            wit = mind::neighbours(w, patient, &mut r2, 2, 10);
            wit.retain(|&q| q != patient);
            wit.truncate(1);
        }
    }
    let mut ev = w.ev(EventKind::Experiment, here).actor(PLAYER).patient(patient).a(topic as i32).b(if slip { mishap as i32 } else { -1 }).sig(if slip && patient.is_some() { 1 } else { 0 }).reason(Reason::Magic);
    ev.witnesses = wit;
    let id = w.commit(ev);
    let ob = Observation { day: w.day, place: here, kind: 2, comp: Comp::new(0, q, 0, 0, 1), target: patient, expected: 0, expected_cost: 0, outcome: if slip { 1 } else { 0 }, drawn: 0, land_drawn: 0, event: id, topic: if slip { mishap as u8 } else { 255 }, days: 0, truth: 0 };
    note(w, ob);
}

// ----- the old workings and the folk ones ------------------------------------------------------------

pub struct OldWorking {
    pub name: &'static str,
    pub reading: &'static str,
    pub comp: (u8, u8, u8, u8, u8),
    /// Where it came from (authored: the trouble it was made for, who and where).
    pub origin: &'static str,
}

/// What the mage carried in from four hundred years of travel. Each is
/// someone's trouble, fossilised.
pub const OLD_WORKINGS: [OldWorking; 11] = [
    OldWorking { name: "繕い", reading: "つくろい", comp: (O_ADD, Q_MATTER, S_THING, D_INSTANT, 1), origin: "四百年ほど前、ミルネの渡し場で、鋳掛け屋のハルデが編んだ。嫁入り道具の鍋が割れたと泣く娘を前に、火を使わずに継ぐ法を考えたのがはじまりだという。あなたはそれを、ハルデの孫から鍋ひとつと引き換えに教わった。" },
    OldWorking { name: "熱冷まし", reading: "ねつさまし", comp: (O_REMOVE, Q_WARMTH, S_PERSON, D_DAY, 1), origin: "乳母のセヴィアが、夜ごと熱を出す主家の末っ子を抱いて、眠らずに編みあげた。子守唄の形をしているのはそのためだ。冷やした布の代わりに、息で熱を外へ連れ出す。" },
    OldWorking { name: "命綱", reading: "いのちづな", comp: (O_ADD, Q_LIFE, S_PERSON, D_INSTANT, 2), origin: "疫病の年に七人の子を亡くした薬師オルドが、八人目の子の枕もとで、ほどけかけた糸を指先で探り当てた。オルドは『結べる糸と、結べない糸がある』とだけ書き残して死んだ。" },
    OldWorking { name: "火伏せ", reading: "ひぶせ", comp: (O_REMOVE, Q_FIRE, S_HOUSE, D_INSTANT, 2), origin: "ひと晩で港町の半分を焼いた大火のあと、焼け出された瓦職人の娘ネーラが考えた。火を消すのではない。火に『眠れ』と言い聞かせるのだ。" },
    OldWorking { name: "空返し", reading: "そらがえし", comp: (O_MOVE, Q_WATER, S_PLACE, D_SEASON, 2), origin: "三年続いた日照りの末に、雨を待つのをやめた羊飼いの老人ディーヴァが編んだ。山の向こうに居すわった雲を呼び返すかわりに、その年、彼はひと言も口をきかなかったという。" },
    OldWorking { name: "熱送り", reading: "ねつおくり", comp: (O_REMOVE, Q_FEVER, S_PLACE, D_INSTANT, 2), origin: "流行り病で閉ざされた港町で、渡し守の女アストリが編んだ。病を小舟に乗せて沖へ送り出す形をしている。送られた熱がどこへ行ったのかは、誰も知らない。" },
    OldWorking { name: "病み付け", reading: "やみつけ", comp: (O_ADD, Q_FEVER, S_PERSON, D_SEASON, 2), origin: "熱冷ましを裏返したもの。セヴィアの弟子のひとりが、乳母に辛くあたった主人に一度だけ使い、それきり師のもとを去った。術は、作った者の手を離れれば、どちらにも転ぶ。" },
    OldWorking { name: "命断ち", reading: "いのちだち", comp: (O_REMOVE, Q_LIFE, S_PERSON, D_INSTANT, 3), origin: "オルドが命綱を編んだ同じ年、同じ枕もとで生まれた。結べない糸を前に、長い苦しみだけでも終わらせてやりたいと願ったのが、はじまりだった。" },
    OldWorking { name: "火付け", reading: "ひつけ", comp: (O_ADD, Q_FIRE, S_HOUSE, D_INSTANT, 2), origin: "ネーラが火伏せを編むより前に、火に『起きろ』と言う法は、とうにあった。誰が作ったかを語る者はいない。" },
    OldWorking { name: "枯らし", reading: "からし", comp: (O_REMOVE, Q_GROWTH, S_PLACE, D_SEASON, 2), origin: "空返しの最初の失敗から生まれた。ディーヴァが呼び返したつもりの雲は、隣の谷の雨だった。隣の谷では、その年、麦が立ち枯れた。" },
    OldWorking { name: "地崩し", reading: "じくずし", comp: (O_REMOVE, Q_GROUND, S_PLACE, D_INSTANT, 3), origin: "坑道の落盤からただひとり生き残った坑夫イェルクが、坑主の館を崩すために編んだ。館は崩れた。坑夫たちの長屋も、同じ揺れで崩れた。" },
];

pub fn old_comp(o: &OldWorking) -> Comp {
    let (op, q, s, d, p) = o.comp;
    Comp::new(op, q, s, d, p)
}

/// Rites and recipes found in the world: someone found a composition long ago;
/// most of the rite is form, one part is the core.
pub struct Folk {
    pub key: &'static str,
    pub name: &'static str,
    /// Who keeps it.
    pub keeper: Occupation,
    pub comp: (u8, u8, u8, u8, u8),
    /// What the rite looks like.
    pub form: &'static str,
    /// What, taken apart, it turns out to be.
    pub core: &'static str,
}

pub const FOLK: [Folk; 4] = [
    Folk { key: "rain_dance", name: "雨乞いの舞", keeper: Occupation::ShrineKeeper, comp: (O_MOVE, Q_WATER, S_PLACE, D_SEASON, 1), form: "鈴を振り、隣の谷のほうへ三度頭を下げ、水甕の水を土に返す。", core: "鈴も舞も飾りだった。芯は三度の礼のほうにある。あれは雨を呼んでいるのではない。隣の谷の雨を、こちらへ引いている。" },
    Folk { key: "green_rite", name: "青葉の祓い", keeper: Occupation::ShrineKeeper, comp: (O_ADD, Q_GROWTH, S_PLACE, D_SEASON, 1), form: "病んだ麦の穂を一本抜いて祠に供え、畦を素足で歩く。", core: "祓いの言葉はほとんどが形ばかりだ。ただ、素足で畦を踏む歩みの拍子だけが、土地の気を麦へ流している。" },
    Folk { key: "house_brew", name: "家伝の煎じ", keeper: Occupation::Healer, comp: (O_ADD, Q_LIFE, S_PERSON, D_INSTANT, 1), form: "七種の草を、決まった順に、決まった数だけ鍋へ落とし、病み上がりの者に飲ませる。", core: "草の大半は香りづけだった。芯は、煎じる者が鍋に手をかざして数を数える、その間だけにある。弱った糸をひとすじ足している。" },
    Folk { key: "fever_song", name: "熱冷ましの歌", keeper: Occupation::Healer, comp: (O_REMOVE, Q_WARMTH, S_PERSON, D_DAY, 1), form: "熱を出した子の額に手を当て、母親が低く歌う。歌詞は土地ごとに違う。", core: "歌詞は何でもよかった。芯は、息を吐く長さにある。熱を、吐く息に乗せて外へ出している。セヴィアの熱冷ましと、同じ根だ。" },
];

pub fn folk_comp(f: &Folk) -> Comp {
    let (op, q, s, d, p) = f.comp;
    Comp::new(op, q, s, d, p)
}

/// Folk workings that can be watched here (someone keeps them).
pub fn folk_here(w: &World) -> Vec<(usize, PersonId)> {
    let here = w.player.loc;
    FOLK.iter().enumerate().filter_map(|(i, f)| of_trade(w, here, f.keeper).filter(|&k| w.p(k).age_on(w.day) >= 25).map(|k| (i, k))).collect()
}

/// Watch a folk working and take it apart (three days). Its composition goes
/// into the grimoire with the keeper's name on it.
pub fn analyse(w: &mut World, key: &str) -> Result<(usize, PersonId, EventId), String> {
    let Some(i) = FOLK.iter().position(|f| f.key == key) else { return Err("unknown working".to_string()) };
    let Some(&(_, keeper)) = folk_here(w).iter().find(|x| x.0 == i) else { return Err("no one here keeps that".to_string()) };
    if w.player.grimoire.iter().any(|s| s.name == FOLK[i].name) {
        return Err("already in the grimoire".to_string());
    }
    let here = w.player.loc;
    w.step(2);
    if !w.present(keeper) {
        return Err("the keeper is gone".to_string());
    }
    let persona = w.player.persona;
    let mut ev = w.ev(EventKind::SpellTaught, here).actor(keeper).patient(PLAYER).a(i as i32).b(persona as i32).sig(1).reason(Reason::Magic);
    ev.witnesses = Vec::new();
    let id = w.commit(ev);
    mage::meet(w, keeper);
    let c = folk_comp(&FOLK[i]);
    w.player.grimoire.push(Saved { name: FOLK[i].name.to_string(), comp: c, old: -1 - i as i32, event: id, day: w.day });
    let q = c.quantity;
    let pts = points_mut(&mut w.player.grasp, q);
    *pts = (*pts + 300).min(5999);
    let ob = Observation { day: w.day, place: here, kind: 3, comp: c, target: keeper, expected: 0, expected_cost: 0, outcome: 0, drawn: 0, land_drawn: 0, event: id, topic: i as u8, days: 3, truth: 0 };
    note(w, ob);
    Ok((i, keeper, id))
}

/// Save a composition under a name (the player's own finding).
pub fn save(w: &mut World, name: &str, c: Comp) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 16 || names::find_forbidden(name).is_some() {
        return Err("that name cannot be used".to_string());
    }
    if !c.valid() {
        return Err("not a composition".to_string());
    }
    if w.player.grimoire.iter().any(|s| s.name == name) {
        return Err("a working of that name is already written".to_string());
    }
    // where it was first found: the first time it held
    let first = w.player.notebook.iter().find(|o| o.kind == 0 && o.outcome == 0 && o.comp == c).map_or(EventId::NONE, |o| o.event);
    w.player.grimoire.push(Saved { name: name.to_string(), comp: c, old: 0, event: first, day: w.day });
    Ok(())
}

/// The grimoire at the start: the old workings.
pub fn first_grimoire() -> Vec<Saved> {
    OLD_WORKINGS.iter().enumerate().map(|(i, o)| Saved { name: o.name.to_string(), comp: old_comp(o), old: i as i32, event: EventId::NONE, day: 0 }).collect()
}

/// A saved working's origin, in words.
pub fn origin_text(w: &World, s: &Saved) -> String {
    if s.old >= 0 {
        return OLD_WORKINGS[s.old as usize].origin.to_string();
    }
    if s.old < 0 {
        let f = &FOLK[(-1 - s.old) as usize];
        let ev = w.log.get(s.event);
        let (t, place, when) = match ev {
            Some(e) => (crate::narrate::person_ref(w, e.actor, crate::narrate::RefStyle::Trade, e.day), crate::narrate::sname(w, e.place), crate::narrate::year_text(e.day)),
            None => ("土地の者".to_string(), "どこか".to_string(), "いつか".to_string()),
        };
        return format!("{place}で{t}が守っていた「{}」。{}{when}、あなたはそれを見せてもらい、ほどいた。{}", f.name, f.form, f.core);
    }
    match w.log.get(s.event) {
        Some(e) => format!("{}、{}で、はじめて形になった。", crate::narrate::year_text(e.day), crate::narrate::sname(w, e.place)),
        None => "まだ一度も試していない。".to_string(),
    }
}

// ----- what the world says of what is beyond -------------------------------------------------------

/// Sayings about what lies beyond mortal craft, as people hold them (not the truth).
pub struct Saying {
    /// Which culture says it (255: written in an old mage's notes).
    pub culture: u8,
    pub domain: u8,
    pub text: &'static str,
    /// Omniscient: whether it is so.
    pub true_: bool,
}

pub const SAYINGS: [Saying; 4] = [
    Saying { culture: 0, domain: DOM_TIME, text: "時は、あのひとのものだ。過ぎた日を返してくれと頼めるのは、あのひとにだけだよ。", true_: true },
    Saying { culture: 255, domain: DOM_DEATH, text: "死んだ者は呼び戻せない。結べるのは、まだほどけきっていない糸だけだ。――薬師オルドの覚え書き", true_: true },
    Saying { culture: 1, domain: DOM_STAR, text: "あの星は、誰の手も届かないところで燃えている。神さまの手もね。", true_: true },
    Saying { culture: 2, domain: DOM_ORDER, text: "名を知らない相手には、まじないはかからない。だから旅の者には本当の名を言うんじゃないよ。", true_: false },
];

// ----- notebook in words -----------------------------------------------------------------------------

/// One observation, as the mage wrote it: what was tried and what happened. No reasons.
pub fn observation_text(w: &World, o: &Observation) -> String {
    let date = crate::narrate::month_day_text(o.day);
    let place = crate::narrate::sname(w, o.place);
    match o.kind {
        1 => format!("{date}から{}日、{place}で{}のことを考えて過ごした。", o.days, topic_name(o.topic)),
        2 => {
            if o.outcome == 0 {
                format!("{date}、{place}で{}を小さく試した。手応えがあった。", qname(o.comp.quantity))
            } else {
                let who = if o.target.is_some() { crate::narrate::person_ref(w, o.target, crate::narrate::RefStyle::Trade, o.day) } else { String::new() };
                let what = match o.topic {
                    0 => format!("{who}の家の井戸が溢れ、蓄えが濡れた。"),
                    1 => format!("{who}の家の物置から火が出た。"),
                    2 => "あくる朝、畑に季節外れの霜が降りていた。".to_string(),
                    3 => "畑の隅の雑草が、一晩で腰の高さまで伸びた。".to_string(),
                    4 => "試しているうちに膝が折れた。しばらく立てなかった。".to_string(),
                    5 => format!("{who}が軽い熱を出した。"),
                    6 => format!("{who}の家の鍋がひとつ、妙な色に変わった。"),
                    7 => format!("{who}が、その朝のことをまるで覚えていなかった。"),
                    8 => format!("{who}が、こちらを見る目つきを変えた。"),
                    9 => format!("{who}の家の壁にひびが入った。"),
                    10 => "あたりの気が、急に薄くなった。".to_string(),
                    _ => "何をしても手応えがなかった。ただ、夜空のあの星が、少し近くに見えた。".to_string(),
                };
                format!("{date}、{place}で{}を試していて、しくじった。{what}", qname(o.comp.quantity))
            }
        }
        3 => format!("{date}、{place}で「{}」を見せてもらい、ほどいた。芯は「{}」だった。", FOLK.get(o.topic as usize).map_or("", |f| f.name), comp_words(&o.comp)),
        _ => {
            let expect = match o.expected {
                0 => "効くはずだった。",
                1 => "効くかどうかは分からなかった。",
                2 => "何も起きないだろうと思っていた。",
                _ => "気が足りないかもしれないと思っていた。",
            };
            let cost = if o.drawn + o.land_drawn > 0 {
                let felt = |x: i32| if x >= 300_000 { "ごっそりと" } else if x >= 50_000 { "かなり" } else if x >= 5_000 { "いくらか" } else { "わずかに" };
                let mut s = format!("身の内の気が{}減った。", felt(o.drawn));
                if o.land_drawn > 0 {
                    s.push_str(&format!("土地の気も{}吸い上げた。", felt(o.land_drawn)));
                }
                if o.expected_cost > 0 {
                    let all = o.drawn + o.land_drawn;
                    if all * 10 > o.expected_cost * 12 {
                        s.push_str("思っていたより重かった。");
                    } else if all * 10 < o.expected_cost * 8 && o.outcome == 0 {
                        s.push_str("思っていたより軽かった。");
                    }
                }
                s
            } else {
                String::new()
            };
            let seen = outcome_text(w, o);
            format!("{date}、{place}で「{}」を試した。{expect}{seen}{cost}", comp_words(&o.comp))
        }
    }
}

/// What the caster saw happen.
pub fn outcome_text(w: &World, o: &Observation) -> String {
    let q = o.comp.quantity;
    match Outcome::from_code(o.outcome as i32) {
        Outcome::Took => match w.log.get(o.event) {
            Some(_) => "術は通った。".to_string(),
            None => "術は通った。".to_string(),
        },
        Outcome::Nothing => "何も起こらなかった。気も動かなかった。".to_string(),
        Outcome::Dispersed => "気は確かに出ていった。だが何にも触れず、霧のように抜けていった。".to_string(),
        Outcome::Faltered => "途中で身の内の泉が尽きた。形になりかけたものが、指のあいだからこぼれた。".to_string(),
        Outcome::Collapsed => match q {
            Q_WATER => "雲が寄りかけ、ほどけて散った。".to_string(),
            Q_FIRE => "火の粉がひとつ浮かび、消えた。".to_string(),
            Q_MEMORY | Q_FEELING => "相手の目が一瞬遠くなり、すぐに戻った。".to_string(),
            Q_GROUND => "地面がかすかに鳴り、それきりだった。".to_string(),
            _ => "一瞬、形になった。そして崩れた。".to_string(),
        },
        Outcome::Spilled => {
            let other = w.log.get(o.event).map(|e| e.third).filter(|p| p.is_some());
            match other {
                Some(p) => format!("術は狙いを外れ、{}のほうへ落ちた。", crate::narrate::person_ref(w, p, crate::narrate::RefStyle::Trade, o.day)),
                None => "術は狙いを外れ、どこかへ落ちた。".to_string(),
            }
        }
        Outcome::Rebound => "術が跳ね返り、胸を打った。しばらく息ができなかった。何かが、戻ってこない気がする。".to_string(),
    }
}

/// What a working of knowing showed.
pub fn insight_text(w: &World, i: &Insight) -> String {
    let s = if i.subject & PERSON_BIT == 0 && (i.subject as usize) < w.settlements.len() { SettleId(i.subject as u16) } else { w.player.loc };
    match i.quantity {
        Q_WATER | Q_GROWTH => {
            let what = match i.a {
                0 => "よく実る年",
                1 => "並の年",
                2 => "実りの薄い年",
                3 => "日照りの年",
                4 => "長雨の年",
                5 => "出水の年",
                6 => "麦が病む年",
                7 => "遅霜の年",
                _ => "雹の降る年",
            };
            if i.b > 0 {
                format!("この土地の今年の空は、{what}だ。刈り入れまで、あと{}日ほど。", i.b)
            } else {
                format!("この土地の今年の空は、{what}だった。刈り入れはもう済んでいる。")
            }
        }
        Q_LIFE | Q_FEVER if i.subject & PERSON_BIT != 0 => {
            let who = crate::narrate::person_ref(w, PersonId(i.subject & !PERSON_BIT), crate::narrate::RefStyle::Trade, i.day);
            match i.a {
                2 => format!("{who}の糸は、ほどけかけている。このままなら、{}日ほどで切れる。", i.b.max(1)),
                1 => format!("{who}の熱は、いずれ引く。"),
                3 => format!("{who}の糸は、老いてほどけていく糸だ。"),
                4 => format!("{who}の体には、病み上がりの弱りが残っている。"),
                _ => if i.b > 0 { format!("{who}のお腹の子の糸が、母親の糸と絡まっている。") } else { format!("{who}の糸は、しっかりしている。") },
            }
        }
        Q_MANA => format!("{}", land_words(w, s)),
        Q_FIRE => if i.a == 1 { "いま、どこかで火が燃えている。".to_string() } else { "火の気はない。".to_string() },
        Q_STAR | Q_TIME => "何も掴めなかった。指が空を切った。".to_string(),
        _ => format!("{}のことを、しばらく見ていた。", qname(i.quantity)),
    }
}

// ----- what a working would do, in words -------------------------------------------------------------

fn weather_word(x: Weather) -> &'static str {
    match x {
        Weather::Good => "よく実る空",
        Weather::Normal => "並の空",
        Weather::Poor => "実りの薄い空",
        Weather::Drought => "日照り",
        Weather::LongRain => "長雨",
        Weather::Flood => "出水",
        Weather::Blight => "麦の病",
        Weather::Frost => "遅霜",
        Weather::Hail => "雹",
    }
}

/// What the year's fields come to under a weather.
fn harvest_word(x: Weather) -> &'static str {
    match x {
        Weather::Good => "よく実る",
        Weather::Normal => "並の出来に落ち着く",
        Weather::Poor => "実りが薄くなる",
        Weather::Drought => "日照りに焼ける",
        Weather::LongRain => "長雨に腐る",
        Weather::Flood => "水に浸かる",
        Weather::Blight => "麦が病む",
        Weather::Frost => "遅霜にやられる",
        Weather::Hail => "雹に打たれる",
    }
}

/// The expected effect of a working, as the mage pictures it (one sentence per kind of change).
pub fn effect_text(w: &World, e: &Effects) -> String {
    let day = w.day;
    let who = |p: PersonId| crate::narrate::person_ref(w, p, crate::narrate::RefStyle::Trade, day);
    let pl = |s: SettleId| crate::narrate::sname(w, s);
    let head = |h: HouseId| who(w.h(h).head);
    let mut out: Vec<String> = Vec::new();
    let count = |f: &dyn Fn(&Change) -> bool| e.changes.iter().filter(|c| f(c)).count();
    let mut said: Vec<&'static str> = Vec::new();
    for c in &e.changes {
        let (key, text): (&'static str, String) = match c {
            Change::Weather { s, to } => ("w", format!("{}の今年の畑は{}", pl(*s), harvest_word(*to))),
            Change::HoldWeather { s, to, until_year } => ("hw", format!("{}では{}年先まで{}が続く", pl(*s), crate::narrate::kanji((until_year - year_of(day)).max(1)), weather_word(*to))),
            Change::Fertility { s, by } => ("fe", format!("{}の土が{}", pl(*s), if *by > 0 { "肥える" } else { "痩せる" })),
            Change::PlotsMax { s, by } => ("pm", format!("{}の拓ける土地が{}", pl(*s), if *by > 0 { "広がる" } else { "狭まる" })),
            Change::Food { s, by } => ("fo", format!("{}の蔵の麦が{}", pl(*s), if *by > 0 { "増える" } else { "減る" })),
            Change::Fire { h, deaths, .. } => {
                let n = count(&|c| matches!(c, Change::Fire { .. }));
                let d: usize = e.changes.iter().map(|c| if let Change::Fire { deaths, .. } = c { deaths.len() } else { 0 }).sum();
                let tail = if d > 0 { format!("、{}人が焼け死ぬ", crate::narrate::kanji(d as i32)) } else { String::new() };
                let _ = deaths;
                ("fi", if n == 1 { format!("{}の家が燃える{tail}", head(*h)) } else { format!("{}軒の家が燃える{tail}", crate::narrate::kanji(n as i32)) })
            }
            Change::Quench { fire } => ("qu", format!("燃えている{}の家の火が鎮まる", who(w.log.events[fire.ix()].actor))),
            Change::Ward { s, until } => ("wa", format!("{}では{}日のあいだ火事が出ない", pl(*s), crate::narrate::kanji(until - day))),
            Change::Mild { s, .. } => ("mi", format!("{}の寒さがゆるむ", pl(*s))),
            Change::Winter { s, .. } => ("wi", format!("{}に季節外れの寒さが居すわる", pl(*s))),
            Change::Illness { p, outcome, .. } => {
                let n = count(&|c| matches!(c, Change::Illness { .. }));
                let fatal = *outcome == Outcome2::Die;
                ("il", if n == 1 { format!("{}が{}病に倒れる", who(*p), if fatal { "命取りの" } else { "" }) } else { format!("{}人が病に倒れる", crate::narrate::kanji(n as i32)) })
            }
            Change::Heal { p, kind } => {
                let n = count(&|c| matches!(c, Change::Heal { .. }));
                if n > 1 {
                    ("he", format!("{}人の病や弱りが癒える", crate::narrate::kanji(n as i32)))
                } else {
                    ("he", match kind {
                        3 => format!("お産で死ぬはずだった{}が助かる", who(*p)),
                        2 => format!("{}の弱りが抜ける", who(*p)),
                        0 => format!("{}の熱が下がる", who(*p)),
                        _ => format!("{}の病が癒える", who(*p)),
                    })
                }
            }
            Change::Postpone { p, days } => ("po", format!("{}の終わりが{}日先へ延びる", who(*p), crate::narrate::kanji(*days))),
            Change::Weaken { p, failing } => ("we", format!("{}が{}", who(*p), if *failing { "衰えはじめる" } else { "弱る" })),
            Change::Kill { p, .. } => {
                let n = count(&|c| matches!(c, Change::Kill { .. }));
                ("ki", if n == 1 { format!("{}が死ぬ", who(*p)) } else { format!("{}人が死ぬ", crate::narrate::kanji(n as i32)) })
            }
            Change::Plague { s } => ("pl", format!("{}に流行り病が入る", pl(*s))),
            Change::PlagueEnd { s, avert } => ("pe", format!("{}の流行り病が去る{}", pl(*s), if *avert { "。死ぬはずだった者も助かる" } else { "" })),
            Change::PlagueSoften { s } => ("ps", format!("{}の流行り病で、死ぬ者がいなくなる", pl(*s))),
            Change::Immune { s, until } => ("im", format!("{}では{}日のあいだ流行り病が入らない", pl(*s), crate::narrate::kanji(until - day))),
            Change::MoveIllness { from, to } => ("mv", format!("{}の病が{}へ移る", who(*from), who(*to))),
            Change::Wealth { h, by } => {
                let n = count(&|c| matches!(c, Change::Wealth { .. }));
                ("we2", if n <= 2 { format!("{}の家の財が{}", head(*h), if *by > 0 { "増える" } else { "減る" }) } else { format!("{}軒の家の財が{}", crate::narrate::kanji(n as i32), if *by > 0 { "増える" } else { "減る" }) })
            }
            Change::Substance { h, props, qty } => {
                let nov = novelty(w, props);
                let s = Substance { name: String::new(), props: *props, made: EventId::NONE, place: SettleId::NONE, price: 0, worked: 0, steps: 0 };
                ("su", if nov > 40 { format!("{}の家に、この世にまだない{}が{}かけ生まれる", head(*h), substance_words(&s), crate::narrate::kanji(*qty)) } else { format!("{}の家に{}が生まれる", head(*h), substance_words(&s)) })
            }
            Change::Forget { p } => ("fg", format!("{}があなたのことを忘れる", who(*p))),
            Change::ForgetPlace { s } => ("fp", format!("{}の人々があなたのことを忘れる", pl(*s))),
            Change::Remember { p } => ("re", format!("{}が忘れていたことを思い出す", who(*p))),
            Change::LoreStrength { s, .. } => ("ls", format!("{}で語られるあなたの話が、長く残る", pl(*s))),
            Change::LoreCredit { s } => ("lc", format!("{}では、あなたの行いが祠の神さまの仕業として語られる", pl(*s))),
            Change::Dream { p } => ("dr", format!("{}は、見たことを夢だと思うようになる", who(*p))),
            Change::MemoMove { from, to } => ("mm", format!("{}の覚えていることが、{}のものになる", who(*from), who(*to))),
            Change::Regard { p, by } => ("rg", format!("{}があなたを{}", who(*p), if *by > 0 { "好ましく思う" } else { "疎ましく思う" })),
            Change::Calm { p, .. } => ("ca", format!("{}の胸のわだかまりが薄れる", who(*p))),
            Change::Invert { p } => ("in", format!("{}のあなたへの思いが裏返る", who(*p))),
            Change::LandMana { s, by } => ("lm", format!("{}の土地の気が{}", pl(*s), if *by > 0 { "満ちる" } else { "抜ける" })),
            Change::SelfMana { .. } => ("sm", "土地の気を身の内に集める".to_string()),
            Change::Steady { s } => ("st", format!("{}の土地の気が落ち着く", pl(*s))),
            Change::Law { s, .. } => ("la", format!("{}で、術の重さが変わる", pl(*s))),
            Change::Insight { .. } => ("is", "何かが分かる".to_string()),
        };
        if said.contains(&key) && !matches!(key, "w" | "hw" | "fo" | "pe") {
            continue;
        }
        said.push(key);
        if !out.contains(&text) {
            out.push(text);
        }
        if out.len() >= 5 {
            break;
        }
    }
    if out.is_empty() {
        return "何も起こらない。".to_string();
    }
    format!("{}。", out.join("。"))
}
