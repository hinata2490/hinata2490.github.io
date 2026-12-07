//! The surfaced Japanese: every event kind renders, nothing leaks a template
//! hole or an internal name, biographies have substance, scenes are rich and
//! honest, and nothing forbidden (crawling bugs) appears anywhere.

use serde_json::{json, Value};
use std::sync::OnceLock;
use utakata_kernel::api::Session;
use utakata_kernel::events::{Event, EventKind, Reason};
use utakata_kernel::ids::*;
use utakata_kernel::model::*;
use utakata_kernel::names::find_forbidden;
use utakata_kernel::rng::Rng;
use utakata_kernel::world::World;
use utakata_kernel::{narrate, scene, worldgen};

/// One shared world: 150 years of pre-roll and 40 of play.
fn world() -> &'static World {
    static W: OnceLock<World> = OnceLock::new();
    W.get_or_init(|| {
        let mut w = worldgen::generate(4);
        w.step(360 * 40);
        w
    })
}

fn check_text(s: &str, what: &str) {
    assert!(!s.trim().is_empty(), "{what}: empty text");
    for bad in ["{", "}", "NONE", "None", "Some(", "PersonId", "SettleId", "の の", "、、", "。。", "　"] {
        assert!(!s.contains(bad), "{what}: found {bad:?} in {s:?}");
    }
    assert!(!s.contains("・。") && !s.starts_with('・') && !s.contains("の・"), "{what}: empty name in {s:?}");
    assert!(s.ends_with('。') || s.ends_with('）'), "{what}: no sentence end in {s:?}");
    if let Some(f) = find_forbidden(s) {
        panic!("{what}: forbidden content {f:?} in {s:?}");
    }
}

#[test]
fn every_event_kind_renders() {
    let w = world();
    let mut seen = vec![0usize; EventKind::ALL.len()];
    for ev in &w.log.events {
        let k = EventKind::ALL.iter().position(|&k| k == ev.kind).unwrap();
        seen[k] += 1;
        // every event of the play years, and a sample of each kind from before
        if ev.day > w.play_start || seen[k] <= 200 {
            check_text(&narrate::render_event(w, ev), &format!("{:?} #{}", ev.kind, ev.id.0));
            check_text(&narrate::render_event_with(w, ev, false), &format!("{:?} #{} (no place)", ev.kind, ev.id.0));
        }
    }
    // kinds this particular history never produced are rendered from a made-up (uncommitted) event
    let adult_m = w.settlements[0].residents.iter().copied().find(|&r| w.p(r).sex == Sex::Male && w.age(r) >= 30 && w.p(r).spouse.is_some()).unwrap();
    let wife = w.p(adult_m).spouse;
    for (i, &kind) in EventKind::ALL.iter().enumerate() {
        println!("{:?}: {}", kind, seen[i]);
        if seen[i] == 0 {
            let mut ev = Event::new(kind, w.day, SettleId(0)).actor(adult_m).patient(wife).a(1).b(1).reason(Reason::Chance);
            ev.id = EventId(0);
            check_text(&narrate::render_event(w, &ev), &format!("{kind:?} (synthetic)"));
        }
    }
    let common = [EventKind::Born, EventKind::Died, EventKind::Married, EventKind::Betrothed, EventKind::Funeral, EventKind::Harvest, EventKind::Moved, EventKind::Inherited, EventKind::CameOfAge, EventKind::TookUpWork];
    for k in common {
        let i = EventKind::ALL.iter().position(|&x| x == k).unwrap();
        assert!(seen[i] > 50, "{k:?} happened only {} times", seen[i]);
    }
}

#[test]
fn rendering_is_stable() {
    let w = world();
    for ev in w.log.events.iter().rev().take(500) {
        assert_eq!(narrate::render_event(w, ev), narrate::render_event(w, ev));
    }
}

#[test]
fn chronicle_sentences_say_the_cause() {
    let w = world();
    // bad harvests name their weather; deaths of the old name old age; moves name their reason
    let mut bad_harvests = 0;
    for ev in &w.log.events {
        match ev.kind {
            EventKind::Harvest if ev.a < 680 && ev.causes[0].is_some() => {
                bad_harvests += 1;
                let t = narrate::render_event(w, ev);
                assert!(["日照り", "長雨", "病", "水", "雹", "霜"].iter().any(|c| t.contains(c)), "{t}");
            }
            EventKind::Moved if ev.reason == Reason::Kin && ev.third.is_some() && ev.sig >= 1 => {
                let t = narrate::render_event(w, ev);
                assert!(t.contains("頼って") || t.contains("とともに"), "{t}");
            }
            _ => {}
        }
    }
    assert!(bad_harvests > 0);
}

#[test]
fn biographies_have_substance() {
    let w = world();
    let mut rng = Rng::keyed(99, 0, 0, 1);
    // people whose whole life is in the log: born in the simulated world (the
    // founders of year one and newcomers from outside have no recorded youth)
    let old_dead: Vec<PersonId> = w.persons.iter().filter(|p| p.born_in.is_some() && p.born > 0 && p.died.map_or(false, |d| p.age_on(d) >= 40)).map(|p| p.id).collect();
    assert!(old_dead.len() > 1000);
    let mut total = 0;
    for _ in 0..100 {
        let id = *rng.pick(&old_dead).unwrap();
        let bio = narrate::biography(w, id);
        assert!(bio.len() >= 5, "{} has only {} sentences: {bio:#?}", narrate::full_name(w, id), bio.len());
        for line in &bio {
            check_text(line, "biography");
        }
        assert!(bio[0].contains(&w.p(id).given), "a biography opens with the name: {}", bio[0]);
        assert!(bio.last().unwrap().contains("世を去った"), "the dead end with their death: {}", bio.last().unwrap());
        check_text(&narrate::epitaph(w, id), "epitaph");
        total += bio.len();
    }
    println!("mean biography length of 100 who died after forty: {}.{} sentences", total / 100, total % 100 / 10);
    // the living, children and the departed have biographies too
    for p in w.persons.iter().rev().take(3000) {
        for line in narrate::biography(w, p.id) {
            check_text(&line, "biography");
        }
    }
}

#[test]
fn scenes_are_rich_and_clean() {
    let mut w = world().clone();
    let n = w.settlements.len();
    let mut rich = vec![0u32; n];
    let days = 120;
    for _ in 0..days {
        w.step(1);
        let before = w.log.len();
        for s in 0..n {
            let sc = scene::scene(&w, SettleId(s as u16));
            for text in [&sc.sky, &sc.feel, &sc.year_line] {
                check_text(text, "scene header");
            }
            for item in sc.today.iter().chain(&sc.ongoing).chain(&sc.recent).chain(&sc.heard) {
                check_text(&item.text, item.kind);
            }
            for c in &sc.upcoming {
                check_text(&c.text, c.kind);
                assert!(c.in_days >= 1 && c.in_days <= 10);
            }
            for p in &sc.people {
                check_text(&p.line, "person line");
                let x = w.p(PersonId(p.id));
                assert!(x.present() && x.home == SettleId(s as u16) && x.health.is_up(), "{} cannot be seen about", p.name);
            }
            assert!(sc.people.len() >= 4, "{}: only {} people about", sc.name, sc.people.len());
            // today's items are log events of today, here
            for item in &sc.today {
                let ev = w.log.get(EventId(item.event.unwrap())).unwrap();
                assert!(ev.day == w.day);
            }
            if sc.notable_count >= 5 {
                rich[s] += 1;
            }
        }
        assert_eq!(before, w.log.len(), "looking must not create events");
    }
    // spec target: a village of about 200 has at least 5 non-routine items most days
    let mut villages = 0;
    let mut share = 0;
    for s in 0..n {
        let pop = w.settlements[s].residents.len();
        println!("{} (pop {}): {} of {} days with >= 5 items", narrate::settle_name(&w.settlements[s]), pop, rich[s], days);
        if pop >= 180 {
            villages += 1;
            share += rich[s] * 100 / days;
            assert!(rich[s] * 100 / days >= 35, "{} is too quiet", w.settlements[s].name);
        }
    }
    assert!(villages > 0 && share / villages >= 60, "villages of 180+ have >= 5 items on only {}% of days", share / villages.max(1));
}

#[test]
fn the_calendar_keeps_its_promises() {
    let mut w = world().clone();
    for _round in 0..6 {
        let now = w.day;
        let mut promised: Vec<(i32, &'static str, Vec<u32>)> = Vec::new();
        for s in 0..w.settlements.len() {
            for c in scene::calendar(&w, SettleId(s as u16), 20) {
                check_text(&c.text, c.kind);
                assert!(c.day > now && c.day <= now + 20);
                promised.push((c.day, c.kind, c.people.iter().map(|p| p.id).collect()));
            }
        }
        assert!(promised.iter().any(|p| p.1 == "wedding") || promised.iter().any(|p| p.1 == "birth_due"));
        let first = w.log.len();
        w.step(20);
        let new = &w.log.events[first..];
        for (day, kind, people) in promised {
            let involves = |e: &Event, who: u32| e.people().any(|p| p.0 == who);
            match kind {
                // a wedding happens on its day, or is called off with a logged cause before it
                "wedding" => {
                    let held = new.iter().any(|e| e.kind == EventKind::Married && e.day == day && people.iter().all(|&p| involves(e, p)));
                    let off = new.iter().any(|e| e.kind == EventKind::WeddingCalledOff && e.day <= day && people.iter().any(|&p| involves(e, p)));
                    assert!(held || off, "wedding of {people:?} promised for day {day} neither held nor called off");
                }
                "funeral" => assert!(new.iter().any(|e| e.kind == EventKind::Funeral && e.day == day && involves(e, people[0]))),
                // a birth comes on its day unless the mother died or left first
                "birth_due" => {
                    let born = new.iter().any(|e| e.kind == EventKind::Born && e.day == day && e.patient.0 == people[0]);
                    let m = w.p(PersonId(people[0]));
                    assert!(born || m.died.map_or(false, |d| d <= day) || m.left.is_some(), "birth promised for day {day} did not come");
                }
                _ => {}
            }
        }
    }
}

#[test]
fn news_travels_on_foot() {
    let w = world();
    let here = w.player.loc;
    let (from, to) = (w.day - 360, w.day);
    let news = scene::news_between(w, here, from, to);
    assert!(news.len() > 50);
    let mut far = 0;
    for x in &news {
        check_text(&x.text, "news");
        assert!(x.heard > from && x.heard <= to);
        if x.local {
            assert!(x.heard == x.day && x.sig >= 1);
        } else {
            far += 1;
            let lag = w.travel_days[here.ix()][x.place as usize] as i32;
            assert!(lag >= 1 && x.heard == x.day + lag && x.sig >= 3, "news from {} heard after {} days (road: {lag})", x.place, x.heard - x.day);
        }
    }
    assert!(far > 0, "a year without any news from elsewhere");
    // nothing that has not had time to arrive
    let fresh = scene::news_between(w, here, to - 1, to);
    assert!(fresh.iter().all(|x| x.local || x.day < to));
}

#[test]
fn api_commands_answer_in_japanese() {
    let mut s = Session::new();
    let call = |s: &mut Session, req: Value| -> Value {
        let out: Value = serde_json::from_str(&s.handle(&req.to_string())).unwrap();
        assert_eq!(out["ok"], true, "{req} -> {out}");
        out
    };
    let sum = call(&mut s, json!({"cmd": "new", "seed": 3, "preroll_years": 60}));
    assert!(sum["date"].as_str().unwrap().starts_with("灯暦"));
    assert!(sum["population"].as_i64().unwrap() > 1500);
    let here = sum["player"]["settlement"].as_u64().unwrap();
    let step = call(&mut s, json!({"cmd": "step", "days": 360}));
    assert!(step["events"].as_array().unwrap().len() > 20);
    for ev in step["events"].as_array().unwrap() {
        check_text(ev["text"].as_str().unwrap(), "step event");
        assert!(ev["sig"].as_u64().unwrap() >= 2);
    }
    let map = call(&mut s, json!({"cmd": "map"}));
    assert_eq!(map["settlements"].as_array().unwrap().len() as u64, sum["settlements"].as_u64().unwrap());
    assert!(map["routes"].as_array().unwrap().len() >= 11);
    let st = call(&mut s, json!({"cmd": "settlement", "id": here}));
    assert!(st["notable"].as_array().unwrap().len() >= 3 && st["history"].as_array().unwrap().len() >= 30);
    let people = call(&mut s, json!({"cmd": "people", "settlement": here, "limit": 500, "sort": "household"}));
    let rows = people["rows"].as_array().unwrap();
    assert_eq!(rows.len() as u64, people["total"].as_u64().unwrap());
    let mut fates = Vec::new();
    for row in rows.iter().take(60) {
        let p = call(&mut s, json!({"cmd": "person", "id": row["id"]}));
        assert!(p["biography"].as_array().unwrap().len() >= 1);
        fates.push(p.to_string());
    }
    // a person never shows their fate
    for f in &fates {
        assert!(!f.contains("outcome") && !f.contains("end_day") && !f.contains("fatal"));
    }
    let grave = call(&mut s, json!({"cmd": "graveyard", "settlement": here, "limit": 5}));
    let g = &grave["graves"][0];
    check_text(g["epitaph"].as_str().unwrap(), "epitaph");
    let dead = call(&mut s, json!({"cmd": "person", "id": g["id"]}));
    assert_eq!(dead["alive"], false);
    assert!(dead["died"]["cause_name"].is_string() && dead["biography"].as_array().unwrap().len() >= 1);
    let found = call(&mut s, json!({"cmd": "search", "text": dead["given"]}));
    assert!(found["rows"].as_array().unwrap().iter().any(|r| r["id"] == dead["id"]));
    let chron = call(&mut s, json!({"cmd": "chronicle", "settlement": here, "min_sig": 1, "limit": 40}));
    assert_eq!(chron["events"].as_array().unwrap().len(), 40);
    let since = chron["events"][0]["id"].as_u64().unwrap();
    let forward = call(&mut s, json!({"cmd": "chronicle", "settlement": here, "min_sig": 1, "since_event": since, "limit": 10}));
    assert_eq!(forward["events"][0]["id"].as_u64().unwrap(), since);
    let life = call(&mut s, json!({"cmd": "chronicle", "person": rows[0]["id"]}));
    assert!(life["events"].as_array().unwrap().len() >= 1);
    let cal = call(&mut s, json!({"cmd": "calendar", "days": 60}));
    assert!(cal["entries"].is_array());
    let sc = call(&mut s, json!({"cmd": "scene"}));
    assert!(sc["people"].as_array().unwrap().len() >= 4 && sc["sky"].is_string());
    let wait = call(&mut s, json!({"cmd": "wait", "days": 30}));
    assert!(wait["news"].as_array().unwrap().len() >= 1);
    // travel: only along a road; the world lives on meanwhile
    let far = map["settlements"].as_array().unwrap().iter().map(|x| x["id"].as_u64().unwrap()).find(|&id| id != here && !st["neighbours"].as_array().unwrap().iter().any(|nb| nb["id"].as_u64() == Some(id)));
    if let Some(far) = far {
        let out: Value = serde_json::from_str(&s.handle(&json!({"cmd": "travel", "to": far}).to_string())).unwrap();
        assert_eq!(out["ok"], false);
    }
    let nb = &st["neighbours"][0];
    let day0 = call(&mut s, json!({"cmd": "summary"}))["day"].as_i64().unwrap();
    let trip = call(&mut s, json!({"cmd": "travel", "to": nb["id"]}));
    assert_eq!(trip["day"].as_i64().unwrap(), day0 + nb["days"].as_i64().unwrap());
    for line in trip["road"].as_array().unwrap() {
        check_text(line.as_str().unwrap(), "road");
    }
    assert_eq!(trip["scene"]["settlement"], nb["id"]);
    assert_eq!(call(&mut s, json!({"cmd": "summary"}))["player"]["settlement"], nb["id"]);
    let m = call(&mut s, json!({"cmd": "metrics"}));
    assert!(m["metrics"]["births"].as_i64().unwrap() > 0);
}

/// Mechanical content lint: every source file with surfaced strings (all
/// templates, tables and month names live in the code), every name pool, and
/// a large sample of generated text. Forbidden: crawling, many-legged bugs
/// (spiders, cockroaches, centipedes, millipedes and their kind) — in any
/// script, as creature, backdrop or metaphor.
#[test]
fn content_lint() {
    let sources = [
        ("narrate.rs", include_str!("../src/narrate.rs")),
        ("scene.rs", include_str!("../src/scene.rs")),
        ("api.rs", include_str!("../src/api.rs")),
        ("economy.rs", include_str!("../src/economy.rs")),
        ("life.rs", include_str!("../src/life.rs")),
        ("households.rs", include_str!("../src/households.rs")),
        ("worldgen.rs", include_str!("../src/worldgen.rs")),
        ("events.rs", include_str!("../src/events.rs")),
        ("model.rs", include_str!("../src/model.rs")),
        ("world.rs", include_str!("../src/world.rs")),
        ("metrics.rs", include_str!("../src/metrics.rs")),
        ("time.rs", include_str!("../src/time.rs")),
    ];
    for (name, text) in sources {
        if let Some(f) = find_forbidden(text) {
            panic!("{name} contains forbidden content {f:?}");
        }
    }
    // the lint itself must catch what it is for
    for bad in ["蜘蛛の巣", "ゴキブリ", "ムカデが這う", "百足", "ヤスデ", "ゲジゲジ", "くもの巣のクモ"] {
        assert!(find_forbidden(bad).is_some(), "{bad}");
    }
    // ...and leave the welcome ones alone
    for good in ["蛍が灯る", "蝉しぐれ", "蝶が舞う", "蜂蜜酒", "とんぼ", "養蚕"] {
        assert!(find_forbidden(good).is_none(), "{good}");
    }
    // names: every pool of several seeds, every settlement, house and realm
    for seed in 1..=6u64 {
        let w = worldgen::generate_with(seed, 20);
        for c in &w.cultures {
            for name in c.male.iter().chain(&c.female) {
                assert!(find_forbidden(name).is_none(), "{name}");
            }
        }
        for name in w.house_names.iter().chain(w.settlements.iter().map(|s| &s.name)).chain(w.realms.iter().map(|r| &r.name)) {
            assert!(find_forbidden(name).is_none(), "{name}");
        }
    }
    // generated text: every sentence of 40 years of chronicle is covered by
    // every_event_kind_renders; here the month names and trades
    for m in narrate::MONTH_NAMES {
        assert!(find_forbidden(m).is_none());
    }
    for occ in Occupation::ALL {
        assert!(find_forbidden(narrate::occ_name(occ, Sex::Female)).is_none());
        assert!(find_forbidden(narrate::craft_word(occ)).is_none());
    }
}
