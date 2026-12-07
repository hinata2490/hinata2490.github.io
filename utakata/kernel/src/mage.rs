//! The mage: the player as an actor in the world.
//!
//! * The player has no `Person` record. Events name them as [`PLAYER`]; they
//!   never age. On each visit they give a persona (a name and a trade), and
//!   people remember the persona, not the truth (`Person::memo`).
//! * Workings (see `magic`) act on real kernel state. Every working that holds
//!   is a `Deed` event with the lives it changed and how much, who perceived
//!   it, and who saw the caster at it. There is no open/hidden switch: being
//!   seen follows from where, when and before whom the working was done.
//! * What a place tells of a deed depends on who saw the caster: seen, it is
//!   told of the traveller; unseen, it is credited to the shrine, to luck,
//!   to a local, or whispered of "that traveller". Small favours never become
//!   stories. A remembrance day is proposed by people with reasons, and may
//!   be turned down or lapse.
//! * Someone who met the traveller ten years ago or more may know the
//!   unchanged face again: a `Recognized` event, which travels as gossip.

use crate::events::*;
use crate::ids::*;
use crate::lore;
use crate::magic::{Args, Effects, How};
use crate::mind;
use crate::model::*;
use crate::names;
use crate::purposes as P;
use crate::rng::Rng;
use crate::time::*;
use crate::world::{insert_sorted, World};

/// The player in events (no record behind it).
pub const PLAYER: PersonId = PersonId(u32::MAX - 2);
/// Attribution stand-ins: a deed credited to the shrine's god, or to heaven's luck.
pub const SHRINE: PersonId = PersonId(u32::MAX - 3);
pub const HEAVEN: PersonId = PersonId(u32::MAX - 4);

pub fn is_player(p: PersonId) -> bool {
    p == PLAYER
}

/// Anyone who is not a person record (the player, a nameless traveller, the shrine, heaven).
pub fn is_figure(p: PersonId) -> bool {
    p.0 >= u32::MAX - 4 && p.is_some()
}

/// Trades a persona may give: (key, name).
pub const TRADES: [(&str, &str); 6] = [("herbalist", "薬草売り"), ("scribe", "代書屋"), ("tinker", "鋳掛け屋"), ("pilgrim", "巡礼"), ("minstrel", "歌うたい"), ("scholar", "書物読み")];

pub fn trade_name(t: u8) -> &'static str {
    TRADES.get(t as usize).map_or("旅の者", |x| x.1)
}

/// Whether a persona's trade makes people take the traveller for one who knows remedies.
pub fn learned_trade(t: u8) -> bool {
    matches!(t, 0 | 1 | 5)
}

// ----- the persona -------------------------------------------------------------------------------

pub fn persona(w: &World) -> &Persona {
    &w.player.personas[w.player.persona as usize]
}

pub fn persona_name(w: &World, ix: u8) -> String {
    w.player.personas.get(ix as usize).map_or("旅の者".to_string(), |p| p.name.clone())
}

pub fn persona_trade(w: &World, ix: u8) -> u8 {
    w.player.personas.get(ix as usize).map_or(0, |p| p.trade)
}

/// 「薬草売りのリオ」
pub fn persona_label(w: &World, ix: u8) -> String {
    format!("{}の{}", trade_name(persona_trade(w, ix)), persona_name(w, ix))
}

/// Give a name and a trade (reusing an earlier persona when it is the same).
pub fn set_persona(w: &mut World, name: &str, trade: u8) -> Result<u8, String> {
    let name = name.trim();
    let chars = name.chars().count();
    if chars == 0 || chars > 12 {
        return Err("name must be 1..=12 characters".to_string());
    }
    if name.chars().any(|c| c.is_control() || "{}「」【】<>".contains(c)) || names::find_forbidden(name).is_some() {
        return Err("that name cannot be used".to_string());
    }
    if trade as usize >= TRADES.len() {
        return Err(format!("unknown trade (one of {})", TRADES.iter().map(|t| t.0).collect::<Vec<_>>().join(", ")));
    }
    let ix = match w.player.personas.iter().position(|p| p.name == name && p.trade == trade) {
        Some(i) => i,
        None => {
            if w.player.personas.len() >= 200 {
                return Err("too many names".to_string());
            }
            w.player.personas.push(Persona { name: name.to_string(), trade, since: w.day });
            w.player.personas.len() - 1
        }
    };
    w.player.persona = ix as u8;
    if let Some(st) = w.player.stays.last_mut() {
        if st.to == 0 {
            st.persona = ix as u8;
        }
    }
    Ok(ix as u8)
}
// ----- troubles -----------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TroubleKind {
    Plague,
    Famine,
    Shortage,
    Drought,
    LongRain,
    Blight,
    Frost,
    Hail,
    Flood,
    Fire,
    HardWinter,
}

#[derive(Clone, Debug)]
pub struct Trouble {
    pub kind: TroubleKind,
    pub since: Day,
    pub event: EventId,
    /// A working the traveller might think of for it.
    pub answer: Option<Comp>,
}

pub fn trouble_key(k: TroubleKind) -> &'static str {
    match k {
        TroubleKind::Plague => "plague",
        TroubleKind::Famine => "famine",
        TroubleKind::Shortage => "shortage",
        TroubleKind::Drought => "drought",
        TroubleKind::LongRain => "long_rain",
        TroubleKind::Blight => "blight",
        TroubleKind::Frost => "frost",
        TroubleKind::Hail => "hail",
        TroubleKind::Flood => "flood",
        TroubleKind::Fire => "fire",
        TroubleKind::HardWinter => "hard_winter",
    }
}

/// The trouble in a word, as people say it (日照り / 流行り病 …).
pub fn trouble_word(k: TroubleKind) -> &'static str {
    match k {
        TroubleKind::Plague => "流行り病",
        TroubleKind::Famine => "飢饉",
        TroubleKind::Shortage => "食べ物の不足",
        TroubleKind::Drought => "日照り",
        TroubleKind::LongRain => "長雨",
        TroubleKind::Blight => "麦の病",
        TroubleKind::Frost => "遅霜",
        TroubleKind::Hail => "雹の害",
        TroubleKind::Flood => "出水",
        TroubleKind::Fire => "火事",
        TroubleKind::HardWinter => "大雪",
    }
}

fn before_harvest(w: &World, s: SettleId) -> i32 {
    crate::magic::before_harvest(w, s)
}

/// The dominant village-scale trouble of a place today, if any (only what its people know).
pub fn trouble(w: &World, s: SettleId) -> Option<Trouble> {
    let st = w.s(s);
    let day = w.day;
    let t = |kind, since, event, answer| Some(Trouble { kind, since, event, answer });
    use crate::magic::*;
    if st.plague_until >= day && st.plague_event.is_some() {
        return t(TroubleKind::Plague, w.log.events[st.plague_event.ix()].day, st.plague_event, Some(Comp::new(O_REMOVE, Q_FEVER, S_PLACE, D_INSTANT, 2)));
    }
    if let Some(e) = w.log.get(st.fire_event) {
        if e.day == day {
            return t(TroubleKind::Fire, day, e.id, Some(Comp::new(O_REMOVE, Q_FIRE, S_HOUSE, D_INSTANT, 2)));
        }
    }
    if let Some(since) = st.shortage_since {
        if st.famine_event.is_some() {
            return t(TroubleKind::Famine, since, st.famine_event, Some(Comp::new(O_ADD, Q_GROWTH, S_PLACE, D_INSTANT, 2)));
        }
        // a shortage behind a bad year that magic can still turn is told as that year's weather
        if !(weather_now(w, s).is_some() && before_harvest(w, s) > 0) {
            return t(TroubleKind::Shortage, since, st.shortage_event, Some(Comp::new(O_ADD, Q_GROWTH, S_PLACE, D_INSTANT, 1)));
        }
    }
    if let Some((kind, ev)) = weather_now(w, s) {
        if before_harvest(w, s) > 0 {
            let spell = match kind {
                TroubleKind::Drought => Some(Comp::new(O_ADD, Q_WATER, S_PLACE, D_SEASON, 2)),
                TroubleKind::LongRain => Some(Comp::new(O_REMOVE, Q_WATER, S_PLACE, D_SEASON, 2)),
                TroubleKind::Blight | TroubleKind::Frost | TroubleKind::Hail => Some(Comp::new(O_ADD, Q_GROWTH, S_PLACE, D_SEASON, 2)),
                TroubleKind::Flood => Some(Comp::new(O_HOLD, Q_GROUND, S_PLACE, D_SEASON, 2)),
                _ => None,
            };
            return t(kind, w.log.events[ev.ix()].day, ev, spell);
        }
    }
    if let Some(since) = st.shortage_since {
        return t(TroubleKind::Shortage, since, st.shortage_event, Some(Comp::new(O_ADD, Q_GROWTH, S_PLACE, D_INSTANT, 1)));
    }
    if st.hard_winter_until >= day && st.winter_event.is_some() {
        return t(TroubleKind::HardWinter, w.log.events[st.winter_event.ix()].day, st.winter_event, Some(Comp::new(O_ADD, Q_WARMTH, S_PLACE, D_SEASON, 1)));
    }
    None
}

/// This year's bad weather, once it has shown itself.
fn weather_now(w: &World, s: SettleId) -> Option<(TroubleKind, EventId)> {
    let st = w.s(s);
    let ev = w.log.get(st.weather_event)?;
    if year_of(ev.day) != year_of(w.day) {
        return None;
    }
    let k = match st.weather {
        Weather::Drought => TroubleKind::Drought,
        Weather::LongRain => TroubleKind::LongRain,
        Weather::Blight => TroubleKind::Blight,
        Weather::Frost => TroubleKind::Frost,
        Weather::Hail => TroubleKind::Hail,
        Weather::Flood => TroubleKind::Flood,
        _ => return None,
    };
    Some((k, ev.id))
}

/// A trouble worth starting beside: village-scale, with time left to act.
fn start_worthy(w: &World, s: SettleId) -> Option<(i32, Trouble)> {
    let tr = trouble(w, s)?;
    let st = w.s(s);
    let rank = match tr.kind {
        TroubleKind::Plague if st.plague_until - w.day >= 25 => 0,
        TroubleKind::Drought | TroubleKind::LongRain | TroubleKind::Blight | TroubleKind::Frost | TroubleKind::Hail if before_harvest(w, s) >= 25 => 1,
        TroubleKind::Famine => 2,
        TroubleKind::Shortage => 3,
        _ => return None,
    };
    let kind = match st.kind {
        SettleKind::Village => 0,
        SettleKind::Hamlet => 1,
        SettleKind::Town => 4,
    };
    Some((kind * 10 + rank, tr))
}
/// Play begins beside a real trouble: the world is run on, day by day (it
/// is not told what to do), until some village has one, and the player
/// stands there. (At most three years; then the middle-sized village.)
pub fn place_player(w: &mut World) {
    for _ in 0..3 * DAYS_PER_YEAR {
        let best = (0..w.settlements.len()).map(SettleId::from_ix).filter_map(|s| start_worthy(w, s).map(|(r, _)| (r, s))).min();
        if let Some((_, s)) = best {
            begin_play(w, s);
            return;
        }
        w.step_day();
    }
    let mut villages: Vec<(i32, SettleId)> = w.settlements.iter().filter(|s| s.kind == SettleKind::Village).map(|s| (s.residents.len() as i32, s.id)).collect();
    villages.sort();
    let loc = villages.get(villages.len() / 2).map(|&(_, id)| id).unwrap_or(SettleId(0));
    begin_play(w, loc);
}

fn begin_play(w: &mut World, loc: SettleId) {
    w.play_start = w.day;
    w.player = Player::at(loc, w.day);
    // a name from a culture not spoken here
    let mut rng = Rng::keyed(w.seed, 0, 0, P::MAGE_NAME);
    // an elvish name: the traveller is an elf of the old forest
    let culture = if w.cultures.len() > crate::folk::ELF_CULTURE as usize { crate::folk::ELF_CULTURE } else { (w.s(loc).culture + 1) % w.cultures.len().max(1) as u8 };
    let sex = if rng.permille(500) { Sex::Female } else { Sex::Male };
    let mut name = names::make_given(&mut rng, culture, sex);
    for _ in 0..20 {
        if !names::given_in_use(w, loc, &name) {
            break;
        }
        name = names::make_given(&mut rng, culture, sex);
    }
    w.player.personas.push(Persona { name, trade: 0, since: w.day });
    w.player.grasp = crate::magic::first_grasp();
    w.player.grimoire = crate::magic::first_grimoire();
    w.player.theory = crate::magic::first_theory();
    // about five thousand times a village healer's full vessel (`docs/mana.md`)
    w.player.mana_max = 500_000;
    w.player.mana = 500_000;
    w.player.sight = 100;
    w.player.slot = 2;
    w.player.stays.push(Stay { place: loc, from: w.day, to: 0, persona: 0 });
    let ev = w.ev(EventKind::Sojourn, loc).actor(PLAYER).a(0).b(-1).sig(0).reason(Reason::Custom);
    w.commit(ev);
    crate::folk::place_kin(w);
    crate::folk::past_visit(w);
}

/// The player reaches a settlement (after `travel`).
pub fn arrive(w: &mut World, s: SettleId, from: SettleId) {
    let day = w.day;
    if let Some(st) = w.player.stays.last_mut() {
        if st.to == 0 {
            st.to = day;
        }
    }
    let persona = w.player.persona;
    w.player.stays.push(Stay { place: s, from: day, to: 0, persona });
    w.player.slot = 2;
    w.player.conv = None;
    let ev = w.ev(EventKind::Sojourn, s).actor(PLAYER).a(persona as i32).b(from.0 as i32).sig(0).reason(Reason::Custom);
    w.commit(ev);
    crate::court::arrived(w, s);
    // old acquaintances on the street
    let cands: Vec<PersonId> = w.s(s).residents.iter().copied().filter(|&r| w.p(r).memo.is_some()).collect();
    let mut known = 0;
    for r in cands {
        if known >= 3 {
            break;
        }
        if try_recognize(w, r, 0) {
            known += 1;
        }
    }
}

/// The stay the player is in now.
pub fn current_stay(w: &World) -> Option<Stay> {
    w.player.stays.last().copied().filter(|s| s.to == 0)
}
// ----- memory of the traveller -------------------------------------------------------------------

pub fn memo(w: &World, p: PersonId) -> Option<&Memo> {
    if is_figure(p) || p.is_none() {
        return None;
    }
    w.p(p).memo.as_deref()
}

/// `p` meets the traveller today (a conversation, a deed seen up close).
pub fn meet(w: &mut World, p: PersonId) -> &mut Memo {
    let day = w.day;
    let persona = w.player.persona;
    insert_sorted(&mut w.player.met, p);
    let x = w.pm(p);
    let m = x.memo.get_or_insert_with(|| Box::new(Memo::new(day, persona)));
    if m.last != day || m.meetings == 0 {
        m.meetings = m.meetings.saturating_add(1);
    }
    if m.persona != persona {
        m.persona = persona;
        m.named = false;
    }
    m.last = day;
    m
}

fn bump(v: i8, by: i32) -> i8 {
    (v as i32 + by).clamp(-100, 100) as i8
}

fn bump_u(v: u8, by: i32) -> u8 {
    (v as i32 + by).clamp(0, 100) as u8
}

pub fn add_regard(w: &mut World, p: PersonId, by: i32) {
    if let Some(m) = w.pm(p).memo.as_mut() {
        m.regard = bump(m.regard, by);
    }
}

pub fn add_awe(w: &mut World, p: PersonId, by: i32) {
    if let Some(m) = w.pm(p).memo.as_mut() {
        m.awe = bump_u(m.awe, by);
    }
}

pub fn add_fear(w: &mut World, p: PersonId, by: i32) {
    if let Some(m) = w.pm(p).memo.as_mut() {
        m.fear = bump_u(m.fear, by);
    }
}

/// Years since `p` last saw the traveller.
pub fn years_since_seen(w: &World, p: PersonId) -> Option<i32> {
    memo(w, p).map(|m| (w.day - m.last) / DAYS_PER_YEAR)
}

/// Someone who has not seen the traveller for ten years or more looks twice
/// at the unchanged face. Returns true when they know it again (and logs it).
pub fn try_recognize(w: &mut World, p: PersonId, salt: i64) -> bool {
    let day = w.day;
    let Some(m) = memo(w, p) else { return false };
    let x = w.p(p);
    // (an elf does not wonder at an unchanged face)
    if x.folk != 0 || !x.present() || !x.health.is_up() || x.home != w.player.loc || day - m.last < 10 * DAYS_PER_YEAR || m.recognized > m.last || x.age_on(day) < 6 {
        return false;
    }
    let same_name = persona_name(w, m.persona) == persona(w).name;
    let knew = m.meetings.min(6) as i32 * 70 + m.saw.len() as i32 * 150 + m.awe as i32 * 2 + (m.regard as i32).abs() / 2;
    let chance = 80 + knew + x.traits.sociable as i32 / 2 + x.traits.bold as i32 / 4 + if same_name { 220 } else { 0 } - ((day - m.last) / DAYS_PER_YEAR - 10) * 6;
    let mut rng = Rng::keyed(w.seed, p.0 as u64, day as i64 ^ (salt << 32), P::RECOGNIZE);
    let (then, years) = (m.persona, (day - m.last) / DAYS_PER_YEAR);
    if !rng.permille(chance.clamp(40, 920) as u32) {
        return false;
    }
    let mut wit = mind::neighbours(w, p, &mut rng, 2, 10);
    wit.retain(|&q| q != p);
    let mut ev = w.ev(EventKind::Recognized, w.p(p).home).actor(p).patient(PLAYER).a(years).b(then as i32).sig(2).reason(Reason::Magic);
    ev.witnesses = wit;
    w.commit(ev);
    if let Some(m) = w.pm(p).memo.as_mut() {
        m.recognized = day;
        m.awe = bump_u(m.awe, 15);
    }
    true
}
// ----- the deed ------------------------------------------------------------------------------------

/// What a deed was, from its event (no ladder: measured facts only).
pub struct DeedInfo {
    pub comp: Comp,
    /// A grown person saw the caster at it.
    pub seen: bool,
    pub averted: bool,
    pub harm: bool,
    /// Lives it changed.
    pub lives: i32,
    /// How much it changed them (deaths and deaths averted weigh most).
    pub weight: i32,
    /// Who noticed the effect: 0 no one, 1 the one, 2 their house, 3 the whole place.
    pub perceived: u8,
    pub persona: u8,
}

/// a: composition (23 bits) | weight << 23 (7 bits). b: seen | averted << 1 | harm << 2 | perceived << 3 (2 bits) | lives << 5 (11 bits) | persona << 16.
pub fn deed_a(c: &Comp, weight: i32) -> i32 {
    c.pack() | (weight.clamp(0, 127) << 23)
}

pub fn deed_b(seen: bool, averted: bool, harm: bool, perceived: u8, lives: i32, persona: u8) -> i32 {
    seen as i32 | (averted as i32) << 1 | (harm as i32) << 2 | ((perceived.min(3) as i32) << 3) | (lives.clamp(0, 2047) << 5) | ((persona as i32) << 16)
}

pub fn deed_info(ev: &Event) -> DeedInfo {
    DeedInfo {
        comp: Comp::unpack(ev.a & 0x7f_ffff),
        weight: (ev.a >> 23) & 127,
        seen: ev.b & 1 == 1,
        averted: ev.b & 2 == 2,
        harm: ev.b & 4 == 4,
        perceived: ((ev.b >> 3) & 3) as u8,
        lives: (ev.b >> 5) & 2047,
        persona: ((ev.b >> 16) & 0xff) as u8,
    }
}

/// A deed that changed little: a small favour, which no one tells of.
pub fn small(ev: &Event) -> bool {
    deed_info(ev).weight < 10
}

/// Whether a deed was felt by a whole place (the sky, a fever, a calamity).
pub fn place_wide(ev: &Event) -> bool {
    deed_info(ev).perceived >= 3
}

/// 0 morning, 1 midday, 2 evening, 3 night.
pub fn slot_key(s: u8) -> &'static str {
    ["morning", "midday", "evening", "night"][s.min(3) as usize]
}

pub fn slot_from_key(k: &str) -> Option<u8> {
    ["morning", "midday", "evening", "night"].iter().position(|&x| x == k).map(|i| i as u8)
}

/// Commit a working that held (the interpreter applies its changes after).
pub fn deed(w: &mut World, c: &Comp, a: &Args, e: &Effects, how: &How) -> EventId {
    let here = w.player.loc;
    let anchor = if e.anchor.is_some() { e.anchor } else { a.target };
    let wit = witnesses(w, c, anchor, how, e.perceived, 0);
    let day = w.day;
    let seen = wit.iter().any(|&q| w.p(q).age_on(day) >= 16);
    let weight = (e.deaths + e.averted) * 12 + e.lives.min(60) + if e.novelty > 40 { 15 } else { 0 };
    // how much the log should care: by what it changed, not by any ladder
    let sig = if weight >= 40 { 4 } else if weight >= 10 { 3 } else if weight >= 3 { 1 } else { 0 };
    let persona = w.player.persona;
    let mut ev = w.ev(EventKind::Deed, here).actor(PLAYER).patient(anchor).a(deed_a(c, weight)).b(deed_b(seen, e.averted > 0, e.harm, e.perceived, e.lives, persona)).sig(sig).reason(Reason::Magic);
    // a working that answers the place's trouble has that trouble as its cause
    if let Some(t) = trouble(w, here).filter(|t| !e.harm && t.answer.map_or(false, |x| x.quantity == c.quantity)) {
        ev = ev.cause(t.event);
    }
    ev.slot = how.slot.min(3);
    ev.witnesses = wit;
    let id = w.commit(ev);
    after_deed(w, id, how);
    id
}

/// Who saw the caster at work: whoever was actually at that place at that
/// hour and could perceive something. A working of memory or feeling shows
/// nothing; a thing left earlier in the house lets the caster stay away.
pub fn witnesses(w: &World, c: &Comp, anchor: PersonId, how: &How, perceived: u8, salt: u64) -> Vec<PersonId> {
    let day = w.day;
    let here = w.player.loc;
    let mut out: Vec<PersonId> = Vec::new();
    if how.proxy || perceived == 0 || matches!(c.quantity, crate::magic::Q_MEMORY | crate::magic::Q_FEELING | crate::magic::Q_MANA) || c.op == crate::magic::O_KNOW {
        return out;
    }
    let slot = how.slot.min(3);
    let mut rng = Rng::keyed(w.seed, (c.pack() as u64) << 32 | anchor.0 as u64, day as i64 ^ ((salt as i64) << 40), P::DEED_WITNESS);
    let rs = &w.s(here).residents;
    let able = |q: PersonId| w.present(q) && w.p(q).health.is_up() && w.p(q).age_on(day) >= 6 && q != anchor;
    // at night only the wakeful: a child at the window, the old who cannot sleep
    let awake = |q: PersonId, rng: &mut Rng| {
        if slot != 3 {
            return true;
        }
        let a = w.p(q).age_on(day);
        rng.permille(if a < 14 || a >= 60 { 250 } else { 40 })
    };
    let anchor_ok = anchor.is_some() && anchor.ix() < w.persons.len() && w.present(anchor);
    let house: Vec<PersonId> = if anchor_ok { w.h(w.p(anchor).household).members.clone() } else { Vec::new() };
    let push = |q: PersonId, out: &mut Vec<PersonId>| {
        if able(q) && !out.contains(&q) {
            out.push(q);
        }
    };
    match how.venue {
        0 => {
            // beside them, among the people it is for
            if !how.send_away {
                for &m in &house {
                    if awake(m, &mut rng) {
                        push(m, &mut out);
                    }
                }
            }
            let crowd = match (slot, c.person_level()) {
                (3, _) => 0,
                (_, true) => 2,
                (1, false) => 10,
                _ => 6,
            };
            if anchor_ok {
                for q in mind::neighbours(w, anchor, &mut rng, crowd, 6) {
                    push(q, &mut out);
                }
            } else {
                for _ in 0..crowd * 3 {
                    if out.len() >= crowd || rs.is_empty() {
                        break;
                    }
                    let q = rs[rng.below(rs.len() as u32) as usize];
                    push(q, &mut out);
                }
            }
        }
        1 => {
            if !how.send_away {
                for &m in &house {
                    if awake(m, &mut rng) {
                        push(m, &mut out);
                    }
                }
            }
        }
        2 | 3 | 4 => {
            let n = match (how.venue, slot) {
                (_, 3) => 0,
                (2, 1) => 4,
                (2, _) => 2,
                (3, 0) => 2,
                (3, _) => 1,
                (4, 1) => 2,
                _ => 1,
            };
            let fits = |q: PersonId| match how.venue {
                2 => matches!(w.p(q).occupation, Occupation::Farmer | Occupation::Herder | Occupation::Laborer | Occupation::Child),
                3 => true,
                _ => true,
            };
            if how.venue == 3 && slot != 3 {
                if let Some(k) = rs.iter().copied().find(|&r| w.p(r).occupation == Occupation::ShrineKeeper) {
                    push(k, &mut out);
                }
            }
            for _ in 0..n * 6 {
                if out.len() >= n + (how.venue == 3) as usize || rs.is_empty() {
                    break;
                }
                let q = rs[rng.below(rs.len() as u32) as usize];
                if fits(q) {
                    push(q, &mut out);
                }
            }
        }
        _ => {
            // outside the settlement: a herder or a woodcutter, by day, now and then
            if slot != 3 && rng.permille(200) {
                if let Some(q) = rs.iter().copied().filter(|&r| matches!(w.p(r).occupation, Occupation::Herder | Occupation::Woodcutter | Occupation::Hunter)).nth(rng.below(4) as usize) {
                    push(q, &mut out);
                }
            }
        }
    }
    out
}

/// Those who saw it, and the house it was done for, make of it what they will.
fn after_deed(w: &mut World, id: EventId, how: &How) {
    let ev = w.log.events[id.ix()].clone();
    let info = deed_info(&ev);
    let day = w.day;
    let big = info.weight.min(80);
    w.player.deeds.push(id);
    if how.send_away && ev.patient.is_some() && w.present(ev.patient) {
        // they were sent out on a pretext; they remember the traveller asked it
        for m in w.h(w.p(ev.patient).household).members.clone() {
            if m != ev.patient && w.present(m) && w.p(m).age_on(day) >= 10 {
                meet(w, m);
            }
        }
    }
    for &q in &ev.witnesses {
        let t = w.p(q).traits;
        let close = ev.patient.is_some() && ev.patient.ix() < w.persons.len() && (ev.patient == q || w.p(q).household == w.p(ev.patient).household);
        let m = meet(w, q);
        if m.saw.len() >= 4 {
            m.saw.remove(0);
        }
        m.saw.push(id);
        if info.harm {
            // terror and hatred, aimed at the face they saw
            m.regard = bump(m.regard, if close { -90 } else { -60 });
            m.fear = bump_u(m.fear, 40 + big / 2);
            m.awe = bump_u(m.awe, 20);
            continue;
        }
        m.regard = bump(m.regard, if close { 8 + big / 2 } else { 2 + big / 4 });
        m.awe = bump_u(m.awe, 3 + big / 2);
        // what the old ways call it: those who hold to them are afraid of it
        if big >= 10 && t.traditional > 25 {
            m.fear = bump_u(m.fear, (t.traditional as i32 - 15) / 2 + if info.seen { 10 } else { 20 });
            m.regard = bump(m.regard, -(t.traditional as i32) / 5);
        }
    }
    if info.harm {
        return;
    }
    // the one it was for, when they were awake beside the caster
    let target_saw = how.venue <= 1 && !how.proxy && how.slot != 3 && info.perceived >= 1;
    if target_saw && ev.patient.is_some() && ev.patient.ix() < w.persons.len() && w.present(ev.patient) {
        let m = meet(w, ev.patient);
        m.regard = bump(m.regard, 10 + big);
        m.awe = bump_u(m.awe, 2 + big / 2);
        if !m.saw.contains(&id) {
            if m.saw.len() >= 4 {
                m.saw.remove(0);
            }
            m.saw.push(id);
        }
    }
    // a family story: the house knows (it saw, it was given the thing, or had just spoken with the traveller)
    if ev.patient.is_some() && ev.patient.ix() < w.persons.len() && w.present(ev.patient) && info.weight >= 3 {
        let h = w.p(ev.patient).household;
        let knew = target_saw || how.proxy || w.h(h).members.iter().any(|&m| ev.witnesses.contains(&m) || memo(w, m).map_or(false, |x| day - x.last <= 10));
        if knew && !w.h(h).tales.contains(&id) {
            let hh = w.hm(h);
            if hh.tales.len() >= 3 {
                hh.tales.remove(0);
            }
            hh.tales.push(id);
        }
    }
}

// ----- deeds in lore -------------------------------------------------------------------------------

/// How strongly a place takes up a deed: by how many lives it changed and how
/// much, who perceived it, who saw the caster, and how rare such a thing is
/// there. Small favours never become stories (`None`).
pub fn deed_lore(w: &World, ev: &Event, rarity: u8) -> Option<Lore> {
    let info = deed_info(ev);
    if info.weight < 10 {
        return None;
    }
    let adults = ev.witnesses.iter().filter(|&&q| w.p(q).age_on(ev.day) >= 16).count() as i32;
    let mut s = 30 + info.weight * 3 / 2;
    s += if info.perceived >= 3 { 30 } else { 0 };
    s += if info.seen { 30 + (ev.witnesses.len() as i32).min(12) * 3 } else { adults * 8 };
    s += if rarity == 255 { 20 } else { (rarity as i32).min(20) };
    let var = attribution(w, ev, &info);
    Some(Lore { event: ev.id, var, strength: s.clamp(10, 250) as u8, stage: Stage::Living, learned: ev.day, via: PersonId::NONE, from: SettleId::NONE, hops: 0, rarity })
}

/// Whom the place credits with a deed. Seen: the traveller (the truth). Not
/// seen: someone or something else — the local healer who sat by the bed, the
/// shrine keeper whose prayers were said, the shrine's god, or heaven's luck —
/// or, where people had just been talking with a learned stranger, "that
/// traveller". A harm nobody saw done: a foe's curse, the mountain, or fate.
fn attribution(w: &World, ev: &Event, info: &DeedInfo) -> Variant {
    if info.seen {
        return Variant::TRUE;
    }
    let day = ev.day;
    let here = ev.place;
    let mut rng = Rng::keyed(w.seed, ev.id.0 as u64, day as i64, P::ATTRIBUTION);
    let who = |p: PersonId| Variant { op: VarOp::WhoSwap, n: 0, who: p };
    let patient = ev.patient.is_some() && ev.patient.ix() < w.persons.len();
    if info.harm {
        if info.comp.person_level() && patient {
            if let Some((foe, _)) = mind::enemy_at_home(w, ev.patient) {
                if rng.permille(550) {
                    return who(foe);
                }
            }
        }
        return if info.perceived >= 3 && rng.permille(550) { who(SHRINE) } else { who(HEAVEN) };
    }
    let talked = w.s(here).residents.iter().any(|&r| memo(w, r).map_or(false, |m| day - m.last <= 10 && m.named) && (!patient || w.p(r).household == w.p(ev.patient).household));
    if talked && learned_trade(persona_trade(w, info.persona)) && rng.permille(650) {
        return who(crate::lore::UNKNOWN_TRAVELLER);
    }
    let of_trade = |o: Occupation| -> Option<PersonId> { w.s(here).residents.iter().copied().filter(|&r| w.p(r).occupation == o && w.p(r).age_on(day) >= 20).min_by_key(|&r| (w.p(r).born, r)) };
    let healing = matches!(info.comp.quantity, crate::magic::Q_LIFE | crate::magic::Q_WARMTH | crate::magic::Q_FEVER) && info.comp.person_level();
    if healing {
        if let Some(h) = of_trade(Occupation::Healer).filter(|_| rng.permille(550)) {
            return who(h);
        }
    } else if let Some(k) = of_trade(Occupation::ShrineKeeper).filter(|_| rng.permille(600)) {
        return who(k);
    }
    if rng.permille(500) {
        who(SHRINE)
    } else {
        who(HEAVEN)
    }
}

/// A retelling of a deed across a road or a generation: the credit drifts
/// (to the shrine, to a famous name of the place, to "a traveller" whose name
/// is forgotten), or a moral is added; far away it may be told as local.
pub fn mutate_deed(w: &World, here: SettleId, l: &Lore, generation: bool, rng: &mut Rng) -> Variant {
    let ev = &w.log.events[l.event.ix()];
    let famous = w.s(here).lore.iter().filter(|x| x.strength >= 70 && x.event != l.event).map(|x| w.log.events[x.event.ix()].actor).find(|&x| x.is_some() && x.ix() < w.persons.len() && w.p(x).home == here && w.p(x).born + 16 * DAYS_PER_YEAR <= ev.day);
    let foreign = l.from.is_some() && ev.place != here;
    let ws = [
        if generation { 30 } else { 10 },                        // the name is forgotten: "a traveller"
        if generation { 26 } else { 8 },                         // the shrine's god did it
        if famous.is_some() { 18 } else { 0 },                   // a famous local did it
        if foreign && generation { 18 } else { 0 },              // it happened here
        24,                                                      // a moral
    ];
    let var = |op, n, who| Variant { op, n, who };
    match rng.weighted(&ws) {
        Some(0) => var(VarOp::WhoSwap, 0, crate::lore::UNKNOWN_TRAVELLER),
        Some(1) => var(VarOp::WhoSwap, 0, SHRINE),
        Some(2) => var(VarOp::WhoSwap, 0, famous.unwrap_or(SHRINE)),
        Some(3) => var(VarOp::PlaceLocal, here.0 as i32, PersonId::NONE),
        _ => var(VarOp::Moralized, 1 + rng.below(4) as i32, PersonId::NONE),
    }
}

/// The lore entry of a deed in a place, if it is still told there.
pub fn deed_told(w: &World, s: SettleId, deed: EventId) -> Option<&Lore> {
    w.s(s).lore.iter().find(|l| l.event == deed)
}
// ----- remembrance days ----------------------------------------------------------------------------

/// Whether someone has kin among those a deed killed (the bereaved).
fn bereaved(w: &World, p: PersonId, deed: EventId) -> bool {
    w.log.at(w.log.events[deed.ix()].place).iter().map(|&e| &w.log.events[e.ix()]).filter(|e| e.kind == EventKind::Died && e.causes.contains(&deed)).any(|e| e.actor != p && w.is_kin(p, e.actor))
}

/// Ten days after the traveller promised to try, and nothing was worked at
/// that place since: the one who was promised remembers it (regard falls,
/// and they say so: `Suspected` a = 2, b = the promise).
fn unkept_promises(w: &mut World) {
    let day = w.day;
    let here = w.player.loc;
    let due: Vec<(EventId, PersonId, SettleId)> = w.log.at(here).iter().rev().map(|&e| &w.log.events[e.ix()]).take_while(|e| day - e.day <= 12).filter(|e| e.kind == EventKind::Promised && e.a == 1 && day - e.day == 10).map(|e| (e.id, e.patient, e.place)).collect();
    for (pr, p, s) in due {
        let from = w.log.events[pr.ix()].day;
        let tried = w.log.at(s).iter().rev().map(|&e| &w.log.events[e.ix()]).take_while(|e| e.day >= from).any(|e| matches!(e.kind, EventKind::Deed | EventKind::Attempt) && e.actor == PLAYER);
        if tried || !w.present(p) {
            continue;
        }
        add_regard(w, p, -20);
        let ev = w.ev(EventKind::Suspected, s).actor(p).patient(PLAYER).a(2).b(pr.0 as i32).sig(1).reason(Reason::Custom).cause(pr);
        w.commit(ev);
    }
}

/// Once a day. No day is founded by rule: on a deed's first anniversary,
/// someone with a reason may propose keeping it (the grateful, the bereaved,
/// the shrine keeper whose god was credited); those who fear the traveller or
/// hold to the old ways may resist. A kept day lapses when the story is gone,
/// or a generation on, when no one left remembers it and it is told faintly.
pub fn daily(w: &mut World) {
    crate::magic::daily(w);
    let day = w.day;
    unkept_promises(w);
    if w.player.deeds.is_empty() {
        return;
    }
    let deeds = w.player.deeds.clone();
    for d in deeds {
        let ev = w.log.events[d.ix()].clone();
        if ev.day + DAYS_PER_YEAR != day || small(&ev) {
            continue;
        }
        let s = ev.place;
        if w.s(s).feasts.iter().any(|f| f.event == d) {
            continue;
        }
        let Some(l) = deed_told(w, s, d).cloned() else { continue };
        let info = deed_info(&ev);
        if !(info.perceived >= 3 || info.weight >= 30) {
            continue;
        }
        let credit = if l.var.op == VarOp::WhoSwap { l.var.who } else { PLAYER };
        let rs: Vec<PersonId> = w.s(s).residents.iter().copied().filter(|&r| w.present(r) && w.p(r).age_on(day) >= 18).collect();
        let knows = |r: PersonId| knows_deed(w, r, d);
        // who has a reason to propose it
        let reason = |r: PersonId| -> i32 {
            let x = w.p(r);
            let mut v = 0;
            if info.harm {
                if bereaved(w, r, d) {
                    v += 60;
                }
            } else {
                if w.h(x.household).tales.contains(&d) {
                    v += 50;
                }
                v += memo(w, r).map_or(0, |m| if m.saw.contains(&d) { m.regard as i32 / 2 } else { 0 });
                if x.occupation == Occupation::ShrineKeeper && (credit == SHRINE || credit == r) {
                    v += 45;
                }
            }
            if v > 0 {
                v += x.traits.sociable as i32 / 4;
            }
            v
        };
        let Some(proposer) = rs.iter().copied().filter(|&r| knows(r)).map(|r| (reason(r), r)).filter(|x| x.0 >= 40).max().map(|x| x.1) else { continue };
        // who would rather not
        let against = |r: PersonId| -> bool {
            let x = w.p(r);
            let fear = memo(w, r).map_or(0, |m| m.fear as i32);
            fear >= 40 || (!info.harm && credit == PLAYER && x.traits.traditional >= 55) || (info.harm && x.traits.traditional < -30 && !bereaved(w, r, d))
        };
        let support = rs.iter().filter(|&&r| knows(r) && (reason(r) > 0 || memo(w, r).map_or(false, |m| m.regard > 0))).count() as i32;
        let resist: Vec<PersonId> = rs.iter().copied().filter(|&r| r != proposer && knows(r) && against(r)).collect();
        let resister = resist.iter().copied().min_by_key(|&r| (w.p(r).born, r)).unwrap_or(PersonId::NONE);
        let mut rng = Rng::keyed(w.seed, d.0 as u64, year_of(day) as i64, P::PROPOSAL);
        let carried = support * 2 > resist.len() as i32 * 3 || (support * 2 == resist.len() as i32 * 3 && rng.permille(500));
        let years = 1;
        if carried {
            w.sm(s).feasts.push(Feast { event: d, founded: day });
        }
        let ev2 = w.ev(EventKind::Remembrance, s).actor(proposer).third(resister).a(if carried { 1 } else { 3 }).b(years).sig(2).reason(Reason::Custom).cause(d);
        w.commit(ev2);
    }
    for i in 0..w.settlements.len() {
        let s = SettleId::from_ix(i);
        if w.s(s).feasts.is_empty() {
            continue;
        }
        let feasts = w.s(s).feasts.clone();
        for f in feasts {
            let ev_day = w.log.events[f.event.ix()].day;
            if day <= f.founded || (day - ev_day) % DAYS_PER_YEAR != 0 {
                continue;
            }
            let years = (day - ev_day) / DAYS_PER_YEAR;
            let told = w.s(s).lore.iter().position(|l| l.event == f.event);
            let living = w.s(s).residents.iter().any(|&r| w.p(r).born < ev_day && knows_deed(w, r, f.event));
            let lapses = match told {
                None => true,
                Some(ix) => years >= 30 && !living && w.s(s).lore[ix].strength < 150,
            };
            if lapses {
                w.sm(s).feasts.retain(|x| x.event != f.event);
                let ev = w.ev(EventKind::Remembrance, s).a(4).b(years).sig(1).reason(Reason::Custom).cause(f.event);
                w.commit(ev);
                continue;
            }
            if let Some(ix) = told {
                let l = &mut w.sm(s).lore[ix];
                l.strength = l.strength.saturating_add(6).min(250);
            }
            let ev = w.ev(EventKind::Remembrance, s).a(0).b(years).sig(1).reason(Reason::Custom).cause(f.event);
            w.commit(ev);
        }
    }
}

/// The remembrance day of a place that falls today, if any.
pub fn feast_today(w: &World, s: SettleId) -> Option<Feast> {
    w.s(s).feasts.iter().copied().find(|f| {
        let d = w.log.events[f.event.ix()].day;
        w.day >= f.founded && (w.day - d) % DAYS_PER_YEAR == 0
    })
}

/// What a deed did, in the one word a day might be named by.
pub fn deed_word(w: &World, ev: &Event) -> &'static str {
    use crate::magic::*;
    let info = deed_info(ev);
    let c = info.comp;
    let cause = ev.causes.iter().filter_map(|&x| w.log.get(x)).next().map(|e| e.kind);
    match (c.quantity, c.op, info.harm) {
        (Q_WATER, O_REMOVE, false) => "晴れ",
        (Q_WATER, _, false) if cause == Some(EventKind::LongRain) => "晴れ",
        (Q_WATER, _, false) => "雨",
        (Q_FEVER, _, false) => "熱送り",
        (Q_GROWTH, _, false) => "青葉",
        (Q_FIRE, _, false) => "火伏せ",
        (Q_WARMTH, _, false) => "ぬくみ",
        (Q_MATTER, O_CHANGE, _) => "光る石",
        (Q_GROUND, _, true) => "崩れ",
        (Q_GROWTH, _, true) => "立ち枯れ",
        (Q_FIRE, _, true) => "大火",
        (Q_FEVER, _, true) => "疫病",
        (Q_WATER, _, true) => "空荒れ",
        (Q_WARMTH, _, true) => "寒の戻り",
        (_, _, true) => "災い",
        _ => "恵み",
    }
}

/// The name a place gives its remembrance day, from the story as told there.
pub fn feast_name(w: &World, s: SettleId, f: &Feast) -> String {
    let ev = &w.log.events[f.event.ix()];
    let info = deed_info(ev);
    let told = deed_told(w, s, f.event).map_or(Variant::TRUE, |l| l.var);
    let what = deed_word(w, ev);
    let who = if told.op == VarOp::WhoSwap { told.who } else { PLAYER };
    if info.harm {
        return match who {
            PLAYER => format!("{}の{what}の弔い日", persona_name(w, info.persona)),
            SHRINE => "山鎮めの日".to_string(),
            HEAVEN => if info.comp.quantity == crate::magic::Q_GROUND { "星落ちの弔い日".to_string() } else { format!("{what}の弔い日") },
            p if p.ix() < w.persons.len() => format!("{}の祟りの弔い日", w.p(p).given),
            _ => format!("{what}の弔い日"),
        };
    }
    match who {
        PLAYER => format!("{}の{what}の日", persona_name(w, info.persona)),
        SHRINE => match what {
            "雨" => "雨乞いの祭り".to_string(),
            "熱送り" => "熱送りの祭り".to_string(),
            _ => format!("祠の{what}の祭り"),
        },
        HEAVEN => format!("恵みの{what}の日"),
        p if p == crate::lore::UNKNOWN_TRAVELLER => format!("旅人の{what}の日"),
        p if p.ix() < w.persons.len() => format!("{}の{what}の日", w.p(p).given),
        _ => format!("{what}の日"),
    }
}

// ----- what people here say of the traveller -------------------------------------------------------

/// A trouble the player stood by and let run its course here: (the trouble's
/// event, the deaths it brought while the player was about or after).
pub fn idle_through(w: &World, s: SettleId) -> Option<(EventId, i32)> {
    for stay in w.player.stays.iter().rev().filter(|st| st.place == s) {
        let to = if stay.to == 0 { w.day } else { stay.to };
        let acted = w.player.deeds.iter().any(|&d| {
            let e = &w.log.events[d.ix()];
            e.place == s && e.day >= stay.from && e.day <= to && !small(e)
        });
        if acted {
            continue;
        }
        let trouble = w.log.at(s).iter().map(|&e| &w.log.events[e.ix()]).filter(|e| e.day <= to && e.day + 200 >= stay.from && matches!(e.kind, EventKind::EpidemicBegan | EventKind::Drought | EventKind::LongRain | EventKind::Blight | EventKind::Famine | EventKind::ShortageBegan)).last();
        if let Some(t) = trouble {
            let deaths = w.log.at(s).iter().map(|&e| &w.log.events[e.ix()]).filter(|e| e.kind == EventKind::Died && e.day >= t.day && e.day <= t.day + DAYS_PER_YEAR && matches!(DeathCause::from_code(e.a), DeathCause::Plague | DeathCause::Hunger | DeathCause::Illness | DeathCause::Cold)).count() as i32;
            if deaths > 0 {
                return Some((t.id, deaths));
            }
        }
    }
    None
}

/// The player's deeds done in a place, oldest first.
pub fn deeds_at(w: &World, s: SettleId) -> Vec<EventId> {
    w.player.deeds.iter().copied().filter(|&d| w.log.events[d.ix()].place == s).collect()
}

/// Whether `p` knows of the player's deed `d` (saw it, it was done for their house, or it is told here).
pub fn knows_deed(w: &World, p: PersonId, d: EventId) -> bool {
    if memo(w, p).map_or(false, |m| m.saw.contains(&d)) {
        return true;
    }
    if w.present(p) && w.h(w.p(p).household).tales.contains(&d) {
        return true;
    }
    lore::knows(w, p, d)
}
