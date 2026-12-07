//! Long stays. The traveller settles in a place for months or years and lives
//! there as someone: practising a trade (the herbalist the village sends for),
//! studying, teaching a gifted child of the place, or simply being a
//! neighbour. Each is a way of being in the world: it produces real events
//! (the sick tended through the same workings, pupils taken and taught, the
//! weddings and funerals attended) and real ties, which later scenes read.

use crate::events::*;
use crate::gift::{self, R_NONE, R_PUPIL};
use crate::ids::*;
use crate::magic::{self, Args, How, D_DAY, D_INSTANT, O_ADD, O_REMOVE, Q_LIFE, Q_WARMTH, S_PERSON};
use crate::mage::{self, PLAYER};
use crate::model::*;
use crate::purposes as P;
use crate::rng::Rng;
use crate::time::*;
use crate::world::World;

pub const ROLES: [(&str, &str); 5] = [("none", "通りすがり"), ("practice", "薬師として暮らす"), ("study", "籠もって研究する"), ("teach", "見込みのある子に教える"), ("neighbour", "隣人として暮らす")];
pub const PRACTICE: u8 = 1;
pub const STUDY: u8 = 2;
pub const TEACH: u8 = 3;
pub const NEIGHBOUR: u8 = 4;

pub fn role_by_key(k: &str) -> Option<u8> {
    ROLES.iter().position(|r| r.0 == k).map(|i| i as u8)
}

pub struct Dwelt {
    pub from: Day,
    pub to: Day,
    /// Events the stay itself produced (tending, teaching, attending), ascending.
    pub events: Vec<EventId>,
}

/// Live in the current place for `days` days in a role.
pub fn dwell(w: &mut World, role: u8, days: i32) -> Result<Dwelt, String> {
    if w.player.travelling.is_some() {
        return Err("on the road".into());
    }
    if role == 0 || role as usize >= ROLES.len() {
        return Err("unknown role".into());
    }
    if !(6..=3600).contains(&days) {
        return Err("days must be 6..=3600".into());
    }
    let from = w.day;
    let here = w.player.loc;
    if w.player.dwelling != role || w.player.dwelling_since == 0 {
        w.player.dwelling = role;
        w.player.dwelling_since = from;
    }
    let first = w.log.events.len();
    let mut done = 0;
    let mut topic = 0u8;
    while done < days {
        let chunk = 6.min(days - done);
        if role == STUDY {
            let t = [magic::Q_LIFE, magic::Q_WATER, magic::Q_MANA, magic::T_PRECISION, magic::Q_GROWTH][(topic % 5) as usize];
            topic += 1;
            magic::study(w, t, chunk)?;
        } else {
            w.step(chunk);
        }
        done += chunk;
        match role {
            PRACTICE => practice_week(w, here),
            TEACH => teach_week(w, here),
            NEIGHBOUR => neighbour_week(w, here),
            _ => {}
        }
        // a few faces become familiar every week
        let rs = w.s(here).residents.clone();
        if !rs.is_empty() {
            let mut rng = Rng::keyed(w.seed, here.0 as u64, w.day as i64, P::DWELL);
            for _ in 0..2 {
                let q = rs[rng.below(rs.len() as u32) as usize];
                if w.p(q).age_on(w.day) >= 8 && w.p(q).health.is_up() {
                    mage::meet(w, q);
                    mage::add_regard(w, q, 1);
                }
            }
        }
        if w.day % 90 < 6 || done >= days {
            let ev = w.ev(EventKind::Dwelt, here).actor(PLAYER).a(role as i32).b(w.day - w.player.dwelling_since).sig(0).reason(Reason::Custom);
            w.commit(ev);
        }
    }
    let events: Vec<EventId> = (first..w.log.events.len()).map(EventId::from_ix).filter(|&e| {
        let ev = &w.log.events[e.ix()];
        ev.place == here && (ev.actor == PLAYER || ev.patient == PLAYER) && !(ev.kind == EventKind::Dwelt && ev.b >= 0)
    }).collect();
    Ok(Dwelt { from, to: w.day, events })
}

/// The herbalist's week: the sick of the place are brought to the traveller,
/// who tends them with the workings they would expect of a good herbalist —
/// or more, for the gravest, if the traveller chooses so (here: the ordinary
/// ease, and the binding of a fraying life only when death is near).
fn practice_week(w: &mut World, here: SettleId) {
    let day = w.day;
    let ill: Vec<PersonId> = w.s(here).residents.iter().copied().filter(|&p| matches!(w.p(p).health, Health::Ill { .. })).collect();
    let mut n = 0;
    for p in ill {
        if n >= 2 {
            break;
        }
        // tended already in this illness
        let Health::Ill { onset, severity, .. } = w.p(p).health else { continue };
        if w.player.deeds.iter().rev().take(12).any(|&d| w.log.events[d.ix()].patient == p && w.log.events[d.ix()].id > onset) {
            continue;
        }
        let c = if severity >= 3 { Comp::new(O_ADD, Q_LIFE, S_PERSON, D_INSTANT, 2) } else { Comp::new(O_REMOVE, Q_WARMTH, S_PERSON, D_DAY, 1) };
        let how = How { venue: 0, slot: 1, hide: 1, ..How::default() };
        if magic::cast(w, c, Args { target: p, ..Args::default() }, how).is_ok() {
            n += 1;
        }
        let _ = day;
    }
}

/// The teacher's week: a gifted child of the place taken as a pupil (asked
/// of the parents), taught a working every couple of months.
fn teach_week(w: &mut World, here: SettleId) {
    let day = w.day;
    let pupil = w.s(here).residents.iter().copied().find(|&p| gift::gift(w, p).map_or(false, |g| g.role == R_PUPIL && g.master == PLAYER));
    let pupil = match pupil {
        Some(p) => p,
        None => {
            let cand = w.s(here).residents.iter().copied().filter(|&p| (8..=20).contains(&w.p(p).age_on(day)) && gift::gift(w, p).map_or(false, |g| g.role == R_NONE && g.talent >= 50)).max_by_key(|&p| (gift::gift(w, p).unwrap().talent, std::cmp::Reverse(p)));
            let Some(p) = cand else { return };
            {
                let g = w.pm(p).gift.as_mut().unwrap();
                g.role = R_PUPIL;
                g.master = PLAYER;
                g.trained = day;
            }
            let ev = w.ev(EventKind::Pupil, here).actor(PLAYER).patient(p).a(0).sig(2).reason(Reason::Magic);
            w.commit(ev);
            mage::meet(w, p);
            mage::add_regard(w, p, 20);
            p
        }
    };
    // a teacher who is far beyond them: understanding grows faster than with any master
    if let Some(g) = w.pm(pupil).gift.as_mut() {
        g.understanding = (g.understanding + 15).min(5_999);
    }
    if (day / 6) % 10 == 0 {
        // the next working from the traveller's grimoire the pupil can take in
        let lvl = gift::gift(w, pupil).map_or(0, |g| (g.understanding / 1000) as u8);
        let gm = w.player.grimoire.clone();
        for s in gm {
            // the traveller does not hand a child the workings that kill
            use magic::{O_ADD, O_REMOVE, Q_FEVER, Q_FIRE, Q_GROUND, Q_GROWTH, Q_LIFE};
            if matches!((s.comp.op, s.comp.quantity), (O_REMOVE, Q_LIFE) | (O_REMOVE, Q_GROWTH) | (O_REMOVE, Q_GROUND) | (O_ADD, Q_FEVER) | (O_ADD, Q_FIRE)) {
                continue;
            }
            let k = match w.workings.iter().position(|x| x.comp == s.comp) {
                Some(k) => k as u16,
                None => {
                    w.workings.push(Working { name: s.name.clone(), comp: s.comp, craft: -1, event: s.event, by: PLAYER, lost: 0 });
                    (w.workings.len() - 1) as u16
                }
            };
            if gift::knows(w, pupil, k) || gift::level_needed(w, k) > lvl + 1 {
                continue;
            }
            gift::teach_from(w, pupil, k, PLAYER);
            break;
        }
    }
}

/// The neighbour's week: a hand lent to a household, and the place's
/// weddings and funerals attended.
fn neighbour_week(w: &mut World, here: SettleId) {
    let day = w.day;
    let hs = w.s(here).households.clone();
    if hs.is_empty() {
        return;
    }
    let mut rng = Rng::keyed(w.seed, here.0 as u64, day as i64, P::DWELL + 1);
    let h = hs[rng.below(hs.len() as u32) as usize];
    let head = w.h(h).head;
    if head.is_some() && w.present(head) {
        let ev = w.ev(EventKind::Dwelt, here).actor(PLAYER).patient(head).a(NEIGHBOUR as i32).b(-1).sig(0).reason(Reason::Custom);
        w.commit(ev);
        for m in w.h(h).members.clone() {
            if w.p(m).age_on(day) >= 6 {
                mage::meet(w, m);
                mage::add_regard(w, m, 3);
            }
        }
    }
    // the week's weddings and funerals in the place
    let recent: Vec<EventId> = w.log.at(here).iter().rev().take_while(|&&e| day - w.log.events[e.ix()].day < 6).copied().filter(|&e| matches!(w.log.events[e.ix()].kind, EventKind::Married | EventKind::Funeral)).collect();
    for e in recent {
        let ev = w.log.events[e.ix()].clone();
        let mut out = w.ev(EventKind::Dwelt, here).actor(PLAYER).patient(ev.actor).a(NEIGHBOUR as i32).b(-2).sig(0).reason(Reason::Custom).cause(e);
        out.witnesses = Vec::new();
        w.commit(out);
        for p in [ev.actor, ev.patient] {
            if w.present(p) {
                mage::meet(w, p);
                mage::add_regard(w, p, 4);
            }
        }
    }
}

/// A stay in words.
pub fn dwelt_text(w: &World, ev: &Event, at: &str) -> String {
    let who = if ev.patient.is_some() && ev.patient.ix() < w.persons.len() { crate::narrate::person_ref(w, ev.patient, crate::narrate::RefStyle::Trade, ev.day) } else { String::new() };
    let me = crate::narrate::person_ref(w, PLAYER, crate::narrate::RefStyle::Trade, ev.day);
    match ev.b {
        -1 => format!("{at}{me}が{who}の家の手伝いをした。"),
        -2 => {
            let what = w.log.get(ev.causes[0]).map(|c| c.kind);
            match what {
                Some(EventKind::Married) => format!("{at}{me}が{who}の婚礼に呼ばれた。"),
                _ => format!("{at}{me}が{who}の弔いに加わった。"),
            }
        }
        d => {
            let role = ROLES.get(ev.a as usize).map_or("", |r| r.1);
            let years = d / DAYS_PER_YEAR;
            let months = d % DAYS_PER_YEAR / 30;
            let span = if years > 0 { format!("{years}年") } else { format!("{}か月", months.max(1)) };
            format!("{at}{me}が{}に住みついて{span}になる（{role}）。", crate::narrate::sname(w, ev.place))
        }
    }
}
