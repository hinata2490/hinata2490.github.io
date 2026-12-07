//! Invariants, asserted every simulated year over several seeds and two
//! centuries of play (after the 150-year pre-roll, whose whole history is
//! checked at play start).

use utakata_kernel::ids::SettleId;
use utakata_kernel::metrics;
use utakata_kernel::model::Occupation;
use utakata_kernel::worldgen;

fn run(seed: u64, years: i32) {
    let mut w = worldgen::generate(seed);
    let bad = metrics::check_invariants(&w);
    assert!(bad.is_empty(), "seed {seed} at play start: {bad:#?}");
    let mut checked = w.log.len();
    let mut missing_before: Vec<(SettleId, Occupation)> = Vec::new();
    for year in 0..years {
        w.step(360);
        let bad = metrics::check_invariants_since(&w, checked);
        assert!(bad.is_empty(), "seed {seed}, play year {year}: {bad:#?}");
        checked = w.log.len();
        // an essential trade may be vacant for a while, never for a whole year
        let missing = metrics::missing_trades(&w);
        for m in &missing {
            assert!(!missing_before.contains(m), "seed {seed}, play year {year}: settlement {:?} has been without {:?} for over a year", m.0, m.1);
        }
        missing_before = missing;
    }
    let pop = w.population();
    assert!((2500..=8000).contains(&pop), "seed {seed}: population {pop}");
}

#[test]
fn invariants_hold_seed_1() {
    run(1, 200);
}

#[test]
fn invariants_hold_seed_2() {
    run(2, 200);
}

#[test]
fn invariants_hold_seed_3() {
    run(3, 200);
}
