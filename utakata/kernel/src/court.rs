//! What people make of the traveller's degree, and what follows from it —
//! each step someone's own move, for their own reasons.
//!
//! * **Word passes from mouth to mouth** (`Telling`). A peer who read the
//!   traveller's working tells whoever they would tell: a guild mage their
//!   guild master; a pupil their master; a village healer with a living
//!   teacher, the teacher; one with none, the shrine keeper, a spouse, a close
//!   friend — or nobody. Each telling is a logged move with the day it was
//!   said. What is carried shrinks in the mouths of those who cannot feel it
//!   themselves; only practitioners pass it on to a guild or a court.
//! * **A court has people in it.** The sitting court mage hears first (word of
//!   magic comes to them). If the traveller is beyond them, their own place is
//!   at stake: an honest one carries it to the ruler; one who is not may make
//!   light of it and keep an eye on the stranger privately. The ruler decides
//!   from their own temper and the realm's need (the stores, a dry run of
//!   years, a rival's mage, prestige): summon, have the stranger watched, or
//!   let it go. A town guild minds its fees: a stranger healing for nothing in
//!   its realm is undercutting it.
//! * **The traveller answers** every step (`answer`): go, refuse, stall, make
//!   light of the degree, serve, bargain for terms, leave the realm, threaten,
//!   accept a match. Each answer has its consequence, in the ruler's temper:
//!   a polite refusal usually ends in being watched; a lie that is found out,
//!   a threat to a proud ruler, service that unseats a bitter court mage, or
//!   service to a rival realm are what make enemies.
//! * **An attempt has an instigator with a reason** (`MOTIVES`), a go-between
//!   in their service, and an agent with a reason of their own (debt, a
//!   grudge, a kinsman held, or a sworn man of the instigator's) — each a
//!   logged move, so the trail can be followed (`trace`): the agent's
//!   neighbours, then the go-between, then the one who sent them.
//! * **Other realms hear**, later and less surely, and decide by their own
//!   rulers and needs.
//!
//! The world never says why: the moves are logged, the texts tell what was
//! done and said; the `court` view shows the traveller only what was said to
//! them and what they have found out.

use crate::events::*;
use crate::gift::{self, R_COURT, R_GUILD, R_PUPIL};
use crate::ids::*;
use crate::mage::PLAYER;
use crate::model::*;
use crate::narrate::{self as n, RefStyle};
use crate::purposes as P;
use crate::rng::Rng;
use crate::time::*;
use crate::world::World;

// ----- vocabulary ------------------------------------------------------------------------------------------

/// Where things stand between a court and the traveller (`Pursuit::status`).
pub const STATUS: [&str; 10] = ["none", "heard", "summoned", "serving", "retained", "watched", "gone", "feared", "dormant", "bound"];
pub const S_NONE: u8 = 0;
pub const S_HEARD: u8 = 1;
pub const S_SUMMONED: u8 = 2;
pub const S_SERVING: u8 = 3;
pub const S_RETAINED: u8 = 4;
pub const S_WATCHED: u8 = 5;
pub const S_GONE: u8 = 6;
pub const S_FEARED: u8 = 7;
pub const S_DORMANT: u8 = 8;
pub const S_BOUND: u8 = 9;

/// What answer a court waits for (`Pursuit::awaiting`).
pub const AWAIT: [&str; 6] = ["none", "summons", "match", "guild", "audience", "task"];
pub const A_NONE: u8 = 0;
pub const A_SUMMONS: u8 = 1;
pub const A_MATCH: u8 = 2;
pub const A_GUILD: u8 = 3;
pub const A_AUDIENCE: u8 = 4;
pub const A_TASK: u8 = 5;

/// What a ruler wants the traveller for.
pub const MOTIVES: [&str; 4] = ["stores", "rain", "war", "prestige"];
pub const M_STORES: u8 = 0;
pub const M_RAIN: u8 = 1;
pub const M_WAR: u8 = 2;
pub const M_PRESTIGE: u8 = 3;

/// Why someone wants the traveller gone (`Intrigue` PLOT `b`).
pub const GRUDGES: [&str; 4] = ["seat", "affront", "enemy", "fees"];
pub const G_SEAT: i32 = 0;
pub const G_AFFRONT: i32 = 1;
pub const G_ENEMY: i32 = 2;
pub const G_FEES: i32 = 3;

/// How an agent was reached (`Intrigue` HIRED `b`).
pub const MEANS: [&str; 4] = ["debt", "grudge", "kin_held", "sworn"];

/// The traveller's answers.
pub const ANSWERS: [(&str, &str); 9] = [
    ("go", "参上する"),
    ("refuse", "丁重に断る"),
    ("stall", "返事を先に延ばす"),
    ("lie", "ただの薬草売りだと言う"),
    ("serve", "仕える"),
    ("bargain", "条件をつけて引き受ける"),
    ("leave", "この国を出る"),
    ("threaten", "力の片鱗を見せて、手を引けと告げる"),
    ("accept", "縁組みを受ける"),
];
pub const ANS_GO: i32 = 0;
pub const ANS_REFUSE: i32 = 1;
pub const ANS_STALL: i32 = 2;
pub const ANS_LIE: i32 = 3;
pub const ANS_SERVE: i32 = 4;
pub const ANS_BARGAIN: i32 = 5;
pub const ANS_LEAVE: i32 = 6;
pub const ANS_THREATEN: i32 = 7;
pub const ANS_ACCEPT: i32 = 8;

/// Moves (`Intrigue.a`).
pub const MOVES: [&str; 17] = ["told", "kept", "buried", "decided", "watch_set", "answer", "plot", "hired", "traced", "guild", "rival", "displaced", "found_out", "audience", "watch_report", "let_go", "slighted"];
pub const TOLD: i32 = 0;
pub const BURIED: i32 = 2;
pub const DECIDED: i32 = 3;
pub const WATCH_SET: i32 = 4;
pub const ANSWER: i32 = 5;
pub const PLOT: i32 = 6;
pub const HIRED: i32 = 7;
pub const TRACED: i32 = 8;
pub const GUILD: i32 = 9;
pub const DISPLACED: i32 = 11;
pub const FOUND_OUT: i32 = 12;
pub const AUDIENCE: i32 = 13;
pub const WATCH_REPORT: i32 = 14;
pub const LET_GO: i32 = 15;
pub const SLIGHTED: i32 = 16;

/// Headline stage names (`Pursuit::stage`, as the summary shows it). The
/// first six are the old ones and keep their meaning.
pub const STAGES: [&str; 14] = ["word", "summons", "marriage", "envy", "attempt", "settled", "watched", "serving", "retained", "gone", "feared", "dormant", "bound", "heard"];

fn stage_of_status(st: u8) -> u8 {
    match st {
        S_SUMMONED => 1,
        S_SERVING => 7,
        S_RETAINED => 8,
        S_WATCHED => 6,
        S_GONE => 9,
        S_FEARED => 10,
        S_DORMANT => 11,
        S_BOUND => 12,
        S_HEARD => 13,
        _ => 0,
    }
}

pub fn answer_by_key(k: &str) -> Option<i32> {
    ANSWERS.iter().position(|a| a.0 == k).map(|i| i as i32)
}

// ----- who's who ----------------------------------------------------------------------------------------------

fn capital(w: &World, r: RealmId) -> SettleId {
    w.realms[r.ix()].capital
}

fn days_between(w: &World, a: SettleId, b: SettleId) -> i32 {
    if a.is_none() || b.is_none() {
        return 3;
    }
    w.travel_days[a.ix()][b.ix()] as i32
}

/// Realms with a court (the elves keep none).
fn has_court(w: &World, r: RealmId) -> bool {
    w.realms.get(r.ix()).map_or(false, |x| w.s(x.capital).culture < crate::folk::ELF_CULTURE)
}

/// The one who rules from the capital: the one named, while they live there;
/// then their eldest grown child in the capital; else the head of the
/// wealthiest house of the capital.
pub fn lord_of(w: &mut World, r: RealmId) -> PersonId {
    let cap = capital(w, r);
    let cur = w.realms[r.ix()].lord;
    if w.present(cur) && w.p(cur).home == cap {
        return cur;
    }
    let day = w.day;
    let heir = if cur.is_some() && cur.ix() < w.persons.len() { w.p(cur).children.iter().copied().filter(|&c| w.present(c) && w.p(c).home == cap && w.p(c).age_on(day) >= 20).min_by_key(|&c| (w.p(c).born, c)) } else { None };
    let next = heir.or_else(|| {
        w.s(cap).households.iter().copied().filter(|&h| w.h(h).dissolved.is_none() && w.present(w.h(h).head) && w.p(w.h(h).head).age_on(day) >= 25 && !gift::gift(w, w.h(h).head).map_or(false, |g| g.role == R_COURT)).max_by_key(|&h| (w.h(h).wealth, std::cmp::Reverse(h))).map(|h| w.h(h).head)
    });
    let next = next.unwrap_or(PersonId::NONE);
    w.realms[r.ix()].lord = next;
    next
}

/// The title a ruler goes by, from what their realm is called.
pub fn lord_title(w: &World, r: RealmId) -> &'static str {
    let name = &w.realms[r.ix()].name;
    if name.ends_with("辺境伯領") {
        "辺境伯"
    } else if name.ends_with("公国") {
        "公"
    } else if name.ends_with("王国") {
        "王"
    } else {
        "領主"
    }
}

/// How a ruler is spoken of: by title and given name, while they rule.
pub fn lord_ref(w: &World, p: PersonId) -> Option<String> {
    let r = w.realms.iter().position(|r| r.lord == p && p.is_some())?;
    Some(format!("{}{}", lord_title(w, RealmId(r as u8)), w.p(p).given))
}

/// How someone is named in the court's business: a ruler by title, a court mage by office.
pub fn who(w: &World, p: PersonId, day: Day) -> String {
    if p == PLAYER {
        return n::person_ref(w, PLAYER, RefStyle::Trade, day);
    }
    if !p.is_some() || p.ix() >= w.persons.len() {
        return "誰か".to_string();
    }
    if let Some(l) = lord_ref(w, p) {
        return l;
    }
    if gift::gift(w, p).map_or(false, |g| g.role == R_COURT) {
        return format!("宮廷魔法使いの{}", w.p(p).given);
    }
    n::person_ref(w, p, RefStyle::Trade, day)
}

fn traits(w: &World, p: PersonId) -> Traits {
    if p.is_some() && p.ix() < w.persons.len() {
        w.p(p).traits
    } else {
        Traits::default()
    }
}

/// The master of a town's guild: its most practised guild mage.
fn guild_master(w: &World, s: SettleId) -> Option<PersonId> {
    w.s(s).residents.iter().copied().filter(|&p| gift::gift(w, p).map_or(false, |g| g.role == R_GUILD) && w.p(p).health.is_up()).max_by_key(|&p| (gift::gift(w, p).unwrap().understanding, std::cmp::Reverse(p)))
}

/// Whom someone who read the traveller's working tells, and why it is them
/// (0 master, 1 guild master, 2 shrine keeper, 3 spouse, 4 friend, 5 the court
/// itself, 6 their ruler). None: they keep it to themselves.
pub fn confidant(w: &World, q: PersonId) -> Option<(PersonId, u8)> {
    let x = w.p(q);
    let g = gift::gift(w, q)?;
    let home = x.home;
    let realm = w.s(home).realm;
    let mut rng = Rng::keyed(w.seed, q.0 as u64, w.day as i64, P::CONFIDE);
    // a court mage answers to their ruler
    if g.role == R_COURT {
        return None; // (they are the court: `peers_hear` takes it from here)
    }
    // a guild mage: to their master
    if g.role == R_GUILD {
        if let Some(m) = guild_master(w, home).filter(|&m| m != q) {
            return Some((m, 1));
        }
        return gift::court_of(w, realm).filter(|&c| c != q).map(|c| (c, 5));
    }
    // a pupil, or anyone whose teacher still lives: to the teacher
    if g.master.is_some() && w.present(g.master) && (g.role == R_PUPIL || rng.permille(700)) {
        return Some((g.master, 0));
    }
    let t = x.traits;
    // a practitioner with no teacher: the keeper of the shrine is who one tells such things
    if gift::practises(w, q) || g.role == R_PUPIL {
        if let Some(k) = w.s(home).residents.iter().copied().find(|&r| r != q && w.p(r).occupation == Occupation::ShrineKeeper && w.p(r).health.is_up()) {
            if t.traditional >= 0 || rng.permille(500) {
                return Some((k, 2));
            }
        }
    }
    // otherwise someone close, if they are one who talks
    if t.sociable < -20 && rng.permille(700) {
        return None;
    }
    if x.spouse.is_some() && w.present(x.spouse) && rng.permille(800) {
        return Some((x.spouse, 3));
    }
    let friend = x.ties.iter().filter(|tie| w.present(tie.who) && w.p(tie.who).home == home).map(|tie| (tie.mods.iter().map(|m| m.v as i32).sum::<i32>(), tie.who)).filter(|f| f.0 >= 30).max_by_key(|f| (f.0, std::cmp::Reverse(f.1)));
    friend.map(|f| (f.1, 4))
}

// ----- word passing ---------------------------------------------------------------------------------------------

/// A peer read the traveller's working (`noticed`): they tell whoever they would.
pub fn peer_read(w: &mut World, q: PersonId, noticed: EventId, belief: u8) {
    let day = w.day;
    let home = w.p(q).home;
    let realm = w.s(home).realm;
    // a court mage who reads it with their own senses is the court
    if gift::gift(w, q).map_or(false, |g| g.role == R_COURT) && has_court(w, realm) && capital(w, realm) == home {
        court_hears(w, realm, q, belief, noticed);
        return;
    }
    if let Some((to, _why)) = confidant(w, q) {
        let d = days_between(w, home, w.p(to).home);
        let mut rng = Rng::keyed(w.seed, q.0 as u64, day as i64, P::CONFIDE + 1);
        let when = day + d + 1 + rng.below(4) as i32;
        w.player.tellings.push(Telling { from: q, to, day: when, belief, cause: noticed });
    }
}

/// What someone makes of what they were told, by who they are.
fn hear(w: &mut World, t: Telling) {
    let day = w.day;
    if !w.present(t.to) || !w.present(t.from) {
        return;
    }
    let to = t.to;
    let home = w.p(to).home;
    let realm = w.s(home).realm;
    // one who cannot feel it carries less than was said
    let sight = gift::gift(w, to).map_or(0, |g| g.sight);
    let practised = gift::practises(w, to) || gift::gift(w, to).map_or(false, |g| g.role == R_PUPIL);
    // a shrine keeper cannot feel it either, but takes a practitioner's word for it,
    // and the shrines answer to the realm: they carry it on to the court
    let keeper = w.p(to).occupation == Occupation::ShrineKeeper && gift::gift(w, t.from).map_or(false, |g| g.sight >= 20);
    let said = t.belief;
    let belief = if said >= 4 { 3 } else if practised && sight >= 35 { said } else if keeper { said.min(2) } else { said.min(1) };
    let mut ev = w.ev(EventKind::Intrigue, home).actor(t.from).patient(to).a(TOLD).b(if said >= 4 { said as i32 | (w.s(w.p(t.from).home).realm.0 as i32) << 8 } else { belief as i32 }).sig(0).reason(Reason::Magic).cause(t.cause);
    ev.witnesses = Vec::new();
    // one who has already passed word on about the traveller this year does not do it twice
    let passed = w.player.tellings.iter().any(|x| x.from == to) || w.log.events.iter().rev().take_while(|e| day - e.day <= DAYS_PER_YEAR).any(|e| e.kind == EventKind::Intrigue && e.a == TOLD && e.actor == to);
    let told = w.commit(ev);
    if passed {
        return;
    }
    // the ruler hears it from a keeper or a guild master: the court has it
    if has_court(w, realm) && w.realms[realm.ix()].lord == to && belief >= 1 {
        court_hears(w, realm, to, belief.max(2), told);
        return;
    }
    if keeper && !practised && belief >= 2 {
        // unless they are one who keeps the shrine's business to the shrine
        if w.p(to).traits.traditional >= -20 && has_court(w, realm) {
            let c = gift::court_of(w, realm).filter(|&c| c != to && w.present(c));
            let target = c.unwrap_or_else(|| lord_of(w, realm));
            if target.is_some() && w.present(target) {
                let d = days_between(w, home, w.p(target).home);
                w.player.tellings.push(Telling { from: to, to: target, day: day + d + 3, belief, cause: told });
            }
        }
        return;
    }
    if !practised || belief == 0 {
        return; // it stays a thing said at a hearth
    }
    let g = gift::gift(w, to).unwrap().clone();
    match g.role {
        R_COURT if has_court(w, realm) && capital(w, realm) == home => court_hears(w, realm, to, belief, told),
        R_GUILD => {
            // the guild master: a strong stranger in the realm is the court's business
            if belief >= 2 || guild_grievance(w, realm) >= 6 {
                if let Some(c) = gift::court_of(w, realm).filter(|&c| c != to) {
                    let d = days_between(w, home, w.p(c).home);
                    w.player.tellings.push(Telling { from: to, to: c, day: day + d + 2, belief, cause: told });
                } else if has_court(w, realm) {
                    court_hears(w, realm, to, belief, told);
                }
            }
        }
        _ => {
            // a master passes it up if they are of a guild or have a teacher of their own
            if let Some((next, why)) = confidant(w, to) {
                if why <= 1 || why == 5 {
                    let d = days_between(w, home, w.p(next).home);
                    w.player.tellings.push(Telling { from: to, to: next, day: day + d + 2, belief, cause: told });
                }
            }
        }
    }
}

/// How much a town guild of this realm loses to the traveller's healing for
/// nothing: the person-level mendings the traveller did in the realm this year,
/// and a long stay practising as an herbalist.
pub fn guild_grievance(w: &World, realm: RealmId) -> i32 {
    let day = w.day;
    let deeds = w.player.deeds.iter().rev().map(|&d| &w.log.events[d.ix()]).take_while(|e| day - e.day <= DAYS_PER_YEAR).filter(|e| {
        let info = crate::mage::deed_info(e);
        e.place.is_some() && w.s(e.place).realm == realm && info.comp.person_level() && !info.harm && matches!(info.comp.quantity, crate::magic::Q_LIFE | crate::magic::Q_WARMTH | crate::magic::Q_FEVER)
    }).count() as i32;
    let practising = if w.player.dwelling == crate::dwell::PRACTICE && w.s(w.player.loc).realm == realm { (day - w.player.dwelling_since) / 60 } else { 0 };
    deeds + practising
}

// ----- the court ----------------------------------------------------------------------------------------------

fn pursuit_ix(w: &World, realm: RealmId) -> Option<usize> {
    w.player.pursuits.iter().position(|p| p.realm == realm)
}

fn new_pursuit(w: &mut World, realm: RealmId, by: PersonId, cause: EventId) -> usize {
    if let Some(i) = pursuit_ix(w, realm) {
        return i;
    }
    let day = w.day;
    w.player.pursuits.push(Pursuit { realm, stage: 0, next: day, by, cause, belief: 0, want: 0, dread: 0, offence: 0, lord: PersonId::NONE, status: S_NONE, watcher: PersonId::NONE, plot: EventId::NONE, last: EventId::NONE, awaiting: A_NONE, stalls: 0, motive: 0, claimed: 0, agent: PersonId::NONE, plot_step: 0, attempt: EventId::NONE, traced: 0, task: EventId::NONE });
    w.player.pursuits.len() - 1
}

fn set_status(w: &mut World, i: usize, st: u8) {
    let pu = &mut w.player.pursuits[i];
    pu.status = st;
    pu.stage = stage_of_status(st);
}

/// Word reaches a court through `by` (the court mage, or the guild master
/// where there is no court mage).
fn court_hears(w: &mut World, realm: RealmId, by: PersonId, belief: u8, cause: EventId) {
    if !has_court(w, realm) {
        return;
    }
    let day = w.day;
    let cap = capital(w, realm);
    let i = new_pursuit(w, realm, by, cause);
    let pu = w.player.pursuits[i];
    // the traveller made light of it, and here is word again: they lied to the crown
    if pu.claimed > 0 && belief >= 1 {
        let lord = lord_of(w, realm);
        let mut ev = w.ev(EventKind::Intrigue, cap).actor(by).patient(lord).third(PLAYER).a(FOUND_OUT).b(realm.0 as i32).sig(1).reason(Reason::Magic).cause(cause);
        ev.witnesses = Vec::new();
        let id = w.commit(ev);
        let pu = &mut w.player.pursuits[i];
        pu.claimed = 0;
        pu.offence = (pu.offence + 30).min(100);
        pu.belief = pu.belief.max(belief);
        pu.last = id;
        pu.next = day + 5;
        set_status(w, i, S_HEARD);
        return;
    }
    // already in hand at least as surely: nothing new
    if pu.belief >= belief && !matches!(pu.status, S_NONE | S_DORMANT | S_GONE) {
        return;
    }
    // the court mage who buried it already keeps burying it
    if pu.status == S_DORMANT && pu.belief >= belief && w.log.get(pu.last).map_or(false, |e| e.kind == EventKind::Intrigue && (e.a == BURIED || e.a == WATCH_SET)) {
        return;
    }
    let court = gift::court_of(w, realm);
    let cm = court.unwrap_or(by);
    let ct = traits(w, cm);
    let cg_level = gift::gift(w, cm).map_or(0, |g| g.understanding / 1000) as i32;
    // the court mage's own place: a stranger beyond them threatens it
    let dread = if belief >= 2 { (35 + 20 * (belief as i32 - 2) + (3 - cg_level).max(0) * 8 - ct.kind as i32 / 5).clamp(0, 100) as i16 } else { 0 };
    {
        let pu = &mut w.player.pursuits[i];
        pu.belief = pu.belief.max(belief);
        pu.dread = pu.dread.max(dread);
        pu.by = cm;
    }
    // one who is not honest, and has most to lose, makes light of it to the ruler
    let lord = lord_of(w, realm);
    if court.is_some() && belief >= 2 && ct.honest < -20 && ct.kind < 10 && cm != lord {
        let mut ev = w.ev(EventKind::Intrigue, cap).actor(cm).patient(lord).a(BURIED).b(belief as i32).sig(0).reason(Reason::Magic).cause(cause);
        ev.witnesses = Vec::new();
        let id = w.commit(ev);
        w.player.pursuits[i].last = id;
        set_status(w, i, S_DORMANT);
        // and keeps an eye on the stranger privately
        set_watch(w, i, cm, id);
        consider_plot(w, i);
        return;
    }
    let mut ev = w.ev(EventKind::Court, cap).actor(cm).patient(PLAYER).a(1).b(realm.0 as i32).sig(2).reason(Reason::Magic).cause(cause);
    ev.witnesses = Vec::new();
    let id = w.commit(ev);
    let mut rng = Rng::keyed(w.seed, realm.0 as u64, day as i64, P::COURT_MOVE);
    let pu = &mut w.player.pursuits[i];
    pu.last = id;
    pu.next = day + 4 + rng.below(10) as i32;
    pu.awaiting = A_NONE;
    set_status(w, i, S_HEARD);
}

/// What the ruler wants the traveller for, and how much (from their temper
/// and the realm's need).
fn weigh(w: &mut World, i: usize) -> (i16, u8) {
    let day = w.day;
    let pu = w.player.pursuits[i];
    let realm = pu.realm;
    let lord = lord_of(w, realm);
    let t = traits(w, lord);
    let mut need = [0i32; 4];
    // the stores: thinner than another court's
    let others: Vec<i32> = w.realms.iter().filter(|r| r.id != realm && has_court(w, r.id)).map(|r| r.store).collect();
    if others.iter().any(|&s| s > w.realms[realm.ix()].store) {
        need[M_STORES as usize] = 15;
    }
    // dry years, blight, hunger in the realm lately
    let bad = w.settlements.iter().filter(|s| s.realm == realm).map(|s| w.log.at(s.id).iter().rev().map(|&e| &w.log.events[e.ix()]).take_while(|e| day - e.day <= 3 * DAYS_PER_YEAR).filter(|e| matches!(e.kind, EventKind::Drought | EventKind::Blight | EventKind::Famine | EventKind::ShortageBegan)).count()).sum::<usize>() as i32;
    need[M_RAIN as usize] = (bad * 4).min(25);
    // a rival holds the traveller, or a rival's court mage is the stronger
    let rival_holds = w.player.pursuits.iter().any(|p| p.realm != realm && matches!(p.status, S_SERVING | S_RETAINED | S_BOUND));
    need[M_WAR as usize] = if rival_holds { 30 } else { 0 } + if t.bold >= 40 { 10 } else { 0 };
    need[M_PRESTIGE as usize] = 8 + t.sociable.max(0) as i32 / 8;
    let (m, top) = need.iter().enumerate().max_by_key(|&(k, v)| (*v, std::cmp::Reverse(k))).map(|(k, v)| (k as u8, *v)).unwrap();
    let want = pu.belief as i32 * 18 + top + t.bold as i32 / 4 - if t.traditional >= 40 { 15 } else { 0 } - if t.kind >= 40 { 5 } else { 0 };
    (want.clamp(0, 100) as i16, m)
}

/// The ruler decides: summon, have the stranger watched, or let it go.
fn ruler_decides(w: &mut World, i: usize) {
    let day = w.day;
    let realm = w.player.pursuits[i].realm;
    let cap = capital(w, realm);
    let lord = lord_of(w, realm);
    let (want, motive) = weigh(w, i);
    let offence = w.player.pursuits[i].offence;
    let decision = if want >= 45 { 2 } else if want >= 20 || offence >= 20 { 1 } else { 0 };
    let advisor = w.player.pursuits[i].by;
    let mut ev = w.ev(EventKind::Intrigue, cap).actor(lord).third(advisor).a(DECIDED).b(decision | (motive as i32) << 4).sig(0).reason(Reason::Magic).cause(w.player.pursuits[i].last);
    ev.witnesses = Vec::new();
    let id = w.commit(ev);
    {
        let pu = &mut w.player.pursuits[i];
        pu.want = want;
        pu.motive = motive;
        pu.lord = lord;
        pu.last = id;
    }
    match decision {
        2 => summon(w, i, id),
        1 => {
            set_status(w, i, S_WATCHED);
            set_watch(w, i, lord, id);
            w.player.pursuits[i].next = day + 120;
        }
        _ => {
            let mut ev = w.ev(EventKind::Intrigue, cap).actor(lord).a(LET_GO).b(realm.0 as i32).sig(0).reason(Reason::Magic).cause(id);
            ev.witnesses = Vec::new();
            w.commit(ev);
            set_status(w, i, S_DORMANT);
        }
    }
    // word of what this court is about reaches the others, in time
    if decision == 2 {
        spread(w, i);
    }
}

/// An envoy is sent to wherever the traveller is.
fn summon(w: &mut World, i: usize, cause: EventId) {
    let day = w.day;
    let realm = w.player.pursuits[i].realm;
    let cap = capital(w, realm);
    let here = w.player.loc;
    let mut rng = Rng::keyed(w.seed, realm.0 as u64, day as i64, P::COURT_MOVE + 1);
    let envoys: Vec<PersonId> = w.s(cap).residents.iter().copied().filter(|&p| matches!(w.p(p).occupation, Occupation::Clerk | Occupation::Guard) && w.p(p).health.is_up() && w.p(p).age_on(day) >= 20).collect();
    let envoy = if envoys.is_empty() { PersonId::NONE } else { envoys[rng.below(envoys.len() as u32) as usize] };
    let motive = w.player.pursuits[i].motive;
    let mut ev = w.ev(EventKind::Court, here).actor(w.player.pursuits[i].lord).patient(PLAYER).third(envoy).a(2).b(realm.0 as i32 | (motive as i32) << 8).sig(2).reason(Reason::Magic).cause(cause);
    ev.witnesses = Vec::new();
    let id = w.commit(ev);
    let travel = days_between(w, here, cap);
    let pu = &mut w.player.pursuits[i];
    pu.last = id;
    pu.awaiting = A_SUMMONS;
    pu.next = day + 30 + travel;
    set_status(w, i, S_SUMMONED);
}

/// Someone is set to keep an eye on the traveller, in the place they are:
/// one who needs the coin, or one of the court's own with kin there.
fn set_watch(w: &mut World, i: usize, by: PersonId, cause: EventId) {
    let day = w.day;
    let here = w.player.loc;
    if w.player.travelling.is_some() {
        return;
    }
    let realm = w.player.pursuits[i].realm;
    if w.s(here).realm != realm {
        return;
    }
    let cands: Vec<PersonId> = w.s(here).residents.iter().copied().filter(|&p| w.p(p).health.is_up() && (20..=60).contains(&w.p(p).age_on(day)) && crate::mage::memo(w, p).map_or(true, |m| m.regard < 30)).collect();
    let best = cands.iter().copied().max_by_key(|&p| {
        let poor = crate::economy::wealth_class(w, w.p(p).household) == 0;
        let sees = gift::gift(w, p).map_or(0, |g| g.sight as i32);
        (poor as i32 * 30 + sees / 2 - w.p(p).traits.honest as i32 / 4 + (w.p(p).occupation == Occupation::Merchant) as i32 * 15, std::cmp::Reverse(p))
    });
    let Some(watcher) = best else { return };
    let mut ev = w.ev(EventKind::Intrigue, here).actor(by).third(watcher).a(WATCH_SET).b(realm.0 as i32).sig(0).reason(Reason::Magic).cause(cause);
    ev.witnesses = Vec::new();
    let id = w.commit(ev);
    let pu = &mut w.player.pursuits[i];
    pu.watcher = watcher;
    pu.last = id;
}

/// Word of a court's interest goes to the other courts (merchants, envoys, their own ears).
fn spread(w: &mut World, i: usize) {
    let day = w.day;
    let pu = w.player.pursuits[i];
    let from = gift::court_of(w, pu.realm).unwrap_or(pu.lord);
    if from.is_none() {
        return;
    }
    let serving = matches!(pu.status, S_SERVING | S_RETAINED | S_BOUND);
    for r in 0..w.realms.len() {
        let r = RealmId(r as u8);
        if r == pu.realm || !has_court(w, r) {
            continue;
        }
        let Some(to) = gift::court_of(w, r) else { continue };
        if w.player.tellings.iter().any(|t| t.to == to && t.day > day) {
            continue;
        }
        let mut rng = Rng::keyed(w.seed, (r.0 as u64) << 8 | pu.realm.0 as u64, day as i64, P::COURT_MOVE + 2);
        // what the letter says: that the traveller now serves this court, or only what was seen
        let belief = if serving { 4 } else { pu.belief.saturating_sub(1).max(1) };
        w.player.tellings.push(Telling { from, to, day: day + 40 + rng.below(90) as i32, belief, cause: pu.last });
    }
}

// ----- plots --------------------------------------------------------------------------------------------------

/// Whether someone now wants the traveller gone enough to act, and has the
/// temper for it. Most do not: a refusal is answered by watching.
fn consider_plot(w: &mut World, i: usize) {
    let pu = w.player.pursuits[i];
    if pu.plot_step != 0 || matches!(pu.status, S_FEARED) {
        return;
    }
    // one who was found out does not try again soon; one who failed lets it cool first
    if pu.traced >= 2 || w.log.get(pu.attempt).map_or(false, |e| w.day - e.day < 2 * DAYS_PER_YEAR) {
        return;
    }
    let realm = pu.realm;
    let lord = lord_of(w, realm);
    let cm = gift::court_of(w, realm).unwrap_or(PersonId::NONE);
    let lt = traits(w, lord);
    let ct = traits(w, cm);
    let mut who = None;
    // the court mage whose place is going to the stranger
    if cm.is_some() && pu.dread >= 70 && ct.honest < -10 && ct.kind < 10 && (matches!(pu.status, S_SERVING | S_RETAINED | S_SUMMONED) || pu.status == S_DORMANT && ct.bold >= 30) {
        who = Some((cm, G_SEAT));
    }
    // a ruler affronted past bearing, and hard enough to answer it so
    if who.is_none() && pu.offence >= 60 && lt.kind < -20 {
        who = Some((lord, G_AFFRONT));
    }
    // a ruler whose rival now holds the traveller
    if who.is_none() && lt.bold >= 40 && lt.kind < 0 && w.player.pursuits.iter().any(|p| p.realm != realm && matches!(p.status, S_SERVING | S_RETAINED | S_BOUND)) && pu.belief >= 2 {
        who = Some((lord, G_ENEMY));
    }
    let Some((inst, why)) = who else { return };
    if inst.is_none() || !w.present(inst) {
        return;
    }
    lay_plot(w, i, inst, why);
}

fn lay_plot(w: &mut World, i: usize, inst: PersonId, why: i32) {
    let day = w.day;
    let home = w.p(inst).home;
    // a go-between of the instigator's own: a clerk, a guard, a servant of their town
    let mut rng = Rng::keyed(w.seed, inst.0 as u64, day as i64, P::AGENT);
    let men: Vec<PersonId> = w.s(home).residents.iter().copied().filter(|&p| p != inst && matches!(w.p(p).occupation, Occupation::Clerk | Occupation::Guard | Occupation::Laborer) && w.p(p).health.is_up() && (20..=55).contains(&w.p(p).age_on(day)) && !w.is_kin(inst, p)).collect();
    if men.is_empty() {
        return;
    }
    // the most pliable of them
    let mut men = men;
    men.sort_by_key(|&p| (w.p(p).traits.honest, p));
    let go = men[rng.below(men.len().min(3) as u32) as usize];
    let mut ev = w.ev(EventKind::Intrigue, home).actor(inst).patient(PLAYER).third(go).a(PLOT).b(why).sig(0).reason(Reason::Magic).cause(w.player.pursuits[i].last);
    ev.witnesses = Vec::new();
    let id = w.commit(ev);
    let here = w.player.loc;
    let next = day + days_between(w, home, here) + 8 + rng.below(20) as i32;
    let pu = &mut w.player.pursuits[i];
    pu.plot = id;
    pu.plot_step = 1;
    pu.traced = 0;
    pu.next = next;
}

/// Someone in `s` the go-between can reach, and how: a grudge against the
/// traveller (their own, or a slighted house's), a debt, a kinsman in the
/// instigator's town who could be made to suffer; or none.
fn find_agent(w: &World, s: SettleId, inst: PersonId) -> Option<(PersonId, i32)> {
    let day = w.day;
    let ihome = w.p(inst).home;
    let slighted: Vec<PersonId> = w.log.events.iter().rev().take(3000).filter(|e| e.kind == EventKind::Intrigue && e.a == SLIGHTED).map(|e| e.actor).collect();
    let mut best: Option<(i32, PersonId, i32)> = None;
    for &p in &w.s(s).residents {
        let x = w.p(p);
        if p == inst || !x.health.is_up() || !(18..=55).contains(&x.age_on(day)) || x.folk != crate::folk::HUMAN {
            continue;
        }
        let m = crate::mage::memo(w, p);
        if m.map_or(false, |m| m.regard >= 30) {
            continue;
        }
        let t = x.traits;
        let grudge = m.map_or(false, |m| m.regard <= -15 || m.fear >= 40) || slighted.contains(&p) || slighted.contains(&w.h(x.household).head);
        let poor = crate::economy::wealth_class(w, x.household) == 0;
        let held = w.siblings(p).iter().chain(x.children.iter()).any(|&k| w.present(k) && w.p(k).home == ihome && matches!(w.p(k).occupation, Occupation::Guard | Occupation::Clerk));
        let (score, means) = if grudge && t.honest < 40 {
            (300 - t.kind as i32, 1)
        } else if held && t.bold < 20 {
            (200 - t.bold as i32, 2)
        } else if poor && t.honest < 0 {
            (150 - t.honest as i32, 0)
        } else {
            continue;
        };
        if best.map_or(true, |b| (score, std::cmp::Reverse(p)) > (b.0, std::cmp::Reverse(b.1))) {
            best = Some((score, p, means));
        }
    }
    best.map(|b| (b.1, b.2))
}

/// The plot moves on: the go-between reaches an agent, the agent comes in the night.
fn plot_step(w: &mut World, i: usize) {
    let day = w.day;
    let pu = w.player.pursuits[i];
    let Some(plot) = w.log.get(pu.plot).cloned() else { return };
    let inst = plot.actor;
    let go = plot.third;
    let here = w.player.loc;
    if w.player.travelling.is_some() {
        w.player.pursuits[i].next = day + 3;
        return;
    }
    if !w.present(inst) || !w.present(go) {
        // the one who would have done it is gone: the plot dies with them
        let pu = &mut w.player.pursuits[i];
        pu.plot_step = 0;
        return;
    }
    let mut rng = Rng::keyed(w.seed, inst.0 as u64, day as i64, P::AGENT + 1);
    match pu.plot_step {
        1 => {
            let (agent, means) = match find_agent(w, here, inst) {
                Some(x) => x,
                None => {
                    // a sworn man of the instigator's own town, sent on the road
                    let ihome = w.p(inst).home;
                    let men: Vec<PersonId> = w.s(ihome).residents.iter().copied().filter(|&p| p != go && w.p(p).occupation == Occupation::Guard && w.p(p).health.is_up() && (20..=45).contains(&w.p(p).age_on(day))).collect();
                    if men.is_empty() {
                        w.player.pursuits[i].plot_step = 0;
                        return;
                    }
                    (men[rng.below(men.len() as u32) as usize], 3)
                }
            };
            let mut ev = w.ev(EventKind::Intrigue, here).actor(go).patient(agent).a(HIRED).b(means).sig(0).reason(Reason::Magic).cause(pu.plot);
            ev.witnesses = Vec::new();
            let id = w.commit(ev);
            // the debt is paid in silver
            if means == 0 {
                let h = w.p(agent).household;
                w.hm(h).wealth += 3;
            }
            let pu = &mut w.player.pursuits[i];
            pu.agent = agent;
            pu.plot_step = 2;
            pu.last = id;
            pu.next = day + 6 + rng.below(25) as i32;
        }
        _ => {
            let agent = pu.agent;
            if !w.present(agent) {
                w.player.pursuits[i].plot_step = 0;
                return;
            }
            let hired = pu.last;
            // the traveller feels the intent before the blade
            let mut ev = w.ev(EventKind::Court, here).actor(agent).patient(PLAYER).a(4).b(pu.realm.0 as i32).sig(3).reason(Reason::Magic).cause(hired);
            ev.witnesses = Vec::new();
            let id = w.commit(ev);
            {
                let pu = &mut w.player.pursuits[i];
                pu.attempt = id;
                pu.plot_step = 0;
                pu.traced = 0;
                pu.stage = 4;
                pu.next = day + 30;
            }
            // one sworn to it, or bold, runs; a frightened neighbour stays and hides it badly
            let flees = w.p(agent).home != here || w.p(agent).traits.bold >= 0;
            if flees && w.p(agent).home == here {
                let old = w.p(agent).household;
                let was_head = w.h(old).head == agent;
                let left = crate::households::leave_region(w, agent, PersonId::NONE, Reason::Magic, EventId::NONE, 1);
                if was_head || w.h(old).members.is_empty() {
                    crate::households::settle_household(w, old, agent, Reason::Magic, left);
                }
            }
        }
    }
}

// ----- the day ---------------------------------------------------------------------------------------------------

/// Once a day: word passes; courts that have heard decide; answers not given
/// in time are taken as given; watchers report; plots move.
pub fn daily(w: &mut World) {
    let day = w.day;
    if !w.player.tellings.is_empty() {
        let due: Vec<Telling> = w.player.tellings.iter().copied().filter(|t| t.day <= day).collect();
        w.player.tellings.retain(|t| t.day > day);
        for t in due {
            hear(w, t);
        }
    }
    for i in 0..w.player.pursuits.len() {
        let pu = w.player.pursuits[i];
        if !has_court(w, pu.realm) {
            continue;
        }
        // the traveller came back into a realm they had left
        if pu.status == S_GONE && w.player.travelling.is_none() && w.s(w.player.loc).realm == pu.realm && day >= pu.next {
            let p = &mut w.player.pursuits[i];
            p.next = day + 20;
            set_status(w, i, S_HEARD);
            continue;
        }
        if pu.plot_step > 0 && day >= pu.next {
            plot_step(w, i);
            continue;
        }
        if day < pu.next {
            continue;
        }
        match pu.status {
            S_HEARD if pu.awaiting == A_NONE => ruler_decides(w, i),
            S_HEARD | S_SUMMONED | S_WATCHED | S_DORMANT | S_SERVING | S_RETAINED | S_BOUND if pu.awaiting != A_NONE => {
                // no answer in time: once it is put off; then it is taken as a refusal
                let k = if pu.stalls == 0 && pu.awaiting != A_TASK { ANS_STALL } else { ANS_REFUSE };
                let _ = respond(w, i, k, true);
            }
            S_WATCHED => watch_report(w, i),
            S_SERVING | S_RETAINED => {
                service(w, i);
                consider_plot(w, i);
            }
            _ => {
                w.player.pursuits[i].next = day + 90;
                consider_plot(w, i);
            }
        }
    }
    // a guild minds its fees, once a month
    if day % 30 == 11 && w.player.travelling.is_none() {
        guild_minds(w);
    }
}

/// The watcher tells what they saw; a ruler who still wants the traveller tries again.
fn watch_report(w: &mut World, i: usize) {
    let day = w.day;
    let pu = w.player.pursuits[i];
    let w8 = pu.watcher;
    let mut rose = false;
    if w8.is_some() && w.present(w8) {
        let cap = capital(w, pu.realm);
        let seen = w.player.deeds.iter().rev().map(|&d| &w.log.events[d.ix()]).take_while(|e| day - e.day <= 120).filter(|e| e.place == w.p(w8).home && !crate::mage::small(e)).count() as i32;
        let mut ev = w.ev(EventKind::Intrigue, w.p(w8).home).actor(w8).patient(pu.lord).a(WATCH_REPORT).b(seen).sig(0).reason(Reason::Magic).cause(pu.last);
        ev.witnesses = Vec::new();
        let id = w.commit(ev);
        let _ = cap;
        w.player.pursuits[i].last = id;
        if seen >= 2 {
            let p = &mut w.player.pursuits[i];
            p.belief = (p.belief + 1).min(3);
            rose = true;
        }
    }
    let (want, motive) = weigh(w, i);
    // what the watcher saw makes the ruler want the traveller after all: a summons
    if rose && w.player.pursuits[i].status == S_WATCHED && w.player.pursuits[i].awaiting == A_NONE && want >= 45 && w.player.pursuits[i].offence < 40 && w.player.pursuits[i].stalls < 2 {
        let lord = lord_of(w, w.player.pursuits[i].realm);
        let cap = capital(w, w.player.pursuits[i].realm);
        let last = w.player.pursuits[i].last;
        let mut ev = w.ev(EventKind::Intrigue, cap).actor(lord).third(w.player.pursuits[i].by).a(DECIDED).b(2 | (motive as i32) << 4).sig(0).reason(Reason::Magic).cause(last);
        ev.witnesses = Vec::new();
        let id = w.commit(ev);
        let pu = &mut w.player.pursuits[i];
        pu.want = want;
        pu.motive = motive;
        pu.last = id;
        summon(w, i, id);
        spread(w, i);
        return;
    }
    // three reports of nothing: the ruler stops paying for them
    let quiet = w8.is_some() && w.present(w8) && {
        let reports: Vec<i32> = w.log.at(w.p(w8).home).iter().rev().map(|&e| &w.log.events[e.ix()]).filter(|e| e.kind == EventKind::Intrigue && e.a == WATCH_REPORT && e.actor == w8).take(3).map(|e| e.b).collect();
        reports.len() == 3 && reports.iter().all(|&b| b == 0)
    };
    if quiet && w.player.pursuits[i].status == S_WATCHED && w.player.pursuits[i].plot.is_none() {
        let realm = w.player.pursuits[i].realm;
        let lord = lord_of(w, realm);
        let mut ev = w.ev(EventKind::Intrigue, capital(w, realm)).actor(lord).a(LET_GO).b(realm.0 as i32).sig(0).reason(Reason::Magic).cause(w.player.pursuits[i].last);
        ev.witnesses = Vec::new();
        let id = w.commit(ev);
        w.player.pursuits[i].last = id;
        w.player.pursuits[i].watcher = PersonId::NONE;
        set_status(w, i, S_DORMANT);
        return;
    }
    let pu = &mut w.player.pursuits[i];
    pu.next = day + 120;
    // a ruler who wants the traveller more than before asks again (a match, to bind them)
    if want >= 60 && pu.offence < 40 && pu.stalls < 4 {
        offer_match(w, i);
    }
    consider_plot(w, i);
}

/// Why a court offers this match (`Court` a = 3, `b >> 8`).
pub const MATCH_GIFTED_LINE: i32 = 2;
pub const MATCH_STANDING: i32 = 1;

/// A ruler who cannot have the traveller by asking tries to bind them, with
/// someone the court would plausibly offer: first a house where the gift runs
/// in the line (a parent or grandparent had it too), which the crown wants
/// bound to it in any case; failing that, one of the few houses of the realm
/// with real standing (the wealthiest, in a town). The head must want the
/// honour. No such person, no offer.
fn offer_match(w: &mut World, i: usize) {
    let day = w.day;
    let realm = w.player.pursuits[i].realm;
    if w.log.events.iter().rev().take(20000).any(|e| e.kind == EventKind::Court && e.a == 3 && e.b & 255 == realm.0 as i32 && day - e.day < 3 * DAYS_PER_YEAR) {
        return;
    }
    let gifted = |p: PersonId| p.is_some() && p.ix() < w.persons.len() && w.p(p).gift.is_some();
    let line_has_it = |p: PersonId| {
        let x = w.p(p);
        [x.father, x.mother].iter().any(|&q| gifted(q) || (q.is_some() && q.ix() < w.persons.len() && (gifted(w.p(q).father) || gifted(w.p(q).mother))))
    };
    // the standing houses: the wealthiest tenth of the realm's town households
    let mut town_wealth: Vec<i32> = w.households.iter().filter(|h| h.dissolved.is_none() && w.s(h.settle).realm == realm && w.s(h.settle).kind == SettleKind::Town).map(|h| h.wealth).collect();
    town_wealth.sort();
    let bar = town_wealth.get(town_wealth.len().saturating_sub(1).saturating_sub(town_wealth.len() / 10)).copied().unwrap_or(i32::MAX);
    let free = |p: PersonId| {
        let x = w.p(p);
        let head = w.h(x.household).head;
        x.spouse.is_none() && x.betrothed.is_none() && (18..=30).contains(&x.age_on(day)) && x.folk == crate::folk::HUMAN && w.present(p) && (head == p || traits(w, head).traditional < 40)
    };
    let people: Vec<PersonId> = w.settlements.iter().filter(|s| s.realm == realm).flat_map(|s| s.residents.iter().copied()).filter(|&p| free(p)).collect();
    let by_line = people.iter().copied().filter(|&p| gift::gift(w, p).map_or(false, |g| g.talent >= 55) && line_has_it(p)).max_by_key(|&p| (gift::gift(w, p).unwrap().talent, std::cmp::Reverse(p)));
    let (c, why) = match by_line {
        Some(c) => (c, MATCH_GIFTED_LINE),
        None => {
            let by_standing = people.iter().copied().filter(|&p| {
                let h = w.h(w.p(p).household);
                w.s(h.settle).kind == SettleKind::Town && h.wealth >= bar && h.wealth > 0
            }).max_by_key(|&p| (w.h(w.p(p).household).wealth, std::cmp::Reverse(p)));
            match by_standing {
                Some(c) => (c, MATCH_STANDING),
                None => return,
            }
        }
    };
    let here = w.player.loc;
    let lord = w.player.pursuits[i].lord;
    let mut ev = w.ev(EventKind::Court, here).actor(lord).patient(PLAYER).third(c).a(3).b(realm.0 as i32 | why << 8).sig(2).reason(Reason::Magic).cause(w.player.pursuits[i].last);
    ev.witnesses = Vec::new();
    let id = w.commit(ev);
    let pu = &mut w.player.pursuits[i];
    pu.last = id;
    pu.awaiting = A_MATCH;
    pu.next = day + 45;
}

/// Why the house was offered, in words (`Court` a = 3).
pub fn match_reason(w: &World, ev: &Event) -> &'static str {
    let _ = w;
    match ev.b >> 8 {
        MATCH_GIFTED_LINE => "親の代から術の才が出る家の者だった。宮廷は、その血を王家の側に繋ぎとめておきたいのだった。",
        MATCH_STANDING => "国でも指折りの、町の大きな家の者だった。",
        _ => "",
    }
}

/// A guild whose realm the traveller heals in for nothing sends to them: join, and pay the dues.
fn guild_minds(w: &mut World) {
    let day = w.day;
    let here = w.player.loc;
    let realm = w.s(here).realm;
    if !has_court(w, realm) || guild_grievance(w, realm) < 6 {
        return;
    }
    let town = w.settlements.iter().filter(|s| s.realm == realm && s.kind == SettleKind::Town).map(|s| s.id).next();
    let Some(town) = town else { return };
    let Some(m) = guild_master(w, town) else { return };
    let i = match pursuit_ix(w, realm) {
        Some(i) => i,
        None => new_pursuit(w, realm, m, EventId::NONE),
    };
    let pu = w.player.pursuits[i];
    if pu.awaiting != A_NONE || matches!(pu.status, S_SERVING | S_RETAINED) {
        return;
    }
    // once a year at most
    if w.log.events.iter().rev().take(20000).any(|e| e.kind == EventKind::Intrigue && e.a == GUILD && e.actor == m && day - e.day < DAYS_PER_YEAR) {
        return;
    }
    let mut ev = w.ev(EventKind::Intrigue, here).actor(m).patient(PLAYER).a(GUILD).b(0).sig(1).reason(Reason::Magic);
    ev.witnesses = Vec::new();
    let id = w.commit(ev);
    let pu = &mut w.player.pursuits[i];
    pu.last = id;
    pu.awaiting = A_GUILD;
    pu.next = day + 40;
    if pu.status == S_NONE {
        pu.status = S_DORMANT;
        pu.stage = stage_of_status(S_DORMANT);
    }
}

/// The traveller reaches a place: at a capital whose ruler sent for them, they are received.
pub fn arrived(w: &mut World, s: SettleId) {
    for i in 0..w.player.pursuits.len() {
        let pu = w.player.pursuits[i];
        if capital(w, pu.realm) == s && matches!(pu.awaiting, A_SUMMONS | A_AUDIENCE) {
            audience(w, i);
        }
    }
}

fn audience(w: &mut World, i: usize) {
    let day = w.day;
    let realm = w.player.pursuits[i].realm;
    let lord = lord_of(w, realm);
    let cap = capital(w, realm);
    let ev = w.ev(EventKind::Intrigue, cap).actor(lord).patient(PLAYER).third(w.player.pursuits[i].by).a(AUDIENCE).b(realm.0 as i32 | (w.player.pursuits[i].motive as i32) << 8).sig(2).reason(Reason::Magic).cause(w.player.pursuits[i].last);
    let id = w.commit(ev);
    let pu = &mut w.player.pursuits[i];
    pu.lord = lord;
    pu.last = id;
    pu.awaiting = A_AUDIENCE;
    pu.next = day + 10;
}

// ----- the traveller's answers -------------------------------------------------------------------------------------

/// What answers a court now waits for, by key.
pub fn answers_open(w: &World, i: usize) -> Vec<&'static str> {
    let pu = w.player.pursuits[i];
    let mut v: Vec<&'static str> = match pu.awaiting {
        A_SUMMONS => vec!["go", "refuse", "stall", "lie", "bargain", "leave", "threaten"],
        A_AUDIENCE => vec!["serve", "bargain", "refuse", "stall", "lie", "threaten"],
        A_MATCH => vec!["accept", "refuse", "stall", "leave"],
        A_GUILD => vec!["serve", "bargain", "refuse", "stall", "leave"],
        A_TASK => vec!["accept", "refuse", "leave"],
        _ => match pu.status {
            S_WATCHED | S_HEARD | S_DORMANT => vec!["go", "leave", "threaten"],
            S_SERVING | S_RETAINED | S_BOUND => vec!["leave"],
            _ => Vec::new(),
        },
    };
    if pu.awaiting == A_SUMMONS && w.player.loc == capital(w, pu.realm) {
        v.retain(|&k| k != "go");
        v.insert(0, "go");
    }
    v
}

/// An answer as the traveller would say it here and now (what it means
/// depends on what is being asked).
pub fn answer_text(w: &World, i: usize, key: &str) -> String {
    let pu = w.player.pursuits[i];
    let rname = &w.realms[pu.realm.ix()].name;
    let t = match (pu.awaiting, key) {
        (A_SUMMONS, "go") if w.player.loc == capital(w, pu.realm) => "宮廷に上がる".to_string(),
        (A_SUMMONS, "go") => format!("{}の宮廷へ向かうと答える", n::sname(w, capital(w, pu.realm))),
        (A_SUMMONS, "refuse") => "召し出しを丁重に断る".to_string(),
        (A_AUDIENCE, "serve") => format!("{rname}に仕える"),
        (A_AUDIENCE, "refuse") => "仕官を丁重に断る".to_string(),
        (A_MATCH, "accept") => "縁組みを受ける".to_string(),
        (A_MATCH, "refuse") => "縁組みを断る".to_string(),
        (A_MATCH, "stall") => "縁組みの返事を先に延ばす".to_string(),
        (A_GUILD, "serve") => "組合に入り、礼金を納める".to_string(),
        (A_GUILD, "bargain") => "組合には入らず、施した分の礼金だけ回す".to_string(),
        (A_GUILD, "refuse") => "組合には入らないと断る".to_string(),
        (A_TASK, "accept") => "求めを引き受ける".to_string(),
        (A_TASK, "refuse") => "できぬと断る".to_string(),
        (_, "go") => format!("自分から{}の宮廷へ名乗り出る", n::sname(w, capital(w, pu.realm))),
        (_, "leave") => format!("{rname}を出る"),
        (_, k) => answer_by_key(k).and_then(|x| ANSWERS.get(x as usize)).map_or(k.to_string(), |a| a.1.to_string()),
    };
    t
}

/// The traveller answers a court (`realm`) with `key`. Returns what is said back.
pub fn answer(w: &mut World, realm: RealmId, key: &str) -> Result<Vec<String>, String> {
    if w.player.travelling.is_some() {
        return Err("on the road".into());
    }
    let i = pursuit_ix(w, realm).ok_or("no court of that realm has business with you")?;
    let k = answer_by_key(key).ok_or_else(|| format!("unknown answer (one of {})", ANSWERS.iter().map(|a| a.0).collect::<Vec<_>>().join(", ")))?;
    if !answers_open(w, i).contains(&key) {
        return Err(format!("not an answer now (one of {})", answers_open(w, i).join(", ")));
    }
    respond(w, i, k, false)
}

fn log_answer(w: &mut World, i: usize, k: i32) -> EventId {
    let realm = w.player.pursuits[i].realm;
    let here = w.player.loc;
    let mut ev = w.ev(EventKind::Intrigue, here).actor(PLAYER).patient(w.player.pursuits[i].lord).a(ANSWER).b(k | (realm.0 as i32) << 8 | (w.player.pursuits[i].awaiting as i32) << 16).sig(1).reason(Reason::Magic).cause(w.player.pursuits[i].last);
    ev.witnesses = Vec::new();
    let id = w.commit(ev);
    w.player.pursuits[i].last = id;
    id
}

/// What follows an answer (given, or taken as given when none came: `silent`).
fn respond(w: &mut World, i: usize, k: i32, silent: bool) -> Result<Vec<String>, String> {
    let day = w.day;
    let realm = w.player.pursuits[i].realm;
    let lord = lord_of(w, realm);
    w.player.pursuits[i].lord = lord;
    let lt = traits(w, lord);
    let awaiting = w.player.pursuits[i].awaiting;
    let id = log_answer(w, i, k);
    let mut rng = Rng::keyed(w.seed, realm.0 as u64, day as i64, P::COURT_MOVE + 3);
    let body = if awaiting == A_GUILD { "組合" } else { "宮廷" };
    let rname = w.realms[realm.ix()].name.clone();
    let mut out: Vec<String> = Vec::new();
    match k {
        ANS_GO => {
            let cap = capital(w, realm);
            if w.player.loc == cap {
                audience(w, i);
                out.push(audience_line(w, i));
            } else {
                let next = day + days_between(w, w.player.loc, cap) + 15;
                let pu = &mut w.player.pursuits[i];
                pu.awaiting = A_AUDIENCE;
                pu.next = next;
                out.push(if awaiting == A_SUMMONS { format!("使いはうなずいた。「では、{}でお待ちしております」", n::sname(w, cap)) } else { format!("あなたは、{}の宮廷へ自分から名乗り出ることにした。", n::sname(w, cap)) });
            }
        }
        ANS_SERVE if awaiting == A_GUILD => {
            let pu = &mut w.player.pursuits[i];
            pu.awaiting = A_NONE;
            out.push("組合の使いは、ほっとしたように笑った。「なら、話は早い。年に銀三枚、それと組合の決まりに従ってもらう」".to_string());
            let pu = &mut w.player.pursuits[i];
            pu.next = day + 360;
        }
        ANS_SERVE => {
            set_status(w, i, S_SERVING);
            let pu = &mut w.player.pursuits[i];
            pu.awaiting = A_NONE;
            pu.offence = (pu.offence - 20).max(0);
            pu.next = day + 90;
            out.push(format!("{}は満足げにうなずいた。「よく来てくれた。{}は、そなたを粗略には扱わぬ」", who(w, lord, day), rname));
            displaced(w, i, id);
            // one crown at a time: whoever the traveller served before is left, and takes it as a betrayal
            let left: Vec<usize> = (0..w.player.pursuits.len()).filter(|&j| j != i && matches!(w.player.pursuits[j].status, S_SERVING | S_RETAINED)).collect();
            for j in left {
                let other = w.player.pursuits[j].realm;
                let ocap = capital(w, other);
                let olord = lord_of(w, other);
                let mut ev = w.ev(EventKind::Intrigue, ocap).actor(PLAYER).patient(olord).a(ANSWER).b(ANS_LEAVE | (other.0 as i32) << 8).sig(1).reason(Reason::Magic).cause(id);
                ev.witnesses = Vec::new();
                let e2 = w.commit(ev);
                out.push(format!("{}の宮廷を、断りもなく離れることになる。", w.realms[other.ix()].name));
                set_status(w, j, S_WATCHED);
                let p = &mut w.player.pursuits[j];
                p.offence = (p.offence + 50).min(100);
                p.last = e2;
                p.next = day + 30;
                consider_plot(w, j);
            }
            spread(w, i);
        }
        ANS_BARGAIN if awaiting == A_GUILD => {
            let pu = &mut w.player.pursuits[i];
            pu.awaiting = A_NONE;
            pu.next = day + 360;
            out.push("「組合には入らないが、施した分の礼金は組合に回す、か。……まあ、それで手を打とう」".to_string());
        }
        ANS_BARGAIN => {
            let pu = w.player.pursuits[i];
            if pu.want >= 50 && (lt.bold < 50 || lt.honest >= 20) {
                set_status(w, i, S_RETAINED);
                let pu = &mut w.player.pursuits[i];
                pu.awaiting = A_NONE;
                pu.next = day + 120;
                out.push("「旅を続けるのは構わぬ。ただし、呼べば来ること。戦の場には立たせぬ、それでよいな」条件は呑まれた。".to_string());
                displaced(w, i, id);
                spread(w, i);
            } else {
                let pu = &mut w.player.pursuits[i];
                pu.offence = (pu.offence + 10).min(100);
                pu.awaiting = A_NONE;
                pu.next = day + 60;
                set_status(w, i, S_WATCHED);
                out.push(format!("「{}に条件をつけるか」声が冷えた。話はそこで打ち切られた。", rname));
                set_watch(w, i, lord, id);
                consider_plot(w, i);
            }
        }
        ANS_REFUSE if awaiting == A_TASK => {
            let pu = &mut w.player.pursuits[i];
            pu.awaiting = A_NONE;
            pu.task = EventId::NONE;
            pu.offence = (pu.offence + 15).min(100);
            pu.stalls = pu.stalls.saturating_add(1);
            pu.next = day + 90;
            out.push(if silent { "返事のないまま日が過ぎた。宮廷は、それを断りと受け取った。".to_string() } else { "使いは黙って頭を下げ、引き下がった。仕える者の断りは、軽くは受け取られない。".to_string() });
            if w.player.pursuits[i].stalls >= 3 {
                // one who will not do what they are kept for is let go, and watched
                set_status(w, i, S_WATCHED);
                set_watch(w, i, lord, id);
                out.push(format!("{rname}の宮廷は、あなたを仕える者として扱うのをやめた。"));
            }
        }
        ANS_REFUSE => {
            let pride = (lt.bold as i32 - lt.kind as i32).max(0) / 5;
            let silent_slight = if silent { 10 } else { 0 };
            if awaiting == A_MATCH {
                // the house offered is slighted
                let c = w.log.get(w.player.pursuits[i].last).and_then(|e| w.log.get(e.causes[0])).filter(|e| e.kind == EventKind::Court && e.a == 3).map(|e| e.third);
                if let Some(c) = c.filter(|c| w.present(*c)) {
                    let head = w.h(w.p(c).household).head;
                    let mut ev = w.ev(EventKind::Intrigue, w.p(c).home).actor(head).patient(PLAYER).third(c).a(SLIGHTED).b(realm.0 as i32).sig(1).reason(Reason::Magic).cause(id);
                    ev.witnesses = Vec::new();
                    w.commit(ev);
                }
                out.push("縁組みの話は、それきりになった。先方の家は、面目をつぶされたと受け取った。".to_string());
            } else if awaiting == A_GUILD {
                out.push("「そうかい。なら、この国で人を診るのは、組合の目の届かないところでやることだ」".to_string());
                // the guild takes it to the court
                let pu = &mut w.player.pursuits[i];
                pu.offence = (pu.offence + 8).min(100);
            } else {
                out.push(if silent { "返事のないまま日が過ぎた。宮廷は、それを断りと受け取った。".to_string() } else { envoy_refused(w, i) });
            }
            let pu = &mut w.player.pursuits[i];
            pu.offence = (pu.offence + 8 + pride as i16 + silent_slight).min(100);
            pu.stalls = pu.stalls.saturating_add(1);
            pu.awaiting = A_NONE;
            pu.next = day + 90 + rng.below(60) as i32;
            if !matches!(pu.status, S_SERVING | S_RETAINED | S_BOUND) {
                set_status(w, i, S_WATCHED);
                if w.player.pursuits[i].watcher.is_none() || !w.present(w.player.pursuits[i].watcher) {
                    set_watch(w, i, lord, id);
                }
            }
            consider_plot(w, i);
        }
        ANS_STALL => {
            let pu = &mut w.player.pursuits[i];
            pu.stalls += 1;
            if pu.stalls >= 3 {
                return respond(w, i, ANS_REFUSE, silent);
            }
            pu.next = day + 45;
            pu.offence = (pu.offence + 3).min(100);
            out.push(if silent { format!("返事はまだかと、{body}から催促が届いた。") } else { "「季節がひとつ巡るまで、考えさせてほしい」使いは渋い顔で引き下がった。".to_string() });
        }
        ANS_LIE => {
            // believed if the court has little to go on, or wants to believe it
            let pu = w.player.pursuits[i];
            let cm = gift::court_of(w, realm);
            let cm_sight = cm.and_then(|c| gift::gift(w, c)).map_or(0, |g| g.sight);
            let believed = pu.belief <= 1 || (pu.belief == 2 && (cm_sight < 50 || pu.dread >= 60));
            if believed {
                let pu = &mut w.player.pursuits[i];
                pu.claimed = 1;
                pu.belief = 0;
                pu.want = 0;
                pu.awaiting = A_NONE;
                pu.next = day + 360;
                set_status(w, i, S_DORMANT);
                out.push("「土地が肥えているだけのことだ。わたしは、ただの薬草売りだ」使いは肩をすくめ、帰っていった。".to_string());
            } else {
                let pu = &mut w.player.pursuits[i];
                pu.offence = (pu.offence + 25).min(100);
                pu.next = day + 30;
                out.push("使いは、あなたの言葉を最後まで聞いてから言った。「宮廷の魔法使い殿は、そうは見ておられませぬ」".to_string());
                consider_plot(w, i);
            }
        }
        ANS_LEAVE => {
            let pu = &mut w.player.pursuits[i];
            pu.awaiting = A_NONE;
            pu.next = day + 60;
            set_status(w, i, S_GONE);
            out.push(format!("あなたは、{}を出るつもりだと告げた。", rname));
        }
        ANS_THREATEN => {
            let afraid = lt.bold < 30;
            let pu = &mut w.player.pursuits[i];
            pu.belief = 3;
            pu.awaiting = A_NONE;
            if afraid {
                pu.next = day + 10 * DAYS_PER_YEAR;
                set_status(w, i, S_FEARED);
                out.push("あなたは、器のほんの片隅だけを開いてみせた。使いの膝が震えた。それきり、宮廷からの使いは来なくなった。".to_string());
            } else {
                pu.offence = (pu.offence + 50).min(100);
                pu.next = day + 30;
                set_status(w, i, S_WATCHED);
                out.push("あなたは、器のほんの片隅だけを開いてみせた。使いは青ざめたまま、一礼して去った。".to_string());
                consider_plot(w, i);
            }
            spread(w, i);
        }
        ANS_ACCEPT if awaiting == A_TASK => {
            let t = w.player.pursuits[i].task;
            let (place, kind) = w.log.get(t).map_or((SettleId::NONE, 0), |e| (e.place, e.b >> 8 & 15));
            let pu = &mut w.player.pursuits[i];
            pu.awaiting = A_NONE;
            pu.next = day + TASK_DAYS;
            out.push(match kind {
                T_RAIN => format!("「では、{}の畑を頼む。ひと月のうちに」", n::sname(w, place)),
                T_HEAL => "「では、すぐに診てやってくれ」".to_string(),
                _ => format!("「では、この季節は{}に詰めていてもらう」", n::sname(w, place)),
            });
        }
        ANS_ACCEPT => {
            set_status(w, i, S_BOUND);
            let pu = &mut w.player.pursuits[i];
            pu.awaiting = A_NONE;
            pu.next = day + 360;
            out.push("縁組みの話は、ゆっくりと進むことになった。".to_string());
            displaced(w, i, id);
            spread(w, i);
        }
        _ => return Err("not an answer".into()),
    }
    Ok(out)
}

/// The sitting court mage, when the traveller comes into the court's service.
fn displaced(w: &mut World, i: usize, cause: EventId) {
    let realm = w.player.pursuits[i].realm;
    let Some(cm) = gift::court_of(w, realm) else { return };
    let t = traits(w, cm);
    let bitter = t.honest < 0 && t.kind < 20;
    let cap = capital(w, realm);
    let mut ev = w.ev(EventKind::Intrigue, cap).actor(cm).patient(PLAYER).a(DISPLACED).b(bitter as i32).sig(if bitter { 0 } else { 1 }).reason(Reason::Magic).cause(cause);
    ev.witnesses = Vec::new();
    w.commit(ev);
    let pu = &mut w.player.pursuits[i];
    pu.dread = if bitter { (pu.dread + 40).min(100) } else { (pu.dread - 20).max(0) };
    consider_plot(w, i);
}

// ----- in service ----------------------------------------------------------------------------------------------

/// What a court asks of one who serves it.
pub const T_RAIN: i32 = 0;
pub const T_HEAL: i32 = 1;
pub const T_ATTEND: i32 = 2;
const TASK_DAYS: i32 = 30;

/// A season in service: the court asks for what it keeps the traveller for, and
/// remembers whether it was done.
fn service(w: &mut World, i: usize) {
    let day = w.day;
    let pu = w.player.pursuits[i];
    let realm = pu.realm;
    let cap = capital(w, realm);
    let lord = lord_of(w, realm);
    // first, the last request: was it done?
    if pu.task.is_some() {
        let t = w.log.events[pu.task.ix()].clone();
        let kind = t.b >> 8 & 15;
        let done = match kind {
            // rain brought over that place, by the traveller standing in it: a
            // working that took, adding water to the whole place's sky, and the
            // drought answered by it (its cause) or gone since
            T_RAIN => w.player.deeds.iter().rev().map(|&d| &w.log.events[d.ix()]).take_while(|e| e.day >= t.day).any(|e| {
                let info = crate::mage::deed_info(e);
                e.kind == EventKind::Deed
                    && e.actor == PLAYER
                    && e.place == t.place
                    && info.comp.quantity == crate::magic::Q_WATER
                    && info.comp.op == crate::magic::O_ADD
                    && info.comp.scope >= crate::magic::S_PLACE
                    && !info.harm
                    && (e.causes.iter().any(|&c| w.log.get(c).map_or(false, |x| x.kind == EventKind::Drought)) || w.s(t.place).weather != Weather::Drought)
            }),
            T_HEAL => !w.present(t.patient) || !matches!(w.p(t.patient).health, Health::Ill { .. } | Health::Failing { .. }) && w.player.deeds.iter().rev().map(|&d| &w.log.events[d.ix()]).take_while(|e| e.day >= t.day).any(|e| e.patient == t.patient),
            _ => w.player.loc == t.place,
        };
        let mut ev = w.ev(EventKind::Court, cap).actor(lord).patient(PLAYER).a(6).b(done as i32 | (realm.0 as i32) << 8).sig(1).reason(Reason::Magic).cause(pu.task);
        ev.witnesses = Vec::new();
        let id = w.commit(ev);
        let p = &mut w.player.pursuits[i];
        p.task = EventId::NONE;
        p.last = id;
        if done {
            p.offence = (p.offence - 10).max(0);
            p.want = (p.want + 5).min(100);
        } else {
            p.offence = (p.offence + 12).min(100);
            p.stalls = p.stalls.saturating_add(1);
        }
        p.next = day + 60;
        if !done && w.player.pursuits[i].stalls >= 3 {
            set_status(w, i, S_WATCHED);
            set_watch(w, i, lord, id);
        }
        return;
    }
    // then, what is needed now
    let mut rng = Rng::keyed(w.seed, realm.0 as u64, day as i64, P::COURT_MOVE + 7);
    let dry = w.settlements.iter().filter(|s| s.realm == realm && s.culture < crate::folk::ELF_CULTURE && s.weather == Weather::Drought).map(|s| s.id).min_by_key(|&s| (days_between(w, cap, s), s));
    let lh = if lord.is_some() { Some(w.p(lord).household) } else { None };
    let sick = lh.and_then(|h| w.h(h).members.iter().copied().find(|&m| w.present(m) && matches!(w.p(m).health, Health::Ill { .. })));
    let (kind, place, patient) = if let Some(s) = dry {
        (T_RAIN, s, PersonId::NONE)
    } else if let Some(m) = sick {
        (T_HEAL, cap, m)
    } else if rng.permille(400) {
        (T_ATTEND, cap, PersonId::NONE)
    } else {
        w.player.pursuits[i].next = day + 90;
        return;
    };
    let envoy = w.s(cap).residents.iter().copied().filter(|&r| w.present(r) && w.p(r).health.is_up() && matches!(w.p(r).occupation, Occupation::Clerk | Occupation::Guard)).min_by_key(|&r| (rng.below(1000), r)).unwrap_or(PersonId::NONE);
    let mut ev = w.ev(EventKind::Court, place).actor(lord).patient(patient).third(envoy).a(5).b(realm.0 as i32 | kind << 8).sig(1).reason(Reason::Magic).cause(pu.last);
    ev.witnesses = Vec::new();
    let id = w.commit(ev);
    let next = day + 20 + days_between(w, w.player.loc, cap);
    let p = &mut w.player.pursuits[i];
    p.task = id;
    p.last = id;
    p.awaiting = A_TASK;
    p.next = next;
}

/// The court's request in its own words.
fn task_line(w: &World, i: usize) -> Option<String> {
    let pu = w.player.pursuits[i];
    let t = w.log.get(pu.task)?;
    let rname = &w.realms[pu.realm.ix()].name;
    let title = lord_title(w, pu.realm);
    Some(match t.b >> 8 & 15 {
        T_RAIN => format!("{rname}の宮廷から使いが来た。「{}が日照りで干上がっている。{title}は、あそこへ雨をと仰せだ」", n::sname(w, t.place)),
        T_HEAL => format!("{rname}の宮廷から使いが来た。「{title}の家の{}が熱を出して臥せっている。診てもらいたい」", n::given(w, t.patient)),
        _ => format!("{rname}の宮廷から使いが来た。「この季節は宮廷に詰めていてもらいたいと、{title}は仰せだ。客がある」"),
    })
}

// ----- following a trail ----------------------------------------------------------------------------------------

pub struct Traced {
    pub lines: Vec<String>,
    /// The person the trail now points to (and where they live), if any.
    pub named: PersonId,
    pub step: u8,
    pub done: bool,
    /// Why the trail could not be followed from here, if it could not: road,
    /// nothing, cold, elsewhere, no_one. The lines then say it in the world's words.
    pub stopped: Option<&'static str>,
    /// Where the trail goes on from, when it is not here.
    pub go_to: Option<SettleId>,
}

fn stopped(line: String, key: &'static str, step: u8, go_to: Option<SettleId>) -> Result<Traced, String> {
    Ok(Traced { lines: vec![line], named: PersonId::NONE, step, done: false, stopped: Some(key), go_to })
}

/// The traveller follows the trail of the last attempt on them, from where they stand.
pub fn trace(w: &mut World) -> Result<Traced, String> {
    if w.player.travelling.is_some() {
        return stopped("道の上では、あの夜のことを訊ねる相手もいない。".to_string(), "road", 0, None);
    }
    let here = w.player.loc;
    let day = w.day;
    let Some(i) = w.player.pursuits.iter().enumerate().filter(|(_, p)| p.attempt.is_some()).max_by_key(|(_, p)| p.attempt).map(|(i, _)| i) else {
        return stopped("たどるべき糸は、どこにもなかった。誰も、あなたの命を狙って来てはいない。".to_string(), "nothing", 0, None);
    };
    let pu = w.player.pursuits[i];
    let attempt = w.log.events[pu.attempt.ix()].clone();
    let cold = || stopped("あの夜のことを思い返しても、糸の端は見つからなかった。".to_string(), "cold", pu.traced, None);
    let Some(hired) = attempt.causes.first().and_then(|&c| w.log.get(c)).cloned() else { return cold() };
    let Some(plot) = hired.causes.first().and_then(|&c| w.log.get(c)).cloned() else { return cold() };
    let agent = attempt.actor;
    let go = plot.third;
    let inst = plot.actor;
    let mut lines = Vec::new();
    let step = pu.traced;
    let tr = |p: PersonId| who(w, p, day);
    let (named, next_step, done) = match step {
        0 => {
            if here != attempt.place {
                return stopped(format!("ここでは、あの夜のことを知る者はいない。糸の端は、{}にある。", n::sname(w, attempt.place)), "elsewhere", step, Some(attempt.place));
            }
            let means = hired.b;
            if w.present(agent) && w.p(agent).home == here {
                let why = match means {
                    0 => "借りが返せなくて",
                    1 => "あんたを恨んでいたのは本当だ。でも、刃物を持たせたのは",
                    2 => "町にいる身内がどうなってもいいのかと言われて",
                    _ => "",
                };
                lines.push(format!("{}は、うなだれたまま言った。「{why}……{}に頼まれたんだ」", tr(agent), tr(go)));
            } else {
                // the neighbours tell what they saw
                let nb = w.s(here).residents.iter().copied().filter(|&r| r != agent && w.p(r).age_on(day) >= 16 && w.p(r).health.is_up()).min_by_key(|&r| (Rng::keyed(w.seed, r.0 as u64, day as i64, P::AGENT + 2).below(1000), r));
                let Some(nb) = nb else { return stopped(format!("{}には、話を聞ける者が残っていなかった。", n::sname(w, here)), "no_one", step, None) };
                let what = match means {
                    0 => format!("{}の家は借りで首が回らなかったのに、あの頃急に銀を持っていた", w.p(agent).given),
                    1 => format!("{}は、前からあんたのことを悪く言っていた", w.p(agent).given),
                    2 => format!("{}は、町にいる身内のことで、ひどく塞ぎこんでいた", w.p(agent).given),
                    _ => format!("あの晩の男は、この{}の者じゃなかった。町の衛兵の歩き方をしていた", n::kind_word(w.s(here))),
                };
                lines.push(format!("{}が声を落とした。「{what}。……{}から来た{}が、何度か訪ねてきていたよ」", tr(nb), n::sname(w, w.p(go).home), tr(go)));
            }
            (go, 1, false)
        }
        1 => {
            if !w.present(go) {
                lines.push(format!("{}は、もうどこにもいなかった。糸はそこで切れた。", tr(go)));
                (PersonId::NONE, 3, true)
            } else if here != w.p(go).home {
                return stopped(format!("糸の先の{}は、{}に住んでいる。ここで訊ねても、それ以上のことは出てこない。", n::person_ref(w, go, RefStyle::Trade, day), n::sname(w, w.p(go).home)), "elsewhere", step, Some(w.p(go).home));
            } else {
                let t = w.p(go).traits;
                if t.bold < 20 || t.honest >= 0 {
                    lines.push(format!("{}は、しばらく黙っていた。それから、{}の名を口にした。「わたしは、言われた通りにしただけです」", tr(go), tr(inst)));
                } else {
                    let sv = w.s(here).residents.iter().copied().find(|&r| r != go && w.p(r).household == w.p(go).household && w.p(r).age_on(day) >= 12).or_else(|| w.s(here).residents.iter().copied().find(|&r| r != go && w.p(r).age_on(day) >= 16));
                    lines.push(format!("{}は、何も知らないと言った。", tr(go)));
                    if let Some(sv) = sv {
                        lines.push(format!("帰りぎわ、{}が追ってきて、小声で言った。「あの人は、{}の家へ何度も呼ばれていました」", tr(sv), tr(inst)));
                    }
                }
                (inst, 2, true)
            }
        }
        _ => {
            lines.push(format!("糸の先にいたのは、{}だった。", tr(inst)));
            (inst, 2, true)
        }
    };
    if named.is_some() || done {
        let place = if named.is_some() && w.present(named) { w.p(named).home } else { here };
        let mut ev = w.ev(EventKind::Intrigue, here).actor(PLAYER).patient(named).third(if next_step >= 2 { inst } else { PersonId::NONE }).a(TRACED).b(next_step as i32).sig(1).reason(Reason::Magic).cause(pu.attempt);
        ev.witnesses = Vec::new();
        w.commit(ev);
        let _ = place;
    }
    w.player.pursuits[i].traced = next_step;
    Ok(Traced { lines, named, step: next_step, done, stopped: None, go_to: None })
}

// ----- words ------------------------------------------------------------------------------------------------------

/// One of the lines that fit, keyed to the occasion (so the same moment reads
/// the same on every reading, and different moments differently).
fn choose(w: &World, key: u64, at: i64, fits: &[(bool, String)]) -> String {
    let v: Vec<&String> = fits.iter().filter(|f| f.0).map(|f| &f.1).collect();
    if v.is_empty() {
        return fits.last().map_or(String::new(), |f| f.1.clone());
    }
    v[Rng::keyed(w.seed, key, at, P::COURT_TEXT).below(v.len() as u32) as usize].clone()
}

/// The envoy who brought this court's last summons, if one did.
fn envoy_of(w: &World, i: usize) -> PersonId {
    let pu = w.player.pursuits[i];
    let mut e = w.log.get(pu.last);
    for _ in 0..4 {
        match e {
            Some(ev) if ev.kind == EventKind::Court && ev.a == 2 => return ev.third,
            Some(ev) => e = ev.causes.first().and_then(|&c| w.log.get(c)),
            None => break,
        }
    }
    PersonId::NONE
}

/// The envoy hears a refusal: by who the envoy is, and how the realm stands.
fn envoy_refused(w: &World, i: usize) -> String {
    let pu = w.player.pursuits[i];
    let e = envoy_of(w, i);
    let t = traits(w, e);
    let title = lord_title(w, pu.realm);
    let cap = n::sname(w, capital(w, pu.realm));
    choose(w, pu.realm.0 as u64, w.day as i64, &[
        (t.bold >= 30 && t.kind < 0, format!("使いは眉ひとつ動かさなかった。「……そうお伝えします。{title}は、断られることに慣れておられませぬが」")),
        (t.kind >= 25, format!("使いは少し困った顔をした。「お気持ちは分かります。ですが、{title}には、そのままお伝えするほかありません」")),
        (t.honest < -20, "使いは愛想よく笑った。「ええ、ええ。確かにそうお伝えしましょう」目は笑っていなかった。".to_string()),
        (pu.motive == M_RAIN, "使いは、戸口の向こうの乾いた畑に目をやった。「この空の下で、その返事を持って帰れと」それ以上は言わなかった。".to_string()),
        (pu.motive == M_WAR, "「国境の向こうが騒がしい折に……」使いはそこで言葉を切り、一礼した。「そうお伝えします」".to_string()),
        (t.traditional >= 30, format!("使いは、決まりどおりの礼をした。「お返事、確かに承りました。{cap}へ持ち帰ります」")),
        (true, "使いは顔色を変えなかった。「……そうお伝えします」".to_string()),
    ])
}

/// The envoy delivers the summons: by who the envoy is, and what the court wants.
fn envoy_summons(w: &World, i: usize, who: &str) -> String {
    let pu = w.player.pursuits[i];
    let e = envoy_of(w, i);
    let t = traits(w, e);
    let title = lord_title(w, pu.realm);
    let need = motive_words(pu.motive, title);
    let cap = n::sname(w, capital(w, pu.realm));
    if pu.stalls > 0 {
        return choose(w, pu.realm.0 as u64 + 1000, pu.last.0 as i64, &[
            (t.kind >= 20, format!("{who}が、言いにくそうに切り出した。「先のお返事は{title}にお伝えしました。それでも、いま一度と。{need}」")),
            (t.bold >= 30, format!("{who}が言った。「二度目です。{title}は、三度目をお送りになる方ではありませぬ。{need}。{cap}へお越し願いたい」")),
            (true, format!("{who}が言った。「先のお返事は{title}に伝えてございます。それでも、いま一度と仰せです。{need}。宮廷へお越し願いたい」")),
        ]);
    }
    choose(w, pu.realm.0 as u64 + 2000, pu.last.0 as i64, &[
        (t.traditional >= 30, format!("{who}は、封を切った書状を読み上げた。「{need}。よって、{cap}の宮廷へ参上されたし」")),
        (t.sociable >= 30, format!("{who}は、旅の埃を払いながら笑った。「探しましたよ。{need}。ご足労ですが、{cap}まで」")),
        (t.bold >= 40 && t.kind < 0, format!("{who}は、名乗るより先に言った。「{need}。{cap}へ来ていただく」")),
        (pu.motive == M_RAIN, format!("{who}は、乾いた道をはるばる来たらしかった。「{need}。宮廷へお越し願いたい」")),
        (true, format!("{who}が言った。「{need}。宮廷へお越し願いたい」")),
    ])
}

fn motive_words(m: u8, title: &str) -> String {
    match m {
        M_STORES => format!("蔵の気が他国に後れを取っている。それを満たせる者を、{title}はお探しだ"),
        M_RAIN => format!("ここ数年、日照りと不作が続いている。空を動かせる者を、{title}はお望みだ"),
        M_WAR => format!("隣国が力をつけている。それに備えられる者を、{title}はお求めだ"),
        _ => format!("それほどの方が国にいるなら、宮廷に迎えるのが筋だと、{title}は仰せだ"),
    }
}

/// The ruler's own words for the same need.
fn motive_own(m: u8) -> &'static str {
    match m {
        M_STORES => "わが蔵の気は、隣の国々に後れを取っている",
        M_RAIN => "ここ数年、日照りと不作が続いた。民は空を見上げてばかりいる",
        M_WAR => "隣国が力をつけている。備えねばならぬ",
        _ => "それほどの者が国にいて、宮廷に迎えぬでは、わしの名折れだ",
    }
}
fn audience_line(w: &World, i: usize) -> String {
    let pu = w.player.pursuits[i];
    let lord = lord_ref(w, pu.lord).unwrap_or_else(|| n::person_ref(w, pu.lord, RefStyle::Trade, w.day));
    let t = traits(w, pu.lord);
    let own = motive_own(pu.motive);
    let cm = gift::court_of(w, pu.realm).filter(|&c| w.present(c));
    choose(w, pu.realm.0 as u64 + 3000, pu.last.0 as i64, &[
        (t.bold >= 30 && t.kind < 10, format!("{lord}は、あなたを値踏みするように見た。「{own}。仕えてもらいたい」")),
        (t.kind >= 20, format!("{lord}は、玉座を下りてあなたを迎えた。「遠いところを、よく来てくれた。{own}。力を貸してはもらえまいか」")),
        (t.traditional >= 30, format!("{lord}は、型どおりの言葉であなたを迎え、それから声を落とした。「{own}。わが宮廷に仕えよ」")),
        (cm.is_some(), format!("{lord}は、傍らの{}に目をやってから、あなたに向き直った。「この者が、そなたは桁が違うと言う。{own}。仕えてもらいたい」", cm.map_or(String::new(), |c| who(w, c, w.day)))),
        (t.sociable >= 30, format!("{lord}は、あなたを見るなり身を乗り出した。「噂の主は、そなたか。{own}。仕えてくれぬか」")),
        (true, format!("{lord}は、しばらく黙ってあなたを見ていた。「{own}。仕えてもらいたい」")),
    ])
}

/// What the traveller has been told by this court, and what stands open.
pub fn view_lines(w: &World, i: usize) -> Vec<String> {
    let pu = w.player.pursuits[i];
    let day = w.day;
    let rname = &w.realms[pu.realm.ix()].name;
    let mut v = Vec::new();
    match pu.awaiting {
        A_SUMMONS => {
            let envoy = w.log.get(pu.last).filter(|e| e.kind == EventKind::Court && e.a == 2).map(|e| e.third).filter(|p| p.is_some());
            let who = envoy.map_or(format!("{rname}の使い"), |e| format!("{rname}の使いの{}", n::person_ref(w, e, RefStyle::Trade, day)));
            let title = lord_title(w, pu.realm);
            let _ = title;
            v.push(envoy_summons(w, i, &who));
        }
        A_AUDIENCE => v.push(if w.player.loc == capital(w, pu.realm) { audience_line(w, i) } else { format!("{}で、宮廷があなたを待っている。", n::sname(w, capital(w, pu.realm))) }),
        A_MATCH => {
            if let Some(e) = w.log.get(pu.last).filter(|e| e.kind == EventKind::Court && e.a == 3 && e.third.is_some()) {
                v.push(format!("{rname}の宮廷の口ききで、{}との縁組みの話が来ている。{}", n::person_ref(w, e.third, RefStyle::Trade, day), match_reason(w, e)));
            }
        }
        A_TASK => v.extend(task_line(w, i)),
        A_GUILD => v.push("町の組合から使いが来た。「この国で人を診るなら、組合に入って決まりの礼金を納めてもらう。それが筋だ」".to_string()),
        _ => {}
    }
    match pu.status {
        S_SERVING => v.push(format!("あなたは{rname}の宮廷に仕えている。")),
        S_RETAINED => v.push(format!("あなたは{rname}と約定を結んでいる。呼ばれれば行く。")),
        S_BOUND => v.push(format!("あなたは{rname}の家と縁を結ぶことになっている。")),
        S_FEARED => v.push(format!("{rname}の宮廷は、あなたに近づかなくなった。")),
        _ => {}
    }
    v
}

/// The court moves in words (the chronicle's sentence; secret moves read plainly
/// for whoever is allowed to read them).
pub fn intrigue_text(w: &World, ev: &Event, at: &str) -> String {
    let day = ev.day;
    let tr = |p: PersonId| who(w, p, day);
    let realm = |b: i32| w.realms.get((b & 255).max(0) as usize).map_or("どこかの国".to_string(), |r| r.name.clone());
    match ev.a {
        TOLD => match ev.b {
            b => {
                let far = ev.actor.is_some() && ev.actor.ix() < w.persons.len() && w.p(ev.actor).home != ev.place;
                let verb = if far { "書き送った" } else { "話した" };
                if b >= 4 {
                    format!("{at}{}が{}に、旅の者が{}の宮廷に仕えはじめたと{verb}。", tr(ev.actor), tr(ev.patient), realm((b >> 8) & 255))
                } else if b <= 1 {
                    format!("{at}{}が{}に、旅の者の術が妙だったと{verb}。", tr(ev.actor), tr(ev.patient))
                } else {
                    format!("{at}{}が{}に、旅の者の術は並の魔法使いのものではないと{verb}。", tr(ev.actor), tr(ev.patient))
                }
            }
        },
        BURIED => format!("{at}{}は、{}に、旅の者のことは土地が肥えていただけの話だと告げた。", tr(ev.actor), tr(ev.patient)),
        DECIDED => match ev.b & 15 {
            2 => format!("{at}{}は、旅の者を宮廷へ呼ぶことに決めた。", tr(ev.actor)),
            1 => format!("{at}{}は、旅の者から目を離すなと命じた。", tr(ev.actor)),
            _ => format!("{at}{}は、旅の者のことを捨て置くことにした。", tr(ev.actor)),
        },
        WATCH_SET => format!("{at}{}が、{}に銀を渡し、旅の者のことを知らせるよう頼んだ。", tr(ev.actor), tr(ev.third)),
        ANSWER => {
            let k = (ev.b & 255) as usize;
            let what = match (k as i32, (ev.b >> 16) as u8) {
                (ANS_ACCEPT, A_TASK) => "引き受ける",
                (ANS_REFUSE, A_TASK) => "できぬと断る",
                _ => ANSWERS.get(k).map_or("答えた", |a| a.1),
            };
            format!("{at}{}は、{}の求めに「{what}」と答えた。", tr(PLAYER), realm((ev.b >> 8) & 255))
        }
        PLOT => format!("{at}{}が{}を呼び、人目を避けて長く話しこんだ。", tr(ev.actor), tr(ev.third)),
        HIRED => match ev.b {
            0 => format!("{at}{}が{}を訪ね、借りを肩代わりする話を持ちかけた。", tr(ev.actor), tr(ev.patient)),
            1 => format!("{at}{}が{}を訪ね、旅の者の話をして帰った。", tr(ev.actor), tr(ev.patient)),
            2 => format!("{at}{}が{}を訪ね、町にいる身内の話をして帰った。", tr(ev.actor), tr(ev.patient)),
            _ => format!("{at}{}が{}に、旅に出るよう命じた。", tr(ev.actor), tr(ev.patient)),
        },
        TRACED => match ev.b {
            1 => format!("{at}{}は、あの夜のことを聞いて回り、{}の名を聞いた。", tr(PLAYER), tr(ev.patient)),
            2 => format!("{at}{}は、糸をたどって{}にたどり着いた。", tr(PLAYER), tr(ev.patient)),
            _ => format!("{at}{}がたどった糸は、途中で切れた。", tr(PLAYER)),
        },
        GUILD => format!("{at}組合の{}が、{}に、組合に入って礼金を納めるよう求めた。", tr(ev.actor), tr(PLAYER)),
        DISPLACED => {
            if ev.b == 1 {
                format!("{at}{}は、旅の者が宮廷に迎えられたことを、誰にも何も言わなかった。", tr(ev.actor))
            } else {
                format!("{at}{}は、旅の者を宮廷に迎えることに異を唱えなかった。", tr(ev.actor))
            }
        }
        FOUND_OUT => format!("{at}{}が、旅の者の話が偽りだったことを{}に伝えた。", tr(ev.actor), tr(ev.patient)),
        AUDIENCE => format!("{at}{}が、{}の前に通された。", tr(PLAYER), tr(ev.actor)),
        WATCH_REPORT => {
            let t = traits(w, ev.actor);
            let x = tr(ev.actor);
            let lord = if ev.patient.is_some() { tr(ev.patient) } else { "宮廷".to_string() };
            if ev.b >= 2 {
                choose(w, ev.id.0 as u64, 0, &[
                    (t.diligent >= 30, format!("{at}{x}が、旅の者がこの百二十日に使った術を、日付と場所を添えて{}つ書き出し、{lord}に送った。", n::kanji(ev.b))),
                    (t.kind >= 30, format!("{at}{x}は迷ったすえ、旅の者の近ごろの術のことを{lord}に書き送った。")),
                    (true, format!("{at}{x}が、旅の者の近ごろの術のことを{lord}に書き送った。")),
                ])
            } else if ev.b == 1 {
                choose(w, ev.id.0 as u64, 0, &[
                    (t.diligent >= 30, format!("{at}{x}が、旅の者は術をひとつ使ったきりで、あとは変わりがないと{lord}に書き送った。")),
                    (true, format!("{at}{x}が、旅の者に目立った動きはないと{lord}に書き送った。")),
                ])
            } else {
                choose(w, ev.id.0 as u64, 0, &[
                    (t.diligent < 0 && ev.causes.first().and_then(|&c| w.log.get(c)).map_or(false, |c| c.kind == EventKind::Intrigue && c.a == WATCH_REPORT), format!("{at}{x}が、前と同じ短い文を{lord}に送った。旅の者に変わりはない、と。")),
                    (t.sociable >= 30, format!("{at}{x}が、旅の者に変わったところはないと、近所の噂話まで添えた長い手紙を{lord}に送った。")),
                    (true, format!("{at}{x}が、旅の者は変わりなく過ごしていると{lord}に書き送った。")),
                ])
            }
        }
        LET_GO => format!("{at}{}の宮廷は、旅の者のことを追わなかった。", realm(ev.b)),
        SLIGHTED => format!("{at}{}の家は、縁組みを断られたことを恥と受け取った。", tr(ev.actor)),
        1 => format!("{at}{}は、旅の者のことを誰にも話さなかった。", tr(ev.actor)),
        _ => format!("{at}{}が、旅の者のことで人に会った。", tr(ev.actor)),
    }
}

/// What a peer says when asked whom they told (from what they did, or did not do).
pub fn told_line(w: &World, p: PersonId) -> String {
    let day = w.day;
    let told = w.p(p).life.iter().rev().take(40).map(|&e| &w.log.events[e.ix()]).find(|e| e.kind == EventKind::Intrigue && e.a == TOLD && e.actor == p && day - e.day <= 120);
    let pending = w.player.tellings.iter().find(|t| t.from == p);
    let to = told.map(|e| e.patient).or(pending.map(|t| t.to));
    let role = gift::gift(w, p).map_or(0, |g| g.role);
    match to {
        Some(q) if q.is_some() => {
            let name = &w.p(q).given;
            let rel = if gift::gift(w, p).map_or(false, |g| g.master == q) {
                format!("師匠の{name}に")
            } else if w.p(p).spouse == q {
                "うちの人に".to_string()
            } else if w.p(q).occupation == Occupation::ShrineKeeper {
                format!("祠守の{name}に")
            } else if gift::gift(w, q).map_or(false, |g| g.role == R_GUILD) {
                format!("組合の{name}親方に")
            } else if gift::gift(w, q).map_or(false, |g| g.role == R_COURT) {
                format!("宮廷の{name}様に")
            } else {
                format!("{name}に")
            };
            let tail = if role == R_GUILD { "。話さないわけにはいかなかった。組合は、黙ってはいないだろう" } else if pending.is_some() { "話すつもりだ" } else { "だけは話した" };
            if pending.is_some() && told.is_none() {
                format!("{rel}{tail}")
            } else if role == R_GUILD {
                format!("{rel}話した{tail}")
            } else {
                format!("{rel}{tail}")
            }
        }
        _ => {
            if role == R_COURT {
                "宮廷のことは、宮廷で決める".to_string()
            } else {
                "誰にも。……話す相手もいないしね".to_string()
            }
        }
    }
}
