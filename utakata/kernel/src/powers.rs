//! The powers behind the shrines. Each shrine has someone behind it: a power
//! with a domain, a temper and a store of mana fed by the festivals and by its
//! land. Prayer reaches it; it answers through the same interpreter and laws as
//! any mage (`magic::Caster::Power`), when it can and when it will. Reasons it
//! does not: the ask is outside its domain; its store is low; its land is
//! drained (a drained valley's shrine is weak); its temper (a jealous power
//! does not answer one who works magic in its seat; an exacting one wants the
//! festival kept; a drowsy one often does not stir); or something above it
//! holds it back this year (no one below knows there is anything above).
//! The world never says which. A few powers are old and hold a domain beyond
//! mortal craft; they may offer the traveller a dispensation, with terms.

use crate::events::*;
use crate::ids::*;
use crate::magic::{self, Args, Caster, D_INSTANT, D_SEASON, O_ADD, O_HOLD, Q_GROUND, Q_GROWTH, Q_LIFE, Q_WARMTH, Q_WATER, S_PERSON, S_PLACE};
use crate::mage::PLAYER;
use crate::mana::UNIT;
use crate::model::*;
use crate::purposes as P;
use crate::rng::Rng;
use crate::time::*;
use crate::world::World;

/// (key, word, quantity it holds). The last two are old powers whose domain
/// lies beyond mortal craft (`magic::DOMAINS` index in `OLD_DOMAIN`).
pub const DOMAINS: [(&str, &str, u8); 7] = [("rain", "雨", Q_WATER), ("harvest", "実り", Q_GROWTH), ("hearth", "炉", Q_WARMTH), ("stone", "岩", Q_GROUND), ("healing", "癒し", Q_LIFE), ("time", "時", 255), ("death", "死", 255)];
pub const D_RAIN: u8 = 0;
pub const D_HARVEST: u8 = 1;
pub const D_HEARTH: u8 = 2;
pub const D_STONE: u8 = 3;
pub const D_HEALING: u8 = 4;
pub const D_TIME: u8 = 5;
pub const D_DEATH: u8 = 6;

/// What an old power wants for itself, which is also what it asks in return:
/// (key, the want in words, price kind for `Dispensation::price`).
/// keeper: its seat has no one to keep it (service, in years);
/// witness: it would know what a long life holds (a memory);
/// thin: it has grown thin since the old days (a share of the vessel).
pub const WANTS: [(&str, &str, u8); 4] = [("none", "何も求めていない", 255), ("keeper", "座を守る者がいない", 1), ("witness", "長い生が何を抱えるのか知りたがっている", 2), ("thin", "昔より痩せている", 0)];

pub const TEMPERS: [(&str, &str); 4] = [("generous", "気前がいい"), ("exacting", "筋を通す"), ("jealous", "妬み深い"), ("drowsy", "まどろみがち")];

/// What one can ask of a power (key, word, domain).
pub const ASKS: [(&str, &str, u8); 5] = [("rain", "雨", D_RAIN), ("harvest", "実り", D_HARVEST), ("warmth", "霜から守ること", D_HEARTH), ("healing", "病人を治すこと", D_HEALING), ("ground", "地を鎮めること", D_STONE)];

pub fn ask_by_key(k: &str) -> Option<usize> {
    ASKS.iter().position(|a| a.0 == k)
}

fn title(domain: u8, terrain: Terrain, elf: bool) -> &'static str {
    match (domain, terrain) {
        (D_RAIN, Terrain::Coast) => "沖の主",
        (D_RAIN, _) => "淵の主",
        (D_HARVEST, _) => "麦の母",
        (D_HEARTH, _) => "炉の翁",
        (D_STONE, _) => "岩の守",
        (D_HEALING, _) => "泉の女神",
        (D_TIME, _) => "古木の方",
        (_, Terrain::Forest) if elf => "梢の精",
        _ => "黒い池の方",
    }
}

/// Give every shrine its power (once, at the founding).
pub fn seed(w: &mut World) {
    let n = w.settlements.len();
    let death_seat = (0..n).filter(|&i| w.settlements[i].terrain == Terrain::Mountain && w.settlements[i].kind != SettleKind::Town).min_by_key(|&i| (Rng::keyed(w.seed, i as u64, 0, P::POWER).below(1000), i));
    // the old one of the woods sits under the deepest of the elf hamlets, where the land is richest
    let elfs: Vec<bool> = w.settlements.iter().map(|x| x.culture == crate::folk::ELF_CULTURE).collect();
    let elf = |i: usize| elfs[i];
    let time_seat = (0..n).filter(|&i| elf(i)).max_by_key(|&i| (w.settlements[i].mana_base, std::cmp::Reverse(i)));
    let first = w.powers.len();
    for i in 0..n {
        let s = SettleId::from_ix(i);
        let mut rng = Rng::keyed(w.seed, i as u64, 0, P::POWER);
        let st = w.s(s);
        let is_elf = st.culture == crate::folk::ELF_CULTURE;
        let domain = if Some(i) == time_seat {
            D_TIME
        } else if is_elf {
            // the lesser spirits of the elf woods keep what the woods give: healing and the groves' yield
            [D_HEALING, D_HARVEST][rng.below(2) as usize]
        } else if Some(i) == death_seat {
            D_DEATH
        } else {
            match st.terrain {
                Terrain::River | Terrain::Coast => D_RAIN,
                Terrain::Plain => [D_HARVEST, D_RAIN][rng.below(2) as usize],
                Terrain::Forest => [D_HARVEST, D_HEALING][rng.below(2) as usize],
                Terrain::Hill => [D_HEARTH, D_HARVEST, D_HEALING][rng.below(3) as usize],
                Terrain::Mountain => [D_STONE, D_HEARTH][rng.below(2) as usize],
            }
        };
        let temper = rng.weighted(&[35, 30, 15, 20]).unwrap_or(0) as u8;
        let store = (st.mana_base as i64 * 15 / 1000).min(i32::MAX as i64) as i32;
        let name = format!("{}の{}", st.name, title(domain, if is_elf { Terrain::Forest } else { st.terrain }, is_elf));
        let idx = w.powers.len() as u16;
        let elder = matches!(domain, D_TIME | D_DEATH);
        // an old power's own reason for dealing with anyone, keyed to it
        // (the old one of the woods has a keeper in its hamlet; what it lacks is
        // to know what a long life holds, or what it was before it thinned)
        let wants = if domain == D_TIME { 2 + Rng::keyed(w.seed, i as u64, 0, P::POWER_AGE).below(2) as u8 } else if elder { 1 + Rng::keyed(w.seed, i as u64, 0, P::POWER_AGE).below(3) as u8 } else { 0 };
        w.powers.push(Power { name, domain, temper, store, seat: s, held_until: 0, answered: 0, favour: 0, elder, liege: NONE_POWER, wants, unravelled: Vec::new() });
        w.sm(s).power = idx;
    }
    // the small power of the village nearest an old one's seat lives in its
    // shadow and answers to it (a few days' walk at most, never a town's shrine)
    for k in first..w.powers.len() {
        if !w.powers[k].elder {
            continue;
        }
        let seat = w.powers[k].seat;
        let near = w.neighbours(seat).into_iter().filter(|&(nb, d)| {
            let v = w.s(nb).power as usize;
            d <= 4 && w.s(nb).kind != SettleKind::Town && v >= first && v < w.powers.len() && !w.powers[v].elder && w.powers[v].liege == NONE_POWER
        }).min_by_key(|&(nb, d)| (d, nb));
        if let Some((nb, _)) = near {
            let v = w.s(nb).power as usize;
            w.powers[v].liege = k as u16;
        }
    }
    // the lesser spirits of the other elf hamlets answer to the old one of the woods
    if let Some(t) = time_seat {
        let lord = w.s(SettleId::from_ix(t)).power;
        for i in 0..n {
            if elf(i) && i != t {
                let k = w.settlements[i].power;
                if (k as usize) >= first && (k as usize) < w.powers.len() {
                    w.powers[k as usize].liege = lord;
                }
            }
        }
    }
}

pub fn power_at(w: &World, s: SettleId) -> Option<u16> {
    let p = w.s(s).power;
    if p == NONE_POWER || p as usize >= w.powers.len() {
        None
    } else {
        Some(p)
    }
}

/// How much of its store a power can bring to bear: a drained valley's shrine is weak.
pub fn strength(w: &World, k: u16) -> i32 {
    let pw = &w.powers[k as usize];
    let f = crate::mana::fill(w, pw.seat);
    let scale = if f >= crate::mana::THIN { 1000 } else { (f * 1000 / crate::mana::THIN).max(0) };
    (pw.store as i64 * scale as i64 / 1000) as i32
}

/// Once a day: the festivals bring the land's offering to the shrine; the
/// stores refill a little from their land; and now and then something above
/// a power holds it back for a year.
pub fn daily(w: &mut World) {
    let day = w.day;
    let doy = day_of_year(day);
    for k in 0..w.powers.len() {
        let seat = w.powers[k].seat;
        // the shrine's festival, once a year, on its own day
        if doy == 140 + (k as i32 * 7) % 60 && w.s(seat).residents.len() >= 10 {
            let take = (w.s(seat).mana.max(0) as i64 * 6 / 1000) as i32;
            if take > 0 {
                w.sm(seat).mana -= take;
                let cap = (w.s(seat).mana_base as i64 * 40 / 1000).min(i32::MAX as i64) as i32;
                w.powers[k].store = (w.powers[k].store as i64 + take as i64).min(cap.max(take) as i64) as i32;
                let keeper = w.s(seat).residents.iter().copied().find(|&p| w.p(p).occupation == Occupation::ShrineKeeper).unwrap_or(PersonId::NONE);
                let ev = w.ev(EventKind::Festival, seat).actor(keeper).a(k as i32).b(take / UNIT).sig(0).reason(Reason::Custom);
                w.commit(ev);
            }
        }
        if doy == 3 {
            let mut rng = Rng::keyed(w.seed, k as u64, day as i64, P::POWER);
            if rng.permille(60) {
                w.powers[k].held_until = day + DAYS_PER_YEAR;
            }
        }
    }
}

/// The working a power does when it answers an ask.
fn answer_comp(domain: u8) -> Comp {
    match domain {
        D_RAIN => Comp::new(O_ADD, Q_WATER, S_PLACE, D_SEASON, 1),
        D_HARVEST => Comp::new(O_ADD, Q_GROWTH, S_PLACE, D_SEASON, 1),
        D_HEARTH => Comp::new(O_HOLD, Q_WARMTH, S_PLACE, magic::D_DAY, 2),
        D_STONE => Comp::new(magic::O_REMOVE, Q_GROUND, S_PLACE, D_INSTANT, 1),
        _ => Comp::new(O_ADD, Q_LIFE, S_PERSON, D_INSTANT, 2),
    }
}

pub struct Prayed {
    pub event: EventId,
    pub answered: bool,
    pub offer: Option<usize>,
}

/// Someone prays at the shrine of `s` for `ask` (for `target`, when it is a person).
/// Whatever happens is logged; nothing is said.
/// Whether the power of `s` answers a prayer today, and with what (taking what it costs it).
fn decide(w: &mut World, who: PersonId, s: SettleId, ask: usize, target: PersonId, favour: bool) -> (Option<u16>, bool, Option<Comp>, Option<magic::Effects>) {
    let day = w.day;
    let want = ASKS[ask].2;
    let k = power_at(w, s);
    let mut answered = false;
    let mut comp = None;
    let mut eff = None;
    if let Some(k) = k {
        let pw = w.powers[k as usize].clone();
        let mut rng = Rng::keyed(w.seed, (k as u64) << 32 | who.0 as u64, day as i64, P::PRAYER);
        let willing = match pw.temper {
            0 => 700,
            1 => {
                // the festival kept this year
                let kept = w.log.at(s).iter().rev().take(400).any(|&e| {
                    let ev = &w.log.events[e.ix()];
                    ev.kind == EventKind::Festival && day - ev.day < DAYS_PER_YEAR
                });
                if kept {
                    850
                } else {
                    150
                }
            }
            2 => {
                // one who works magic in its seat is not answered
                let cast_here = who == PLAYER && w.player.deeds.iter().rev().take(20).any(|&d| w.log.events[d.ix()].place == s && day - w.log.events[d.ix()].day < 3 * DAYS_PER_YEAR);
                if cast_here {
                    0
                } else {
                    650
                }
            }
            _ => 300,
        } + pw.favour as i32 * 3 * (who == PLAYER) as i32;
        let in_domain = pw.domain == want;
        if in_domain && pw.held_until < day && rng.permille(willing.clamp(0, 950) as u32) {
            let c = answer_comp(pw.domain);
            let a = Args { target, ..Args::default() };
            if let Ok(e) = magic::effects_at(w, s, &c, &a) {
                if e.beyond.is_none() && !e.changes.is_empty() {
                    let law = magic::law_at(w, s).clone();
                    let cost = magic::cost_for(w, Caster::Power(k), s, &law, &c, &e);
                    if cost <= strength(w, k) {
                        answered = true;
                        comp = Some(c);
                        eff = Some(e);
                        w.powers[k as usize].store -= cost;
                    }
                }
            }
        }
        if who == PLAYER && favour {
            let f = &mut w.powers[k as usize].favour;
            *f = (*f as i32 + 2).min(100) as i8;
        }
        if answered {
            w.powers[k as usize].answered = day;
        }
    }
    (k, answered, comp, eff)
}

pub fn pray(w: &mut World, who: PersonId, s: SettleId, ask: usize, target: PersonId, cause: EventId) -> Prayed {
    vigil(w, who, s, ask, target, cause, 1)
}

/// Someone keeps praying at the shrine of `s`, a day at a time, for up to
/// `days` days or until it is answered. However long it is kept, it is one
/// happening: one event, with how many days it was kept and on which day (if
/// any) the answer came. The world moves on underneath, a day at a time.
pub fn vigil(w: &mut World, who: PersonId, s: SettleId, ask: usize, target: PersonId, cause: EventId, days: i32) -> Prayed {
    let days = days.clamp(1, 60);
    let mut kept = 0;
    let (mut k, mut answered, mut comp, mut eff) = (None, false, None, None);
    for d in 0..days {
        if d > 0 {
            if who == PLAYER && w.player.travelling.is_some() {
                break;
            }
            w.step(1);
        }
        kept = d + 1;
        let r = decide(w, who, s, ask, target, d == 0);
        k = r.0;
        if r.1 {
            answered = true;
            comp = r.2;
            eff = r.3;
            break;
        }
        // one praying for someone stops when there is no one left to pray for
        if target.is_some() && (!w.present(target) || !matches!(w.p(target).health, Health::Ill { .. } | Health::Failing { .. })) {
            break;
        }
    }
    // an old power may answer the traveller otherwise: with an offer. Decided
    // before the vigil is written down, so the vigil and the voice are one happening.
    let grantor = if who == PLAYER && !answered { k.and_then(|k| dealer(w, k, kept)) } else { None };
    let mut ev = w.ev(EventKind::Prayer, s).actor(who).patient(target).a(k.map_or(-1, |k| k as i32)).b(answered as i32 | (ask as i32) << 1 | (kept.min(255)) << 4 | (grantor.is_some() as i32) << 12).sig(if answered || grantor.is_some() { 2 } else { 0 }).reason(Reason::Custom);
    if cause.is_some() {
        ev = ev.cause(cause);
    }
    if who != PLAYER {
        ev.witnesses = Vec::new();
    }
    let id = w.commit(ev);
    if let (Some(k), Some(c), Some(e)) = (k, comp, eff) {
        magic::apply_by(w, Caster::Power(k), id, &c, &e);
    }
    let offer = grantor.map(|g| offer_dispensation(w, g, s, id));
    Prayed { event: id, answered, offer }
}

/// Whether the power behind a shrine where the traveller kept `kept` days of
/// vigil will deal, and who: the power itself if it is old, or the old power it
/// answers to, speaking through it. A small power has nothing of time or death
/// to lend, and none of them deals without a reason of its own.
fn dealer(w: &World, k: u16, kept: i32) -> Option<u16> {
    let day = w.day;
    let pw = &w.powers[k as usize];
    let (g, need) = if pw.elder {
        (k, 3)
    } else if pw.liege != NONE_POWER && (pw.liege as usize) < w.powers.len() && w.powers[pw.liege as usize].elder {
        // the lord hears only a long vigil kept at a vassal's shrine
        (pw.liege, 7)
    } else {
        return None;
    };
    let gp = &w.powers[g as usize];
    let ok = kept >= need
        && gp.wants != 0
        && gp.favour >= 0
        && pw.held_until < day
        && gp.held_until < day
        && gp.store > 0
        && strength(w, g) * 2 >= gp.store
        && !w.player.dispensations.iter().any(|d| d.grantor == g as u32 && d.state <= 1);
    if ok {
        Some(g)
    } else {
        None
    }
}

/// How far back a granted unravelling reaches, in days from when it is used.
pub const UNRAVEL_DAYS: i32 = 30;

/// The unravelling, as the course that goes on records it.
pub fn unravelled_text(w: &World, ev: &Event, at: &str) -> String {
    let who = crate::narrate::person_ref(w, ev.actor, crate::narrate::RefStyle::Trade, ev.day);
    let power = w.powers.get(ev.b.max(0) as usize).map_or("古い方".to_string(), |p| p.name.clone());
    let n = crate::narrate::kanji((ev.a - ev.day).max(1));
    format!("{at}{who}は、{n}日先から戻ってきた。そのあいだに起きたことを覚えているのは、{who}と{power}だけだった。")
}

/// An old power names its terms.
fn offer_dispensation(w: &mut World, k: u16, at: SettleId, cause: EventId) -> usize {
    let pw = w.powers[k as usize].clone();
    let domain = if pw.domain == D_TIME { 1 } else { 2 };
    // the price is what it wants; how much, its temper
    let (price, amount, terms) = match (WANTS[pw.wants as usize % WANTS.len()].2, pw.temper) {
        (1, 1) => (1u8, 12, "years"),
        (1, _) => (1, 7, "years"),
        (2, _) => (2, 1, "memory"),
        (_, 0) => (0, 20_000 * UNIT / 100, "vessel"),
        _ => (0, 50_000 * UNIT / 100, "vessel"),
    };
    let d = Dispensation { grantor: k as u32, domain, quantity: 255, op: 255, scope: magic::S_HOUSE, until: w.day + DAYS_PER_YEAR, uses: 1, price, amount, terms: terms.to_string(), state: 0 };
    w.player.dispensations.push(d);
    let i = w.player.dispensations.len() - 1;
    let ev = w.ev(EventKind::Offer, at).actor(PLAYER).a(k as i32).b(i as i32).sig(2).reason(Reason::Magic).cause(cause);
    w.commit(ev);
    i
}

/// The traveller takes up an offered dispensation.
pub fn accept(w: &mut World, i: usize) -> Result<(), String> {
    let d = w.player.dispensations.get_mut(i).ok_or("no such offer")?;
    if d.state != 0 {
        return Err("not an open offer".into());
    }
    d.state = 1;
    let k = d.grantor;
    let seat = w.powers.get(k as usize).map_or(w.player.loc, |p| p.seat);
    let ev = w.ev(EventKind::Pact, seat).actor(PLAYER).a(i as i32).b(1).sig(2).reason(Reason::Magic);
    w.commit(ev);
    Ok(())
}

/// The terms as the power puts them (its own voice: it is a being in the world).
pub fn terms_text(w: &World, i: usize) -> String {
    let Some(d) = w.player.dispensations.get(i) else { return String::new() };
    let name = w.powers.get(d.grantor as usize).map_or("それ".to_string(), |p| p.name.clone());
    let what = if d.domain == 1 { format!("一度だけ、時の糸をほどくことを許そう。ほどけるのは、いまから{}日のうちのどこかまでだ。戻りたい日を思い浮かべて、わたしを呼べ", crate::narrate::kanji(UNRAVEL_DAYS)) } else { "一度だけ、死の淵から一人を呼び戻すことを許そう".to_string() };
    let price = match d.price {
        0 => format!("代わりに、おまえの器を{}ぶん貰う。わたしも、昔ほど満ちてはいない", crate::mana::units_text(d.amount)),
        1 => format!("代わりに、おまえは{}年、{}のわたしの祠に仕える。あそこには、もう守る者がいない", crate::narrate::kanji(d.amount), w.powers.get(d.grantor as usize).map_or("この地".to_string(), |p| crate::narrate::sname(w, p.seat))),
        _ => "代わりに、おまえの覚えていることを一つ貰う。どれかは、わたしが選ぶ。長く生きる者が何を抱えているのか、見てみたい".to_string(),
    };
    format!("{name}の声がした。「{what}。{price}。一年のうちに使わなければ、この話はなかったことになる」")
}

/// A prayer in words: what was seen, never why.
pub fn prayer_text(w: &World, ev: &Event, at: &str) -> String {
    let who = crate::narrate::person_ref(w, ev.actor, crate::narrate::RefStyle::Trade, ev.day);
    let ask = ASKS.get(((ev.b >> 1) & 7) as usize).map_or("", |a| a.1);
    let answered = ev.b & 1 == 1;
    let power = if ev.a >= 0 { w.powers.get(ev.a as usize).map(|p| p.name.clone()) } else { None };
    let place = power.unwrap_or_else(|| "祠".to_string());
    let kept = (ev.b >> 4) & 255;
    if kept > 1 {
        let kk = crate::narrate::kanji(kept);
        let on = if answered { format!("{kk}日目の晩、") } else { String::new() };
        let spoke = (ev.b >> 12) & 1 == 1;
        let after = match ((ev.b >> 1) & 7) as usize {
            _ if !answered && spoke => format!("願ったものは来なかった。{kk}日目の晩、祠の奥の暗がりが、こちらを見ている気がした。"),
            _ if !answered => "最後まで、何も起きなかった。".to_string(),
            0 => format!("{on}雨が来た。"),
            1 => format!("{on}畑の色が、目に見えて戻りはじめた。"),
            2 => format!("{on}霜が降りなかった。"),
            3 if ev.patient.is_some() => format!("{on}{}の息が落ち着いた。", crate::narrate::person_ref(w, ev.patient, crate::narrate::RefStyle::Trade, ev.day)),
            3 => format!("{on}病人の息が落ち着いた。"),
            _ => format!("{on}揺れていた地が静まった。"),
        };
        let how = if answered { format!("{kk}日のあいだ") } else { format!("{kk}日、毎朝") };
        return format!("{at}{who}が{how}{place}に通い、{ask}を願った。{after}");
    }
    if answered {
        let after = match ((ev.b >> 1) & 7) as usize {
            0 => "その晩、雨が来た。",
            1 => "畑の色が、目に見えて戻った。",
            2 => "その夜は、霜が降りなかった。",
            3 if ev.patient.is_some() => "",
            3 => "病人の息が、朝までに落ち着いた。",
            _ => "揺れていた地が静まった。",
        };
        if after.is_empty() {
            let sick = crate::narrate::person_ref(w, ev.patient, crate::narrate::RefStyle::Trade, ev.day);
            return format!("{at}{who}が{place}に{ask}を願った。{sick}の息が、朝までに落ち着いた。");
        }
        format!("{at}{who}が{place}に{ask}を願った。{after}")
    } else {
        format!("{at}{who}が{place}に{ask}を願った。何も起きなかった。")
    }
}

/// An old power's offer, in the words of what was seen: through its own shrine,
/// or through a lesser one's that answers to it.
pub fn offer_text(w: &World, ev: &Event, at: &str) -> String {
    let Some(g) = w.powers.get(ev.a.max(0) as usize) else { return format!("{at}祠の奥から、旅の者に取引を持ちかける声がした。") };
    let here = if ev.place.is_some() { w.s(ev.place).power } else { NONE_POWER };
    if here != NONE_POWER && here as usize != ev.a as usize && (here as usize) < w.powers.len() {
        format!("{at}{}の祠の奥から、それより古い{}の声がして、旅の者に取引を持ちかけた。", w.powers[here as usize].name, g.name)
    } else {
        format!("{at}{}が、旅の者に取引を持ちかけた。", g.name)
    }
}
