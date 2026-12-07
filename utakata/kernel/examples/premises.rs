//! World premises: mages as people, elves, powers, mana. Prints a census and transcripts.
//! cargo run --release --example premises -- [census|skip|story] [seed]
use utakata_kernel::events::EventKind;
use utakata_kernel::ids::*;
use utakata_kernel::model::*;
use utakata_kernel::world::World;
use utakata_kernel::{api, dwell, gift, mage, magic, mana, narrate as n, powers, scene, talk, worldgen};

fn census(w: &World) {
    let elves = w.persons.iter().filter(|p| p.present() && p.folk == 1).count();
    let gifted = w.persons.iter().filter(|p| p.present() && p.gift.is_some()).count();
    println!("day {} pop {} elves {} gifted {}", w.day, w.persons.iter().filter(|p| p.present()).count(), elves, gifted);
    let mut kinds = std::collections::BTreeMap::new();
    for e in &w.log.events {
        if matches!(e.kind, EventKind::Working | EventKind::Learned | EventKind::Lost | EventKind::Pupil | EventKind::LandThin | EventKind::SpringHurt | EventKind::Prayer | EventKind::Festival | EventKind::Court | EventKind::Noticed) {
            *kinds.entry(format!("{:?}", e.kind)).or_insert(0) += 1;
        }
    }
    println!("{kinds:?}");
    let ans = w.log.events.iter().filter(|e| e.kind == EventKind::Prayer && e.b & 1 == 1).count();
    println!("prayers answered {ans}");
    let mut outs = [0; 8];
    for e in w.log.events.iter().filter(|e| e.kind == EventKind::Working) {
        outs[(e.b & 7) as usize] += 1;
    }
    println!("working outcomes (took,nothing,dispersed,faltered,collapsed,spilled,rebound): {outs:?}");
    // grave illness: died with and without a healer's working that held
    let (mut tended, mut tended_died, mut alone, mut alone_died) = (0, 0, 0, 0);
    for e in w.log.events.iter().filter(|e| e.kind == EventKind::FellIll && e.a >= 3) {
        let p = w.p(e.actor);
        let worked = p.life.iter().any(|&x| { let v = &w.log.events[x.ix()]; v.kind == EventKind::Working && v.patient == e.actor && v.causes[0] == e.id && v.b & 7 == 0 });
        let died = p.life.iter().any(|&x| { let v = &w.log.events[x.ix()]; v.kind == EventKind::Died && v.causes[0] == e.id });
        if worked { tended += 1; tended_died += died as i32; } else { alone += 1; alone_died += died as i32; }
    }
    println!("grave illness: tended {tended} died {tended_died} ({}‰) / untended {alone} died {alone_died} ({}‰)", tended_died * 1000 / tended.max(1), alone_died * 1000 / alone.max(1));
    for s in &w.settlements {
        let pr: Vec<String> = gift::practitioners(w, s.id).iter().take(6).map(|&p| format!("{}({})", n::person_ref(w, p, n::RefStyle::Trade, w.day), gift::gift(w, p).map_or("", |g| gift::role_name(g.role)))).collect();
        println!("{} land{} fill{} mana {} | {}", n::sname(w, s.id), s.land, mana::fill(w, s.id), mana::units_text(s.mana), pr.join(" "));
    }
    for (i, k) in w.workings.iter().enumerate() {
        println!("working {i} {} knowers {} lost {}", k.name, gift::knowers(w, i as u16).len(), k.lost);
    }
}

/// Walk to a settlement along the roads (a hop at a time), as `travel` does.
fn go(w: &mut World, to: SettleId) {
    while w.player.loc != to {
        let from = w.player.loc;
        // next hop on a shortest path
        let (next, days) = w.neighbours(from).into_iter().min_by_key(|&(o, d)| (d as i32 + w.travel_days[o.ix()][to.ix()] as i32, o)).unwrap();
        let left = w.day;
        w.player.travelling = Some(Travel { from, to: next, arrive_day: left + days as i32 });
        w.step(days as i32);
        w.player.travelling = None;
        w.player.loc = next;
        w.player.arrived = w.day;
        mage::arrive(w, next, from);
        println!("（{}から{}へ、{}日の道のり）", n::sname(w, from), n::sname(w, next), days);
    }
}

fn show(w: &World, title: &str) {
    let s = scene::scene(w, w.player.loc);
    println!("\n=== {title}: {} {} ===", s.date, s.name);
    println!("{}", s.sky);
    println!("{}", s.feel);
    println!("{}", s.land);
    if let Some(sh) = &s.shrine {
        println!("[祠] {sh}");
    }
    if !s.mages.is_empty() {
        println!("[術を使う人] {}", s.mages.iter().map(|m| format!("{}（{}）", m.name, m.role)).collect::<Vec<_>>().join("、"));
    }
    if let Some(t) = &s.trouble {
        println!("[困りごと] {}", t.word);
    }
    for i in s.today.iter().take(5) {
        println!("・今日: {}", i.text);
    }
    for i in s.recent.iter().take(5) {
        println!("・近ごろ: {}", i.text);
    }
    for a in &s.approach {
        println!("[話しかけてきそうな人] {} ({})", a.name, a.scene);
    }
}

fn converse(w: &mut World, p: PersonId, prefer: &[&str]) -> Option<Comp> {
    let Ok(s) = talk::talk(w, p) else { return None };
    println!("\n--- {}と話す（{}）---", n::full_name(w, p), s.scene);
    for l in &s.lines {
        println!("{l}");
    }
    let mut cur = s;
    let mut offer = None;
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
        if cur.offer.is_some() {
            offer = cur.offer;
        }
    }
    offer
}

fn cast(w: &mut World, c: Comp, target: PersonId, how: magic::How) -> EventId {
    let r = magic::cast(w, c, magic::Args { target, ..Default::default() }, how).unwrap();
    let ev = w.log.events[r.event.ix()].clone();
    println!("[術] {} → {}", magic::comp_words(&c), n::render_event(w, &ev));
    println!("[覚え書き] {}", magic::observation_text(w, w.player.notebook.last().unwrap()));
    let names: Vec<String> = ev.witnesses.iter().take(3).map(|&q| n::person_ref(w, q, n::RefStyle::Trade, w.day)).collect();
    let more = ev.witnesses.len().saturating_sub(3);
    if !names.is_empty() {
        println!("[見た者] {}{}", names.join("、"), if more > 0 { format!("ほか{more}人") } else { String::new() });
    }
    println!("[気] 身の内 {} / 土地 {}（汲んだ {}）", mana::units_text(w.player.mana), mana::units_text(w.s(w.player.loc).mana), mana::units_text(r.land_drawn));
    r.event
}

/// Events since `from` that concern the traveller or the world's magic, here or anywhere.
fn events_since(w: &World, from: usize, kinds: &[EventKind], limit: usize) {
    for e in w.log.events[from..].iter().filter(|e| kinds.contains(&e.kind)).take(limit) {
        println!("・[{}年] {}", utakata_kernel::time::year_of(e.day), n::render_event(w, e));
    }
}

fn story(mut w: World) {
    let start = w.player.loc;
    println!("あなたは{}。{}の生まれのエルフで、{}年を生きてきた。", mage::persona_label(&w, 0), n::sname(&w, w.player.born_in), (w.day - w.player.born) / 360);
    for &(r, p) in &w.player.kin {
        println!("  身内: {}（{}、{}）", n::full_name(&w, p), utakata_kernel::folk::KIN_ROLES[r as usize], n::sname(&w, w.p(p).home));
    }
    show(&w, "旅の始まり");

    // 1. a village with its own healer, and a house where the healer tried
    println!("\n##### 1. 治し手のいる村");
    let villages: Vec<SettleId> = w.settlements.iter().filter(|s| s.kind == SettleKind::Village && gift::healer_of(&w, s.id).map_or(false, |h| gift::gift(&w, h).map_or(false, |g| g.role == gift::R_HEALER))).map(|s| s.id).collect();
    let target = *villages.iter().min_by_key(|&&s| (w.travel_days[start.ix()][s.ix()], s)).unwrap();
    go(&mut w, target);
    show(&w, "着いた日");
    let healer = gift::healer_of(&w, target).unwrap();
    println!("（この村の治し手: {}。知っている術: {}）", n::full_name(&w, healer), gift::gift(&w, healer).unwrap().known.iter().map(|&k| gift::working_name(&w, k)).collect::<Vec<_>>().join("、"));
    // wait in the village until a house has someone the healer could not mend
    let mut found = None;
    for _ in 0..400 {
        let cand = w.s(target).residents.iter().copied().filter(|&p| w.p(p).age_on(w.day) >= 18).find(|&p| talk::scene_for(&w, p).map_or(false, |(s, c)| s.id == "sick_house" || (s.id == "plea" && c.ev.is_some())));
        if let Some(p) = cand {
            found = Some(p);
            break;
        }
        w.step(1);
    }
    if let Some(p) = found {
        show(&w, "ある日");
        let mine: Vec<&utakata_kernel::events::Event> = w.log.at(target).iter().rev().map(|&e| &w.log.events[e.ix()]).filter(|e| e.kind == EventKind::Working).take(3).collect();
        for e in mine.into_iter().rev() {
            println!("・[{}年] {}", utakata_kernel::time::year_of(e.day), n::render_event(&w, e));
        }
        if let Some(c) = converse(&mut w, p, &["treat"]) {
            let sick = w.h(w.p(p).household).members.iter().copied().find(|&m| matches!(w.p(m).health, Health::Ill { .. })).unwrap_or(PersonId::NONE);
            cast(&mut w, c, sick, magic::How { venue: 0, slot: 1, hide: 1, ..Default::default() });
        }
    }
    // 2. a peer notices
    println!("\n##### 2. 同業者の目");
    let mark = w.log.events.len();
    let big = Comp::new(magic::O_ADD, magic::Q_GROWTH, magic::S_PLACE, magic::D_LASTING, 2);
    cast(&mut w, big, PersonId::NONE, magic::How { venue: 2, slot: 1, ..Default::default() });
    events_since(&w, mark, &[EventKind::Noticed, EventKind::Learned], 4);
    for e in w.log.events[mark..].iter().filter(|e| e.kind == EventKind::Noticed) {
        let g = gift::gift(&w, e.actor).unwrap();
        println!("（作り手用: {} 役 {} 見る力 {} 才 {}）", n::full_name(&w, e.actor), gift::role_name(g.role), g.sight, g.talent);
    }
    let peer = w.log.events[mark..].iter().find(|e| e.kind == EventKind::Noticed).map(|e| e.actor);
    if let Some(q) = peer {
        w.step(1);
        converse(&mut w, q, &["told", "vessel"]);
    }
    // the courts, over the next two years
    let mark2 = w.log.events.len();
    for _ in 0..24 {
        w.step(30);
    }
    events_since(&w, mark2, &[EventKind::Court, EventKind::Intrigue], 14);
    for i in 0..w.player.pursuits.len() {
        let pu = w.player.pursuits[i];
        println!("（{}: {} / 待ち {}）", w.realms[pu.realm.ix()].name, utakata_kernel::court::STATUS[pu.status as usize], utakata_kernel::court::AWAIT[pu.awaiting as usize]);
        for l in utakata_kernel::court::view_lines(&w, i) {
            println!("　{l}");
        }
    }

    // 3. prayer
    println!("\n##### 3. 祈り");
    // at this village's shrine, for what this village needs
    let here = w.player.loc;
    let r = powers::pray(&mut w, mage::PLAYER, here, 0, PersonId::NONE, EventId::NONE);
    println!("・{}", n::render_event(&w, &w.log.events[r.event.ix()]));
    if let Some(k) = powers::power_at(&w, here) {
        let pw = &w.powers[k as usize];
        println!("（作り手用: {}の領分は「{}」、気性 {}。雨はその領分の外）", pw.name, powers::DOMAINS[pw.domain as usize].1, powers::TEMPERS[pw.temper as usize].1);
    }
    // at the nearest shrine of healing, for someone gravely ill there
    let heal_seat = w.powers.iter().filter(|p| p.domain == powers::D_HEALING).map(|p| p.seat).min_by_key(|&s| (w.travel_days[here.ix()][s.ix()], s));
    if let Some(seat) = heal_seat {
        go(&mut w, seat);
        for _ in 0..200 {
            if w.s(seat).residents.iter().any(|&m| matches!(w.p(m).health, Health::Ill { severity: 2..=3, .. })) {
                break;
            }
            w.step(1);
        }
        let sick = w.s(seat).residents.iter().copied().find(|&m| matches!(w.p(m).health, Health::Ill { severity: 2..=3, .. })).unwrap_or(PersonId::NONE);
        // a week's vigil is one happening, with a shape: how long it was kept, and when (if ever) it was answered
        let r = powers::vigil(&mut w, mage::PLAYER, seat, 3, sick, EventId::NONE, 8);
        println!("・{}", n::render_event(&w, &w.log.events[r.event.ix()]));
        let k = powers::power_at(&w, seat).unwrap();
        let pw = &w.powers[k as usize];
        println!("（作り手用: {} 気性 {} 蓄え {} 使える {} 上から抑えられている {}）", pw.name, powers::TEMPERS[pw.temper as usize].1, mana::units_text(pw.store), mana::units_text(powers::strength(&w, k)), pw.held_until >= w.day);
        if let Some(keeper) = w.s(seat).residents.iter().copied().find(|&p| talk::scene_for(&w, p).map_or(false, |(s, _)| s.id == "keeper_prayed")) {
            converse(&mut w, keeper, &["why"]);
        }
    }
    // a keeper's prayers in the world's past, answered and not
    let ans = w.log.events.iter().rev().find(|e| e.kind == EventKind::Prayer && e.b & 1 == 1 && e.actor != mage::PLAYER).cloned();
    let un = w.log.events.iter().rev().find(|e| e.kind == EventKind::Prayer && e.b & 1 == 0 && e.actor != mage::PLAYER).cloned();
    for e in [ans, un].into_iter().flatten() {
        println!("・[{}年] {}", utakata_kernel::time::year_of(e.day), n::render_event(&w, &e));
    }

    // 4. kin, and someone from long ago
    println!("\n##### 4. 故郷と、昔の知り合い");
    let old: Vec<PersonId> = w.persons.iter().filter(|p| p.present() && p.folk == 0 && p.memo.as_ref().map_or(false, |m| m.first < w.play_start - 30 * 360)).map(|p| p.id).collect();
    if let Some(&o) = old.first() {
        let at = w.p(o).home;
        go(&mut w, at);
        show(&w, "昔通った村");
        // face to face, a day or two in the same village
        let mut known = false;
        for i in 0..8 {
            if mage::try_recognize(&mut w, o, i) {
                known = true;
                break;
            }
            w.step(1);
        }
        println!("（作り手用: {}を最後に見たのは{}年前。気づいたか {}）", n::full_name(&w, o), (w.day - mage::memo(&w, o).unwrap().last) / 360, known);
        converse(&mut w, o, &["ask_since", "admit"]);
    }
    let home = w.player.born_in;
    go(&mut w, home);
    show(&w, "里");
    let kin = w.player.kin.clone();
    for (i, (_, p)) in kin.iter().enumerate() {
        if w.present(*p) && w.p(*p).home == home {
            let pref: &[&str] = if i % 2 == 0 { &["home"] } else { &["ask"] };
            converse(&mut w, *p, pref);
        }
    }

    // 5. a long stay
    println!("\n##### 5. 長逗留");
    go(&mut w, target);
    let r = dwell::dwell(&mut w, dwell::PRACTICE, 2 * 360).unwrap();
    for &e in r.events.iter().take(12) {
        println!("・[{}年] {}", utakata_kernel::time::year_of(w.log.events[e.ix()].day), n::render_event(&w, &w.log.events[e.ix()]));
    }
    println!("（ほか{}件）", r.events.len().saturating_sub(12));
    let r = dwell::dwell(&mut w, dwell::TEACH, 3 * 360).unwrap();
    for &e in r.events.iter().take(8) {
        println!("・[{}年] {}", utakata_kernel::time::year_of(w.log.events[e.ix()].day), n::render_event(&w, &w.log.events[e.ix()]));
    }
    show(&w, "五年目");
    let fond: Vec<PersonId> = talk::approaches(&w).into_iter().map(|x| x.0).take(2).collect();
    for p in fond {
        converse(&mut w, p, &["glad", "promise", "ask_place"]);
    }

    // 6. drained land
    println!("\n##### 6. 汲み尽くした土地");
    let here = w.player.loc;
    let mark = w.log.events.len();
    let gather = Comp::new(magic::O_MOVE, magic::Q_MANA, magic::S_PLACE, magic::D_INSTANT, 3);
    // (spent between draws on the fields, for years to come)
    let region = Comp::new(magic::O_ADD, magic::Q_GROWTH, magic::S_PLACE, magic::D_LASTING, 3);
    for i in 0..6 {
        cast(&mut w, gather, PersonId::NONE, magic::How { venue: 5, slot: 3, ..Default::default() });
        if i < 5 {
            cast(&mut w, region, PersonId::NONE, magic::How { venue: 5, slot: 3, ..Default::default() });
        }
    }
    w.step(1);
    show(&w, "その翌朝");
    events_since(&w, mark, &[EventKind::LandThin, EventKind::SpringHurt, EventKind::Noticed], 6);
    let k = powers::power_at(&w, here);
    if let Some(k) = k {
        println!("（祠の{}の力: 蓄え {} → 使える {}）", w.powers[k as usize].name, mana::units_text(w.powers[k as usize].store), mana::units_text(powers::strength(&w, k)));
    }
    let mark = w.log.events.len();
    w.step(360);
    let harvests: Vec<&utakata_kernel::events::Event> = w.log.at(here).iter().map(|&e| &w.log.events[e.ix()]).filter(|e| e.kind == EventKind::Harvest).collect();
    for e in harvests.iter().rev().take(3).rev() {
        println!("・[{}年] {}（作り手用: 出来 {}‰、土地のせい {}）", utakata_kernel::time::year_of(e.day), n::render_event(&w, e), e.a, e.reason == utakata_kernel::events::Reason::Magic);
    }
    events_since(&w, mark, &[EventKind::LandThin, EventKind::SpringHurt, EventKind::Prayer], 6);
    show(&w, "一年後");
    // the JSON shapes
    let mut s = api::Session::from_world(w);
    for req in [r#"{"cmd":"mages"}"#, r#"{"cmd":"pray","ask":"rain"}"#, r#"{"cmd":"summary"}"#] {
        let out = s.handle(req);
        println!("\n> {req}\n{}", &out[..out.len().min(1500)]);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mode = args.get(1).map(String::as_str).unwrap_or("census");
    let seed: u64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(20261207);
    let t = std::time::Instant::now();
    let mut w = worldgen::generate(seed);
    eprintln!("generate {:?}", t.elapsed());
    match mode {
        "census" => census(&w),
        "skip" => {
            let t = std::time::Instant::now();
            w.step(100 * 360);
            eprintln!("100 years {:?}", t.elapsed());
            census(&w);
        }
        "later" => {
            let years: i32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(40);
            w.step(years * 360);
            census(&w);
            for s in &w.settlements {
                println!("{} spring {} fill {} harvest {} wound {}", n::sname(&w, s.id), s.spring, mana::fill(&w, s.id), mana::harvest_factor(&w, s.id), s.wound);
            }
        }
        "powers" => old_powers(w),
        _ => story(w),
    }
}

/// The powers: who is old, who answers to whom, and a vigil kept before each kind.
fn old_powers(mut w: World) {
    for (k, p) in w.powers.iter().enumerate() {
        if p.elder || p.liege != NONE_POWER {
            println!("[{k}] {} 古い:{} 主:{} 望み:{}", p.name, p.elder, w.powers.get(p.liege as usize).map_or("-".to_string(), |l| l.name.clone()), powers::WANTS[p.wants as usize].1);
        }
    }
    let vassal = (0..w.powers.len()).find(|&k| w.powers[k].liege != NONE_POWER);
    let small = (0..w.powers.len()).find(|&k| !w.powers[k].elder && w.powers[k].liege == NONE_POWER).unwrap();
    let elder = (0..w.powers.len()).find(|&k| w.powers[k].elder).unwrap();
    for (label, k, days) in [("村の祠に十日", Some(small), 10), ("里の梢の精に三日", vassal, 3), ("里の梢の精に八日", vassal, 8), ("古い方の座に五日", Some(elder), 5)] {
        let Some(k) = k else { continue };
        let seat = w.powers[k].seat;
        w.player.loc = seat;
        w.player.arrived = w.day;
        let r = powers::vigil(&mut w, mage::PLAYER, seat, 1, PersonId::NONE, EventId::NONE, days);
        println!("\n## {label}");
        println!("{}", n::render_event(&w, &w.log.events[r.event.ix()]));
        if let Some(i) = r.offer {
            let o = w.log.events.iter().rev().find(|e| e.kind == EventKind::Offer).unwrap();
            println!("{}", n::render_event(&w, o));
            println!("{}", powers::terms_text(&w, i));
        }
    }
}
