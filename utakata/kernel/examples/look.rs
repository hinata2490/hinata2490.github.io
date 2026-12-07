//! Read the world: `cargo run --release --example look -- <seed> [what] [settlement]`
//! what = chronicle | bios | scenes | all (default all).
//! Prints ten years of one settlement's chronicle, five biographies and a
//! week of scenes on consecutive days — for reading the Japanese critically.
use utakata_kernel::ids::{PersonId, SettleId};
use utakata_kernel::rng::Rng;
use utakata_kernel::time::year_of;
use utakata_kernel::{narrate, scene, worldgen};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let seed: u64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(1);
    let what = args.get(2).map(|s| s.as_str()).unwrap_or("all").to_string();
    let mut w = worldgen::generate(seed);
    let s = args.get(3).and_then(|s| s.parse::<usize>().ok()).map(SettleId::from_ix).unwrap_or(w.player.loc);
    let start = w.day;
    let min_sig: u8 = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(1);
    if what == "scenes" || what == "all" {
        w.step(100);
        for _ in 0..7 {
            w.step(1);
            let sc = scene::scene(&w, s);
            println!("\n===== {} {}（{}） =====", sc.date, sc.name, sc.season);
            println!("{}\n{}", sc.sky, sc.feel);
            println!("-- 今日 --");
            for i in &sc.today { println!("  {}", i.text); }
            println!("-- いま --");
            for i in &sc.ongoing { println!("  [{}] {}", i.kind, i.text); }
            println!("-- このごろ --");
            for i in &sc.recent { println!("  {}", i.text); }
            println!("-- これから --");
            for c in &sc.upcoming { println!("  {}（{}）{}", c.date, c.in_days, c.text); }
            println!("-- 見かけた人 --");
            for i in &sc.heard { println!("  [聞こえてきた] {}", i.text); }
            for p in &sc.people { println!("  {}（{}）[{}]: {}", p.label, p.age, p.kind, p.line); }
            println!("  (items: {})", sc.notable_count);
        }
        let news = scene::news_between(&w, s, w.day - 60, w.day);
        println!("\n-- この六十日に耳に入ったこと（{}件）--", news.len());
        for x in news.iter().filter(|x| !x.local).take(16) { println!("  [{}日遅れ] {}", x.heard - x.day, x.text); }
        let (total, graves) = scene::graveyard(&w, s, 0, 6);
        println!("\n-- 墓地（{}基）--", total);
        for g in graves { println!("  {}（{}、享年{}）{}", g.name, g.years, g.age, g.epitaph); }
    }
    if what == "lore" {
        w.step(360 * args.get(4).and_then(|s| s.parse::<i32>().ok()).unwrap_or(0));
        println!("\n=== {} が語ること（{}）===", narrate::sname_long(&w, s), narrate::date_text(w.day));
        let mut ls: Vec<_> = w.s(s).lore.iter().collect();
        ls.sort_by_key(|l| (std::cmp::Reverse(l.stage), std::cmp::Reverse(l.strength), l.event));
        for l in ls {
            let ev = w.log.get(l.event).unwrap();
            let (text, truth) = narrate::lore_text(&w, s, l, w.day);
            println!("[{:?} {:>3} {:?} hops{}] 〈{}〉 {}", l.stage, l.strength, l.var.op, l.hops, narrate::age_label(&w, s, ev.day, w.day), text);
            if let Some(t) = truth { println!("        ほんとうは: {t}"); }
        }
        return;
    }
    if what == "ties" {
        w.step(360 * args.get(4).and_then(|s| s.parse::<i32>().ok()).unwrap_or(0));
        let mut shown = 0;
        for &r in &w.s(s).residents {
            let p = w.p(r);
            let feud = p.ties.iter().any(|t| utakata_kernel::mind::mods_sum(&w, r, t.who) <= -30);
            let friend = p.ties.iter().any(|t| utakata_kernel::mind::mods_sum(&w, r, t.who) >= 30 && !w.is_kin(r, t.who));
            if !(feud && friend) || w.age(r) < 35 { continue; }
            println!("\n--- {}（{}） ---", narrate::person_ref(&w, r, narrate::RefStyle::Trade, w.day), w.age(r));
            for t in narrate::ties_text(&w, r, 6) {
                println!("  ◇ {}：{} ── {}", narrate::full_name(&w, t.who), t.feeling, t.because);
            }
            for line in narrate::biography(&w, r) { println!("{line}"); }
            shown += 1;
            if shown >= 4 { break; }
        }
        return;
    }
    if what == "chronicle" || what == "all" {
        w.step(360 * 10);
        println!("\n=== {} の十年 ===", narrate::sname_long(&w, s));
        let mut year = -1;
        for &e in w.log.at(s) {
            let ev = w.log.get(e).unwrap();
            if ev.day > start && ev.sig >= min_sig {
                if year_of(ev.day) != year {
                    year = year_of(ev.day);
                    println!("【{}】", narrate::year_text(ev.day));
                }
                println!("[{}] {}、{}", ev.sig, narrate::month_day_text(ev.day), narrate::render_event_with(&w, ev, false));
            }
        }
    }
    if what == "bios" || what == "all" {
        w.step(360 * 50);
        println!("\n=== 伝記 ===");
        let mut rng = Rng::keyed(seed, 0, 0, 9999);
        let mut shown = 0;
        while shown < 6 {
            let id = PersonId::from_ix(rng.below(w.persons.len() as u32) as usize);
            let p = w.p(id);
            // the first three: lives that have ended after forty; then anyone with a story
            let old_dead = p.died.map_or(false, |d| p.age_on(d) >= 40 && d > start);
            if (shown < 3 && !old_dead) || p.born < start - 360 * 40 || p.life.len() < 8 { continue; }
            println!("\n--- {} ---", narrate::full_name(&w, id));
            for line in narrate::biography(&w, id) { println!("{line}"); }
            if p.died.is_some() { println!("  墓碑: {}", narrate::epitaph(&w, id)); }
            shown += 1;
        }
    }
}
