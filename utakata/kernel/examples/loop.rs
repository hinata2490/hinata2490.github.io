//! Play the loop for one seed and print what the player sees.
//! cargo run --release --example loop -- [open|hidden|idle|calamity|matter|forget] [seed]
use utakata_kernel::ids::*;
use utakata_kernel::model::*;
use utakata_kernel::world::World;
use utakata_kernel::{mage, magic, narrate as n, scene, talk};

fn show_scene(w: &World, title: &str) {
    let s = scene::scene(w, w.player.loc);
    println!("\n=== {title}: {} {} ({}) ===", s.date, s.name, s.slot);
    println!("{}", s.sky);
    println!("{}", s.feel);
    println!("{}", s.land);
    if let Some(t) = &s.trouble {
        println!("[困りごと] {}", t.word);
    }
    if let Some(r) = &s.remembrance {
        println!("[今日は] {r}");
    }
    for i in s.today.iter().take(6) {
        println!("・今日: {}", i.text);
    }
    for i in s.ongoing.iter().take(4) {
        println!("・続いていること: {}", i.text);
    }
    for i in s.recent.iter().take(5) {
        println!("・近ごろ: {}", i.text);
    }
    for p in s.people.iter().take(4) {
        println!("・人: {}", p.line);
    }
    for a in &s.approach {
        println!("[話しかけてきそうな人] {} ({})", a.name, a.scene);
    }
    for r in s.about_you.iter().take(6) {
        println!("[あなたを覚えている] {} 名:{:?} {}年前 regard {} awe {} fear {}", r.name, r.knew_as, r.years, r.regard, r.awe, r.fear);
    }
}

fn converse(w: &mut World, p: PersonId, prefer: &[&str]) {
    let Ok(s) = talk::talk(w, p) else { return };
    println!("\n--- {}と話す（{}）---", n::full_name(w, p), s.scene);
    for l in &s.lines {
        println!("{l}");
    }
    let mut cur = s;
    let mut guard = 0;
    while !cur.ended && guard < 4 {
        guard += 1;
        for c in &cur.choices {
            println!("  > [{}] {}", c.0, c.1);
        }
        let pick = prefer.iter().find(|k| cur.choices.iter().any(|c| c.0 == **k)).map(|k| k.to_string()).or_else(|| cur.choices.first().map(|c| c.0.clone()));
        let Some(k) = pick else { break };
        let text = cur.choices.iter().find(|c| c.0 == k).map(|c| c.1.clone()).unwrap_or_default();
        println!("あなた「{text}」");
        cur = match talk::say(w, &k) {
            Ok(x) => x,
            Err(e) => {
                println!("(err {e})");
                break;
            }
        };
        for l in &cur.lines {
            println!("{l}");
        }
        if let Some(o) = &cur.offer {
            println!("  (思いついた術: {})", magic::comp_words(o));
        }
    }
}

fn lore_here(w: &World, limit: usize) {
    let here = w.player.loc;
    let mut ls: Vec<&Lore> = w.s(here).lore.iter().collect();
    ls.sort_by_key(|l| (std::cmp::Reverse(l.strength), l.event));
    println!("\n--- {}で語られていること ---", n::sname(w, here));
    for l in ls.iter().filter(|l| w.log.events[l.event.ix()].kind == utakata_kernel::events::EventKind::Deed).chain(ls.iter().filter(|l| w.log.events[l.event.ix()].kind != utakata_kernel::events::EventKind::Deed)).take(limit) {
        let (t, truth) = n::lore_text(w, here, l, w.day);
        println!("・{t}");
        if let Some(tr) = truth {
            println!("    （本当は：{tr}）");
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mode = args.get(1).map(|s| s.as_str()).unwrap_or("open").to_string();
    let seed: u64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(20261207);
    let mut w = utakata_kernel::worldgen::generate(seed);
    let home = w.player.loc;
    println!("あなたは{}。", mage::persona_label(&w, 0));
    show_scene(&w, "着いた日");
    let tr = mage::trouble(&w, home);
    // two conversations
    let ap: Vec<PersonId> = talk::approaches(&w).into_iter().map(|x| x.0).collect();
    let mut talked = 0;
    for p in ap.iter().copied() {
        if talked >= 2 {
            break;
        }
        converse(&mut w, p, &["name", "ask", "promise_help", "respect", "ask_old"]);
        talked += 1;
    }
    if talked < 2 {
        let others: Vec<PersonId> = w.s(home).residents.iter().copied().filter(|&r| w.p(r).age_on(w.day) >= 20).take(2).collect();
        for p in others {
            converse(&mut w, p, &["ask_place", "help"]);
        }
    }
    let answer = tr.as_ref().and_then(|t| t.answer);
    println!("\n[困りごと: {:?} / 思いつく術: {:?}]", tr.as_ref().map(|t| mage::trouble_word(t.kind)), answer.map(|c| magic::comp_words(&c)));
    let target = w.s(home).residents.iter().copied().find(|&r| w.p(r).memo.is_some()).unwrap_or(w.s(home).residents[0]);
    let act = |w: &mut World, c: Comp, a: magic::Args, how: magic::How| {
        let x = magic::expect(w, &c, &a);
        println!("\n[見込み] {} — {} 気:{}", magic::comp_words(&c), x.effects.as_ref().map(|e| magic::effect_text(w, e)).unwrap_or_default(), x.cost);
        let r = magic::cast(w, c, a, how).unwrap();
        let ev = &w.log.events[r.event.ix()];
        println!("[結果] {} / {}", r.outcome.key(), n::render_event(w, ev));
        println!("[覚え書き] {}", magic::observation_text(w, w.player.notebook.last().unwrap()));
        let names: Vec<String> = ev.witnesses.iter().take(3).map(|&q| n::person_ref(w, q, n::RefStyle::Trade, w.day)).collect();
        let more = ev.witnesses.len().saturating_sub(3);
        println!("[見た者] {}{}", names.join("、"), if more > 0 { format!("ほか{more}人") } else { String::new() });
        r
    };
    match mode.as_str() {
        "open" | "hidden" | "forget" => {
            if let Some(c) = answer {
                let how = if mode != "hidden" { magic::How { venue: 0, slot: 1, ..Default::default() } } else { magic::How { venue: 5, slot: 3, ..Default::default() } };
                act(&mut w, c, magic::Args { target, ..Default::default() }, how);
            }
        }
        "calamity" => {
            let c = Comp::new(magic::O_REMOVE, magic::Q_GROUND, magic::S_PLACE, magic::D_INSTANT, 3).share(30);
            act(&mut w, c, magic::Args::default(), magic::How { venue: 5, slot: 3, ..Default::default() });
        }
        "matter" => {
            // a soft, heavy, yellow metal nothing rusts — first the understanding it needs
            let r = magic::study(&mut w, magic::Q_MATTER, 45).unwrap();
            for &i in r.observations.iter() {
                println!("[研究] {}", magic::observation_text(&w, &w.player.notebook[i]));
            }
            let r = magic::study(&mut w, magic::T_PRECISION, 40).unwrap();
            for &i in r.observations.iter() {
                println!("[研究] {}", magic::observation_text(&w, &w.player.notebook[i]));
            }
            let target = w.s(home).residents.iter().copied().find(|&r| w.p(r).memo.is_some() && w.present(r)).unwrap_or(w.s(home).residents[0]);
            let c = Comp::new(magic::O_CHANGE, magic::Q_MATTER, magic::S_HOUSE, magic::D_LASTING, 2);
            let args = magic::Args { target, props: Some([95, 25, 90, 4, 55, 100, 85, 0]), ..Default::default() };
            act(&mut w, c, args.clone(), magic::How { venue: 1, slot: 2, ..Default::default() });
            // it came apart: go back to the books, longer, and try again
            if w.substances.len() <= magic::NATURAL.len() {
                for (t, d) in [(magic::Q_MATTER, 90), (magic::T_PRECISION, 60)] {
                    let r = magic::study(&mut w, t, d).unwrap();
                    if let Some(&i) = r.observations.last() {
                        println!("[研究] {}", magic::observation_text(&w, &w.player.notebook[i]));
                    }
                }
                act(&mut w, c, args, magic::How { venue: 1, slot: 3, ..Default::default() });
            }
        }
        _ => println!("\n（何もしなかった）"),
    }
    // the week after
    // the days after (for one who did nothing, long enough for the promise to be remembered)
    let after = if mode == "idle" { 12 } else { 7 };
    w.step(after);
    w.player.slot = 0;
    show_scene(&w, if after == 7 { "一週間後" } else { "十二日後" });
    let ap: Vec<PersonId> = talk::approaches(&w).into_iter().map(|x| x.0).collect();
    for p in ap.into_iter().take(2) {
        converse(&mut w, p, &["glad", "hush", "let_be", "comfort", "listen", "sorry"]);
    }
    if let Some(&p) = w.s(home).residents.iter().find(|&&r| w.p(r).age_on(w.day) >= 16 && talk::scene_for(&w, r).is_none()) {
        println!("\n（すれ違う人）{}", talk::small_talk(&w, p));
    }
    if mode == "forget" {
        // seen at it by half the village: take the memory back, the whole place at once
        let c = Comp::new(magic::O_REMOVE, magic::Q_MEMORY, magic::S_PLACE, magic::D_LASTING, 2);
        let r = act(&mut w, c, magic::Args::default(), magic::How { venue: 5, slot: 3, ..Default::default() });
        if r.outcome != magic::Outcome::Took {
            // rest until the well inside fills again, change one thing, and try once more: not for good, for a season
            w.step(15);
            let c = Comp::new(magic::O_REMOVE, magic::Q_MEMORY, magic::S_PLACE, magic::D_SEASON, 2);
            act(&mut w, c, magic::Args::default(), magic::How { venue: 5, slot: 3, ..Default::default() });
        }
        w.step(3);
        show_scene(&w, "三日後");
        lore_here(&w, 3);
    }
    if mode == "matter" {
        w.step(360);
        println!("\n--- それからの一年 ---");
        for e in w.log.events.iter().filter(|e| e.kind == utakata_kernel::events::EventKind::Matter) {
            println!("・{}", n::render_event(&w, e));
        }
    }
    // farewell and away
    if let Some(&p) = w.s(home).residents.iter().find(|&&r| talk::scene_for(&w, r).map_or(false, |(s, _)| s.id == "farewell")) {
        converse(&mut w, p, &["promise"]);
    }
    let away = w.neighbours(home)[0].0;
    w.player.travelling = Some(Travel { from: home, to: away, arrive_day: w.day + 2 });
    w.step(2);
    w.player.travelling = None;
    w.player.loc = away;
    mage::arrive(&mut w, away, home);
    w.step(360 * 30);
    w.player.travelling = Some(Travel { from: away, to: home, arrive_day: w.day + 2 });
    w.step(2);
    w.player.travelling = None;
    w.player.loc = home;
    mage::arrive(&mut w, home, away);
    show_scene(&w, "三十年後に戻る");
    lore_here(&w, 6);
    let ap: Vec<PersonId> = talk::approaches(&w).into_iter().map(|x| x.0).collect();
    let mut n_talk = 0;
    for p in ap.into_iter().take(3) {
        converse(&mut w, p, &["admit", "listen", "more", "ask_since", "comfort"]);
        n_talk += 1;
    }
    if n_talk < 2 {
        let p = w.s(home).residents.iter().copied().find(|&r| w.p(r).age_on(w.day) >= 30).unwrap();
        converse(&mut w, p, &["ask_place"]);
    }
    let graves = w.s(home).graves.len();
    println!("\n[墓地には {graves} の墓]");
}
