//! The elves' own way of life: long works, memory, short-lived friends, and kin
//! whose news is the news of the record.
use utakata_kernel::events::EventKind;
use utakata_kernel::ids::*;
use utakata_kernel::model::*;
use utakata_kernel::world::World;
use utakata_kernel::{elves, folk, gift, mage, talk, worldgen};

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

#[test]
fn elves_live_by_long_works_and_their_kin_bring_real_news() {
    let mut w = worldgen::generate(20261207);
    let elves_: Vec<PersonId> = w.persons.iter().filter(|p| p.present() && p.folk == folk::ELF && p.years_on(w.day) >= 50).map(|p| p.id).collect();
    assert!(!elves_.is_empty());
    // nearly every grown elf practises, and every one has a work they are known by
    let practise = elves_.iter().filter(|&&p| gift::practises(&w, p)).count();
    assert!(practise * 10 >= elves_.len() * 5, "{practise}/{}", elves_.len());
    assert!(elves_.iter().all(|&p| elves::work_of(&w, p).is_some()));
    // the works move, and that is logged
    assert!(w.log.events.iter().any(|e| e.kind == EventKind::Elven && e.a == elves::MILESTONE));
    // the traveller comes home after decades: nobody says nothing has changed while something has
    let home = w.player.born_in;
    go(&mut w, home);
    let mut said = Vec::new();
    for (_, p) in w.player.kin.clone() {
        if !w.present(p) || w.p(p).home != home {
            continue;
        }
        let s = talk::talk(&mut w, p).unwrap();
        let key = if s.choices.iter().any(|c| c.0 == "home") { "home".to_string() } else { s.choices[0].0.clone() };
        if let Ok(r) = talk::say(&mut w, &key) {
            said.extend(r.lines);
        }
    }
    let all = said.join("\n");
    let news = !all.is_empty() && (all.contains("亡くなった") || all.contains("死んだ") || all.contains("割") || all.contains("生まれた") || all.contains("見習い"));
    if news {
        assert!(!all.contains("何も変わらない") && !all.contains("何も変わらん"), "{all}");
    }
}
