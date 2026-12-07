//! Mana: the caster's vessel and the land's well, in the figures agreed in
//! `docs/mana.md`.
//!
//! * Unit: what a village healer holds when full = 1. The kernel counts in
//!   hundredths (`UNIT` = 100) so that lighting a fire (0.01–0.05) is a whole
//!   number.
//! * The vessel fills from the air in about a week (sooner on dense land,
//!   slower on thin). A working is paid from the vessel first; only what it
//!   cannot hold is drawn from the land, and drawing is itself a skill.
//! * The land is a well: level, its own level when rested (`mana_base`), and
//!   a spring it wells from. It comes back 1–3% of its level a month; a land
//!   drawn dry has its spring hurt, and a hurt spring wells slowly for decades
//!   or centuries. Neighbouring land flows in slowly, so a great working
//!   thins a whole district a little.
//! * Thin land: poorer harvests and workings that cost more; under 60% the
//!   place feels it (a logged `LandThin`), and its shrine is weaker for it.
//! * What a caster pays for a working depends on understanding and
//!   perception (`efficiency`): the player does what others do for a tenth.

use crate::events::*;
use crate::ids::*;
use crate::model::*;
use crate::purposes as P;
use crate::rng::Rng;
use crate::time::*;
use crate::world::World;

/// One unit of mana in kernel counts.
pub const UNIT: i32 = 100;

/// (key, name, low, high) in units, per class of land.
pub const LAND_CLASSES: [(&str, &str, i32, i32); 4] = [("thin", "薄い荒れ地", 500, 2_000), ("ordinary", "並の土地", 10_000, 30_000), ("dense", "気の濃い谷", 100_000, 300_000), ("spring", "湧き口", 1_000_000, 1_400_000)];

/// The day's share of the vessel that comes back (a week to fill), permille.
pub const VESSEL_DAILY: i32 = 143;

/// Below this share of its own level (permille) the land's thinness shows in harvest and craft.
pub const THIN: i32 = 600;
/// Below this the land is drawn dry and the spring is hurt.
pub const DRY: i32 = 50;

/// Fill of a place's land, permille of its own level.
pub fn fill(w: &World, s: SettleId) -> i32 {
    let st = w.s(s);
    (st.mana as i64 * 1000 / st.mana_base.max(1) as i64) as i32
}

/// Before the pre-roll: what kind of land each place is and how much it holds.
/// Each realm has one dense valley among its villages; the region has one
/// spring (where the elves live, if they are on the map); one village on a
/// border was a battlefield before the founders came and its spring is still hurt.
pub fn seed_land(w: &mut World) {
    let n = w.settlements.len();
    let mut class = vec![1u8; n];
    for r in 0..w.realms.len() {
        let cands: Vec<SettleId> = w.settlements.iter().filter(|s| s.realm.ix() == r && s.kind != SettleKind::Town && s.culture < 3).map(|s| s.id).collect();
        if cands.is_empty() {
            continue;
        }
        let mut rng = Rng::keyed(w.seed, r as u64, 0, P::LAND_MANA + 1000);
        // mountains and forests are likelier to hold a dense valley
        let weights: Vec<u32> = cands.iter().map(|&s| match w.s(s).terrain {
            Terrain::Mountain | Terrain::Forest => 3,
            Terrain::Hill | Terrain::River => 2,
            _ => 1,
        }).collect();
        if let Some(i) = rng.weighted(&weights) {
            class[cands[i].ix()] = 2;
        }
    }
    for s in &w.settlements {
        if s.culture == 3 {
            class[s.id.ix()] = 3;
        }
    }
    // a hamlet on poor ground is thin land
    for s in &w.settlements {
        if s.kind == SettleKind::Hamlet && class[s.id.ix()] == 1 && matches!(s.terrain, Terrain::Coast | Terrain::Plain | Terrain::Hill) {
            class[s.id.ix()] = 0;
        }
    }
    // the old battlefield: the ordinary village nearest another realm's town
    let mut best: Option<(i32, SettleId)> = None;
    for s in &w.settlements {
        if s.kind != SettleKind::Village || class[s.id.ix()] != 1 {
            continue;
        }
        let d = w.realms.iter().filter(|r| r.id != s.realm && w.s(r.capital).culture < 3).map(|r| w.travel_days[s.id.ix()][r.capital.ix()] as i32).min().unwrap_or(99);
        if best.map_or(true, |(bd, bs)| (d, s.id) < (bd, bs)) {
            best = Some((d, s.id));
        }
    }
    for i in 0..n {
        let s = SettleId::from_ix(i);
        let mut rng = Rng::keyed(w.seed, i as u64, 0, P::LAND_MANA);
        let (_, _, lo, hi) = LAND_CLASSES[class[i] as usize];
        let base = (lo + rng.below((hi - lo) as u32 + 1) as i32) * UNIT;
        let st = w.sm(s);
        st.land = class[i];
        st.mana_base = base;
        st.mana = base;
        st.spring = 1000;
    }
    if let Some((_, s)) = best {
        // forty years before the founding; the spring has been welling back ever since
        let st = w.sm(s);
        st.spring = 0;
        st.wound = -40 * DAYS_PER_YEAR;
        st.wound_how = 1;
        st.mana = st.mana_base * 6 / 100;
    }
}

/// Harvest in permille of what the weather alone would give: rich land
/// yields a little more; land drawn below 60% yields less, down to 70% when dry.
pub fn harvest_factor(w: &World, s: SettleId) -> i32 {
    let st = w.s(s);
    let rich = [970, 1000, 1050, 1080][st.land.min(3) as usize];
    let f = fill(w, s).min(1000);
    let thin = if f >= THIN { 1000 } else { 700 + 300 * f / THIN };
    rich * thin / 1000
}

/// What a working costs here, permille of what it costs on rested ordinary land.
pub fn cost_factor(w: &World, s: SettleId) -> i32 {
    let st = w.s(s);
    let rich = [1100, 1000, 900, 850][st.land.min(3) as usize];
    let f = fill(w, s).min(1000);
    let thin = if f >= THIN { 1000 } else { 1000 + (THIN - f) };
    rich * thin / 1000
}

/// How fast a vessel fills here, permille of the ordinary week.
pub fn refill_factor(w: &World, s: SettleId) -> i32 {
    let st = w.s(s);
    let f = fill(w, s).min(1200);
    [600, 1000, 1400, 1700][st.land.min(3) as usize] * (400 + f * 600 / 1000) / 1000
}

/// What a caster pays, permille of the ordinary cost, by their level of
/// understanding of what they are doing (0..=5) and their perception (0..=100).
/// An ordinary practitioner (level 2, dim perception) pays about the table;
/// the player (level 4, perception 100) about a tenth.
pub fn efficiency(level: u8, sight: u8) -> i32 {
    let u = [2500, 1500, 1000, 600, 300, 150][level.min(5) as usize];
    let p = 1000 - sight.min(100) as i32 * 7;
    (u * p / 1000).max(20)
}

/// Once a day: the land wells back (as fast as its spring allows), and a land
/// drawn dry has its spring hurt. Once a month: neighbouring land flows into
/// the thinner, and hurt springs mend a little. The player's vessel fills.
pub fn daily(w: &mut World) {
    let day = w.day;
    if w.player.mana_max > 0 && w.player.travelling.is_none() {
        let loc = w.player.loc;
        let max = w.player.mana_max;
        if w.player.mana < max {
            let daily = crate::magic::law_at(w, loc).regen_self as i64;
            let add = (max as i64 * daily / 1000 * refill_factor(w, loc) as i64 / 1000) as i32;
            w.player.mana = (w.player.mana + add.max(1)).min(max);
        }
    }
    for i in 0..w.settlements.len() {
        let s = SettleId::from_ix(i);
        let (mana, base, spring) = (w.s(s).mana, w.s(s).mana_base, w.s(s).spring as i64);
        let f = (mana as i64 * 1000 / base.max(1) as i64) as i32;
        if f < DRY && w.log.get(w.s(s).wound_event).map_or(true, |e| day - e.day > DAYS_PER_YEAR) {
            hurt_spring(w, s);
        }
        let cap = holds(base, spring as u16);
        if mana < cap {
            let r = crate::magic::law_at(w, s).regen_land as i64; // permille a month
            let add = (base as i64 * r / 1000 * spring / 1000 / 30) as i32;
            let st = w.sm(s);
            st.mana = (mana + add.max((spring > 0) as i32)).min(cap);
        }
        let now = (w.s(s).mana as i64 * 1000 / base.max(1) as i64) as i32;
        let seen = w.s(s).seen_fill as i32;
        thin_watch(w, s, seen, now);
        w.sm(s).seen_fill = now.clamp(0, 1000) as u16;
    }
    if day % 30 == 0 {
        inflow(w);
        for i in 0..w.settlements.len() {
            let st = &mut w.settlements[i];
            if st.spring < 1000 {
                // a hurt spring mends slowly; one that was hurt deeply, more slowly still
                let step = if st.spring < 500 { (day / 30) % 3 == 0 } else { true };
                if step {
                    st.spring += 1;
                }
            }
        }
    }
}

/// The place notices when its land falls below 60% (and when it comes back above 90%).
fn thin_watch(w: &mut World, s: SettleId, before: i32, now: i32) {
    if before >= THIN && now < THIN {
        let ev = w.ev(EventKind::LandThin, s).a(now).b(0).sig(2).reason(Reason::Magic);
        w.commit(ev);
    } else if before < 900 && now >= 900 && w.log.at(s).iter().rev().take(4000).map(|&e| &w.log.events[e.ix()]).find(|e| e.kind == EventKind::LandThin).map_or(false, |e| e.b == 0) {
        let ev = w.ev(EventKind::LandThin, s).a(now).b(1).sig(1).reason(Reason::Magic);
        w.commit(ev);
    }
}

/// Drawn dry: the spring itself is hurt (more, the drier and the more often).
fn hurt_spring(w: &mut World, s: SettleId) {
    let st = w.s(s);
    let f = (st.mana as i64 * 1000 / st.mana_base.max(1) as i64) as i32;
    let cut = (300 + (DRY - f).max(0) * 10).min(900) as u16;
    let to = st.spring.saturating_sub(cut);
    let day = w.day;
    let ev = w.ev(EventKind::SpringHurt, s).a(to as i32).b(2).sig(4).reason(Reason::Magic);
    let id = w.commit(ev);
    let st = w.sm(s);
    st.spring = to;
    st.wound = day;
    st.wound_how = 2;
    st.wound_event = id;
}

/// Neighbouring land flows into thinner land, slowly (3% of the difference a month).
fn inflow(w: &mut World) {
    let fills: Vec<i32> = (0..w.settlements.len()).map(|i| fill(w, SettleId::from_ix(i)).min(1000)).collect();
    let mut delta = vec![0i64; w.settlements.len()];
    for r in &w.routes {
        let (a, b) = (r.a.ix(), r.b.ix());
        let (hi, lo) = if fills[a] > fills[b] { (a, b) } else { (b, a) };
        let diff = (fills[hi] - fills[lo]) as i64;
        if diff <= 20 {
            continue;
        }
        let size = w.settlements[hi].mana_base.min(w.settlements[lo].mana_base) as i64;
        let amt = size * diff / 1000 * 30 / 1000 / r.days.max(1) as i64;
        delta[hi] -= amt;
        delta[lo] += amt;
    }
    for (i, d) in delta.into_iter().enumerate() {
        let st = &mut w.settlements[i];
        // a hurt spring does not hold what flows in beyond what it can keep
        let cap = holds(st.mana_base, st.spring).max(st.mana) as i64;
        st.mana = (st.mana as i64 + d).clamp(0, cap) as i32;
    }
}

/// What land with a spring this sound can keep: a hurt spring leaks, so even
/// what flows in from its neighbours does not stay (a battlefield stays thin).
pub fn holds(base: i32, spring: u16) -> i32 {
    (base as i64 * (300 + spring.min(1000) as i64 * 700 / 1000) / 1000) as i32
}

/// The land as one who can sense it feels it: the finer the perception, the
/// more is felt (a dim sense feels only that it is much or little).
pub fn land_felt(w: &World, s: SettleId, sight: u8) -> &'static str {
    let st = w.s(s);
    let f = fill(w, s);
    if sight < 20 {
        return "";
    }
    if st.spring < 400 && f < 300 {
        return if sight >= 60 { "土地の気が抜けている。湧き口そのものが傷んでいて、底のほうで細く、途切れがちに湧いているだけだ。" } else { "土地の気が抜けている。空気が乾いた紙のように軽い。" };
    }
    match (f, st.land) {
        (x, _) if x > 1100 => "土地の気が、溢れるほどに満ちている。足もとがかすかに温い。",
        (x, 3) if x >= 900 => "足もとから、気が絶えず湧き上がってくる。息をするだけで身の内が満ちていく。",
        (x, 2) if x >= 900 => "気の濃い土地だ。草の匂いまで濃く感じる。",
        (x, 0) if x >= 900 => "もともと気の薄い土地だ。満ちてはいるが、浅い。",
        (900..=1100, _) => "土地の気は満ちている。",
        (600..=899, _) => if sight >= 50 { "土地の気は、いつもより少し浅い。誰かが近ごろ汲んだ跡がある。" } else { "土地の気は、いつもより少し浅い。" },
        (300..=599, _) => "土地の気が薄れている。井戸の水が重たく、火の起こりが鈍い。",
        _ => "土地の気が抜けている。空気が乾いた紙のように軽く、鳥が鳴かない。",
    }
}

/// A sum of mana in units, as a mage would say it.
pub fn units_text(centi: i32) -> String {
    let u = centi / UNIT;
    if centi < UNIT {
        return "一にも満たない".to_string();
    }
    if u >= 10_000 {
        let k = crate::narrate::kanji;
        let (man, sen) = (u / 10_000, u % 10_000 / 1000);
        return if sen > 0 { format!("{}万{}千あまり", k(man), k(sen)) } else { format!("{}万あまり", k(man)) };
    }
    crate::narrate::kanji(u)
}
