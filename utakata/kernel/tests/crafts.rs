//! The small workings of villages: each has a maker, a place and a reason; they
//! differ by region; they are used when something calls for them; and costs
//! follow docs/mana.md.
use std::sync::OnceLock;
use utakata_kernel::events::EventKind;
use utakata_kernel::model::*;
use utakata_kernel::world::World;
use utakata_kernel::{gift, magic, mana, worldgen};

fn world() -> World {
    static W: OnceLock<World> = OnceLock::new();
    W.get_or_init(|| worldgen::generate(20261207)).clone()
}

fn craft_of(w: &World, e: &utakata_kernel::events::Event) -> i32 {
    let k = ((e.a >> 23) & 255) as usize;
    w.workings.get(k).map_or(-1, |x| x.craft)
}

#[test]
fn every_working_has_a_maker_a_place_and_a_reason() {
    for c in gift::CRAFT.iter() {
        assert!(c.origin.chars().count() >= 40, "{} has no story", c.name);
    }
    // the same need takes a different shape in different regions
    let names: Vec<&str> = gift::W_BIRTH.iter().map(|&k| gift::CRAFT[k as usize].name).collect();
    assert_eq!(names.len(), 3);
    assert!(names[0] != names[1] && names[1] != names[2]);
}

#[test]
fn village_workings_are_used_when_called_for() {
    let w = world();
    let mut used = std::collections::BTreeMap::new();
    for e in w.log.events.iter().filter(|e| e.kind == EventKind::Working && e.b & 7 == 0) {
        let c = craft_of(&w, e);
        if c >= 11 {
            *used.entry(c).or_insert(0) += 1;
        }
    }
    // births, herds, stores, blades, lost things, boundaries, wells
    for group in [&gift::W_BIRTH[..], &gift::W_FOLD[..], &[gift::W_KEEP][..], &[gift::W_MEND][..], &[gift::W_FIND][..], &gift::W_BOUND[..]] {
        let n: i32 = group.iter().map(|&k| used.get(&(k as i32)).copied().unwrap_or(0)).sum();
        assert!(n > 0, "{} never used: {used:?}", gift::CRAFT[group[0] as usize].name);
    }
    // a midwife's working is done at a birth that was going to kill the mother
    for e in w.log.events.iter().filter(|e| e.kind == EventKind::Working && gift::W_BIRTH.contains(&(craft_of(&w, e) as u16))) {
        let c = w.log.get(e.causes[0]).expect("a midwife came for no reason");
        assert_eq!(c.kind, EventKind::Conceived);
    }
    // a lost thing found by a practitioner was lost first
    for e in w.log.events.iter().filter(|e| e.kind == EventKind::Mislaid && e.b == 1) {
        let cast = w.log.get(e.causes[0]).unwrap();
        assert_eq!(cast.kind, EventKind::Working);
        assert_eq!(w.log.get(cast.causes[0]).unwrap().kind, EventKind::Mislaid);
    }
    // practitioners of different regions know different shapes of the same work
    let mut shapes = std::collections::BTreeSet::new();
    for p in w.persons.iter().filter(|p| p.present()) {
        if let Some(g) = gift::gift(&w, p.id) {
            for &k in &gift::W_BIRTH {
                if g.known.contains(&k) {
                    shapes.insert(k);
                }
            }
        }
    }
    assert!(shapes.len() >= 2, "{shapes:?}");
}

/// What an ordinary practitioner pays on rested ordinary land, over the four seasons (hundredths of a unit).
fn ordinary(c: &Comp) -> i32 {
    let l = magic::actual_law();
    let e = magic::Effects::default();
    (0..4).map(|k| magic::cost_under(&l, c, &e, k * 90 + 10)).sum::<i32>() / 4
}

/// docs/mana.md's table of costs, row by row, against the law.
#[test]
fn the_cost_table_holds() {
    let u = mana::UNIT;
    let rows: [(&str, Comp, i32, i32); 12] = [
        ("火を点ける", Comp::new(magic::O_ADD, magic::Q_FIRE, magic::S_THING, magic::D_INSTANT, 1), 1, 10),
        ("器を直す", Comp::new(magic::O_ADD, magic::Q_MATTER, magic::S_THING, magic::D_INSTANT, 1), 1, 10),
        ("失せ物", Comp::new(magic::O_KNOW, magic::Q_MATTER, magic::S_HOUSE, magic::D_INSTANT, 1), 1, 10),
        // "熱を下げる 0.2": the cooling song; curing a fever outright is a different, dearer thing
        ("熱を下げる", Comp::new(magic::O_REMOVE, magic::Q_WARMTH, magic::S_PERSON, magic::D_DAY, 1), 10, 40),
        ("家一軒の火事を消す", Comp::new(magic::O_REMOVE, magic::Q_FIRE, magic::S_HOUSE, magic::D_INSTANT, 2), 150, 450),
        ("死病の一人を治す", Comp::new(magic::O_ADD, magic::Q_LIFE, magic::S_PERSON, magic::D_INSTANT, 2), 500, 2000),
        ("一晩霜から守る", Comp::new(magic::O_HOLD, magic::Q_WARMTH, magic::S_PLACE, magic::D_DAY, 2), 2000, 4500),
        ("村に一度まとまった雨", Comp::new(magic::O_ADD, magic::Q_WATER, magic::S_PLACE, magic::D_DAY, 2), 20000, 45000),
        ("村の疫病を止める", Comp::new(magic::O_REMOVE, magic::Q_FEVER, magic::S_PLACE, magic::D_INSTANT, 2), 70000, 150000),
        ("日照りを一季終わらせる", Comp::new(magic::O_ADD, magic::Q_WATER, magic::S_PLACE, magic::D_SEASON, 2), 140000, 300000),
        ("一地方の天気を一季", Comp::new(magic::O_CHANGE, magic::Q_WATER, magic::S_REGION, magic::D_SEASON, 2), 10_000_000, i32::MAX),
        // the one row the law cannot meet as written: see the note below
        ("軍を焼く", Comp::new(magic::O_ADD, magic::Q_FIRE, magic::S_PLACE, magic::D_INSTANT, 3), 10000, 50000),
    ];
    for (name, c, lo, hi) in rows {
        let got = ordinary(&c);
        assert!(got >= lo && got <= hi, "{name}: {} units, wanted {}..{}", got as f64 / u as f64, lo as f64 / u as f64, hi as f64 / u as f64);
    }
    // the traveller rains on a village for about thirty
    let rain = ordinary(&Comp::new(magic::O_ADD, magic::Q_WATER, magic::S_PLACE, magic::D_DAY, 2));
    let mine = rain as i64 * mana::efficiency(4, 100) as i64 / 1000;
    assert!((2000..=4000).contains(&mine), "the traveller's rain costs {}", mine as f64 / u as f64);
}
