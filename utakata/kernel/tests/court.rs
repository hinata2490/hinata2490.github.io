//! The court's reaction to a traveller who works beyond any degree: who hears,
//! who decides, what the traveller can answer, and what follows from each answer.
use utakata_kernel::events::EventKind;
use utakata_kernel::ids::*;
use utakata_kernel::model::*;
use utakata_kernel::world::World;
use utakata_kernel::{court, folk, gift, mage, magic, worldgen};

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

/// A world where the traveller has just done a lasting working on a whole
/// place in a town with a practitioner who perceives. `shape` sets who the
/// people of the realm are before word reaches them (the scenario under test).
fn seen_with(seed: u64, shape: impl Fn(&mut World, utakata_kernel::ids::RealmId)) -> World {
    let mut w = worldgen::generate(seed);
    let s = w.settlements.iter().filter(|s| s.culture < folk::ELF_CULTURE).find(|s| s.residents.iter().any(|&r| gift::gift(&w, r).map_or(false, |g| g.sight >= 45 && g.role != gift::R_PUPIL))).map(|s| s.id).unwrap();
    go(&mut w, s);
    w.step(2);
    let realm = w.s(s).realm;
    shape(&mut w, realm);
    let big = Comp::new(magic::O_ADD, magic::Q_GROWTH, magic::S_PLACE, magic::D_LASTING, 2);
    magic::cast(&mut w, big, magic::Args::default(), magic::How { venue: 2, slot: 1, ..Default::default() }).unwrap();
    w
}

fn seen(seed: u64) -> World {
    seen_with(seed, |_, _| {})
}

/// The ruler of the realm (and every head who might come to rule it) is one who wants a strong mage near.
fn eager(w: &mut World, realm: utakata_kernel::ids::RealmId) {
    let cap = w.realms[realm.ix()].capital;
    for h in w.s(cap).households.clone() {
        let head = w.h(h).head;
        if w.present(head) {
            let t = &mut w.persons[head.ix()].traits;
            t.bold = 80;
            t.traditional = 0;
        }
    }
}

/// Every attempt on the traveller has a plot behind it, laid by a named
/// instigator, and a go-between who reached the one who came.
fn attempts_are_traceable(w: &World) {
    for e in w.log.events.iter().filter(|e| e.kind == EventKind::Court && e.a == 4) {
        let hired = w.log.get(e.causes[0]).expect("an attempt with no cause");
        assert!(hired.kind == EventKind::Intrigue && hired.a == court::HIRED, "attempt not caused by a hiring");
        assert_eq!(hired.patient, e.actor, "the one who came is not the one who was hired");
        let plot = w.log.get(hired.causes[0]).expect("a hiring with no plot");
        assert!(plot.kind == EventKind::Intrigue && plot.a == court::PLOT);
        assert!(plot.actor.is_some() && plot.third == hired.actor, "plot and go-between disagree");
        // the one who came had a reason of their own to be used: debt, grudge, kin held, or sworn service
        assert!((0..4).contains(&hired.b));
    }
}

#[test]
fn word_climbs_to_a_court_and_silence_is_watched_not_murdered() {
    let mut w = seen_with(5, eager);
    let mark = w.log.events.len();
    w.step(3 * 360);
    let ev = &w.log.events[mark..];
    // word passed from person to person, each by who they are
    let told: Vec<_> = ev.iter().filter(|e| e.kind == EventKind::Intrigue && e.a == court::TOLD).collect();
    assert!(!told.is_empty());
    assert!(ev.iter().any(|e| e.kind == EventKind::Court && e.a == 1), "no court heard");
    assert!(ev.iter().any(|e| e.kind == EventKind::Intrigue && e.a == court::DECIDED), "no ruler decided");
    // a ruler who summons and gets no answer has them watched; they do not send a knife for silence
    let summoned = ev.iter().any(|e| e.kind == EventKind::Court && e.a == 2);
    assert!(summoned);
    assert!(w.player.pursuits.iter().any(|p| p.status == court::S_WATCHED || p.status == court::S_DORMANT));
    attempts_are_traceable(&w);
    // and other realms heard of it, in their own time, and decided for themselves
    let realms: Vec<u8> = w.player.pursuits.iter().map(|p| p.realm.0).collect();
    assert!(realms.len() >= 2, "word did not reach another court: {realms:?}");
}

#[test]
fn a_summons_can_be_answered_and_each_answer_has_consequences() {
    let base = {
        let mut w = seen_with(5, eager);
        for _ in 0..40 {
            w.step(1);
            if w.player.pursuits.iter().any(|p| p.awaiting == court::A_SUMMONS) {
                break;
            }
        }
        w
    };
    let i = base.player.pursuits.iter().position(|p| p.awaiting == court::A_SUMMONS).expect("no summons");
    let realm = base.player.pursuits[i].realm;
    let open = court::answers_open(&base, i);
    // every open answer has words to show
    for k in &open {
        let t = court::answer_text(&base, i, k);
        assert!(!t.is_empty() && !t.is_ascii(), "{k}: {t}");
    }
    for k in ["go", "refuse", "stall", "lie", "bargain", "leave", "threaten"] {
        assert!(open.contains(&k), "{k} not open to a summons");
    }
    // refusing politely: watched, a little offence, no blade
    let mut w = base.clone();
    let said = court::answer(&mut w, realm, "refuse").unwrap();
    assert!(!said.is_empty());
    let pu = w.player.pursuits[i];
    assert_eq!(pu.status, court::S_WATCHED);
    assert!(pu.offence > 0 && pu.offence < 40);
    assert!(pu.watcher.is_some() && w.present(pu.watcher));
    // the answer is a logged event in the world, not just a line
    assert!(w.log.events.iter().rev().take(5).any(|e| e.kind == EventKind::Intrigue && e.a == court::ANSWER));
    // threatening: a timid ruler comes to fear the traveller; a bold one takes it as an affront
    let mut w = base.clone();
    court::answer(&mut w, realm, "threaten").unwrap();
    let t = w.player.pursuits[i];
    assert!(t.status == court::S_FEARED || t.offence >= 50, "status {} offence {}", t.status, t.offence);
    // serving: going to the capital and taking service there
    let mut w = base.clone();
    court::answer(&mut w, realm, "go").unwrap();
    let cap = w.realms[realm.ix()].capital;
    go(&mut w, cap);
    let open = court::answers_open(&w, i);
    assert!(open.contains(&"serve"), "no audience at the capital: {open:?}");
    court::answer(&mut w, realm, "serve").unwrap();
    assert_eq!(w.player.pursuits[i].status, court::S_SERVING);
    // in service, the court asks for what it keeps the traveller for
    let mark = w.log.events.len();
    for _ in 0..24 {
        w.step(30);
        if w.player.pursuits[i].awaiting == court::A_TASK {
            court::answer(&mut w, realm, "accept").unwrap();
        }
    }
    let asked = w.log.events[mark..].iter().filter(|e| e.kind == EventKind::Court && e.a == 5).count();
    let judged = w.log.events[mark..].iter().filter(|e| e.kind == EventKind::Court && e.a == 6).count();
    assert!(asked >= 2 && judged >= 1, "service asked {asked} judged {judged}");
    // an unknown answer is refused, not guessed at
    assert!(court::answer(&mut w, realm, "dance").is_err());
}

#[test]
fn an_attempt_has_an_instigator_with_a_reason_and_a_trail() {
    // a court mage who is neither honest nor kind, and whose seat a stranger beyond them threatens,
    // buries the news; when the traveller takes service anyway, they plot
    let mut w = seen_with(5, |w, realm| {
        if let Some(cm) = gift::court_of(w, realm) {
            let t = &mut w.persons[cm.ix()].traits;
            t.honest = -70;
            t.kind = -40;
            t.bold = 50;
            // and one who can feel what they are told of
            if let Some(g) = w.persons[cm.ix()].gift.as_mut() {
                g.sight = g.sight.max(70);
            }
        }
    });
    let mut i = None;
    for _ in 0..200 {
        w.step(1);
        i = w.player.pursuits.iter().position(|p| p.status == court::S_DORMANT);
        if i.is_some() {
            break;
        }
    }
    let i = i.expect("the court mage did not bury it");
    // the burying is in the record, kept from the ruler
    assert!(w.log.events.iter().any(|e| e.kind == EventKind::Intrigue && e.a == court::BURIED));
    let realm = w.player.pursuits[i].realm;
    court::answer(&mut w, realm, "go").unwrap();
    let cap = w.realms[realm.ix()].capital;
    go(&mut w, cap);
    court::answer(&mut w, realm, "serve").unwrap();
    let mut attempt = None;
    for _ in 0..400 {
        w.step(1);
        if let Some(e) = w.log.events.iter().rev().take(200).find(|e| e.kind == EventKind::Court && e.a == 4) {
            attempt = Some(e.clone());
            break;
        }
    }
    let attempt = attempt.expect("no attempt");
    attempts_are_traceable(&w);
    let hired = w.log.get(attempt.causes[0]).unwrap().clone();
    let plot = w.log.get(hired.causes[0]).unwrap().clone();
    // the instigator: the court mage, for their seat
    assert_eq!(gift::gift(&w, plot.actor).map(|g| g.role), Some(gift::R_COURT));
    assert_eq!(plot.b, court::G_SEAT);
    // following the trail from where it happened leads to them
    if w.player.loc != attempt.place {
        go(&mut w, attempt.place);
    }
    // from anywhere else, the trail says so in the world's words
    if let Some((other, _)) = w.neighbours(attempt.place).into_iter().next() {
        let mut far = w.clone();
        go(&mut far, other);
        let t = court::trace(&mut far).unwrap();
        assert_eq!(t.stopped, Some("elsewhere"));
        assert_eq!(t.go_to, Some(attempt.place));
        assert!(t.lines.iter().all(|l| !l.is_ascii()), "{:?}", t.lines);
    }
    if w.player.loc != attempt.place {
        go(&mut w, attempt.place);
    }
    let mut named = Vec::new();
    for _ in 0..3 {
        let t = court::trace(&mut w).unwrap();
        assert!(!t.lines.is_empty());
        if t.named.is_some() {
            named.push(t.named);
            let to = w.p(t.named).home;
            if to != w.player.loc {
                go(&mut w, to);
            }
        }
        if t.done {
            break;
        }
    }
    assert!(named.contains(&plot.actor), "the trail did not reach the instigator: {named:?}");
}

#[test]
fn who_a_peer_tells_depends_on_who_they_are() {
    let w = worldgen::generate(5);
    let mut seen = [0usize; 7];
    for p in w.persons.iter().filter(|p| p.present()) {
        let Some(g) = gift::gift(&w, p.id) else { continue };
        let Some((to, why)) = court::confidant(&w, p.id) else { continue };
        seen[why as usize] += 1;
        assert_ne!(to, p.id);
        match g.role {
            gift::R_GUILD => assert!(why == 1 || why == 5, "a guild mage told someone outside the guild"),
            gift::R_PUPIL => assert!(why == 0 || why == 2, "a pupil went past their master"),
            _ => {}
        }
        if why == 0 {
            assert_eq!(to, g.master);
        }
        if why == 2 {
            assert_eq!(w.p(to).occupation, Occupation::ShrineKeeper);
        }
    }
    // more than one kind of confidant exists in a world
    assert!(seen.iter().filter(|&&n| n > 0).count() >= 3, "{seen:?}");
}
