//! World generation: one region of three realms (a town and three or four
//! villages or hamlets each), founder households at day 0, then the ordinary
//! simulation run for 150 years so that at play start everyone has real
//! ancestors and every settlement a real history. Pre-roll uses exactly the
//! same code path as play.

use crate::economy;
use crate::events::*;
use crate::households::{self, NewPerson};
use crate::ids::*;
use crate::life;
use crate::model::*;
use crate::names;
use crate::num::isqrt;
use crate::purposes as P;
use crate::rng::Rng;
use crate::world::{World, PREROLL_YEARS};
use std::collections::BTreeMap;

/// Twelve compass directions as integer vectors (x, y) scaled by 100.
const DIRS: [(i32, i32); 12] = [(100, 0), (87, 50), (50, 87), (0, 100), (-50, 87), (-87, 50), (-100, 0), (-87, -50), (-50, -87), (0, -100), (50, -87), (87, -50)];

/// Realm centres and cultures: forest folk in the north-west, mountain folk in
/// the east, coast folk in the south (larger y is further south).
const REALMS: [(i32, i32, u8); 3] = [(250, 300, 0), (745, 285, 2), (500, 765, 1)];

/// Create the world for a seed, including the standard pre-roll.
pub fn generate(seed: u64) -> World {
    generate_with(seed, PREROLL_YEARS)
}

pub fn generate_with(seed: u64, preroll_years: i32) -> World {
    let mut house_names = Vec::new();
    let cultures = names::build_cultures(seed, &mut house_names);
    let mut w = World {
        seed,
        day: 0,
        play_start: 0,
        persons: Vec::new(),
        households: Vec::new(),
        settlements: Vec::new(),
        routes: Vec::new(),
        realms: Vec::new(),
        cultures,
        house_names,
        travel_days: Vec::new(),
        log: EventLog::default(),
        queue: BTreeMap::new(),
        phase: vec![Vec::new(); 6],
        player: Player::at(SettleId(0), 0),
        laws: Laws::default(),
        substances: Vec::new(),
        workings: Vec::new(),
        powers: Vec::new(),
        tally: Default::default(),
    };
    lay_out(&mut w);
    endow(&mut w);
    for i in 0..w.settlements.len() {
        found(&mut w, SettleId::from_ix(i));
    }
    crate::magic::seed_world(&mut w);
    crate::gift::seed_founders(&mut w);
    crate::powers::seed(&mut w);
    economy::new_year(&mut w); // year 0: weather, capacity
    w.step(preroll_years * 360);
    crate::mage::place_player(&mut w);
    w
}

fn blank_settlement(id: SettleId, name: String, kind: SettleKind, x: i32, y: i32, realm: RealmId, culture: u8, terrain: Terrain) -> Settlement {
    Settlement {
        id,
        name,
        kind,
        x: x.clamp(40, 960) as i16,
        y: y.clamp(40, 960) as i16,
        realm,
        culture,
        terrain,
        fertility: 800,
        plots_total: 0,
        plots_max: 0,
        food: 0,
        shortage_since: None,
        shortage_event: EventId::NONE,
        prosperity: 450,
        weather: Weather::Normal,
        weather_event: EventId::NONE,
        hard_winter_until: -1,
        winter_event: EventId::NONE,
        last_harvest: EventId::NONE,
        last_quality: 1000,
        last_relief: EventId::NONE,
        market: SettleId::NONE,
        market_share: 0,
        import: 0,
        wild: 0,
        capacity: 1,
        households: Vec::new(),
        residents: Vec::new(),
        graves: Vec::new(),
        founded: 0,
        year_births: 0,
        year_deaths: 0,
        year_marriages: 0,
        history: Vec::new(),
        lore: Vec::new(),
        last_kind: Vec::new(),
        plague_until: -1,
        plague_event: EventId::NONE,
        plague_immune_until: -1,
        closed_until: -1,
        closed_event: EventId::NONE,
        famine_event: EventId::NONE,
        feasts: Vec::new(),
        fire_event: EventId::NONE,
        ward_until: 0,
        mild_until: 0,
        mana: 0,
        mana_base: 0,
        held_weather: None,
        land: 1,
        spring: 1000,
        wound: 0,
        wound_how: 0,
        wound_event: EventId::NONE,
        power: NONE_POWER,
        seen_fill: 1000,
    }
}

fn dist(a: &Settlement, b: &Settlement) -> i32 {
    let (dx, dy) = ((a.x - b.x) as i64, (a.y - b.y) as i64);
    isqrt((dx * dx + dy * dy) as u64) as i32
}

/// Settlements, realms, routes and travel times.
fn lay_out(w: &mut World) {
    let seed = w.seed;
    let mut taken: Vec<String> = Vec::new();
    let mut place_name = |rng: &mut Rng, culture: u8| -> String {
        loop {
            let n = names::make_place(rng, culture);
            if !taken.contains(&n) {
                taken.push(n.clone());
                return n;
            }
        }
    };
    let mut satellites: Vec<Vec<SettleId>> = Vec::new();
    for (r, &(cx, cy, culture)) in REALMS.iter().enumerate() {
        let realm = RealmId(r as u8);
        let mut rng = Rng::keyed(seed, r as u64, 0, P::GEN_MAP);
        let (tx, ty) = (cx + rng.range(-30, 30), cy + rng.range(-30, 30));
        let town_terrain = match r {
            0 => Terrain::River,
            1 => Terrain::Hill,
            _ => Terrain::Coast,
        };
        let town = SettleId::from_ix(w.settlements.len());
        let name = place_name(&mut rng, culture);
        w.realms.push(Realm { id: realm, name: format!("{}{}", name, names::SOUNDS[culture as usize].realm_suffix), capital: town, store: 0, lord: PersonId::NONE });
        w.settlements.push(blank_settlement(town, name, SettleKind::Town, tx, ty, realm, culture, town_terrain));
        let n_sat = 3 + rng.below(2) as usize;
        let hamlet = if rng.permille(700) { rng.below(n_sat as u32) as usize } else { usize::MAX };
        let start = rng.below(12) as usize;
        let mut sats = Vec::new();
        for k in 0..n_sat {
            let dir = DIRS[(start + k * 12 / n_sat + rng.below(2) as usize) % 12];
            let d = 125 + rng.below(110) as i32;
            let (x, y) = (tx + dir.0 * d / 100, ty + dir.1 * d / 100);
            let terrain = match r {
                0 => [Terrain::Forest, Terrain::Forest, Terrain::Hill, Terrain::Hill, Terrain::Plain, Terrain::River][rng.below(6) as usize],
                1 => [Terrain::Mountain, Terrain::Mountain, Terrain::Hill, Terrain::Hill, Terrain::Forest, Terrain::Plain][rng.below(6) as usize],
                _ => {
                    if y > ty + 20 && rng.permille(750) {
                        Terrain::Coast
                    } else {
                        [Terrain::Plain, Terrain::Plain, Terrain::River, Terrain::River, Terrain::Hill][rng.below(5) as usize]
                    }
                }
            };
            let kind = if k == hamlet { SettleKind::Hamlet } else { SettleKind::Village };
            let id = SettleId::from_ix(w.settlements.len());
            let name = place_name(&mut rng, culture);
            w.settlements.push(blank_settlement(id, name, kind, x, y, realm, culture, terrain));
            sats.push(id);
        }
        satellites.push(sats);
    }
    // The elves' settlement in the old forest beyond the north-western march,
    // older than any realm; nominally within the march's reach.
    let elf = {
        let mut rng = Rng::keyed(seed, 99, 0, P::GEN_MAP);
        let (cx, cy, _) = REALMS[0];
        let id = SettleId::from_ix(w.settlements.len());
        let name = place_name(&mut rng, crate::folk::ELF_CULTURE);
        w.settlements.push(blank_settlement(id, name, SettleKind::Hamlet, cx - 175 + rng.range(-15, 15), cy - 215 + rng.range(-15, 15), RealmId(0), crate::folk::ELF_CULTURE, Terrain::Forest));
        id
    };
    // Routes: every satellite to its town; neighbouring satellites when close;
    // each pair of realms joined through their closest settlements.
    let days_between = |a: &Settlement, b: &Settlement| -> u8 {
        let rough = (a.terrain == Terrain::Mountain || b.terrain == Terrain::Mountain) as i32;
        ((dist(a, b) + 50) / 85 + rough).clamp(1, 5) as u8
    };
    let mut routes: Vec<Route> = Vec::new();
    let mut link = |w: &World, a: SettleId, b: SettleId| {
        let (a, b) = if a < b { (a, b) } else { (b, a) };
        if !routes.iter().any(|r| r.a == a && r.b == b) {
            routes.push(Route { a, b, days: days_between(w.s(a), w.s(b)) });
        }
    };
    for (r, sats) in satellites.iter().enumerate() {
        let town = w.realms[r].capital;
        for (k, &s) in sats.iter().enumerate() {
            link(w, town, s);
            let next = sats[(k + 1) % sats.len()];
            if next != s && dist(w.s(s), w.s(next)) < 230 {
                link(w, s, next);
            }
        }
    }
    for r1 in 0..3 {
        for r2 in r1 + 1..3 {
            let mut best: Option<(i32, SettleId, SettleId)> = None;
            for a in w.settlements.iter().filter(|s| s.realm.0 == r1 && s.culture < 3) {
                for b in w.settlements.iter().filter(|s| s.realm.0 == r2 && s.culture < 3) {
                    let d = dist(a, b);
                    if best.map_or(true, |(bd, _, _)| d < bd) {
                        best = Some((d, a.id, b.id));
                    }
                }
            }
            if let Some((_, a, b)) = best {
                link(w, a, b);
            }
        }
    }
    // one path out of the old forest: to the nearest settlement of the march
    if let Some(near) = w.settlements.iter().filter(|s| s.realm.0 == 0 && s.id != elf).min_by_key(|s| (dist(s, w.s(elf)), s.id)).map(|s| s.id) {
        routes.push(Route { a: near.min(elf), b: near.max(elf), days: 3 });
    }
    routes.sort_by_key(|r| (r.a, r.b));
    w.routes = routes;
    // all-pairs shortest travel time
    let n = w.settlements.len();
    let mut t = vec![vec![60u8; n]; n];
    for (i, row) in t.iter_mut().enumerate() {
        row[i] = 0;
    }
    for r in &w.routes {
        t[r.a.ix()][r.b.ix()] = r.days;
        t[r.b.ix()][r.a.ix()] = r.days;
    }
    for k in 0..n {
        for i in 0..n {
            for j in 0..n {
                let via = t[i][k].saturating_add(t[k][j]);
                if via < t[i][j] {
                    t[i][j] = via;
                }
            }
        }
    }
    w.travel_days = t;
}

/// Land, fertility and trade: sized so that each settlement can feed its
/// intended population in a normal year.
fn endow(w: &mut World) {
    let seed = w.seed;
    let n = w.settlements.len();
    let mut targets = vec![0i64; n];
    for i in (0..n).rev() {
        // satellites first (reverse order is fine: towns need their inflow, computed below)
        let mut rng = Rng::keyed(seed, i as u64, 0, P::GEN_SETTLEMENT);
        let st = &w.settlements[i];
        let target: i64 = match st.kind {
            SettleKind::Town => 690 + rng.below(190) as i64,
            SettleKind::Village => 200 + rng.below(150) as i64,
            SettleKind::Hamlet => 64 + rng.below(40) as i64,
        };
        targets[i] = target;
        let fertility: i64 = match st.terrain {
            Terrain::Plain => 880,
            Terrain::River => 920,
            Terrain::Coast => 760,
            Terrain::Forest => 740,
            Terrain::Hill => 720,
            Terrain::Mountain => 640,
        } + rng.range(-50, 50) as i64;
        let wild_pct: i64 = match st.terrain {
            Terrain::Coast => 28,
            Terrain::Mountain => 20,
            Terrain::Hill => 16,
            Terrain::Forest => 12,
            Terrain::River => 10,
            Terrain::Plain => 5,
        };
        let need = target * economy::YEAR_NEED_PER_HEAD;
        let realm = st.realm;
        let town = w.realms[realm.ix()].capital;
        let st = &mut w.settlements[i];
        st.fertility = fertility as u16;
        if st.kind == SettleKind::Town {
            st.wild = (need * wild_pct / 200) as i32;
            st.plots_total = (need * 28 / 100 * 1000 / (economy::FOOD_PER_PLOT * fertility)) as u16;
        } else {
            st.market = town;
            st.market_share = if st.kind == SettleKind::Village { 190 + rng.below(50) as u16 } else { 120 };
            st.wild = (need * wild_pct / 100) as i32;
            let net = need - st.wild as i64;
            st.plots_total = (net * 1000 * 1000 / (economy::FOOD_PER_PLOT * fertility * (1000 - st.market_share as i64))) as u16;
        }
        st.plots_max = st.plots_total * 120 / 100;
    }
    // Towns buy from beyond the map whatever their fields and markets do not bring.
    for i in 0..n {
        if w.settlements[i].kind == SettleKind::Town {
            let s = SettleId::from_ix(i);
            let have = economy::compute_capacity(w, s) as i64 * economy::YEAR_NEED_PER_HEAD;
            let need = targets[i] * economy::YEAR_NEED_PER_HEAD;
            w.settlements[i].import = (need - have).max(0) as i32;
        }
    }
    for i in 0..n {
        let s = SettleId::from_ix(i);
        w.settlements[i].capacity = economy::compute_capacity(w, s).max(1);
    }
}

/// Founder households of one settlement at day 0.
fn found(w: &mut World, s: SettleId) {
    let seed = w.seed;
    let ev = w.ev(EventKind::SettlementFounded, s).sig(4);
    w.commit(ev);
    let target = w.s(s).capacity * 80 / 100;
    let culture = w.s(s).culture;
    let mut rng = Rng::keyed(seed, s.0 as u64, 1, P::GEN_HOUSEHOLD);
    let mk = |w: &mut World, rng: &mut Rng, h: HouseId, house: u16, sex: Sex, age: i32, mother: PersonId, father: PersonId| -> PersonId {
        let given = names::pick_given(w, rng, culture, sex, s, house);
        let traits = life::random_traits(rng);
        let frailty = rng.bell(0, 30).clamp(-100, 100) as i8;
        let born = -(crate::folk::years_for(crate::folk::folk_of_culture(culture), age) * 360) - rng.below(360) as i32;
        let id = households::create_person(w, NewPerson { given, house, sex, born, mother, father, born_in: SettleId::NONE, culture, traits, frailty }, h);
        w.pm(id).adult = age >= 16;
        id
    };
    while w.pop(s) < target {
        let house_culture = if rng.permille(900) || culture == crate::folk::ELF_CULTURE { culture } else { rng.below(3) as u8 };
        let house = names::pick_house(w, &mut rng, house_culture);
        let h = households::new_household(w, s, PersonId::NONE, house);
        let roll = rng.below(100);
        if roll < 8 {
            // a young person on their own
            let sex = if rng.permille(600) { Sex::Male } else { Sex::Female };
            let age = rng.range(20, 30);
            let head = mk(w, &mut rng, h, house, sex, age, PersonId::NONE, PersonId::NONE);
            w.hm(h).head = head;
            continue;
        }
        let head_age = rng.bell(38, 9).clamp(22, 62);
        let widowed = roll < 18;
        let head_sex = if widowed && rng.permille(500) { Sex::Female } else { Sex::Male };
        let head = mk(w, &mut rng, h, house, head_sex, head_age, PersonId::NONE, PersonId::NONE);
        w.hm(h).head = head;
        let wife_age = if head_sex == Sex::Female { head_age } else { (head_age - rng.range(-2, 6)).max(19) };
        let (mother, father) = if widowed {
            if head_sex == Sex::Female {
                (head, PersonId::NONE)
            } else {
                (PersonId::NONE, head)
            }
        } else {
            let wife = mk(w, &mut rng, h, house, Sex::Female, wife_age, PersonId::NONE, PersonId::NONE);
            w.pm(wife).spouse = head;
            w.pm(head).spouse = wife;
            (wife, head)
        };
        // children still at home
        let mut at_birth = rng.range(19, 24);
        let mut count = 0;
        while at_birth <= wife_age.min(42) && count < 6 {
            let child_age = wife_age - at_birth;
            if child_age < 19 {
                let sex = if rng.permille(512) { Sex::Male } else { Sex::Female };
                let c = mk(w, &mut rng, h, house, sex, child_age, mother, father);
                for par in [mother, father] {
                    if par.is_some() {
                        w.pm(par).children.push(c);
                    }
                }
                if mother.is_some() {
                    let born = w.p(c).born;
                    let lb = w.p(mother).last_birth.max(born);
                    w.pm(mother).last_birth = lb;
                }
                count += 1;
            }
            at_birth += rng.range(2, 5);
        }
        // sometimes an old parent of the head lives with them
        let elder_age = head_age + rng.range(22, 30);
        if rng.permille(140) && elder_age <= 86 {
            let sex = if rng.permille(400) { Sex::Male } else { Sex::Female };
            let e = mk(w, &mut rng, h, house, sex, elder_age, PersonId::NONE, PersonId::NONE);
            w.pm(e).children.push(head);
            if sex == Sex::Male {
                w.pm(head).father = e;
            } else {
                w.pm(head).mother = e;
            }
        }
    }
    assign_founder_work(w, s, &mut rng);
    // Founding marker: the first entry of every founder's life trace.
    let ids = w.s(s).residents.clone();
    for p in ids {
        let (occ, trade) = (w.p(p).occupation, w.p(p).trade);
        let ev = w.ev(EventKind::Founder, s).actor(p).a(occ.code()).b(trade.code()).sig(0);
        w.commit(ev);
    }
    let food = economy::weekly_need(w, s) * 36;
    w.sm(s).food = food;
}

const FOUNDER_TRADES: [Occupation; 16] = [
    Occupation::Farmer,
    Occupation::Herder,
    Occupation::Hunter,
    Occupation::Fisher,
    Occupation::Woodcutter,
    Occupation::Miller,
    Occupation::Smith,
    Occupation::Carpenter,
    Occupation::Weaver,
    Occupation::Brewer,
    Occupation::Merchant,
    Occupation::Healer,
    Occupation::ShrineKeeper,
    Occupation::Guard,
    Occupation::Clerk,
    Occupation::Laborer,
];

fn assign_founder_work(w: &mut World, s: SettleId, rng: &mut Rng) {
    let pop = w.pop(s);
    let mut left: Vec<u32> = FOUNDER_TRADES.iter().map(|&o| economy::wanted(w.s(s), pop, o).max(0) as u32).collect();
    // every essential trade is present from the first day
    for occ in economy::essential(w.s(s), pop) {
        let i = FOUNDER_TRADES.iter().position(|&o| o == occ).unwrap();
        left[i] = left[i].max(1);
    }
    let fallback = life::default_work(w, s);
    let draw = |rng: &mut Rng, left: &mut Vec<u32>, prefer: Option<Occupation>| -> Occupation {
        if let Some(pf) = prefer {
            let i = FOUNDER_TRADES.iter().position(|&o| o == pf).unwrap();
            if left[i] > 0 && rng.permille(600) {
                left[i] -= 1;
                return pf;
            }
        }
        match rng.weighted(left) {
            Some(i) => {
                left[i] -= 1;
                FOUNDER_TRADES[i]
            }
            None => fallback,
        }
    };
    let hids = w.s(s).households.clone();
    // heads first, so that the scarce crafts go to people who can teach them
    for &h in &hids {
        let head = w.h(h).head;
        let age = w.age(head);
        let occ = if age >= 64 { Occupation::Elder } else { draw(rng, &mut left, None) };
        set_founder_work(w, head, occ, age, rng);
    }
    for &h in &hids {
        let head = w.h(h).head;
        let head_trade = w.p(head).trade;
        let members = w.h(h).members.clone();
        for m in members {
            if m == head {
                continue;
            }
            let age = w.age(m);
            if age < 13 {
                continue;
            }
            let occ = if age >= 64 { Occupation::Elder } else { draw(rng, &mut left, Some(head_trade).filter(|t| *t != Occupation::Child)) };
            set_founder_work(w, m, occ, age, rng);
        }
        let head_p = w.p(head);
        let craft = if head_p.trade.is_craft() { Some(head_p.trade) } else { None };
        let size = w.h(h).members.len() as i32;
        let wealth = rng.range(12, 60) * size / 2;
        let hh = w.hm(h);
        hh.craft = craft;
        hh.wealth = wealth;
    }
    // farmland among the farming households
    let farm_houses: Vec<HouseId> = hids.iter().copied().filter(|&h| w.h(h).members.iter().any(|&m| w.p(m).occupation == Occupation::Farmer)).collect();
    if !farm_houses.is_empty() {
        let each = (w.s(s).plots_total as i32 * 85 / 100 / farm_houses.len() as i32).clamp(1, 6) as u16;
        let mut free = w.s(s).plots_total;
        for h in farm_houses {
            let n = each.min(free);
            w.hm(h).plots = n;
            free -= n;
        }
    }
}

fn set_founder_work(w: &mut World, p: PersonId, occ: Occupation, age: i32, rng: &mut Rng) {
    let skill = (8 + (age.min(45) - 14) * 2 + rng.below(18) as i32).clamp(5, 85) as u8;
    let day = w.day;
    let q = w.pm(p);
    q.skill = skill;
    if occ == Occupation::Elder {
        q.occupation = Occupation::Elder;
        q.trade = Occupation::Farmer;
        q.work_since = day - (age - 14) * 360;
    } else if occ.is_craft() && age < 18 {
        q.occupation = Occupation::Apprentice;
        q.trade = occ;
        q.work_since = day - (age - 13).max(0) * 360;
    } else {
        q.occupation = occ;
        q.trade = occ;
        q.work_since = day - (age - 14).max(0) * 360;
    }
}

