//! Numbers behind M1b: `cargo run --release --example probe -- <seed> [play years]`
//! Counts of every event kind (pre-roll / play), why-counts of opinion
//! modifiers, retelling operators, the decisions ties took part in, lore
//! sizes by stage, and how much a day's scene holds by settlement size.
use utakata_kernel::events::EventKind;
use utakata_kernel::ids::SettleId;
use utakata_kernel::model::{Stage, VarOp, Why};
use utakata_kernel::{scene, worldgen};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let seed: u64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(1);
    let years: i32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(100);
    let mut w = worldgen::generate(seed);
    let start = w.day;
    let pre_tally = w.tally.clone();
    // one year of scenes, every 6th day
    let mut rich = vec![(0u32, 0u32, 0u32, 0u32); w.settlements.len()]; // days, items, days>=5, people lines
    for _ in 0..60 {
        w.step(6);
        for (i, r) in rich.iter_mut().enumerate() {
            let sc = scene::scene(&w, SettleId::from_ix(i));
            let n = sc.notable_count as u32;
            r.0 += 1;
            r.1 += n;
            r.2 += (n >= 5) as u32;
            r.3 += sc.people.iter().filter(|p| p.kind != "routine").count() as u32;
        }
    }
    println!("scene richness over the first play year (sampled every 6th day):");
    for (i, r) in rich.iter().enumerate() {
        let st = &w.settlements[i];
        println!("  {:>2} pop {:>4}: non-routine {:.1}/day, days with >=5: {}/{}; real people lines {:.1}/day", i, st.residents.len(), r.1 as f64 / r.0 as f64, r.2, r.0, r.3 as f64 / r.0 as f64);
    }
    w.step((years - 1).max(0) * 360);
    println!("events: {} pre-roll, {} play ({} years)", w.log.events.iter().filter(|e| e.day <= start).count(), w.log.events.iter().filter(|e| e.day > start).count(), years);
    for k in EventKind::ALL {
        let pre = w.log.events.iter().filter(|e| e.kind == k && e.day <= start).count();
        let play: Vec<_> = w.log.events.iter().filter(|e| e.kind == k && e.day > start).collect();
        let sig = |s: u8| play.iter().filter(|e| e.sig == s).count();
        println!("  {:<24} pre {:>7} play {:>7}  sig0-5: {} {} {} {} {} {}", format!("{k:?}"), pre, play.len(), sig(0), sig(1), sig(2), sig(3), sig(4), sig(5));
    }
    println!("why (all / play): ");
    for (i, y) in Why::ALL.iter().enumerate() {
        println!("  {:<14} {:>7} {:>7}", format!("{y:?}"), w.tally.why[i], w.tally.why[i] - pre_tally.why[i]);
    }
    println!("retelling operators (all / play):");
    for (i, o) in VarOp::ALL.iter().enumerate() {
        println!("  {:<12} {:>6} {:>6}", format!("{o:?}"), w.tally.ops[i], w.tally.ops[i] - pre_tally.ops[i]);
    }
    let t = &w.tally;
    println!("courtships [asked, betrothed]: at odds {:?}, good terms {:?}, neutral {:?}; called off over a feud {}", t.courtships[0], t.courtships[1], t.courtships[2], t.called_off);
    println!("helpers: {} picks, {} already warm ({}‰); candidates {} of which warm {} ({}‰)", t.help_picks, t.help_warm, t.help_warm as u64 * 1000 / t.help_picks.max(1) as u64, t.help_cands, t.help_cands_warm, t.help_cands_warm as u64 * 1000 / t.help_cands.max(1) as u64);
    for st in &w.settlements {
        let n = |s: Stage| st.lore.iter().filter(|l| l.stage == s).count();
        let varied = st.lore.iter().filter(|l| l.var.op != VarOp::None).count();
        let foreign = st.lore.iter().filter(|l| l.from.is_some()).count();
        println!("  lore {:>2} pop {:>4}: {} living, {} hearsay, {} legend; {} varied, {} from elsewhere", st.id.0, st.residents.len(), n(Stage::Living), n(Stage::Hearsay), n(Stage::Legend), varied, foreign);
    }
    let ties: usize = w.persons.iter().filter(|p| p.present()).map(|p| p.ties.len()).sum();
    let with: usize = w.persons.iter().filter(|p| p.present() && !p.ties.is_empty()).count();
    let bynames = w.persons.iter().filter(|p| p.present() && !p.byname.is_empty()).count();
    println!("living {}: {} have ties ({} ties in all); {} carry a by-name", w.population(), with, ties, bynames);
}
