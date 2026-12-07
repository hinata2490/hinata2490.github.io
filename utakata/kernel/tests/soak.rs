//! Soak bands: long unattended runs must stay demographically plausible.
//!
//! * `light_soak` (default run): 2 seeds x 100 play years after the 150-year
//!   pre-roll; all per-seed bands.
//! * `heavy_soak` (`cargo test --release -- --ignored heavy_soak --nocapture`):
//!   8 seeds x 300 play years; per-seed bands, the pooled bands (shortages per
//!   settlement-century on average, extinctions) and yearly population limits.
//!   `UTAKATA_SOAK_SEEDS` / `UTAKATA_SOAK_YEARS` override the size.

use std::time::Instant;
use utakata_kernel::metrics::{self, Metrics};
use utakata_kernel::worldgen;

fn soak(seed: u64, years: i32) -> (Metrics, Vec<String>) {
    let t = Instant::now();
    let mut w = worldgen::generate(seed);
    let t_new = t.elapsed();
    let start = w.play_start;
    let pop0 = w.population();
    let mut failures = Vec::new();
    let t = Instant::now();
    let mut t_100 = None;
    for y in 0..years {
        w.step(360);
        if y == 99 {
            t_100 = Some(t.elapsed());
        }
        let pop = w.population();
        if !(2500..=8000).contains(&pop) || pop * 100 < pop0 * 65 || pop * 100 > pop0 * 160 {
            failures.push(format!("seed {seed}: population {pop} in play year {y} (start {pop0})"));
            break;
        }
    }
    let m = metrics::metrics(&w, start);
    println!("seed {seed}: new {:?}, first 100 years {:?}, {} years {:?}; {} settlements\n  {}", t_new, t_100, years, t.elapsed(), w.settlements.len(), metrics::report(&m));
    for f in metrics::band_failures(&m) {
        failures.push(format!("seed {seed}: {f}"));
    }
    (m, failures)
}

fn run(seeds: std::ops::RangeInclusive<u64>, years: i32, pooled: bool) {
    let mut all = Vec::new();
    let mut ms = Vec::new();
    for seed in seeds {
        let (m, f) = soak(seed, years);
        ms.push(m);
        all.extend(f);
    }
    if pooled {
        all.extend(metrics::pooled_failures(&ms));
        let mean = ms.iter().map(|m| m.shortages_per_settlement_century_x100 as i64).sum::<i64>() / ms.len() as i64;
        println!("mean shortages per settlement-century (x100) over {} seeds: {mean}", ms.len());
    }
    assert!(all.is_empty(), "soak bands failed:\n{}", all.join("\n"));
}

#[test]
fn light_soak() {
    run(21..=22, 100, false);
}

#[test]
#[ignore = "heavy: 8 seeds x 300 years; run with --release -- --ignored"]
fn heavy_soak() {
    let seeds: u64 = std::env::var("UTAKATA_SOAK_SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(8);
    let years: i32 = std::env::var("UTAKATA_SOAK_YEARS").ok().and_then(|s| s.parse().ok()).unwrap_or(300);
    run(1..=seeds, years, true);
}
