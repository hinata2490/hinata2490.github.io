//! Invariant checks and the demographic metrics used by the soak tests and
//! the `metrics` debug command. Everything here only reads the world.

use crate::economy;
use crate::events::*;
use crate::ids::*;
use crate::model::*;
use crate::time::*;
use crate::world::World;
use serde::Serialize;

/// Every structural rule the world must keep. Returns one line per violation
/// (empty = healthy). Events are checked from `since_event` on.
pub fn check_invariants_since(w: &World, since_event: usize) -> Vec<String> {
    let mut bad: Vec<String> = Vec::new();
    let day = w.day;
    let mut seen = vec![0u8; w.persons.len()];
    for st in &w.settlements {
        if st.food < 0 {
            bad.push(format!("settlement {} has negative food", st.id.0));
        }
        if !st.residents.windows(2).all(|x| x[0] < x[1]) {
            bad.push(format!("settlement {} residents not ascending", st.id.0));
        }
        for &r in &st.residents {
            let p = w.p(r);
            if !p.present() || p.home != st.id {
                bad.push(format!("resident {} of {} is not living there", r.0, st.id.0));
            }
        }
        let mut held = 0;
        for &h in &st.households {
            let hh = w.h(h);
            held += hh.plots as i32;
            if hh.dissolved.is_some() || hh.settle != st.id {
                bad.push(format!("household {} listed in {} wrongly", h.0, st.id.0));
            }
            if hh.members.is_empty() {
                bad.push(format!("live household {} is empty", h.0));
            }
            if !w.present(hh.head) || !hh.members.contains(&hh.head) {
                bad.push(format!("household {} has no living head among its members", h.0));
            }
            for &m in &hh.members {
                let p = w.p(m);
                seen[m.ix()] += 1;
                if !p.present() || p.household != h || p.home != st.id {
                    bad.push(format!("member {} of household {} inconsistent", m.0, h.0));
                }
            }
        }
        // no two living people of one place answer to the same name
        let mut called: Vec<(&str, &str, PersonId)> = st.residents.iter().map(|&r| (w.p(r).given.as_str(), w.p(r).byname.as_str(), r)).collect();
        called.sort();
        for pair in called.windows(2) {
            if pair[0].0 == pair[1].0 && pair[0].1 == pair[1].1 {
                bad.push(format!("{} and {} of settlement {} are both called {}{}", pair[0].2 .0, pair[1].2 .0, st.id.0, pair[0].1, pair[0].0));
            }
        }
        // lore points at real events, and only foreign entries have a source
        for l in &st.lore {
            match w.log.get(l.event) {
                None => bad.push(format!("settlement {} tells of a missing event", st.id.0)),
                Some(e) => {
                    if l.learned < e.day || (l.from.is_none() && e.place != st.id) || l.from == st.id {
                        bad.push(format!("settlement {} holds an impossible lore entry for event {}", st.id.0, e.id.0));
                    }
                }
            }
        }
        if held > st.plots_total as i32 {
            bad.push(format!("settlement {} households hold {} plots of {}", st.id.0, held, st.plots_total));
        }
    }
    for hh in &w.households {
        if hh.dissolved.is_some() && !hh.members.is_empty() {
            bad.push(format!("dissolved household {} still has members", hh.id.0));
        }
    }
    for p in &w.persons {
        let id = p.id;
        if p.present() {
            if seen[id.ix()] != 1 {
                bad.push(format!("living person {} is in {} households", id.0, seen[id.ix()]));
            }
            if w.s(p.home).residents.binary_search(&id).is_err() {
                bad.push(format!("living person {} missing from residents", id.0));
            }
            if p.spouse.is_some() {
                let sp = w.p(p.spouse);
                if !sp.present() || sp.spouse != id {
                    bad.push(format!("spouse of {} not mutual or not alive", id.0));
                }
                if sp.sex == p.sex || w.too_close(id, p.spouse) {
                    bad.push(format!("marriage of {} and {} is not allowed", id.0, p.spouse.0));
                }
                if sp.household != p.household {
                    bad.push(format!("spouses {} and {} live apart", id.0, p.spouse.0));
                }
            }
            if p.betrothed.is_some() {
                let b = w.p(p.betrothed);
                if !b.present() || b.betrothed != id || p.wedding_day <= day - 1 {
                    bad.push(format!("betrothal of {} inconsistent", id.0));
                }
            }
            if let Some(pg) = p.pregnancy {
                if pg.due < day {
                    bad.push(format!("pregnancy of {} overdue", id.0));
                }
            }
            if p.occupation == Occupation::Child && p.age_on(day) >= 17 {
                bad.push(format!("{} is {} and has no work", id.0, p.age_on(day)));
            }
            if p.occupation != Occupation::Child && p.age_on(day) < 12 {
                bad.push(format!("{} works at {}", id.0, p.age_on(day)));
            }
        } else if seen[id.ix()] != 0 {
            bad.push(format!("dead or departed person {} still in a household", id.0));
        }
        for par in [p.mother, p.father] {
            if par.is_some() && !w.p(par).children.contains(&id) {
                bad.push(format!("{} not in the children of parent {}", id.0, par.0));
            }
        }
        for &c in &p.children {
            if w.p(c).mother != id && w.p(c).father != id {
                bad.push(format!("{} lists {} as child but is not its parent", id.0, c.0));
            }
        }
        if p.born > 0 && p.born_in.is_some() {
            if p.mother.is_none() {
                bad.push(format!("{} born here without a mother", id.0));
            } else {
                let m = w.p(p.mother);
                let age = m.age_on(p.born);
                if !(15..=48).contains(&age) {
                    bad.push(format!("mother of {} was {} at the birth", id.0, age));
                }
                if m.died.map_or(false, |d| d < p.born) {
                    bad.push(format!("mother of {} died before the birth", id.0));
                }
            }
            if p.father.is_some() && w.p(p.father).died.map_or(false, |d| d < p.born - 290) {
                bad.push(format!("father of {} died too long before the birth", id.0));
            }
        }
        if !p.life.windows(2).all(|x| x[0] < x[1]) {
            bad.push(format!("life trace of {} not ascending", id.0));
        }
        match p.life.first().map(|&e| &w.log.events[e.ix()]) {
            Some(e) if e.actor == id && matches!(e.kind, EventKind::Born | EventKind::Arrived | EventKind::Founder) => {}
            _ => bad.push(format!("life trace of {} does not start with a beginning", id.0)),
        }
    }
    for e in &w.log.events[since_event.min(w.log.len())..] {
        for c in e.causes {
            if c.is_some() && w.log.get(c).map_or(true, |x| x.day > e.day || x.id >= e.id) {
                bad.push(format!("event {} has a bad cause", e.id.0));
            }
        }
        if e.actor.is_some() && e.actor.ix() < w.persons.len() {
            let a = w.p(e.actor);
            let after_death = a.died.map_or(false, |d| e.day > d) && e.kind != EventKind::Funeral;
            let after_leaving = a.left.map_or(false, |d| e.day > d);
            if after_death || after_leaving {
                bad.push(format!("event {} ({:?}): {} acts after death or departure", e.id.0, e.kind, e.actor.0));
            }
        }
    }
    if w.queue.keys().next().map_or(false, |&d| d <= day) {
        bad.push("the queue holds the past".to_string());
    }
    bad.truncate(40);
    bad
}

pub fn check_invariants(w: &World) -> Vec<String> {
    check_invariants_since(w, 0)
}

/// Essential trades (farmers included) a settlement is currently without.
pub fn missing_trades(w: &World) -> Vec<(SettleId, Occupation)> {
    let mut out = Vec::new();
    for st in &w.settlements {
        let (have, _) = economy::trade_counts(w, st.id);
        for occ in economy::essential(st, st.residents.len() as i32) {
            if have[occ as usize] == 0 {
                out.push((st.id, occ));
            }
        }
    }
    out
}

/// Demography of a window of time. Ratios are integers: `*_pm` permille,
/// `*_x10` tenths, `*_x100` hundredths.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Metrics {
    pub from_day: Day,
    pub to_day: Day,
    pub years: i32,
    pub settlements: i32,
    pub pop_start: i32,
    pub pop_end: i32,
    pub pop_min: i32,
    pub pop_max: i32,
    pub births: i32,
    pub deaths: i32,
    pub arrived: i32,
    pub left: i32,
    /// Deaths before age 10 per 1000 births (cohorts old enough to tell).
    pub child_death_pm: i32,
    /// Mean age at death of those who died aged 15 or more, in tenths of a year.
    pub life_exp_15_x10: i32,
    /// Oldest age at death in the window.
    pub oldest: i32,
    /// Ever married among those who reached 40, permille.
    pub ever_married_pm: i32,
    /// Children ever born per woman who reached 45, hundredths.
    pub completed_fertility_x100: i32,
    pub mean_household_x100: i32,
    /// Mean age at first marriage, tenths (women, men).
    pub first_marriage_f_x10: i32,
    pub first_marriage_m_x10: i32,
    pub shortages: i32,
    pub shortages_per_settlement_century_x100: i32,
    /// Events of significance >= 2 per 1000 people per year, tenths.
    pub notable_per_1000_x10: i32,
    /// Settlements that began the window with >= 100 people and are now empty.
    pub extinct: i32,
    /// Deaths by cause in the window: old age, illness, childbirth, hunger, cold, drowning, fall, mishap, the fever.
    pub death_causes: [i32; 9],
    /// Households by wealth class now: poor, modest, comfortable, rich.
    pub wealth_classes: [i32; 4],
}

/// Metrics for the window `from..=w.day`.
pub fn metrics(w: &World, from: Day) -> Metrics {
    let to = w.day;
    let mut m = Metrics { from_day: from, to_day: to, years: (to - from) / DAYS_PER_YEAR, settlements: w.settlements.len() as i32, ..Default::default() };
    let y0 = year_of(from);
    // population series from the yearly rows
    let n_rows = w.settlements.iter().map(|s| s.history.len()).min().unwrap_or(0);
    let mut series: Vec<i32> = Vec::new();
    for k in 0..n_rows {
        if w.settlements[0].history[k].year + 1 >= y0 {
            series.push(w.settlements.iter().map(|s| s.history[k].pop).sum());
        }
    }
    m.pop_end = w.population();
    m.pop_start = series.first().copied().unwrap_or(m.pop_end);
    m.pop_min = series.iter().copied().min().unwrap_or(m.pop_end).min(m.pop_end);
    m.pop_max = series.iter().copied().max().unwrap_or(m.pop_end).max(m.pop_end);
    let person_years: i64 = series.iter().map(|&x| x as i64).sum::<i64>().max(1);
    for st in &w.settlements {
        let start = st.history.iter().find(|r| r.year + 1 >= y0).map(|r| r.pop).unwrap_or(0);
        if start >= 100 && st.residents.is_empty() {
            m.extinct += 1;
        }
    }
    let (mut kids, mut kids_dead) = (0i64, 0i64);
    let (mut age_sum, mut age_n) = (0i64, 0i64);
    let (mut at40, mut wed40) = (0i64, 0i64);
    let (mut women45, mut their_children) = (0i64, 0i64);
    let (mut fm_sum, mut fm_n, mut mm_sum, mut mm_n) = (0i64, 0i64, 0i64, 0i64);
    for p in &w.persons {
        let gone = p.died.or(p.left).unwrap_or(i32::MAX);
        if p.born >= from && p.born_in.is_some() {
            m.births += 1;
            // cohorts that have had ten years, not counting those who left as children
            if p.born + 10 * DAYS_PER_YEAR <= to && !(p.left.map_or(false, |l| l < p.born + 10 * DAYS_PER_YEAR)) {
                kids += 1;
                if p.died.map_or(false, |d| d < p.born + 10 * DAYS_PER_YEAR) {
                    kids_dead += 1;
                }
            }
        }
        if let Some(d) = p.died {
            if d >= from {
                m.deaths += 1;
                let age = p.age_on(d);
                if let Some(c) = p.death_cause {
                    m.death_causes[c as usize] += 1;
                }
                if age >= 15 {
                    age_sum += (d - p.born) as i64;
                    age_n += 1;
                }
                m.oldest = m.oldest.max(age);
            }
        }
        if p.left.map_or(false, |l| l >= from) {
            m.left += 1;
        }
        let first_marriage = p.life.iter().map(|&e| &w.log.events[e.ix()]).find(|e| e.kind == EventKind::Married);
        let d40 = p.born + 40 * DAYS_PER_YEAR;
        if d40 >= from && d40 <= to && gone > d40 {
            at40 += 1;
            if first_marriage.map_or(false, |e| e.day <= d40) {
                wed40 += 1;
            }
        }
        let d45 = p.born + 45 * DAYS_PER_YEAR;
        if p.sex == Sex::Female && d45 >= from && d45 <= to && gone > d45 {
            women45 += 1;
            their_children += p.children.len() as i64;
        }
        if let Some(e) = first_marriage {
            if e.day >= from {
                let age10 = (e.day - p.born) as i64 * 10 / DAYS_PER_YEAR as i64;
                if p.sex == Sex::Female {
                    fm_sum += age10;
                    fm_n += 1;
                } else {
                    mm_sum += age10;
                    mm_n += 1;
                }
            }
        }
    }
    let mut notable = 0i64;
    for e in w.log.events.iter().rev() {
        if e.day < from {
            break;
        }
        if e.sig >= 2 {
            notable += 1;
        }
        match e.kind {
            EventKind::ShortageBegan => m.shortages += 1,
            EventKind::Arrived => m.arrived += 1,
            _ => {}
        }
    }
    let div = |a: i64, b: i64| if b == 0 { 0 } else { (a / b) as i32 };
    m.child_death_pm = div(kids_dead * 1000, kids);
    m.life_exp_15_x10 = div(age_sum * 10 / DAYS_PER_YEAR as i64, age_n);
    m.ever_married_pm = div(wed40 * 1000, at40);
    m.completed_fertility_x100 = div(their_children * 100, women45);
    m.first_marriage_f_x10 = div(fm_sum, fm_n);
    m.first_marriage_m_x10 = div(mm_sum, mm_n);
    let households: i64 = w.settlements.iter().map(|s| s.households.len() as i64).sum();
    m.mean_household_x100 = div(m.pop_end as i64 * 100, households);
    m.shortages_per_settlement_century_x100 = div(m.shortages as i64 * 100 * 100, m.settlements as i64 * m.years.max(1) as i64);
    m.notable_per_1000_x10 = div(notable * 1000 * 10, person_years);
    for st in &w.settlements {
        for &h in &st.households {
            m.wealth_classes[economy::wealth_class(w, h) as usize] += 1;
        }
    }
    m
}

/// The soak bands of the specification for ONE seed (population bands scaled
/// to the 4,000–5,000 region of the addendum, as ratios to the play-start
/// value). Shortages are a small-number count per seed, so the per-seed band
/// is wide; the specified "1–4 per settlement-century on average" is checked
/// across seeds by [`pooled_failures`]. Returns one line per band that fails.
pub fn band_failures(m: &Metrics) -> Vec<String> {
    let mut out = Vec::new();
    let mut band = |name: &str, v: i64, lo: i64, hi: i64| {
        if v < lo || v > hi {
            out.push(format!("{name}: {v} outside {lo}..={hi}"));
        }
    };
    let start = m.pop_start.max(1) as i64;
    band("population min / start (permille)", m.pop_min as i64 * 1000 / start, 650, 100_000);
    band("population max / start (permille)", m.pop_max as i64 * 1000 / start, 0, 1600);
    band("population minimum", m.pop_min as i64, 2500, 8000);
    band("population maximum", m.pop_max as i64, 2500, 8000);
    band("deaths before 10 (permille of births)", m.child_death_pm as i64, 80, 150);
    band("life expectancy at 15 (x10)", m.life_exp_15_x10 as i64, 600, 680);
    band("ever married at 40 (permille)", m.ever_married_pm as i64, 750, 930);
    band("completed fertility (x100)", m.completed_fertility_x100 as i64, 260, 360);
    band("mean household size (x100)", m.mean_household_x100 as i64, 350, 600);
    band("shortages per settlement-century, one seed (x100)", m.shortages_per_settlement_century_x100 as i64, 10, 700);
    band("notable events per 1000 per year (x10)", m.notable_per_1000_x10 as i64, 150, 1_000_000);
    out
}

/// Bands that are defined across seeds: shortages 1–4 per settlement-century
/// on average, and no more than one seed in eight losing a settlement that
/// started with at least 100 people.
pub fn pooled_failures(ms: &[Metrics]) -> Vec<String> {
    let mut out = Vec::new();
    if ms.is_empty() {
        return out;
    }
    let mean = ms.iter().map(|m| m.shortages_per_settlement_century_x100 as i64).sum::<i64>() / ms.len() as i64;
    if !(100..=400).contains(&mean) {
        out.push(format!("mean shortages per settlement-century (x100): {mean} outside 100..=400"));
    }
    let extinct = ms.iter().filter(|m| m.extinct > 0).count();
    if extinct * 8 > ms.len().max(8) {
        out.push(format!("{extinct} of {} seeds lost a settlement that started with 100 or more people", ms.len()));
    }
    out
}

/// 645 -> "64.5" (display only; the kernel keeps no floating point anywhere).
fn tenths(v: i32) -> String {
    format!("{}.{}", v / 10, (v % 10).abs())
}

fn hundredths(v: i32) -> String {
    format!("{}.{:02}", v / 100, (v % 100).abs())
}

/// A readable one-screen report.
pub fn report(m: &Metrics) -> String {
    format!(
        "years {} | pop start {} end {} min {} max {} | births {} deaths {} arrived {} left {}\n  child deaths <10: {}% | e15: {} | oldest {} | ever-married@40: {}% | fertility: {} | hh size: {}\n  first marriage f {} m {} | shortages {} ({}/settlement-century) | notable/1000/yr: {} | extinct {}\n  death causes [old,ill,birth,hunger,cold,drown,fall,mishap,fever] {:?} | wealth classes {:?}",
        m.years,
        m.pop_start,
        m.pop_end,
        m.pop_min,
        m.pop_max,
        m.births,
        m.deaths,
        m.arrived,
        m.left,
        tenths(m.child_death_pm),
        tenths(m.life_exp_15_x10),
        m.oldest,
        tenths(m.ever_married_pm),
        hundredths(m.completed_fertility_x100),
        hundredths(m.mean_household_x100),
        tenths(m.first_marriage_f_x10),
        tenths(m.first_marriage_m_x10),
        m.shortages,
        hundredths(m.shortages_per_settlement_century_x100),
        tenths(m.notable_per_1000_x10),
        m.extinct,
        m.death_causes,
        m.wealth_classes,
    )
}
