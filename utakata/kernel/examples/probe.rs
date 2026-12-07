use utakata_kernel::events::EventKind;
use utakata_kernel::narrate;
fn main() {
    let w = utakata_kernel::worldgen::generate(20261207);
    let mut bad = 0;
    for p in w.persons.iter().filter(|p| p.born_in.is_some() && p.born > 0 && p.died.map_or(false, |d| p.age_on(d) >= 40)) {
        let bio = narrate::biography(&w, p.id);
        if !bio.last().unwrap().contains("世を去った") {
            bad += 1;
            if bad < 3 {
                let d = w.log.events.iter().find(|e| e.kind == EventKind::Died && e.actor == p.id);
                println!("{} died {:?} ev {:?} last {:?}", p.given, p.died, d.map(|e| (e.day, e.a, e.reason)), bio.last());
                println!("{:?}", p.life.iter().rev().take(3).map(|&e| w.log.events[e.ix()].kind).collect::<Vec<_>>());
            }
        }
    }
    println!("bad {bad}");
}
