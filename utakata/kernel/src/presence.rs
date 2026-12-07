//! What can be seen in a place right now, as data: where each person is at
//! this hour, the sky as fields, the fields' state, and the marks the past
//! has left on the place (burnt houses, new graves, the flood line).
//!
//! Whereabouts follow from a person's work, age, health and the hour, and
//! from the month (no one is in the field in deep winter, everyone is at
//! harvest). The sky fields are read from the same choice as the sky
//! sentence, so the two never disagree.
use crate::economy;
use crate::events::*;
use crate::ids::*;
use crate::model::*;
use crate::narrate as n;
use crate::rng::Rng;
use crate::time::*;
use crate::world::World;
use serde::Serialize;

/// Where someone is: home (indoors), bed (laid up at home), field, pasture,
/// forest, shore, workshop, market, shrine, well, road (out and about in the
/// place), away (not in the place at all).
/// lodging: a family whose house burned sleeps under someone else's roof.
pub const PLACES: [&str; 13] = ["home", "bed", "field", "pasture", "forest", "shore", "workshop", "market", "shrine", "well", "road", "away", "lodging"];

/// Where `p` is at `slot` (0 morning .. 3 night) of today, seen from `here`.
pub fn whereabouts(w: &World, p: PersonId, here: SettleId, slot: u8) -> &'static str {
    let x = w.p(p);
    if !w.present(p) || x.home != here {
        return "away";
    }
    if matches!(x.health, Health::Ill { .. } | Health::Failing { .. } | Health::Bedridden { .. }) {
        return "bed";
    }
    let day = w.day;
    let age = x.age_on(day);
    let month = Date::from_day(day).month;
    let doy = day_of_year(day);
    let harvest = economy::harvest_doy(here);
    let harvesting = (harvest..harvest + 12).contains(&doy);
    let winter = month >= 10 || month == 12;
    let mut rng = Rng::keyed(w.seed, p.0 as u64, day as i64 * 4 + slot as i64, crate::purposes::ELF_DAY + 2);
    let roofless = w.h(x.household).burnt > 0;
    if slot == 3 {
        return if roofless { "lodging" } else { "home" };
    }
    if slot == 2 {
        // the evening: water fetched, a word at the well, the keeper at the shrine; most are in
        if x.occupation == Occupation::ShrineKeeper {
            return "shrine";
        }
        return if age >= 10 && rng.permille(150) { "well" } else if age >= 14 && rng.permille(100) { "road" } else { "home" };
    }
    if age < 6 {
        return "home";
    }
    if age < 12 {
        return if harvesting { "field" } else if rng.permille(500) { "road" } else { "home" };
    }
    if harvesting && w.s(here).plots_total > 0 && !matches!(x.occupation, Occupation::ShrineKeeper | Occupation::Guard | Occupation::Clerk | Occupation::Merchant) {
        return "field";
    }
    match x.occupation {
        Occupation::Farmer | Occupation::Laborer => if winter { if rng.permille(300) { "road" } else { "home" } } else { "field" },
        Occupation::Herder => if winter { "home" } else { "pasture" },
        Occupation::Hunter | Occupation::Woodcutter => "forest",
        Occupation::Fisher => if winter && slot == 1 { "home" } else { "shore" },
        Occupation::Miller | Occupation::Smith | Occupation::Carpenter | Occupation::Brewer | Occupation::Apprentice => "workshop",
        Occupation::Weaver => "home",
        Occupation::Merchant => "market",
        Occupation::ShrineKeeper => "shrine",
        Occupation::Healer => if rng.permille(400) { "road" } else { "home" },
        Occupation::Guard | Occupation::Clerk => "road",
        Occupation::Elder | Occupation::Child => if slot == 1 && rng.permille(300) { "road" } else { "home" },
    }
}

/// The sky as fields.
#[derive(Serialize)]
pub struct Sky {
    /// What is falling now: none, rain, snow, hail.
    pub falling: &'static str,
    /// calm, breeze, strong.
    pub wind: &'static str,
    /// clear, broken, overcast.
    pub cloud: &'static str,
    /// Snow on the ground.
    pub snow_lying: bool,
    /// What fell earlier today and has stopped ("hail"), if anything.
    pub earlier_today: Option<&'static str>,
    /// The slot a hailstorm fell in today (morning, midday, evening), if one did.
    pub hail_slot: Option<&'static str>,
}

/// The part of the day the hailstorm over `s` on `day` fell in (0 morning,
/// 1 midday, 2 evening): the slot of that day's Hail event, the same one the
/// news and the chronicle tell it at.
pub fn hail_slot(w: &World, s: SettleId, day: Day) -> u8 {
    w.log.at(s).iter().rev().map(|&e| &w.log.events[e.ix()]).take_while(|e| e.day >= day).find(|e| e.kind == EventKind::Hail && e.day == day).map_or_else(|| crate::world::hail_slot_of(w.seed, s, day), |e| e.slot.min(3))
}

/// The sky over `s` now, read from the same sentence the scene shows.
pub fn sky(w: &World, s: SettleId) -> Sky {
    let line = crate::scene::sky_line(w, s);
    let has = |k: &str| line.contains(k);
    let month = Date::from_day(w.day).month;
    let hail_today = w.log.at(s).iter().rev().take(40).any(|&e| w.log.events[e.ix()].kind == EventKind::Hail && w.log.events[e.ix()].day == w.day);
    let hs = hail_slot(w, s, w.day);
    let now = w.player.slot.min(3);
    let falling = if hail_today && now == hs {
        "hail"
    } else if has("雨が降") || has("雨が降りやまない") || has("しとしと") {
        "rain"
    } else if has("雪が降") || (has("吹雪")) {
        "snow"
    } else {
        "none"
    };
    let wind = if has("吹きつけ") || has("乾いた風が土ぼこり") || has("吹雪") {
        "strong"
    } else if has("風") {
        "breeze"
    } else {
        "calm"
    };
    let cloud = if falling != "none" || has("低い雲") || has("垂れこめ") || has("日が差さない") {
        "overcast"
    } else if has("雲ひとつなく") || has("澄んだ空") || has("空が高く") || has("日ざし") {
        "clear"
    } else {
        "broken"
    };
    let snow_lying = has("雪が積も") || has("雪は軒") || has("雪が深") || has("雪かき") || (month >= 11 || month == 1) && has("雪");
    let earlier_today = if hail_today && now > hs { Some("hail") } else { None };
    let hail_slot = if hail_today { Some(crate::mage::slot_key(hs)) } else { None };
    Sky { falling, wind, cloud, snow_lying, earlier_today, hail_slot }
}

/// The fields of `s`: sown, growing, ripe, cut, fallow; and what struck them this year.
#[derive(Serialize)]
pub struct Fields {
    pub state: &'static str,
    pub struck_by: Option<&'static str>,
    /// The crop has come back from what struck it (mended, or the bad weather lifted).
    pub recovered: bool,
    pub plots: u16,
}

pub fn fields(w: &World, s: SettleId) -> Fields {
    let day = w.day;
    let month = Date::from_day(day).month;
    let doy = day_of_year(day);
    let harvest = economy::harvest_doy(s);
    let state = match month {
        1 => "fallow",
        2 => "sown",
        3..=6 => "growing",
        _ if doy < harvest && month <= 8 => "ripe",
        _ if doy < harvest + 60 => "cut",
        _ => "fallow",
    };
    let state = if month == 7 { "ripening" } else { state };
    let yr = year_of(day);
    let struck_by = w.log.at(s).iter().rev().map(|&e| &w.log.events[e.ix()]).take_while(|e| year_of(e.day) == yr).find_map(|e| match e.kind {
        EventKind::Drought => Some("drought"),
        EventKind::Blight => Some("blight"),
        EventKind::Hail => Some("hail"),
        EventKind::Frost => Some("frost"),
        EventKind::Flood => Some("flood"),
        EventKind::LongRain => Some("long_rain"),
        _ => None,
    });
    let damaged = matches!(w.s(s).weather, Weather::Drought | Weather::Blight | Weather::Hail | Weather::Frost | Weather::Flood | Weather::LongRain);
    let recovered = struck_by.is_some() && !damaged;
    Fields { state, struck_by, recovered, plots: w.s(s).plots_total }
}

/// A mark the past has left on the place.
#[derive(Serialize)]
pub struct Mark {
    /// burnt_house, grave, flood_line, rebuilt_house.
    pub kind: &'static str,
    pub day: Day,
    pub event: u32,
    /// The household (burnt / rebuilt houses) or person (graves), or -1.
    pub who: i64,
    pub text: String,
}

/// The marks on `s`: houses standing burnt now, houses rebuilt in the last
/// three years, graves dug in the last year, and the flood line of the last
/// flood within ten years.
pub fn marks(w: &World, s: SettleId) -> Vec<Mark> {
    let day = w.day;
    let mut v = Vec::new();
    for &h in &w.s(s).households {
        let hh = w.h(h);
        if hh.burnt > 0 && hh.dissolved.is_none() {
            let ev = w.log.at(s).iter().rev().map(|&e| &w.log.events[e.ix()]).find(|e| e.kind == EventKind::Fire && e.b == h.0 as i32);
            v.push(Mark { kind: "burnt_house", day: hh.burnt, event: ev.map_or(u32::MAX, |e| e.id.0), who: h.0 as i64, text: format!("{}の家の焼け跡。まだ屋根がない。", n::person_ref(w, hh.head, n::RefStyle::Trade, day)) });
        }
    }
    for &e in w.log.at(s).iter().rev() {
        let ev = &w.log.events[e.ix()];
        if day - ev.day > 10 * DAYS_PER_YEAR {
            break;
        }
        match ev.kind {
            EventKind::Died if day - ev.day <= DAYS_PER_YEAR && ev.actor.is_some() && ev.actor.ix() < w.persons.len() => {
                v.push(Mark { kind: "grave", day: ev.day, event: ev.id.0, who: ev.actor.0 as i64, text: format!("{}の新しい墓。", n::full_name(w, ev.actor)) });
            }
            EventKind::Rebuilt if day - ev.day <= 3 * DAYS_PER_YEAR => {
                v.push(Mark { kind: "rebuilt_house", day: ev.day, event: ev.id.0, who: ev.b as i64, text: "建て直されたばかりの家。木の色がまだ新しい。".to_string() });
            }
            EventKind::Flood if !v.iter().any(|m| m.kind == "flood_line") => {
                v.push(Mark { kind: "flood_line", day: ev.day, event: ev.id.0, who: -1, text: format!("家々の壁に、{}年前の水の跡が残っている。", n::kanji(((day - ev.day) / DAYS_PER_YEAR).max(1))) });
            }
            _ => {}
        }
    }
    v
}

/// Once a month for a place: a burnt-out family builds again when it can,
/// and when it cannot, the neighbours raise the house for it in the end.
pub fn monthly(w: &mut World, s: SettleId) {
    let day = w.day;
    let month = Date::from_day(day).month;
    if month >= 10 {
        return; // no one raises a house in the frost
    }
    let hs: Vec<HouseId> = w.s(s).households.iter().copied().filter(|&h| w.h(h).burnt > 0 && w.h(h).dissolved.is_none()).collect();
    for h in hs {
        let since = day - w.h(h).burnt;
        let wealth = w.h(h).wealth;
        let (go, by_neighbours) = if since >= 60 && wealth >= 4 { (true, false) } else if since >= DAYS_PER_YEAR { (true, true) } else { (false, false) };
        if !go {
            continue;
        }
        if !by_neighbours {
            w.hm(h).wealth -= 4;
        }
        w.hm(h).burnt = 0;
        let fire = w.log.at(s).iter().rev().map(|&e| &w.log.events[e.ix()]).find(|e| e.kind == EventKind::Fire && e.b == h.0 as i32).map(|e| e.id);
        let head = w.h(h).head;
        let mut ev = w.ev(EventKind::Rebuilt, s).actor(head).a(by_neighbours as i32).b(h.0 as i32).sig(1).reason(Reason::Custom);
        if let Some(f) = fire {
            ev = ev.cause(f);
        }
        w.commit(ev);
    }
}

pub fn rebuilt_text(w: &World, ev: &Event, at: &str) -> String {
    let who = n::person_ref(w, ev.actor, n::RefStyle::Trade, ev.day);
    if ev.a == 1 {
        format!("{at}焼け出された{who}の家を、近所の者が総出で建て直した。")
    } else {
        format!("{at}焼け出された{who}の家が、建て直された。")
    }
}
