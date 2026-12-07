//! Things that read wrong once seen on a screen: weather that falls all day
//! after a storm at noon, struck fields that never mend, asides only the world
//! knows leaking into public text, a power lending what is not its own.
use utakata_kernel::events::EventKind;
use utakata_kernel::ids::*;
use utakata_kernel::model::*;
use utakata_kernel::{narrate as n, powers, presence, worldgen};

#[test]
fn hail_falls_in_one_part_of_the_day_and_fields_say_when_they_recover() {
    let mut w = worldgen::generate(20261207);
    // a hailstorm over a village today (the world's own path for bad weather showing)
    w.step(140);
    let s = w.settlements.iter().find(|x| x.kind != SettleKind::Town && x.culture < utakata_kernel::folk::ELF_CULTURE).map(|x| x.id).unwrap();
    w.sm(s).weather = Weather::Hail;
    w.sm(s).weather_event = EventId::NONE;
    utakata_kernel::economy::weather_shows(&mut w, s);
    assert!(w.log.events.iter().rev().take(50).any(|e| e.kind == EventKind::Hail && e.place == s && e.day == w.day));
    let hs = presence::hail_slot(&w, s, w.day);
    // the event itself is told at that slot (the day's news reads 朝/昼/夕方 from it)
    let ev = w.log.events.iter().rev().find(|e| e.kind == EventKind::Hail && e.place == s).unwrap();
    assert_eq!(ev.slot, hs);
    for slot in 0..4u8 {
        w.player.slot = slot;
        let sky = presence::sky(&w, s);
        assert_eq!(sky.falling == "hail", slot == hs, "slot {slot}, hail at {hs}: {}", sky.falling);
        assert_eq!(sky.earlier_today == Some("hail"), slot > hs);
    }
    let f = presence::fields(&w, s);
    assert_eq!(f.struck_by, Some("hail"));
    assert!(!f.recovered, "recovered the day it was struck");
    // the crop comes back (here: the year's weather lifted), and the fields say so
    w.sm(s).weather = Weather::Normal;
    let f = presence::fields(&w, s);
    assert_eq!(f.struck_by, Some("hail"));
    assert!(f.recovered);
}

#[test]
fn public_text_never_carries_what_no_one_knows() {
    let w = worldgen::generate(20261207);
    for ev in w.log.events.iter().rev().take(20000) {
        let t = n::render_event(&w, ev);
        assert!(!t.contains("誰も知らないが"), "{t}");
    }
    // the old powers are few, and only they and their own can deal in time or death
    let old = w.powers.iter().filter(|p| p.elder).count();
    assert!((1..=2).contains(&old), "{old}");
    for p in &w.powers {
        if matches!(p.domain, powers::D_TIME | powers::D_DEATH) {
            assert!(p.elder);
        }
        if p.liege != NONE_POWER {
            assert!(w.powers[p.liege as usize].elder, "{} answers to a power that is not old", p.name);
        }
    }
}
