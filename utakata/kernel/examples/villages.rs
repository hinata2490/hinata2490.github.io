//! Three villages' practitioners and what they have done lately; and a homecoming.
//! cargo run --release --example villages
use utakata_kernel::events::EventKind;
use utakata_kernel::ids::*;
use utakata_kernel::model::*;
use utakata_kernel::world::World;
use utakata_kernel::{folk, gift, mage, narrate as n, talk, worldgen};

fn go(w: &mut World, to: SettleId) {
    while w.player.loc != to {
        let from = w.player.loc;
        let (next, days) = w.neighbours(from).into_iter().min_by_key(|&(o, d)| (d as i32 + w.travel_days[o.ix()][to.ix()] as i32, o)).unwrap();
        w.player.travelling = Some(Travel { from, to: next, arrive_day: w.day + days as i32 });
        w.step(days as i32);
        w.player.travelling = None;
        w.player.loc = next;
        w.player.arrived = w.day;
        mage::arrive(w, next, from);
    }
}

fn main() {
    let seed: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(20261207);
    let mut w = worldgen::generate(seed);
    // three villages of different regions
    let mut picked: Vec<SettleId> = Vec::new();
    for s in w.settlements.iter().filter(|s| s.kind == SettleKind::Village && s.culture < folk::ELF_CULTURE) {
        if picked.iter().any(|&p| w.s(p).culture == s.culture) {
            continue;
        }
        if s.residents.iter().filter(|&&r| gift::practises(&w, r)).count() >= 1 {
            picked.push(s.id);
        }
    }
    for s in picked.into_iter().take(3) {
        println!("\n## {}（{:?}、{}人）", n::sname(&w, s), w.s(s).terrain, w.s(s).residents.len());
        for &r in w.s(s).residents.iter().filter(|&&r| gift::practises(&w, r)) {
            let g = gift::gift(&w, r).unwrap();
            let names: Vec<String> = g.known.iter().map(|&k| gift::working_name(&w, k)).collect();
            println!("- {}（{}）: {}", n::full_name(&w, r), gift::role_name(g.role), names.join("、"));
        }
        let mine: Vec<_> = w.log.at(s).iter().rev().map(|&e| &w.log.events[e.ix()]).filter(|e| matches!(e.kind, EventKind::Working | EventKind::Mislaid)).take(6).collect();
        for e in mine.into_iter().rev() {
            println!("  ・{}", n::render_event(&w, e));
        }
    }
    // homecoming
    let home = w.player.born_in;
    println!("\n## 帰郷: {}", n::sname(&w, home));
    go(&mut w, home);
    for (_, p) in w.player.kin.clone() {
        if !w.present(p) || w.p(p).home != home {
            continue;
        }
        let Ok(s) = talk::talk(&mut w, p) else { continue };
        println!("[{}]", n::full_name(&w, p));
        for l in &s.lines {
            println!("  {l}");
        }
        let key = if s.choices.iter().any(|c| c.0 == "home") { "home".to_string() } else { s.choices.first().map(|c| c.0.clone()).unwrap_or_default() };
        if let Ok(r) = talk::say(&mut w, &key) {
            println!("  > {key}");
            for l in &r.lines {
                println!("  {l}");
            }
        }
    }
    let recent: Vec<_> = w.log.at(home).iter().rev().map(|&e| &w.log.events[e.ix()]).filter(|e| e.kind == EventKind::Elven).take(6).collect();
    println!("\n(この里の最近のエルフの暮らし)");
    for e in recent.into_iter().rev() {
        println!("  ・{}", n::render_event(&w, e));
    }
}
