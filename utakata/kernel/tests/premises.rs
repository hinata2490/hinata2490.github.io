//! World premises: mana in numbers (the consequences of docs/mana.md), mages
//! as people, elves with homes and kin, the powers behind the shrines, the
//! degree seen by peers and what follows, long stays, and the text these make.
use std::sync::OnceLock;
use utakata_kernel::events::{EventKind, Reason};
use utakata_kernel::ids::*;
use utakata_kernel::magic::{self, Caster};
use utakata_kernel::model::*;
use utakata_kernel::names::find_forbidden;
use utakata_kernel::world::World;
use utakata_kernel::{dwell, folk, gift, mage, mana, narrate as n, powers, talk, worldgen};

const SEED: u64 = 20261207;
const U: i32 = mana::UNIT;

fn start() -> World {
    static W: OnceLock<World> = OnceLock::new();
    W.get_or_init(|| worldgen::generate(SEED)).clone()
}

fn c(op: u8, q: u8, scope: u8, dur: u8, power: u8) -> Comp {
    Comp::new(op, q, scope, dur, power)
}

/// What an ordinary practitioner pays on rested ordinary land, over the four seasons.
fn ordinary(comp: &Comp) -> i32 {
    let l = magic::actual_law();
    let e = magic::Effects::default();
    (0..4).map(|k| magic::cost_under(&l, comp, &e, k * 90 + 10)).sum::<i32>() / 4
}

/// Walk to a place along the roads, as `travel` does.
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

fn ordinary_land(w: &World) -> i32 {
    let (lo, hi) = (mana::LAND_CLASSES[1].2, mana::LAND_CLASSES[1].3);
    let _ = w;
    (lo + hi) / 2 * U
}

// ----- mana: the numbers and what follows from them -----------------------------------------------

#[test]
fn mana_numbers_give_the_documented_consequences() {
    use magic::*;
    let w = start();
    let land = ordinary_land(&w);
    // village rain: 1-3% of ordinary land
    let rain = ordinary(&c(O_ADD, Q_WATER, S_PLACE, D_DAY, 2));
    assert!(rain * 100 >= land && rain * 100 <= 3 * land, "village rain {} of land {}", rain / U, land / U);
    // ending a drought (a season of water): about a tenth
    let drought = ordinary(&c(O_ADD, Q_WATER, S_PLACE, D_SEASON, 2));
    assert!(drought * 20 >= land && drought * 5 <= land, "drought {} of land {}", drought / U, land / U);
    // fifty army mages burning, twice each in a day's battle: ordinary land runs dry
    let burn = ordinary(&c(O_ADD, Q_FIRE, S_PLACE, D_INSTANT, 3));
    assert!(burn * 50 * 2 >= land * 9 / 10, "battle {} vs land {}", burn * 100 / U, land / U);
    // a mortal illness: more than a village healer's vessel holds
    let mortal = ordinary(&c(O_ADD, Q_LIFE, S_PERSON, D_INSTANT, 2));
    assert!((5 * U..=20 * U).contains(&mortal), "mortal {}", mortal / U);
    // the player: village rain for about 30 units, from the vessel alone
    let eff = magic::efficiency_for(&w, Caster::Player, &c(O_ADD, Q_WATER, S_PLACE, D_DAY, 2));
    let mine = rain as i64 * eff as i64 / 1000;
    assert!((20 * U as i64..=40 * U as i64).contains(&mine), "player's rain {}", mine / U as i64);
    assert!(w.player.mana_max as i64 / mine >= 30, "rains from a full vessel {}", w.player.mana_max as i64 / mine);
    // a region's weather for a season is beyond even the player's vessel
    let region = ordinary(&c(O_CHANGE, Q_WATER, S_REGION, D_SEASON, 2)) as i64 * eff as i64 / 1000;
    assert!(region > w.player.mana_max as i64, "region {} vs vessel {}", region / U as i64, w.player.mana_max / U);
}

#[test]
fn a_village_healer_alone_cannot_mend_a_mortal_illness() {
    let w = start();
    let mortal = c(magic::O_ADD, magic::Q_LIFE, magic::S_PERSON, magic::D_INSTANT, 2);
    let need = magic::needs(&mortal, 0).iter().find(|x| x.0 == magic::T_PRECISION).map_or(0, |x| x.1);
    let healers: Vec<PersonId> = w.persons.iter().filter(|p| p.present() && p.folk == folk::HUMAN && gift::gift(&w, p.id).map_or(false, |g| g.role == gift::R_HEALER)).map(|p| p.id).collect();
    // (a sample, not a premise: enough healers to say "nearly none of them")
    assert!(healers.len() >= 5, "healers {}", healers.len());
    let able = healers.iter().filter(|&&h| magic::level_of(&w, Caster::Npc(h), magic::T_PRECISION) >= need && magic::level_of(&w, Caster::Npc(h), magic::Q_LIFE) >= 2).count();
    assert!(able * 10 <= healers.len(), "{able} of {} village healers could mend a mortal illness", healers.len());
    // ...and their vessels hold less than it costs
    let held = healers.iter().filter(|&&h| magic::vessel_of(&w, Caster::Npc(h)) >= ordinary(&mortal)).count();
    assert!(held * 5 <= healers.len(), "{held} of {} vessels hold a mortal healing", healers.len());
}

#[test]
fn draining_the_land_thins_harvests_magic_and_the_shrine_and_hurts_the_spring() {
    let mut w = start();
    let here = w.player.loc;
    let before_harvest = mana::harvest_factor(&w, here);
    let before_cost = mana::cost_factor(&w, here);
    let shrine = powers::power_at(&w, here);
    let before_power = shrine.map(|k| powers::strength(&w, k));
    let full = w.s(here).mana;
    // take most of it at once: gather into the vessel, spend, gather again
    let gather = c(magic::O_MOVE, magic::Q_MANA, magic::S_PLACE, magic::D_INSTANT, 3);
    let spend = c(magic::O_ADD, magic::Q_GROWTH, magic::S_PLACE, magic::D_LASTING, 3);
    let mark = w.log.events.len();
    for _ in 0..6 {
        let _ = magic::cast(&mut w, gather, magic::Args::default(), magic::How { venue: 5, slot: 3, ..Default::default() });
        let _ = magic::cast(&mut w, spend, magic::Args::default(), magic::How { venue: 5, slot: 3, ..Default::default() });
    }
    assert!(w.s(here).mana * 10 < full, "land {} of {}", w.s(here).mana, full);
    w.step(2);
    let kinds: Vec<EventKind> = w.log.events[mark..].iter().filter(|e| e.place == here).map(|e| e.kind).collect();
    assert!(kinds.contains(&EventKind::LandThin) && kinds.contains(&EventKind::SpringHurt), "{kinds:?}");
    assert!(mana::harvest_factor(&w, here) < before_harvest * 9 / 10);
    assert!(mana::cost_factor(&w, here) > before_cost * 11 / 10);
    if let (Some(k), Some(b)) = (shrine, before_power) {
        assert!(powers::strength(&w, k) * 2 < b, "shrine {} vs {}", powers::strength(&w, k), b);
    }
    // neighbours flow in slowly: a neighbour loses some, the drained land gains some
    let (nb, _) = w.neighbours(here).into_iter().min_by_key(|x| (x.1, x.0)).unwrap();
    let (m0, n0) = (w.s(here).mana, w.s(nb).mana);
    w.step(60);
    assert!(w.s(here).mana > m0, "no inflow");
    let _ = n0;
    // a hurt spring: after years it is still far from full (decades to centuries)
    w.step(5 * 360);
    assert!(mana::fill(&w, here) < 600, "fill after five years {}", mana::fill(&w, here));
    // the harvest says so, in the record
    let thin_harvest = w.log.at(here).iter().map(|&e| &w.log.events[e.ix()]).any(|e| e.kind == EventKind::Harvest && e.day > w.log.events[mark].day && e.reason == Reason::Magic);
    assert!(thin_harvest);
}

// ----- mages are people -----------------------------------------------------------------------------

#[test]
fn practitioners_are_ordinary_people_who_teach_steal_and_lose_workings() {
    let w = start();
    let with: usize = w.settlements.iter().filter(|s| !gift::practitioners(&w, s.id).is_empty()).count();
    assert!(with * 10 >= w.settlements.len() * 8, "{with} of {} places have practitioners", w.settlements.len());
    let mut roles = [0; 8];
    for p in w.persons.iter().filter(|p| p.present()) {
        if let Some(g) = gift::gift(&w, p.id) {
            roles[g.role as usize] += 1;
        }
    }
    for r in [gift::R_HEALER, gift::R_WEATHER, gift::R_GUILD, gift::R_COURT, gift::R_PUPIL] {
        assert!(roles[r as usize] > 0, "no {}: {roles:?}", gift::role_name(r));
    }
    let count = |k: EventKind| w.log.events.iter().filter(|e| e.kind == k).count();
    assert!(count(EventKind::Pupil) >= 30 && count(EventKind::Learned) >= 50, "pupil {} learned {}", count(EventKind::Pupil), count(EventKind::Learned));
    assert!(w.log.events.iter().any(|e| e.kind == EventKind::Learned && e.b == 1), "no working taken by watching");
    assert!(count(EventKind::Lost) > 0, "no working ever lost");
    // they cast through the same interpreter: some take, some fail
    let works: Vec<_> = w.log.events.iter().filter(|e| e.kind == EventKind::Working).collect();
    assert!(works.len() > 1000);
    assert!(works.iter().any(|e| e.b & 7 == 0) && works.iter().any(|e| e.b & 7 != 0));
    // three axes, not one: talent, sight and vessel are not the same ranking
    let gs: Vec<&Gift> = w.persons.iter().filter(|p| p.present()).filter_map(|p| p.gift.as_deref()).collect();
    assert!(gs.iter().any(|g| g.sight >= 50 && g.talent < 40) && gs.iter().any(|g| g.talent >= 60 && g.sight < 30));
}

#[test]
fn a_healer_lowers_deaths_from_grave_illness() {
    let w = start();
    let (mut tended, mut tended_died, mut alone, mut alone_died) = (0, 0, 0, 0);
    for e in w.log.events.iter().filter(|e| e.kind == EventKind::FellIll && e.a >= 3) {
        let p = w.p(e.actor);
        let worked = p.life.iter().any(|&x| {
            let v = &w.log.events[x.ix()];
            v.kind == EventKind::Working && v.patient == e.actor && v.causes[0] == e.id && v.b & 7 == 0
        });
        let died = p.life.iter().any(|&x| {
            let v = &w.log.events[x.ix()];
            v.kind == EventKind::Died && v.causes[0] == e.id
        });
        if worked {
            tended += 1;
            tended_died += died as i32;
        } else {
            alone += 1;
            alone_died += died as i32;
        }
    }
    assert!(tended >= 30 && alone >= 30, "tended {tended} alone {alone}");
    assert!(tended_died * 1000 / tended < alone_died * 1000 / alone, "tended {tended_died}/{tended} vs alone {alone_died}/{alone}");
}

// ----- the traveller is an elf, with a home and kin -------------------------------------------------

#[test]
fn the_traveller_is_an_elf_with_living_kin_and_elves_have_few_children() {
    let w = start();
    assert!(w.player.born_in.is_some());
    assert_eq!(w.s(w.player.born_in).culture, folk::ELF_CULTURE);
    assert!((w.day - w.player.born) / 360 >= 200);
    assert!(w.player.kin.len() >= 3, "kin {:?}", w.player.kin);
    for &(_, p) in &w.player.kin {
        assert!(w.present(p) && w.p(p).folk == folk::ELF);
        assert!(mage::memo(&w, p).is_some(), "kin with no memory of the traveller");
    }
    assert!(w.player.kin.iter().any(|k| k.0 == 0), "no mother");
    // elves live centuries; elf women have fewer children than human women
    let elves: Vec<&Person> = w.persons.iter().filter(|p| p.present() && p.folk == folk::ELF).collect();
    assert!(elves.len() >= 40);
    assert!(elves.iter().any(|p| p.years_on(w.day) >= 300));
    // children per century of a grown woman's life (elves grow up at forty)
    let per_century = |f: u8, grown: i32| {
        let ws: Vec<&Person> = w.persons.iter().filter(|p| p.present() && p.folk == f && p.sex == Sex::Female && p.years_on(w.day) >= grown + 10).collect();
        let kids: usize = ws.iter().map(|p| p.children.len()).sum();
        let years: i32 = ws.iter().map(|p| p.years_on(w.day) - grown).sum();
        kids as i64 * 100_000 / years.max(1) as i64
    };
    let (elf, human) = (per_century(folk::ELF, 40), per_century(folk::HUMAN, 16));
    assert!(elf * 4 < human, "children per century of adult life (x1000): elf {elf} human {human}");
    // someone in a human village remembers the traveller from long ago
    assert!(w.persons.iter().any(|p| p.present() && p.folk == folk::HUMAN && p.memo.as_ref().map_or(false, |m| m.first < w.day - 40 * 360)));
}

#[test]
fn kin_meet_the_traveller_at_home_each_in_their_own_words() {
    let mut w = start();
    let home = w.player.born_in;
    go(&mut w, home);
    let mut said: Vec<String> = Vec::new();
    for (_, p) in w.player.kin.clone() {
        if !w.present(p) || w.p(p).home != home {
            continue;
        }
        let s = talk::talk(&mut w, p).unwrap();
        assert_eq!(s.scene, "kin");
        let key = if s.choices.iter().any(|c| c.0 == "home") { "home" } else { &s.choices[0].0 };
        let r = talk::say(&mut w, key).unwrap();
        said.extend(r.lines.iter().cloned());
        let r = talk::say(&mut w, &r.choices[0].0.clone());
        if let Ok(r) = r {
            said.extend(r.lines.iter().cloned());
        }
    }
    assert!(said.len() >= 4);
    let mut sorted = said.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted.len(), said.len(), "two kin said the same line: {said:?}");
}

// ----- the degree, and what follows ------------------------------------------------------------------

#[test]
fn a_peer_reads_the_degree_and_the_court_follows() {
    let mut w = start();
    // a place with a practitioner who perceives
    let s = w.settlements.iter().filter(|s| s.culture < folk::ELF_CULTURE).find(|s| s.residents.iter().any(|&r| gift::gift(&w, r).map_or(false, |g| g.sight >= 45 && g.role != gift::R_PUPIL))).map(|s| s.id).unwrap();
    go(&mut w, s);
    w.step(2);
    let mark = w.log.events.len();
    let big = c(magic::O_ADD, magic::Q_GROWTH, magic::S_PLACE, magic::D_LASTING, 2);
    let r = magic::cast(&mut w, big, magic::Args::default(), magic::How { venue: 2, slot: 1, ..Default::default() }).unwrap();
    assert_eq!(r.land_drawn, 0, "the player drew land for this");
    let noticed: Vec<PersonId> = w.log.events[mark..].iter().filter(|e| e.kind == EventKind::Noticed).map(|e| e.actor).collect();
    assert!(!noticed.is_empty() && noticed.len() <= 2, "noticed {noticed:?}");
    // ordinary folk who saw it took it for skill, not degree: none of them noticed
    for q in &noticed {
        assert!(gift::gift(&w, *q).map_or(false, |g| g.sight >= 20));
    }
    // the same day, a second working does not make them notice twice
    let _ = magic::cast(&mut w, big, magic::Args::default(), magic::How { venue: 2, slot: 1, ..Default::default() });
    let twice = w.log.events[mark..].iter().filter(|e| e.kind == EventKind::Noticed).count();
    assert_eq!(twice, noticed.len());
    // the peer has words for it
    w.step(1);
    let (sc, _) = talk::scene_for(&w, noticed[0]).expect("no scene");
    assert_eq!(sc.id, "peer");
    // and word goes on from them, as real events: to whom depends on who they are
    let mark = w.log.events.len();
    w.step(3 * 360);
    let told = w.log.events[mark..].iter().filter(|e| e.kind == EventKind::Intrigue && e.a == utakata_kernel::court::TOLD).count();
    assert!(told > 0, "no one passed the word on");
    // no blade comes for a traveller who has given no one cause: an attempt needs a plot behind it
    for e in w.log.events[mark..].iter().filter(|e| e.kind == EventKind::Court && e.a == 4) {
        let hired = w.log.get(e.causes[0]).unwrap();
        assert_eq!(hired.kind, EventKind::Intrigue);
    }
}

// ----- powers behind the shrines ---------------------------------------------------------------------

#[test]
fn prayer_works_sometimes_for_reasons() {
    let mut w = start();
    let ans = w.log.events.iter().filter(|e| e.kind == EventKind::Prayer && e.b & 1 == 1).count();
    let un = w.log.events.iter().filter(|e| e.kind == EventKind::Prayer && e.b & 1 == 0).count();
    assert!(ans > 0 && un > ans, "answered {ans} unanswered {un}");
    // out of its domain: never
    let here = w.player.loc;
    let k = powers::power_at(&w, here).unwrap();
    let dom = w.powers[k as usize].domain;
    let other = (0..powers::ASKS.len()).find(|&a| powers::ASKS[a].2 != dom).unwrap();
    for _ in 0..10 {
        let r = powers::pray(&mut w, mage::PLAYER, here, other, PersonId::NONE, EventId::NONE);
        assert!(!r.answered);
        w.step(1);
    }
    // a generous power on rested land, asked within its domain: answered at least once in ten days
    let gen = w.powers.iter().position(|p| p.temper == 0 && p.domain == powers::D_RAIN);
    if let Some(g) = gen {
        let seat = w.powers[g].seat;
        go(&mut w, seat);
        let ask = (0..powers::ASKS.len()).find(|&a| powers::ASKS[a].2 == powers::D_RAIN).unwrap();
        let mut any = false;
        for _ in 0..10 {
            let r = powers::pray(&mut w, mage::PLAYER, seat, ask, PersonId::NONE, EventId::NONE);
            any |= r.answered;
            w.step(1);
        }
        assert!(any || w.powers[g].held_until >= w.day, "a generous power never answered");
    }
    // festivals feed the powers (land mana passes to them)
    assert!(w.log.events.iter().filter(|e| e.kind == EventKind::Festival).count() > 100);
}

#[test]
fn old_powers_offer_terms() {
    let mut w = start();
    // time and death are few: not behind every shrine
    let old: Vec<usize> = (0..w.powers.len()).filter(|&k| matches!(w.powers[k].domain, powers::D_TIME | powers::D_DEATH)).collect();
    assert!(!old.is_empty() && old.len() <= 2, "old powers: {}", old.len());
    assert!(old.iter().all(|&k| w.powers[k].elder && w.powers[k].wants != 0));
    // a small power with no lord has nothing of time or death to lend, however long the vigil
    let small = (0..w.powers.len()).find(|&k| !w.powers[k].elder && w.powers[k].liege == NONE_POWER).expect("no small power");
    let sseat = w.powers[small].seat;
    go(&mut w, sseat);
    for a in 0..powers::ASKS.len() {
        let r = powers::vigil(&mut w, mage::PLAYER, sseat, a, PersonId::NONE, EventId::NONE, 10);
        assert!(r.offer.is_none(), "a village power offered what is not its own");
    }
    // an old one, at its own seat, after a vigil of some days
    let k = old[0];
    let seat = w.powers[k].seat;
    go(&mut w, seat);
    let r = powers::pray(&mut w, mage::PLAYER, seat, 0, PersonId::NONE, EventId::NONE);
    assert!(r.offer.is_none(), "an old power stirred for a single morning");
    let mut offered = None;
    for a in 0..powers::ASKS.len() {
        let r = powers::vigil(&mut w, mage::PLAYER, seat, a, PersonId::NONE, EventId::NONE, 5);
        if r.offer.is_some() {
            // the vigil and the voice are one happening
            let text = n::render_event(&w, &w.log.events[r.event.ix()]);
            assert!(!text.contains("何も起きなかった"), "{text}");
            offered = r.offer;
            break;
        }
    }
    let i = offered.expect("the old power named no terms");
    assert!(!powers::terms_text(&w, i).is_empty());
}

// ----- long stays ------------------------------------------------------------------------------------

#[test]
fn a_long_stay_has_content() {
    let mut w = start();
    let r = dwell::dwell(&mut w, dwell::PRACTICE, 180).unwrap();
    assert!(!r.events.is_empty(), "half a year of practice and nothing happened");
    let r = dwell::dwell(&mut w, dwell::TEACH, 720).unwrap();
    let pupils: Vec<PersonId> = r.events.iter().map(|&e| &w.log.events[e.ix()]).filter(|e| e.kind == EventKind::Pupil && e.actor == mage::PLAYER).map(|e| e.patient).collect();
    assert!(!pupils.is_empty(), "two years teaching and no pupil");
    let taught = r.events.iter().filter(|&&e| w.log.events[e.ix()].kind == EventKind::Learned).count();
    assert!(taught >= 2, "taught {taught}");
    // what the pupil learned is theirs: they know it and cast it
    assert!(gift::gift(&w, pupils[0]).map_or(false, |g| !g.known.is_empty()));
    let r = dwell::dwell(&mut w, dwell::NEIGHBOUR, 360).unwrap();
    assert!(r.events.iter().any(|&e| w.log.events[e.ix()].b < 0), "a year as a neighbour and nothing shared");
    // after a year here, people know the traveller's name
    let speaker = w.s(w.player.loc).residents.iter().copied().find(|&p| w.p(p).age_on(w.day) >= 20 && talk::scene_for(&w, p).map_or(false, |(s, _)| s.id == "plea"));
    if let Some(p) = speaker {
        let s = talk::talk(&mut w, p).unwrap();
        assert!(!s.lines.join("").contains("旅の"), "a neighbour of years addressed as a traveller: {:?}", s.lines);
    }
}

// ----- the text ----------------------------------------------------------------------------------------

#[test]
fn the_new_events_read_clean() {
    let w = start();
    let kinds = [EventKind::Working, EventKind::Learned, EventKind::Lost, EventKind::Pupil, EventKind::Prayer, EventKind::Festival, EventKind::LandThin, EventKind::SpringHurt];
    let mut seen = 0;
    for e in w.log.events.iter().filter(|e| kinds.contains(&e.kind)).step_by(7) {
        let t = n::render_event(&w, e);
        assert!(!t.is_empty());
        assert!(find_forbidden(&t).is_none(), "forbidden word in {t}");
        assert!(!t.contains("{") && !t.contains("NONE"), "{t}");
        seen += 1;
    }
    assert!(seen > 200);
    // no census lines, no doubled quotes in small talk, "どういうわけか" not everywhere
    let mut w = w;
    let here = w.player.loc;
    let people: Vec<PersonId> = w.s(here).residents.iter().copied().filter(|&p| w.p(p).age_on(w.day) >= 10).take(40).collect();
    let mut lines: Vec<String> = Vec::new();
    for p in people {
        if let Ok(s) = talk::talk(&mut w, p) {
            lines.extend(s.lines);
        }
    }
    for l in &lines {
        assert!(!l.contains("」「"), "two quotes glued: {l}");
        assert!(!l.contains("人を見送って"), "census line: {l}");
        assert!(find_forbidden(l).is_none(), "{l}");
    }
    let all: String = w.log.events.iter().rev().take(3000).map(|e| n::render_event(&w, e)).collect();
    assert!(all.matches("どういうわけか").count() * 50 < 3000);
}

#[test]
fn two_speakers_of_one_plea_do_not_say_the_same_thing() {
    let mut w = start();
    let mut found = 0;
    for _ in 0..30 {
        let here = w.player.loc;
        let pleas: Vec<PersonId> = w.s(here).residents.iter().copied().filter(|&p| talk::scene_for(&w, p).map_or(false, |(s, _)| s.id == "plea")).take(3).collect();
        if pleas.len() >= 2 {
            let a = talk::talk(&mut w, pleas[0]).unwrap();
            let a2 = talk::say(&mut w, "ask").map(|r| r.lines).unwrap_or_default();
            let b = talk::talk(&mut w, pleas[1]).unwrap();
            let b2 = talk::say(&mut w, "ask").map(|r| r.lines).unwrap_or_default();
            let strip = |v: &[String], who: PersonId| v.iter().map(|l| l.replace(&w.p(who).given, "")).collect::<Vec<_>>();
            assert_ne!(strip(&a.lines, pleas[0]), strip(&b.lines, pleas[1]), "same opening");
            if !a2.is_empty() && !b2.is_empty() {
                assert_ne!(strip(&a2, pleas[0]), strip(&b2, pleas[1]), "same telling");
            }
            found += 1;
            break;
        }
        // move on until somewhere is in trouble
        let next = w.neighbours(here).into_iter().map(|x| x.0).max_by_key(|&s| (mage::trouble(&w, s).is_some(), s)).unwrap();
        go(&mut w, next);
        w.step(20);
    }
    assert!(found > 0, "no place with two pleas in thirty moves");
}
