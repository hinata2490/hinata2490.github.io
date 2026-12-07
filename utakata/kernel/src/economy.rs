//! Coarse settlement economy: weather, harvest, food stores, shortage, relief
//! along routes, prosperity, household wealth, and the guardrails (capacity
//! and pressure) that keep the region from dying out or exploding.
//!
//! Units: food is counted in tenths of a person-week. An adult eats 10 a week,
//! a child under twelve 6. One plot of farmland yields `FOOD_PER_PLOT` in a
//! normal year at fertility 1000 — enough for a little over one person.

use crate::events::*;
use crate::households;
use crate::ids::*;
use crate::life;
use crate::lore;
use crate::mind;
use crate::model::*;
use crate::num::approach;
use crate::purposes as P;
use crate::rng::Rng;
use crate::time::*;
use crate::world::World;

pub const FOOD_PER_PLOT: i64 = 750;
pub const PLOTS_PER_FARMER: i32 = 4;
pub const EAT_ADULT: i32 = 10;
pub const EAT_CHILD: i32 = 6;
/// Food one average resident (children included) eats in a year (about 550),
/// plus the prudent margin a village keeps against bad years. Capacity is
/// reckoned with this figure, so a settlement "at capacity" still has slack.
pub const YEAR_NEED_PER_HEAD: i64 = 574;
/// Share of the old stock that survives a year in the granary (percent).
pub const KEEPING: i32 = 80;
/// A shortage begins below this many weeks of food (unless the harvest is nearer).
pub const SHORTAGE_WEEKS: i32 = 6;
/// ...and ends above this many.
pub const RELIEVED_WEEKS: i32 = 12;
/// A shortage that has lasted this long with the stores nearly empty is a famine.
pub const FAMINE_DAYS: i32 = 50;
/// Transport loss per route day (percent).
pub const LOSS_PER_DAY: i32 = 3;

// ----- derived quantities ---------------------------------------------------------

pub fn weekly_need(w: &World, s: SettleId) -> i32 {
    let day = w.day;
    w.s(s).residents.iter().map(|&p| if w.p(p).age_on(day) < 12 { EAT_CHILD } else { EAT_ADULT }).sum::<i32>().max(1)
}

pub fn weeks_of_food(w: &World, s: SettleId) -> i32 {
    w.s(s).food / weekly_need(w, s)
}

/// Day of the year of a settlement's harvest (month 8).
pub fn harvest_doy(s: SettleId) -> i32 {
    224 + (s.0 as i32 % 5) * 2
}

/// Whole weeks until the settlement's next harvest.
pub fn weeks_to_harvest(w: &World, s: SettleId) -> i32 {
    let doy = day_of_year(w.day);
    let h = harvest_doy(s);
    let days = if doy <= h { h - doy } else { DAYS_PER_YEAR - doy + h };
    days / 6
}

/// Population as permille of what a normal year feeds.
pub fn pressure(w: &World, s: SettleId) -> i32 {
    let st = w.s(s);
    (st.residents.len() as i64 * 1000 / st.capacity.max(1) as i64) as i32
}

/// Whether there is room for one more hearth.
pub fn housing_room(w: &World, s: SettleId) -> bool {
    let st = w.s(s);
    (st.households.len() as i32) < st.capacity * 10 / 48
}

pub fn free_plots(w: &World, s: SettleId) -> i32 {
    let st = w.s(s);
    let held: i32 = st.households.iter().map(|&h| w.h(h).plots as i32).sum();
    (st.plots_total as i32 - held).max(0)
}

fn normal_farm(st: &Settlement) -> i64 {
    st.plots_total as i64 * FOOD_PER_PLOT * st.fertility as i64 / 1000
}

/// Food a settlement's market share brings to its town in a normal year.
fn market_flow(w: &World, st: &Settlement) -> i64 {
    if st.market.is_none() {
        return 0;
    }
    let days = w.travel_days[st.id.ix()][st.market.ix()] as i64;
    normal_farm(st) * st.market_share as i64 / 1000 * (100 - LOSS_PER_DAY as i64 * days) / 100
}

/// People a normal year feeds: own fields (less the market share), pasture /
/// wood / water, market inflow and bought grain.
pub fn compute_capacity(w: &World, s: SettleId) -> i32 {
    let st = w.s(s);
    let own = normal_farm(st) * (1000 - st.market_share as i64) / 1000;
    let inflow: i64 = w.settlements.iter().filter(|v| v.market == s).map(|v| market_flow(w, v)).sum();
    ((own + st.wild as i64 + st.import as i64 + inflow) / YEAR_NEED_PER_HEAD) as i32
}

/// Trades a settlement of this size cannot do without.
pub fn essential(st: &Settlement, pop: i32) -> Vec<Occupation> {
    use Occupation::*;
    let mut v = Vec::new();
    if pop >= 40 && st.plots_total > 0 {
        v.push(Farmer);
    }
    if pop >= 60 {
        v.push(Miller);
    }
    if pop >= 100 {
        v.extend([Smith, Healer]);
    }
    if pop >= 150 {
        v.extend([Carpenter, Weaver, Brewer, ShrineKeeper]);
    }
    if st.kind == SettleKind::Town && pop >= 150 {
        v.extend([Merchant, Guard, Clerk]);
    }
    v
}

/// How many hands of a trade the settlement wants at its present size.
pub fn wanted(st: &Settlement, pop: i32, occ: Occupation) -> i32 {
    use Occupation::*;
    use Terrain::*;
    let town = st.kind == SettleKind::Town;
    let t = st.terrain;
    if occ == Farmer {
        return (st.plots_total as i32 * 11 / 10 + 2) / PLOTS_PER_FARMER;
    }
    // per 1000 residents
    let rate: i32 = match occ {
        Miller => if town { 12 } else { 8 },
        Smith => if town { 35 } else { 9 },
        Carpenter => if town { 40 } else { 10 },
        Weaver => if town { 70 } else { 16 },
        Brewer => if town { 30 } else { 8 },
        Merchant => if town { 60 } else { 4 },
        Healer => if town { 14 } else { 7 },
        ShrineKeeper => if town { 9 } else { 6 },
        Guard => if town { 30 } else { 0 },
        Clerk => if town { 16 } else { 0 },
        Woodcutter => match t {
            Forest => 45,
            Mountain | Hill => 20,
            _ => 8,
        },
        Herder => match t {
            Hill => 70,
            Mountain => 60,
            Plain => 20,
            _ => 8,
        },
        Hunter => match t {
            Forest | Mountain => 30,
            Hill => 12,
            _ => 0,
        },
        Fisher => match t {
            Coast => 110,
            River => 30,
            _ => 0,
        },
        Laborer => if town { 90 } else { 0 },
        _ => 0,
    };
    (pop * rate + 500) / 1000
}

/// Practitioners and apprentices per trade among the residents.
pub fn trade_counts(w: &World, s: SettleId) -> ([i32; Occupation::COUNT], [i32; Occupation::COUNT]) {
    let mut have = [0; Occupation::COUNT];
    let mut learning = [0; Occupation::COUNT];
    for &r in &w.s(s).residents {
        let p = w.p(r);
        if p.occupation == Occupation::Apprentice {
            learning[p.trade as usize] += 1;
        } else if p.occupation.is_working() {
            have[p.occupation as usize] += 1;
        }
    }
    (have, learning)
}

/// 0 poor, 1 modest, 2 comfortable, 3 rich — by coin per head.
pub fn wealth_class(w: &World, h: HouseId) -> u8 {
    let hh = w.h(h);
    let per = hh.wealth / (hh.members.len().max(1) as i32);
    match per {
        i32::MIN..=19 => 0,
        20..=79 => 1,
        80..=199 => 2,
        _ => 3,
    }
}

/// Yearly earnings of one working person, in coin.
fn earnings(p: &Person, quality: i32, prosperity: i32, plots: i32) -> i32 {
    use Occupation::*;
    let base = match p.occupation {
        Farmer => 9 * quality / 1000 + plots,
        Merchant => 24 * prosperity / 500,
        Smith | Miller => 17 * prosperity / 500,
        Carpenter | Brewer | Clerk => 15 * prosperity / 500,
        Healer | Weaver => 13 * prosperity / 500,
        ShrineKeeper | Guard => 10,
        Herder | Fisher => 9,
        Hunter | Woodcutter => 8,
        Laborer => 6,
        Apprentice => 2,
        Child | Elder => 0,
    };
    base * (500 + p.skill as i32 * 8) / 1000
}

// ----- the yearly round -----------------------------------------------------------------

/// First day of the year: the growing season's weather is fated, capacity is
/// recomputed, vacancies in essential trades are filled, fields may be extended.
pub fn new_year(w: &mut World) {
    let year = year_of(w.day);
    let seed = w.seed;
    let draw = |y: i32| match Rng::keyed(seed, 0, y as i64, P::WEATHER_REGION).below(1000) {
        0..=239 => Weather::Good,
        240..=799 => Weather::Normal,
        800..=939 => Weather::Poor,
        940..=969 => Weather::Drought,
        _ => Weather::LongRain,
    };
    // Bad years come in pairs: after a year of drought or rain over the whole
    // region, the next is often no better (one year back only: no long chains).
    let mut regional = draw(year);
    let before = draw(year - 1);
    let second_year = matches!(before, Weather::Drought | Weather::LongRain) && Rng::keyed(seed, 0, year as i64, P::DEARTH).permille(450);
    if second_year {
        regional = before;
    }
    let hard_winter_year = Rng::keyed(seed, 0, year as i64, P::WINTER).permille(70);
    for i in 0..w.settlements.len() {
        let s = SettleId::from_ix(i);
        let terrain = w.s(s).terrain;
        let kind = w.s(s).kind;
        // local variation: a neighbouring valley may fare a little differently
        let mut weather = regional;
        let mut local = Rng::keyed(seed, i as u64, year as i64, P::WEATHER_LOCAL);
        if local.permille(if second_year { 60 } else { 180 }) {
            weather = match regional {
                Weather::Drought | Weather::LongRain => Weather::Poor,
                Weather::Poor | Weather::Good => Weather::Normal,
                _ => if local.permille(500) { Weather::Good } else { Weather::Poor },
            };
        }
        // rare local disasters
        let mut dis = Rng::keyed(seed, i as u64, year as i64, P::DISASTER);
        let r = dis.below(1000);
        let flood = match terrain {
            Terrain::River => 28,
            Terrain::Coast => 10,
            _ => 3,
        };
        let frost = match terrain {
            Terrain::Hill | Terrain::Mountain => 25,
            _ => 8,
        };
        let (hail, blight) = (12, 16);
        if !matches!(weather, Weather::Drought | Weather::LongRain) {
            if r < flood {
                weather = Weather::Flood;
            } else if r < flood + frost {
                weather = Weather::Frost;
            } else if r < flood + frost + hail {
                weather = Weather::Hail;
            } else if r < flood + frost + hail + blight {
                weather = Weather::Blight;
            }
        }
        // a working held last year's sky over this place
        if let Some((held, until)) = w.s(s).held_weather {
            if year <= until {
                weather = held;
            } else {
                w.sm(s).held_weather = None;
            }
        }
        let start = w.day;
        let shows = match weather {
            Weather::Drought => Some(150 + dis.below(28) as i32),
            Weather::LongRain => Some(118 + dis.below(30) as i32),
            Weather::Flood => Some(15 + dis.below(60) as i32),
            Weather::Frost => Some(40 + dis.below(35) as i32),
            Weather::Hail => Some(130 + dis.below(60) as i32),
            Weather::Blight => Some(170 + dis.below(35) as i32),
            _ => None,
        };
        {
            let st = w.sm(s);
            st.weather = weather;
            st.weather_event = EventId::NONE;
        }
        if let Some(doy) = shows {
            w.schedule(start + doy, Scheduled::WeatherShows(s));
        }
        let mut win = Rng::keyed(seed, i as u64, year as i64, P::WINTER_LOCAL);
        let local_chance = if terrain == Terrain::Mountain { 25 } else { 8 };
        if (hard_winter_year && win.permille(800)) || win.permille(local_chance) {
            w.schedule(start + 283 + win.below(20) as i32, Scheduled::WinterBites(s));
        }
        let mut fire = Rng::keyed(seed, i as u64, year as i64, P::FIRE);
        if fire.permille(if kind == SettleKind::Town { 60 } else { 22 }) {
            w.schedule(start + 1 + fire.below(358) as i32, Scheduled::Fire(s));
        }
        // New fields: when the village is full and land remains, some is cleared.
        let st = w.s(s);
        if pressure(w, s) > 930 && st.plots_total < st.plots_max && st.shortage_since.is_none() {
            let mut cl = Rng::keyed(seed, i as u64, year as i64, P::CLEARING);
            if cl.permille(250) {
                let add = (3 + cl.below(4) as u16).min(st.plots_max - st.plots_total);
                w.sm(s).plots_total += add;
                let ev = w.ev(EventKind::Cleared, s).sig(2).a(add as i32).reason(Reason::Crowding);
                w.commit(ev);
            }
        }
    }
    for i in 0..w.settlements.len() {
        let s = SettleId::from_ix(i);
        let cap = compute_capacity(w, s);
        w.sm(s).capacity = cap;
        fill_vacancies(w, s, true);
        lore::yearly(w, s);
    }
    lore::plan_year(w);
}

/// Last day of the year: the yearly history row.
pub fn year_end(w: &mut World) {
    let year = year_of(w.day);
    for st in &mut w.settlements {
        st.history.push(YearRow {
            year,
            pop: st.residents.len() as i32,
            births: st.year_births,
            deaths: st.year_deaths,
            marriages: st.year_marriages,
            harvest: st.last_quality,
            prosperity: st.prosperity as i32,
        });
        st.year_births = 0;
        st.year_deaths = 0;
        st.year_marriages = 0;
    }
}

/// Settlement pulses of the day: weekly eating, monthly affairs, the harvest.
pub fn daily(w: &mut World) {
    let day = w.day;
    let doy = day_of_year(day);
    for i in 0..w.settlements.len() {
        let s = SettleId::from_ix(i);
        if (day + i as i32) % 6 == 0 {
            eat(w, s);
        }
        if doy == harvest_doy(s) {
            harvest(w, s);
        }
        if doy % 30 == (i as i32 * 7) % 30 {
            monthly(w, s);
        }
    }
}

fn eat(w: &mut World, s: SettleId) {
    let mut need = weekly_need(w, s);
    let day = w.day;
    if w.s(s).hard_winter_until >= day {
        need += need / 10; // a hard winter burns more
    }
    let st = w.sm(s);
    // In a shortage everyone goes on short rations.
    let eaten = if st.shortage_since.is_some() { need * 3 / 4 } else { need };
    st.food = (st.food - eaten).max(0);
    let weeks = st.food / need;
    let to_harvest = weeks_to_harvest(w, s);
    let st = w.s(s);
    match st.shortage_since {
        None => {
            if weeks < SHORTAGE_WEEKS && weeks + 1 < to_harvest {
                // Cause: the failed harvest behind it, and whatever spoiled that harvest.
                let mut ev = w.ev(EventKind::ShortageBegan, s).sig(4).a(weeks).reason(Reason::Shortage);
                if st.last_harvest.is_some() && st.last_quality < 900 {
                    ev = ev.cause(st.last_harvest);
                }
                if st.hard_winter_until >= day {
                    ev = ev.cause(st.winter_event);
                }
                let id = w.commit(ev);
                let st = w.sm(s);
                st.shortage_since = Some(day);
                st.shortage_event = id;
            }
        }
        Some(since) => {
            if weeks >= RELIEVED_WEEKS {
                let by_harvest = st.last_harvest.is_some() && w.log.events[st.last_harvest.ix()].day >= since;
                let cause = if by_harvest { st.last_harvest } else { st.last_relief };
                let reason = if by_harvest { Reason::None } else { Reason::Relief };
                let ev = w.ev(EventKind::ShortageEnded, s).sig(3).a(day - since).b(st.famine_event.is_some() as i32).reason(reason).cause(cause).cause(st.shortage_event);
                w.commit(ev);
                let st = w.sm(s);
                st.shortage_since = None;
                st.shortage_event = EventId::NONE;
                st.famine_event = EventId::NONE;
            } else if st.famine_event.is_none() && day - since >= FAMINE_DAYS && weeks < 3 {
                // The stores are all but empty and no end in sight: hunger in earnest.
                let ev = w.ev(EventKind::Famine, s).sig(4).a(day - since).reason(Reason::Hunger).cause(st.shortage_event);
                let id = w.commit(ev);
                w.sm(s).famine_event = id;
            }
        }
    }
}

/// Harvest quality in permille of a normal year.
fn quality_of(weather: Weather) -> i32 {
    match weather {
        Weather::Good => 1150,
        Weather::Normal => 1000,
        Weather::Poor => 820,
        Weather::Drought => 540,
        Weather::LongRain => 600,
        Weather::Flood => 660,
        Weather::Blight => 600,
        Weather::Frost => 730,
        Weather::Hail => 700,
    }
}

fn harvest(w: &mut World, s: SettleId) {
    let year = year_of(w.day);
    let mut rng = Rng::keyed(w.seed, s.0 as u64, year as i64, P::HARVEST_NOISE);
    let st = w.s(s);
    let pop = st.residents.len() as i32;
    // drained land yields less; rich land a little more (`mana`)
    let factor = crate::mana::harvest_factor(w, s);
    let quality = (quality_of(st.weather) + rng.range(-50, 50)) * factor / 1000;
    // a harvest the drained land took from (the reason says so; the fields show it)
    let reason = if factor < 950 { Reason::Magic } else { Reason::Weather };
    let (have, _) = trade_counts(w, s);
    let farmers = have[Occupation::Farmer as usize];
    let workable = (st.plots_total as i32).min(farmers * PLOTS_PER_FARMER) as i64;
    let farm = workable * FOOD_PER_PLOT * st.fertility as i64 / 1000 * quality as i64 / 1000;
    // Pasture, wood and water give in proportion to the hands that work them,
    // and suffer only half as much from a bad year.
    let wild_hands: i32 = [Occupation::Herder, Occupation::Hunter, Occupation::Fisher].iter().map(|&o| have[o as usize]).sum();
    let wild_wanted: i32 = [Occupation::Herder, Occupation::Hunter, Occupation::Fisher].iter().map(|&o| wanted(st, pop, o)).sum();
    let staffing = (wild_hands as i64 * 1000 / wild_wanted.max(1) as i64).min(1000);
    let wild = st.wild as i64 * staffing / 1000 * (1000 + quality as i64) / 2000;
    let share = farm * st.market_share as i64 / 1000;
    let market = st.market;
    let weather_event = st.weather_event;
    let prosperity = st.prosperity as i32;
    let sig = if quality < 680 {
        3
    } else if !(850..1100).contains(&quality) {
        2
    } else {
        1
    };
    {
        let st = w.sm(s);
        st.food = (st.food as i64 * KEEPING as i64 / 100 + farm - share + wild) as i32;
    }
    if market.is_some() && share > 0 {
        let days = w.travel_days[s.ix()][market.ix()] as i64;
        w.sm(market).food += (share * (100 - LOSS_PER_DAY as i64 * days) / 100) as i32;
    }
    let ev = w.ev(EventKind::Harvest, s).sig(sig).a(quality).b(((farm + wild) / 10) as i32).cause(weather_event).reason(reason);
    let id = w.commit(ev);
    let st = w.sm(s);
    st.last_harvest = id;
    st.last_quality = quality;

    // Household purses: the year's earnings less the year's living.
    let hids = w.s(s).households.clone();
    for h in hids {
        let hh = w.h(h);
        let plots = hh.plots as i32;
        let mut income = 0;
        for &m in &hh.members {
            income += earnings(w.p(m), quality, prosperity, plots.min(4));
        }
        let cost = hh.members.len() as i32 * 5;
        let hh = w.hm(h);
        hh.wealth = (hh.wealth * 96 / 100 + income - cost).clamp(0, 100_000);
    }
}

fn monthly(w: &mut World, s: SettleId) {
    // Grain bought from beyond the map (towns): scarce and dear in a year
    // when the whole region's weather has failed.
    let dear = matches!(w.s(s).weather, Weather::Drought | Weather::LongRain) && w.s(s).weather_event.is_some();
    let import = w.s(s).import / 12 * if dear { 55 } else { 100 } / 100;
    w.sm(s).food += import;
    relief(w, s);
    hard_times_help(w, s);
    // Prosperity drifts toward what food security, the last harvest and the
    // purses of the households justify.
    let weeks = weeks_of_food(w, s);
    let st = w.s(s);
    let heads = st.residents.len().max(1) as i32;
    let coin: i32 = st.households.iter().map(|&h| w.h(h).wealth).sum();
    let mut target = 360
        + match st.kind {
            SettleKind::Town => 120,
            SettleKind::Village => 40,
            SettleKind::Hamlet => 0,
        };
    target += ((weeks - 24) * 5).clamp(-200, 120);
    target += ((st.last_quality - 1000) / 3).clamp(-150, 60);
    target += (coin / heads * 3).clamp(0, 180);
    if st.shortage_since.is_some() {
        target -= 200;
    }
    let p = approach(st.prosperity as i32, target.clamp(0, 1000), 100);
    w.sm(s).prosperity = p as i16;
    immigration(w, s);
    fill_vacancies(w, s, false);
}

/// In a shortage the poorest houses go under first; each month one of them
/// may find a neighbour who shares what they have.
fn hard_times_help(w: &mut World, s: SettleId) {
    let st = w.s(s);
    if st.shortage_since.is_none() || st.households.is_empty() {
        return;
    }
    let mut rng = Rng::keyed(w.seed, s.0 as u64, w.day as i64, P::HELPER);
    let n = st.households.len();
    let start = rng.below(n as u32) as usize;
    let poor = (0..n).map(|k| st.households[(start + k) % n]).find(|&h| wealth_class(w, h) == 0 && w.h(h).members.len() >= 2 && w.present(w.h(h).head));
    let Some(h) = poor else { return };
    let head = w.h(h).head;
    let cause = if st.famine_event.is_some() { st.famine_event } else { st.shortage_event };
    if let Some(helper) = mind::pick_helper(w, head) {
        mind::help(w, helper, head, 2, cause);
    }
}

/// Neighbours with grain to spare send some to a settlement that is running out.
fn relief(w: &mut World, s: SettleId) {
    let need = weekly_need(w, s);
    let mut weeks = w.s(s).food / need;
    if weeks >= 9 || weeks + 1 >= weeks_to_harvest(w, s) {
        return;
    }
    for (n, days) in w.neighbours(s) {
        if weeks >= 14 {
            break;
        }
        if w.s(n).shortage_since.is_some() {
            continue;
        }
        let n_need = weekly_need(w, n);
        let reserve = (weeks_to_harvest(w, n) + 14) * n_need;
        let spare = w.s(n).food - reserve;
        let want = (14 - weeks) * need;
        let give = spare.min(want * 100 / (100 - LOSS_PER_DAY * days as i32));
        if give < need * 2 {
            continue;
        }
        let arrives = give * (100 - LOSS_PER_DAY * days as i32) / 100;
        w.sm(n).food -= give;
        w.sm(s).food += arrives;
        weeks = w.s(s).food / need;
        let ev = w.ev(EventKind::Relief, s).sig(2).a(n.0 as i32).b(arrives / 10).reason(Reason::Relief).cause(w.s(s).shortage_event);
        let id = w.commit(ev);
        w.sm(s).last_relief = id;
    }
}

/// The outside world sends people where there is room and a living to be made.
fn immigration(w: &mut World, s: SettleId) {
    let st = w.s(s);
    if st.shortage_since.is_some() {
        return;
    }
    let p = pressure(w, s);
    let pop = st.residents.len() as i32;
    let mut chance = ((880 - p) / 3).clamp(0, 160);
    if p < 900 {
        chance += st.prosperity as i32 / 40;
    }
    if pop < 30 {
        chance += 200; // a dwindling place draws settlers to its empty fields
    }
    let mut rng = Rng::keyed(w.seed, s.0 as u64, w.day as i64, P::IMMIGRATION);
    if chance > 0 && rng.permille(chance as u32) {
        let family = rng.permille(450);
        households::arrive(w, s, None, family, Reason::Work);
    }
}

/// Keep every settlement supplied with its essential trades. A trade left
/// without a practitioner is filled by an apprentice old enough to stand alone,
/// otherwise (sooner or later, at the latest at the new year) by a master
/// invited from outside.
pub fn fill_vacancies(w: &mut World, s: SettleId, force: bool) {
    let pop = w.pop(s);
    let needed = essential(w.s(s), pop);
    if needed.is_empty() {
        return;
    }
    let (have, _) = trade_counts(w, s);
    for (k, occ) in needed.into_iter().enumerate() {
        if have[occ as usize] > 0 {
            continue;
        }
        let day = w.day;
        let apprentice = w.s(s).residents.iter().copied().find(|&r| {
            let p = w.p(r);
            p.occupation == Occupation::Apprentice && p.trade == occ && p.age_on(day) >= 16
        });
        if let Some(a) = apprentice {
            life::finish_apprenticeship(w, a, Reason::Work);
            continue;
        }
        let mut rng = Rng::keyed(w.seed, (s.0 as u64) << 8 | k as u64, w.day as i64, P::VACANCY);
        if force || rng.permille(300) {
            let family = rng.permille(500);
            households::arrive(w, s, Some(occ), family, Reason::Custom);
        }
    }
}

// ----- dated weather and misfortune -----------------------------------------------------------

/// This year's bad weather becomes public.
pub fn weather_shows(w: &mut World, s: SettleId) {
    // already shown this year (a working brought it on early)
    if w.log.get(w.s(s).weather_event).map_or(false, |e| year_of(e.day) == year_of(w.day)) {
        return;
    }
    let kind = match w.s(s).weather {
        Weather::Drought => EventKind::Drought,
        Weather::LongRain => EventKind::LongRain,
        Weather::Flood => EventKind::Flood,
        Weather::Blight => EventKind::Blight,
        Weather::Frost => EventKind::Frost,
        Weather::Hail => EventKind::Hail,
        _ => return,
    };
    let ev = w.ev(kind, s).sig(3).reason(Reason::Weather);
    let id = w.commit(ev);
    w.sm(s).weather_event = id;
    // the weather-reader works the sky; failing that, the keeper prays
    let before = w.s(s).weather;
    crate::gift::on_weather(w, s, id);
    if w.s(s).weather == before && matches!(before, Weather::Drought | Weather::Blight | Weather::Frost) {
        let keeper = w.s(s).residents.iter().copied().find(|&p| w.p(p).occupation == Occupation::ShrineKeeper && w.p(p).health.is_up());
        if let Some(k) = keeper {
            let ask = match before {
                Weather::Drought => 0,
                Weather::Frost => 2,
                _ => 1,
            };
            crate::powers::pray(w, k, s, ask, PersonId::NONE, id);
        }
    }
}

pub fn winter_bites(w: &mut World, s: SettleId) {
    if w.s(s).mild_until >= w.day {
        return;
    }
    let ev = w.ev(EventKind::HardWinter, s).sig(3).reason(Reason::Weather);
    let id = w.commit(ev);
    let until = year_start(year_of(w.day) + 1) + 24;
    let st = w.sm(s);
    st.winter_event = id;
    st.hard_winter_until = until;
}

/// A house burns: most of its goods are lost.
pub fn fire(w: &mut World, s: SettleId) {
    if w.s(s).ward_until >= w.day {
        return;
    }
    let hs = &w.s(s).households;
    if hs.is_empty() {
        return;
    }
    let mut rng = Rng::keyed(w.seed, s.0 as u64, w.day as i64, P::FIRE_HOUSE);
    let h = hs[rng.below(hs.len() as u32) as usize];
    let loss = w.h(h).wealth * 6 / 10;
    let head = w.h(h).head;
    w.hm(h).wealth -= loss;
    let ev = w.ev(EventKind::Fire, s).sig(3).actor(head).a(loss).b(h.0 as i32).reason(Reason::Chance);
    let burned = w.commit(ev);
    w.sm(s).fire_event = burned;
    w.hm(h).burnt = w.day;
    crate::gift::on_fire(w, s, burned);
    // a neighbour takes the burnt-out family in hand
    if w.present(head) {
        if let Some(helper) = mind::pick_helper(w, head) {
            mind::help(w, helper, head, 0, burned);
        }
    }
}
