//! Probe: the court's reaction to a working beyond degree, answered one way or another.
//! cargo run --release --example courtprobe -- refuse|serve|silent
use utakata_kernel::events::EventKind;
use utakata_kernel::ids::*;
use utakata_kernel::magic;
use utakata_kernel::model::*;
use utakata_kernel::world::World;
use utakata_kernel::{court, folk, gift, mage, narrate as n, worldgen};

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

fn show(w: &World, from: usize) {
    for e in &w.log.events[from..] {
        if matches!(e.kind, EventKind::Court | EventKind::Intrigue | EventKind::Noticed) {
            println!("・[{}] {}", n::date_text(e.day), n::render_event(w, e));
        }
    }
}

fn view(w: &World) {
    for i in 0..w.player.pursuits.len() {
        let pu = &w.player.pursuits[i];
        println!("  〔{} 状態 {} 待ち {}〕", w.realms[pu.realm.ix()].name, court::STATUS[pu.status as usize], court::AWAIT[pu.awaiting as usize]);
        for l in court::view_lines(w, i) {
            println!("   {l}");
        }
        println!("   答え: {:?}", court::answers_open(w, i));
    }
}

fn main() {
    let mode = std::env::args().nth(1).unwrap_or_else(|| "refuse".into());
    let seed: u64 = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(20261207);
    let mut w = worldgen::generate(seed);
    let s = w.settlements.iter().filter(|s| s.culture < folk::ELF_CULTURE).find(|s| s.residents.iter().any(|&r| gift::gift(&w, r).map_or(false, |g| g.sight >= 45 && g.role != gift::R_PUPIL))).map(|s| s.id).unwrap();
    go(&mut w, s);
    w.step(2);
    let mark = w.log.events.len();
    let big = Comp::new(magic::O_ADD, magic::Q_GROWTH, magic::S_PLACE, magic::D_LASTING, 2);
    let _ = magic::cast(&mut w, big, magic::Args::default(), magic::How { venue: 2, slot: 1, ..Default::default() });
    let mut shown = mark;
    for month in 0..(4 * 12) {
        w.step(30);
        if mode != "serve" && month % 2 == 1 && month < 8 {
            let r = magic::cast(&mut w, Comp::new(magic::O_ADD, magic::Q_GROWTH, magic::S_HOUSE, magic::D_SEASON, 2), magic::Args::default(), magic::How { venue: 2, slot: 1, ..Default::default() });
            println!("  (旅人はまた術を使った: {:?})", r.as_ref().map(|x| n::render_event(&w, &w.log.events[x.event.ix()])).map_err(|e| e.clone()));
        }
        show(&w, shown);
        shown = w.log.events.len();
        let open: Vec<(usize, RealmId, Vec<&str>, u8)> = (0..w.player.pursuits.len()).map(|i| (i, w.player.pursuits[i].realm, court::answers_open(&w, i), w.player.pursuits[i].awaiting)).collect();
        for (i, r, ans, awaiting) in open {
            if ans.is_empty() || (awaiting == 0 && mode != "serve") {
                continue;
            }
            let key = match mode.as_str() {
                "serve" => ["serve", "go", "accept"].into_iter().find(|k| ans.contains(k)),
                "refuse" => ["refuse"].into_iter().find(|k| ans.contains(k)),
                "stall" => ["stall", "refuse"].into_iter().find(|k| ans.contains(k)),
                "lie" => ["lie", "refuse"].into_iter().find(|k| ans.contains(k)),
                "bargain" => ["bargain", "go", "accept"].into_iter().find(|k| ans.contains(k)),
                "threaten" => ["threaten"].into_iter().find(|k| ans.contains(k)),
                _ => None,
            };
            if let Some(k) = key {
                println!("  〔{} 状態 {} 待ち {}〕", w.realms[r.ix()].name, court::STATUS[w.player.pursuits[i].status as usize], court::AWAIT[awaiting as usize]);
                for l in court::view_lines(&w, i) {
                    println!("   {l}");
                }
                println!("   答えられること: {:?}", ans);
                println!(">> {k}");
                match court::answer(&mut w, r, k) {
                    Ok(lines) => lines.iter().for_each(|l| println!("   「{l}」")),
                    Err(e) => println!("   (拒まれた: {e})"),
                }
                show(&w, shown);
                shown = w.log.events.len();
                if k == "go" {
                    let cap = w.realms[r.ix()].capital;
                    go(&mut w, cap);
                    show(&w, shown);
                    shown = w.log.events.len();
                }
                break;
            }
        }
        if w.log.events[mark..].iter().any(|e| e.kind == EventKind::Court && e.a == 4) && mode == "trace" {
            break;
        }
    }
    println!("\n== 最後に");
    view(&w);
}
