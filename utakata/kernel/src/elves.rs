//! The elves' own life, derived from what they are: they live for centuries
//! and have few children, so a life is long enough for one great work and an
//! elf is known by it; nearly all of them practise, on land thick with mana;
//! they remember what humans have forgotten; and the short-lived neighbours
//! they befriend die while the work is still young.
//!
//! Each grown elf has a long work (`work_of`): what it is follows from the
//! elf's hand (healer, weather-reader, hedge-craft, or none), and when it was
//! begun and how long it takes are keyed to the elf, so it is the same work on
//! every reading and stands as far along as the years since it was begun. Its
//! milestones are logged as `Elven` events (a = 0, b = tenths done), as are
//! humans who come to the hamlet for an elf's healing (a = 1).
use crate::events::*;
use crate::folk;
use crate::gift;
use crate::ids::*;
use crate::model::*;
use crate::narrate::{self as n, RefStyle};
use crate::purposes as P;
use crate::rng::Rng;
use crate::time::*;
use crate::world::World;

pub const MILESTONE: i32 = 0;
pub const VISITOR: i32 = 1;
pub const TOOK_UP: i32 = 2;

/// Long works, by the hand that makes them: (the work, the word for a tenth of it done).
const WORKS: [[(&str, &str); 3]; 4] = [
    // healers
    [("森じゅうの薬草を、生える場所と季節ごとに書き留める仕事", "書き留めた草"), ("人間の病を、出た年と土地ごとに覚えておく仕事", "覚えた病"), ("古木の方の根の下に、薬草の庭を作る仕事", "庭")],
    // weather-readers
    [("この谷の空を、百年分つけておく仕事", "空の覚え書き"), ("遅霜の来る夜を、前の晩に読めるようにする仕事", "霜の読み"), ("南の斜面に、雨を呼ぶ樫を植えていく仕事", "樫の列")],
    // hedge-craft
    [("森の境に、獣よけの石を並べていく仕事", "石の列"), ("一本の弓を、三代の木を継いで作る仕事", "弓"), ("古い歌を、ひとつも落とさずに織物に写す仕事", "織物")],
    // no hand for it
    [("泉の縁石を、ひとつずつ積み直す仕事", "縁石"), ("森の小道を、獣道から人の道に変える仕事", "小道"), ("家の梁を、一本ずつ新しい木に替えていく仕事", "梁")],
];

pub struct Work {
    pub what: &'static str,
    pub unit: &'static str,
    pub begun: Day,
    pub years: i32,
}

impl Work {
    /// Tenths done, 0..=10.
    pub fn tenths(&self, day: Day) -> i32 {
        ((day - self.begun) / DAYS_PER_YEAR * 10 / self.years.max(1)).clamp(0, 10)
    }
}

/// An elf's long work (None for elves not yet grown, and for humans).
pub fn work_of(w: &World, p: PersonId) -> Option<Work> {
    let x = w.p(p);
    if x.folk != folk::ELF || x.years_on(w.day) < 50 {
        return None;
    }
    let hand = match gift::gift(w, p).map(|g| g.role) {
        Some(gift::R_HEALER) => 0,
        Some(gift::R_WEATHER) => 1,
        Some(gift::R_HEDGE) => 2,
        _ => 3,
    };
    let mut rng = Rng::keyed(w.seed, p.0 as u64, 0, P::ELF_WORK);
    let (what, unit) = WORKS[hand][rng.below(3) as usize];
    let years = rng.range(80, 320) as i32;
    // begun when they came of age, or when the last one was finished
    let grown = x.born + 50 * DAYS_PER_YEAR;
    let age_since = (w.day - grown) / DAYS_PER_YEAR;
    let rounds = age_since / (years + 10);
    let begun = grown + rounds * (years + 10) * DAYS_PER_YEAR;
    Some(Work { what, unit, begun, years })
}

/// Once a month for each elf hamlet: milestones of long works, and humans who come for healing.
pub fn monthly(w: &mut World, s: SettleId) {
    let day = w.day;
    let rs: Vec<PersonId> = w.s(s).residents.iter().copied().filter(|&p| w.present(p) && w.p(p).folk == folk::ELF).collect();
    for p in rs {
        // a grown elf takes up a hand, as nearly all do: on this land the mana is always to hand
        if w.p(p).years_on(day) >= 50 && !gift::practises(w, p) && w.p(p).health.is_up() {
            let mut rng = Rng::keyed(w.seed, p.0 as u64, day as i64, P::ELF_DAY + 1);
            if rng.permille(40) {
                let role = [gift::R_HEALER, gift::R_WEATHER, gift::R_HEDGE, gift::R_HEALER, gift::R_WEATHER][(p.0 % 5) as usize];
                let years = (w.p(p).years_on(day) - 50).max(0) / 3;
                gift::make_practitioner(w, p, role, rng.range(66, 84) as u8, years);
                if let Some(g) = w.pm(p).gift.as_mut() {
                    for k in [gift::W_FIRE_WARD, gift::W_FROST, gift::W_TIE, gift::W_FIND, gift::W_KEEP] {
                        if !g.known.contains(&k) {
                            g.known.push(k);
                        }
                    }
                }
                let mut ev = w.ev(EventKind::Elven, s).actor(p).a(TOOK_UP).b(role as i32).sig(1).reason(Reason::Custom);
                ev.witnesses = Vec::new();
                w.commit(ev);
            }
        }
        let Some(wk) = work_of(w, p) else { continue };
        let now = wk.tenths(day);
        let then = wk.tenths(day - 30);
        if now > then {
            let mut ev = w.ev(EventKind::Elven, s).actor(p).a(MILESTONE).b(now).sig(if now == 10 { 2 } else { 1 }).reason(Reason::Custom);
            ev.witnesses = w.h(w.p(p).household).members.iter().copied().filter(|&m| m != p && w.present(m)).take(3).collect();
            w.commit(ev);
        }
    }
    // a human of a nearby village, gravely ill where no human can help, is brought to the elves
    let mut rng = Rng::keyed(w.seed, s.0 as u64, day as i64, P::ELF_DAY);
    let healer = w.s(s).residents.iter().copied().find(|&p| w.present(p) && w.p(p).health.is_up() && gift::gift(w, p).map_or(false, |g| g.role == gift::R_HEALER));
    let Some(h) = healer else { return };
    for (nb, d) in w.neighbours(s) {
        if d > 4 || w.s(nb).culture >= folk::ELF_CULTURE {
            continue;
        }
        let sick = w.s(nb).residents.iter().copied().find(|&r| w.present(r) && matches!(w.p(r).health, Health::Ill { severity: 3, .. }));
        if let Some(r) = sick {
            if gift::healer_of(w, nb).is_none() && rng.permille(300) {
                let mut ev = w.ev(EventKind::Elven, s).actor(r).patient(h).a(VISITOR).b(nb.0 as i32).sig(2).reason(Reason::Custom);
                ev.witnesses = Vec::new();
                let id = w.commit(ev);
                gift::npc_cast(w, h, gift::W_TIE, s, r, id);
                return;
            }
        }
    }
}

pub fn elven_text(w: &World, ev: &Event, at: &str) -> String {
    let who = n::person_ref(w, ev.actor, RefStyle::Trade, ev.day);
    match ev.a {
        MILESTONE => {
            let Some(wk) = (if ev.actor.is_some() && ev.actor.ix() < w.persons.len() { work_of(w, ev.actor) } else { None }) else { return format!("{at}{who}の長い仕事が、少し進んだ。") };
            if ev.b >= 10 {
                format!("{at}{who}が、{}年がかりの「{}」を終えた。", n::kanji(wk.years), wk.what)
            } else {
                format!("{at}{who}が続けている「{}」が、{}割がたまで進んだ。", wk.what, n::kanji(ev.b))
            }
        }
        VISITOR => {
            let from = if ev.b >= 0 && (ev.b as usize) < w.settlements.len() { n::sname(w, SettleId(ev.b as u16)) } else { "近くの村".to_string() };
            format!("{at}{from}から、重い病の{who}が戸板に乗せられて運ばれてきた。{}が診た。", n::person_ref(w, ev.patient, RefStyle::Trade, ev.day))
        }
        TOOK_UP => format!("{at}{who}が、{}の手わざを本気で学びはじめた。", match ev.b as u8 {
            gift::R_HEALER => "治し手",
            gift::R_WEATHER => "空読み",
            _ => "まじない",
        }),
        _ => format!("{at}{who}は、いつものように森の仕事をした。"),
    }
}

/// What an elf has to tell of their own years since the traveller left: the
/// long work, and the humans they knew who died meanwhile.
pub fn news(w: &World, p: PersonId, since: Day) -> Vec<String> {
    let day = w.day;
    let mut v = Vec::new();
    if let Some(wk) = work_of(w, p) {
        let t = wk.tenths(day);
        if wk.begun > since {
            v.push(format!("わたしは{}年前から、{}にかかっている。まだ{}", (day - wk.begun) / DAYS_PER_YEAR, wk.what, if t == 0 { "始めたばかりだ".to_string() } else { format!("{}割というところだ", n::kanji(t)) }));
        } else if t > wk.tenths(since) {
            let then = wk.tenths(since);
            v.push(if then == 0 {
                format!("わたしの{}は、あなたが出ていったころは手をつけたばかりだった。いまは{}割だ", wk.unit, n::kanji(t))
            } else {
                format!("わたしの{}は、あなたが出ていったころは{}割、いまは{}割だ", wk.unit, n::kanji(then), n::kanji(t))
            });
        }
    }
    // the short-lived they knew
    let x = w.p(p);
    let dead: Vec<PersonId> = x.ties.iter().map(|t| t.who).filter(|&q| q.ix() < w.persons.len() && w.p(q).folk != folk::ELF && w.p(q).died.map_or(false, |d| d > since)).take(1).collect();
    for q in dead {
        v.push(format!("{}の{}が、{}年前に死んだ。人間の友だちは、いつもこうだ", n::sname(w, w.p(q).home), w.p(q).given, n::kanji(((day - w.p(q).died.unwrap()) / DAYS_PER_YEAR).max(1))));
    }
    v
}
