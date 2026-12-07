//! Soak run: `cargo run --release --example soak -- <seeds> <play years> [check]`
//! Prints the demographic metrics per seed and which bands fail.
use std::time::Instant;
use utakata_kernel::{metrics, worldgen};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let seeds: u64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(4);
    let years: i32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(200);
    let check = args.get(3).is_some();
    let mut failures = 0;
    for seed in 1..=seeds {
        let t = Instant::now();
        let mut w = worldgen::generate(seed);
        let t_new = t.elapsed();
        let start = w.play_start;
        let pre = metrics::metrics(&w, 360 * 60);
        println!("seed {seed}: new {:?}; play-start pop {} in {} settlements, {} events, {} persons", t_new, w.population(), w.settlements.len(), w.log.len(), w.persons.len());
        println!(" pre-roll (y60-150): {}", metrics::report(&pre).replace('\n', "\n  "));
        let t = Instant::now();
        let mut checked = w.log.len();
        for _ in 0..years {
            w.step(360);
            if check {
                let bad = metrics::check_invariants_since(&w, checked);
                checked = w.log.len();
                if !bad.is_empty() {
                    println!("INVARIANTS BROKEN at day {}: {:#?}", w.day, bad);
                    std::process::exit(1);
                }
            }
        }
        let m = metrics::metrics(&w, start);
        println!(" play ({} y in {:?}): {}", years, t.elapsed(), metrics::report(&m).replace('\n', "\n  "));
        let pops: Vec<String> = w.settlements.iter().map(|s| format!("{}/{}", s.residents.len(), s.capacity)).collect();
        println!("  settlements pop/capacity: {}", pops.join(" "));
        let mut per: Vec<i32> = w.households.iter().filter(|h| h.dissolved.is_none()).map(|h| h.wealth / h.members.len().max(1) as i32).collect();
        per.sort();
        let q = |p: usize| per[per.len() * p / 100];
        println!("  wealth per head percentiles: p10 {} p20 {} p40 {} p60 {} p80 {} p90 {} p97 {}", q(10), q(20), q(40), q(60), q(80), q(90), q(97));
        let bad = metrics::band_failures(&m);
        for b in &bad {
            println!("  BAND FAIL: {b}");
        }
        failures += bad.len();
    }
    println!("band failures: {failures}");
}
