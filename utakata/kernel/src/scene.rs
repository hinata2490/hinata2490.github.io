//! The mage's minimal presence: what somebody standing in a settlement can
//! see today and has come to hear. Everything here is derived from the world
//! state and the log — looking never creates an event, and a scene never
//! asserts a happening that is not in the log. (Season, sky and the routine of
//! work are described freely; they are not happenings.)
//!
//! Fated ends (who will die, who will recover, this year's weather before it
//! shows) are in the queue but are never surfaced here: only what the people
//! of the place know — weddings, funerals, births awaited, birthdays, harvest.

use crate::economy;
use crate::events::{Event, EventKind, Reason};
use crate::ids::*;
use crate::model::*;
use crate::narrate::{self as n, kanji, RefStyle};
use crate::purposes as P;
use crate::rng::Rng;
use crate::time::*;
use crate::world::World;
use serde::Serialize;

/// Days a household is in mourning after a death.
pub const MOURNING_DAYS: i32 = 49;

#[derive(Clone, Debug, Serialize)]
pub struct PersonTag {
    pub id: u32,
    pub name: String,
}

/// One thing to notice. `kind` is a stable ASCII key for the UI.
#[derive(Clone, Debug, Serialize)]
pub struct Item {
    pub kind: &'static str,
    pub text: String,
    pub people: Vec<PersonTag>,
    /// Day it happened / began, when there is one.
    pub day: Option<Day>,
    /// The log event behind it, when there is one.
    pub event: Option<u32>,
}

/// A dated item people of the place know is coming.
#[derive(Clone, Debug, Serialize)]
pub struct CalendarEntry {
    pub day: Day,
    pub date: String,
    pub in_days: i32,
    pub kind: &'static str,
    pub text: String,
    pub people: Vec<PersonTag>,
}

/// Someone seen about the place.
#[derive(Clone, Debug, Serialize)]
pub struct Seen {
    pub id: u32,
    pub name: String,
    /// 粉挽きのハンネ
    pub label: String,
    pub age: i32,
    pub line: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Scene {
    pub day: Day,
    pub date: String,
    pub settlement: u16,
    pub name: String,
    pub season: &'static str,
    /// Season and sky.
    pub sky: String,
    /// One line on how the place feels today.
    pub feel: String,
    /// Births, deaths and weddings here since the new year.
    pub year_line: String,
    /// What happened here today (log events, with the time of day).
    pub today: Vec<Item>,
    /// Standing situations, from the state.
    pub ongoing: Vec<Item>,
    /// What happened here in the last fourteen days and is not told above.
    pub recent: Vec<Item>,
    /// News from elsewhere that arrived in the last six days.
    pub heard: Vec<Item>,
    pub upcoming: Vec<CalendarEntry>,
    pub people: Vec<Seen>,
    /// today + ongoing + recent + heard + upcoming.
    pub notable_count: usize,
}

/// A piece of news as it reaches a listener.
#[derive(Clone, Debug, Serialize)]
pub struct News {
    pub id: u32,
    pub day: Day,
    pub date: String,
    /// Day the listener came to know of it.
    pub heard: Day,
    /// Happened where the listener is (or set out from there): known at once.
    pub local: bool,
    pub sig: u8,
    pub kind: &'static str,
    pub place: i32,
    pub text: String,
    pub actors: Vec<u32>,
}

pub fn tag(w: &World, p: PersonId) -> PersonTag {
    PersonTag { id: p.0, name: n::full_name(w, p) }
}

fn tags(w: &World, ps: &[PersonId]) -> Vec<PersonTag> {
    let mut out: Vec<PersonTag> = Vec::new();
    for &p in ps {
        if p.is_some() && !out.iter().any(|t| t.id == p.0) {
            out.push(tag(w, p));
        }
    }
    out
}

fn tr(w: &World, p: PersonId) -> String {
    n::person_ref(w, p, RefStyle::Trade, w.day)
}

fn pick<'a>(w: &World, key: u64, tick: Day, lines: &[&'a str]) -> &'a str {
    let mut rng = Rng::keyed(w.seed, key, tick as i64, P::SCENE_LINE);
    lines[rng.below(lines.len() as u32) as usize]
}

/// 三日前から / 二週前から …
fn since_text(now: Day, then: Day) -> String {
    match now - then {
        i32::MIN..=0 => "今日から".to_string(),
        1 => "昨日から".to_string(),
        d => format!("{}前から", n::span_text(d)),
    }
}

/// 昨日 / 三日前に / 先月に — for "…に亡くし" sentences.
fn ago(now: Day, then: Day) -> String {
    match now - then {
        i32::MIN..=0 => "今日".to_string(),
        1 => "昨日".to_string(),
        2 => "一昨日".to_string(),
        _ => format!("{}に", n::relative_text(now, then)),
    }
}

/// 明日 / あさって / 五日後
fn in_days_text(d: i32) -> String {
    match d {
        i32::MIN..=0 => "今日".to_string(),
        1 => "明日".to_string(),
        2 => "あさって".to_string(),
        _ => format!("{}日後", kanji(d)),
    }
}

fn weather_known(w: &World, st: &Settlement) -> Option<Weather> {
    let ev = w.log.get(st.weather_event)?;
    // known from the day it showed until the harvest is in
    let harvest = year_start(year_of(w.day)) + economy::harvest_doy(st.id);
    if year_of(ev.day) == year_of(w.day) && w.day <= harvest + 6 {
        Some(st.weather)
    } else {
        None
    }
}

// ----- sky and feel -----------------------------------------------------------------------------

/// Season and sky: routine imagery by month, bent by what the year has shown.
pub fn sky_line(w: &World, s: SettleId) -> String {
    let st = w.s(s);
    let day = w.day;
    let month = Date::from_day(day).month;
    let key = s.0 as u64;
    let tick = day / 3;
    let coast = st.terrain == Terrain::Coast;
    if st.hard_winter_until >= day && w.log.get(st.winter_event).is_some() {
        return pick(w, key, tick, &["例年にない寒さが続いている。雪は軒に届くほど深い。", "雪が深く、家々のあいだには細い踏み跡しかない。", "凍える風が吹きつけ、外に出る人はまばらだ。"]).to_string();
    }
    match weather_known(w, st) {
        Some(Weather::Drought) if (4..=8).contains(&month) => {
            return pick(w, key, tick, &["雨のない日が続き、畑の土は白くひび割れている。", "空は今日も雲ひとつなく、井戸の水かさが減っている。", "乾いた風が土ぼこりを巻き上げている。"]).to_string();
        }
        Some(Weather::LongRain) if (4..=8).contains(&month) => {
            return pick(w, key, tick, &["今日も雨が降りやまない。畑には水がたまっている。", "低い雲が垂れこめ、もう幾日も日が差さない。", "ぬかるんだ道に、荷車の轍が深く残っている。"]).to_string();
        }
        _ => {}
    }
    let harvest = economy::harvest_doy(s);
    let doy = day_of_year(day);
    let lines: &[&str] = match month {
        1 => &["軒の氷柱が溶け、道はぬかるんでいる。", "雪解け水が小川を太らせ、畑の黒い土が顔を出しはじめた。", "日なたの雪は消え、早い草の芽がのぞいている。"],
        2 => &["木々の枝先が、うっすらと緑にけぶっている。", "つばめが軒先に戻ってきた。畑では種まきが進んでいる。", "風はまだ冷たいが、日ざしは日ごとに強くなっている。"],
        3 => &["果樹の花が満開で、蜜を集める蜂の羽音がする。", "野に花が咲き、蝶が畑の縁を舞っている。", "風が甘く、どの家の庭先にも洗い物がはためいている。"],
        4 => &["若葉が陽に透け、麦は膝の高さまで伸びた。", "夕暮れが長くなり、子どもたちが遅くまで外で遊んでいる。", "草いきれのする道を、荷車がゆっくり行き交っている。"],
        5 => &["しとしとと雨が降り、軒から雫が落ちている。", "雨あがりの道に、水たまりが光っている。", "低い雲の下で、畑の緑がいっそう濃い。"],
        6 => {
            if coast {
                &["日が落ちると、浜のほうから涼しい風が来る。", "夜になっても風がぬるく、戸を開けたまま涼む家が多い。", "蝉が鳴きはじめた。"]
            } else {
                &["日が落ちると、水辺に蛍が灯る。", "夜になっても風がぬるく、戸を開けたまま涼む家が多い。", "蝉が鳴きはじめた。夕立のあとは土の匂いがする。"]
            }
        }
        7 => &["蝉しぐれのなか、麦の穂が色づいてきた。", "入道雲が立ち、畑の上をとんぼが行き交っている。", "穂が出そろい、畑は金色に変わりつつある。"],
        8 => {
            if doy < harvest {
                &["刈り入れを前に、どの家でも鎌を研ぐ音がする。", "麦畑は金色に波打ち、刈り入れを待つばかりだ。", "朝晩の風に、秋の気配が混じりはじめた。"]
            } else {
                &["刈り株の残る畑で、子どもたちが落ち穂を拾っている。", "赤とんぼが群れて飛び、脱穀の音が一日じゅう聞こえる。", "麦わらの山があちこちに積まれている。"]
            }
        }
        9 => &["木々が色づき、落ち葉が道を埋めている。", "朝晩の冷えこみが増し、炉に火を入れる家が出てきた。", "澄んだ空を、渡り鳥の列が南へ過ぎていく。"],
        10 => &["朝、畑に霜が降りていた。", "薪を割る音があちこちから聞こえる。", "吐く息が白い。冬支度が急がれている。"],
        11 => &["雪が積もり、屋根も道も白い。", "家々の煙突から、煙がまっすぐ昇っている。", "朝から雪かきの音が続いている。"],
        _ => &["一年でいちばん寒い時期で、人は炉端を離れたがらない。", "凍った道を、人々が足もとを確かめながら歩いている。", "寒さは厳しいが、日は少しずつ長くなってきた。"],
    };
    pick(w, key, tick, lines).to_string()
}

/// One line on how the place feels, from its state.
fn feel_line(w: &World, s: SettleId, today: &[&Event], mourning: usize) -> String {
    let st = w.s(s);
    let name = n::sname_long(w, s);
    let kind = n::kind_word(st);
    let base = format!("{name}。{}軒に{}人ほどが暮らしている。", kanji(st.households.len() as i32), kanji(round_pop(st.residents.len() as i32)));
    let doy = day_of_year(w.day);
    let harvest = economy::harvest_doy(s);
    let mood = if today.iter().any(|e| e.kind == EventKind::Married) {
        format!("今日は祝言があり、{kind}は華やいでいる。")
    } else if today.iter().any(|e| e.kind == EventKind::Funeral && e.sig >= 1) {
        format!("今日は弔いがあり、{kind}は静かだ。")
    } else if st.shortage_since.is_some() {
        format!("食べ物が乏しく、通りに人影は少ない。")
    } else if (harvest..harvest + 12).contains(&doy) && st.plots_total > 0 {
        format!("刈り入れの最中で、手の空いた者はみな畑に出ている。")
    } else if mourning >= 3 && mourning * 120 >= st.residents.len() {
        format!("このところ弔いが続き、{kind}は沈んでいる。")
    } else if st.prosperity >= 700 {
        format!("蔵にも家々にも余裕があり、暮らしは落ち着いている。")
    } else if st.prosperity < 350 {
        format!("暮らし向きは楽ではなく、繕いの跡の目立つ家が多い。")
    } else {
        match st.terrain {
            Terrain::Coast => "潮の匂いのする、静かな浜の暮らしだ。".to_string(),
            Terrain::Forest => "森に抱かれた、静かな暮らしだ。".to_string(),
            Terrain::Mountain => "山に囲まれた、静かな暮らしだ。".to_string(),
            Terrain::River => "川の音の絶えない、穏やかな暮らしだ。".to_string(),
            Terrain::Hill => "丘に羊の散らばる、穏やかな暮らしだ。".to_string(),
            Terrain::Plain => "畑のひろがる、穏やかな暮らしだ。".to_string(),
        }
    };
    format!("{base}{mood}")
}

fn round_pop(p: i32) -> i32 {
    if p < 30 {
        p
    } else if p < 200 {
        (p + 5) / 10 * 10
    } else {
        (p + 25) / 50 * 50
    }
}

// ----- the public calendar ------------------------------------------------------------------------

/// Dated items within `days` that people of `s` know are coming: weddings,
/// funerals, births awaited, coming-of-age birthdays, the harvest, the new year.
pub fn calendar(w: &World, s: SettleId, days: i32) -> Vec<CalendarEntry> {
    let now = w.day;
    let until = now + days.clamp(0, 720);
    let st = w.s(s);
    let mut out: Vec<CalendarEntry> = Vec::new();
    let mut push = |day: Day, kind: &'static str, text: String, people: Vec<PersonTag>| {
        out.push(CalendarEntry { day, date: n::month_day_text(day), in_days: day - now, kind, text, people });
    };
    for (&day, items) in w.queue.range(now + 1..=until) {
        for item in items {
            match *item {
                Scheduled::Wedding(m, f) => {
                    let (hm, hf) = (w.p(m).home, w.p(f).home);
                    if hm != s && hf != s {
                        continue;
                    }
                    let text = if hm == hf {
                        format!("{}と{}の祝言。", tr(w, m), tr(w, f))
                    } else if hf == s {
                        format!("{}の{}と、{}の祝言。", n::sname(w, hm), tr(w, m), tr(w, f))
                    } else {
                        format!("{}と、{}の{}の祝言。", tr(w, m), n::sname(w, hf), tr(w, f))
                    };
                    push(day, "wedding", text, tags(w, &[m, f]));
                }
                Scheduled::Funeral(p) => {
                    if w.p(p).home == s {
                        push(day, "funeral", format!("{}の弔い。", n::person_ref(w, p, RefStyle::Trade, w.p(p).died.unwrap_or(now))), tags(w, &[p]));
                    }
                }
                Scheduled::BirthDue(m) => {
                    let pm = w.p(m);
                    if pm.home != s || !pm.present() {
                        continue;
                    }
                    if let Some(pg) = pm.pregnancy {
                        if w.showing(&pg) {
                            push(day, "birth_due", format!("{}の産み月（このころ）。", tr(w, m)), tags(w, &[m]));
                        }
                    }
                }
                _ => {} // fated ends are nobody's knowledge
            }
        }
    }
    // sixteenth birthdays
    for &r in &st.residents {
        let p = w.p(r);
        let sixteenth = p.born + 16 * DAYS_PER_YEAR;
        if sixteenth > now && sixteenth <= until && !p.adult {
            let parent = if p.father.is_some() { p.father } else { p.mother };
            let who = if parent.is_some() { format!("{}の{}{}", w.p(parent).given, n::child_order(w, parent, r), p.given) } else { p.given.clone() };
            push(sixteenth, "coming_of_age", format!("{who}が十六になる（成人の祝い）。"), tags(w, &[r]));
        }
    }
    // harvest and the turn of the year
    if st.plots_total > 0 {
        for year in year_of(now)..=year_of(until) {
            let h = year_start(year) + economy::harvest_doy(s);
            if h > now && h <= until {
                push(h, "harvest", "刈り入れの始まり。".to_string(), Vec::new());
            }
        }
    }
    for year in year_of(now) + 1..=year_of(until) {
        let d = year_start(year);
        if d > now && d <= until {
            push(d, "new_year", format!("年が改まる（{}）。", n::year_text(d)), Vec::new());
        }
    }
    out.sort_by(|a, b| (a.day, a.kind, a.text.as_str()).cmp(&(b.day, b.kind, b.text.as_str())));
    out
}

// ----- the scene ----------------------------------------------------------------------------------

fn slot_word(slot: u8) -> &'static str {
    match slot {
        0 => "朝",
        1 => "昼",
        2 => "夕方",
        _ => "夜",
    }
}

fn event_item(w: &World, ev: &Event, text: String) -> Item {
    let people: Vec<PersonId> = ev.people().collect();
    Item { kind: kind_key(ev.kind), text, people: tags(w, &people), day: Some(ev.day), event: Some(ev.id.0) }
}

/// Stable ASCII key of an event kind for UIs.
pub fn kind_key(k: EventKind) -> &'static str {
    use EventKind::*;
    match k {
        Founder => "founder",
        SettlementFounded => "settlement_founded",
        Conceived => "conceived",
        Born => "born",
        Died => "died",
        Funeral => "funeral",
        FellIll => "fell_ill",
        Recovered => "recovered",
        BeganToFail => "began_to_fail",
        TookToBed => "took_to_bed",
        CameOfAge => "came_of_age",
        TookUpWork => "took_up_work",
        FinishedApprenticeship => "finished_apprenticeship",
        Retired => "retired",
        Betrothed => "betrothed",
        Married => "married",
        WeddingCalledOff => "wedding_called_off",
        Widowed => "widowed",
        HouseholdFounded => "household_founded",
        HouseholdDissolved => "household_dissolved",
        Inherited => "inherited",
        TakenIn => "taken_in",
        Moved => "moved",
        Arrived => "arrived",
        Left => "left",
        Harvest => "harvest",
        ShortageBegan => "shortage_began",
        ShortageEnded => "shortage_ended",
        Relief => "relief",
        HardWinter => "hard_winter",
        Drought => "drought",
        LongRain => "long_rain",
        Flood => "flood",
        Blight => "blight",
        Frost => "frost",
        Hail => "hail",
        Fire => "fire",
        Cleared => "cleared",
    }
}

/// Events of settlement `s` in `(from, to]`, ascending.
fn events_between<'a>(w: &'a World, s: SettleId, from: Day, to: Day) -> Vec<&'a Event> {
    let ids = w.log.at(s);
    let mut out: Vec<&Event> = Vec::new();
    for &e in ids.iter().rev() {
        let ev = &w.log.events[e.ix()];
        if ev.day <= from {
            break;
        }
        if ev.day <= to {
            out.push(ev);
        }
    }
    out.reverse();
    out
}

/// What today looks like in settlement `s`.
pub fn scene(w: &World, s: SettleId) -> Scene {
    let st = w.s(s);
    let now = w.day;
    let kind = n::kind_word(st);
    let window = events_between(w, s, now - MOURNING_DAYS, now);

    // --- today ---
    let todays: Vec<&Event> = window.iter().copied().filter(|e| e.day == now && e.sig >= 1).collect();
    let mut today: Vec<Item> = Vec::new();
    {
        let mut sorted = todays.clone();
        sorted.sort_by_key(|e| (e.slot, e.id));
        for ev in sorted {
            let text = format!("{}、{}", slot_word(ev.slot), n::render_event_with(w, ev, false));
            today.push(event_item(w, ev, text));
        }
    }

    // --- ongoing ---
    let mut ongoing: Vec<Item> = Vec::new();
    let item = |kind: &'static str, text: String, people: &[PersonId], day: Option<Day>, event: Option<EventId>| Item { kind, text, people: tags(w, people), day, event: event.filter(|e| e.is_some()).map(|e| e.0) };

    if let Some(since) = st.shortage_since {
        ongoing.push(item("shortage", format!("蔵が底を見せて{}になる。どの家も粥を薄くしてしのいでいる。", n::span_text(now - since)), &[], Some(since), Some(st.shortage_event)));
    } else if st.plots_total > 0 && economy::weeks_of_food(w, s) < economy::weeks_to_harvest(w, s) && economy::weeks_to_harvest(w, s) < 40 {
        ongoing.push(item("stores_low", "蔵の蓄えは、次の刈り入れまでもつかどうかというところだ。".to_string(), &[], None, None));
    }
    if st.hard_winter_until >= now {
        if let Some(ev) = w.log.get(st.winter_event) {
            ongoing.push(item("hard_winter", format!("{}厳しい寒さが続いていて、薪の減りが早い。", since_text(now, ev.day)), &[], Some(ev.day), Some(ev.id)));
        }
    }
    if let (Some(weather), Some(ev)) = (weather_known(w, st), w.log.get(st.weather_event)) {
        let harvest = year_start(year_of(now)) + economy::harvest_doy(s);
        if now < harvest {
            let text = match weather {
                Weather::Drought => "日照りが続いている。畑は乾き、今年の実りが案じられている。",
                Weather::LongRain => "長雨が続いている。麦の根が傷み、今年の実りが案じられている。",
                Weather::Flood => "水に浸かった畑の手入れが続いている。今年の実りは薄そうだ。",
                Weather::Blight => "麦畑に病が広がっている。枯れた穂を抜く人の姿がある。",
                Weather::Frost => "遅霜で傷んだ畑は、まだ立ち直りきっていない。",
                Weather::Hail => "雹に打たれた畑は、まだ立ち直りきっていない。",
                _ => "",
            };
            if !text.is_empty() {
                ongoing.push(item("weather", text.to_string(), &[], Some(ev.day), Some(ev.id)));
            }
        }
    }
    // a trade the place cannot do without, and nobody plies
    {
        let pop = st.residents.len() as i32;
        let (have, _) = economy::trade_counts(w, s);
        for occ in economy::essential(st, pop) {
            if have[occ.code() as usize] == 0 {
                ongoing.push(item("no_trade", format!("{kind}にはいま{}がいない。", n::occ_name(occ, Sex::Male)), &[], None, None));
            }
        }
    }
    // the sick and the bedridden
    let mut ill: Vec<(Day, PersonId, String)> = Vec::new();
    let mut mild = 0;
    for &r in &st.residents {
        match w.p(r).health {
            Health::Ill { since, severity, .. } => {
                if severity >= 2 {
                    let how = if severity >= 3 { "重い病で臥せっている" } else { "病で寝込んでいる" };
                    ill.push((since, r, format!("{}が{}{how}。", tr(w, r), since_text(now, since))));
                } else {
                    mild += 1;
                }
            }
            Health::Bedridden { since, .. } => ill.push((since, r, format!("{}は{}床に就いたきりだ。", tr(w, r), since_text(now, since)))),
            _ => {}
        }
    }
    ill.sort_by_key(|x| (std::cmp::Reverse(x.0), x.1));
    let ill_total = ill.len();
    for (since, r, text) in ill.into_iter().take(6) {
        let key = if matches!(w.p(r).health, Health::Bedridden { .. }) { "bedridden" } else { "ill" };
        ongoing.push(item(key, text, &[r], Some(since), None));
    }
    if ill_total > 6 || mild > 0 {
        let more = ill_total.saturating_sub(6) as i32 + mild;
        ongoing.push(item("ill_others", format!("ほかに{}人が、風邪や熱で休んでいる。", kanji(more)), &[], None, None));
    }
    // the old whose strength is going (not yet abed)
    let mut failing: Vec<(Day, PersonId)> = st.residents.iter().filter_map(|&r| if let Health::Failing { since, .. } = w.p(r).health { Some((since, r)) } else { None }).collect();
    failing.sort_by_key(|x| (std::cmp::Reverse(x.0), x.1));
    for &(since, r) in failing.iter().take(3) {
        ongoing.push(item("failing", format!("{}は{}足腰が弱り、杖が手放せなくなっている。", tr(w, r), if now - since < 12 { "このところ".to_string() } else { since_text(now, since) }), &[r], Some(since), None));
    }
    // betrothed pairs (the wedding is further than the 10-day calendar shows)
    for &r in &st.residents {
        let p = w.p(r);
        if p.betrothed.is_some() && p.wedding_day > now + 10 {
            let o = p.betrothed;
            // tell each pair once: from the bride's side, or the groom's when she lives elsewhere
            let tell = p.sex == Sex::Female || w.p(o).home != s;
            if !tell {
                continue;
            }
            let (m, f) = if p.sex == Sex::Male { (r, o) } else { (o, r) };
            let away = |x: PersonId| if w.p(x).home != s { format!("{}の", n::sname(w, w.p(x).home)) } else { String::new() };
            ongoing.push(item(
                "betrothed",
                format!("{}{}と{}{}は言い交わした仲で、祝言は{}。", away(m), tr(w, m), away(f), tr(w, f), n::month_day_text(p.wedding_day)),
                &[m, f],
                w.log.get(p.betrothal).map(|e| e.day),
                Some(p.betrothal),
            ));
        }
    }
    // with child
    let mut expecting: Vec<(Day, PersonId)> = Vec::new();
    for &r in &st.residents {
        if let Some(pg) = w.p(r).pregnancy {
            if w.showing(&pg) && pg.due > now + 10 {
                expecting.push((pg.due, r));
            }
        }
    }
    expecting.sort();
    for &(due, r) in expecting.iter().take(5) {
        let third = match Date::from_day(due).day {
            1..=10 => "はじめ",
            11..=20 => "半ば",
            _ => "終わり",
        };
        ongoing.push(item("with_child", format!("{}は身重で、{}の{third}ごろに産み月を迎える。", tr(w, r), n::month_name(due)), &[r], None, None));
    }
    if expecting.len() > 5 {
        ongoing.push(item("with_child_others", format!("ほかにも{}人が身重だ。", kanji(expecting.len() as i32 - 5)), &[], None, None));
    }
    // houses in mourning, newborns, newcomers, new hearths: from the recent log, checked against the state
    let mut mourning = 0usize;
    for ev in window.iter().rev() {
        match ev.kind {
            EventKind::Died if ev.day < now => {
                let dead = ev.actor;
                let hh = w.p(dead).household;
                if hh.is_none() || w.h(hh).dissolved.is_some() || w.h(hh).settle != s {
                    continue;
                }
                let head = w.h(hh).head;
                if !w.present(head) {
                    continue;
                }
                mourning += 1;
                if mourning > 5 {
                    continue;
                }
                let who = match n::kin_label(w, head, dead) {
                    Some(k) => format!("{k}{}", w.p(dead).given),
                    None => w.p(dead).given.clone(),
                };
                ongoing.push(item("mourning", format!("{}の家は、{}{who}を亡くし、喪に服している。", tr(w, head), ago(now, ev.day)), &[head, dead], Some(ev.day), Some(ev.id)));
            }
            EventKind::Born if ev.day < now && now - ev.day <= 30 && ev.a != 2 => {
                let c = ev.actor;
                if !w.present(c) || w.p(c).home != s {
                    continue;
                }
                let parent = if w.present(ev.third) { ev.third } else { ev.patient };
                let what = if ev.a == 1 && ev.b >= 0 && w.present(PersonId(ev.b as u32)) {
                    format!("双子の{}と{}", w.p(c).given, w.p(PersonId(ev.b as u32)).given)
                } else {
                    format!("{}{}", n::child_order(w, parent, c), w.p(c).given)
                };
                ongoing.push(item("newborn", format!("{}の家には、{}生まれたばかりの{what}がいる。", tr(w, parent), ago(now, ev.day)), &[c, ev.patient, ev.third], Some(ev.day), Some(ev.id)));
            }
            EventKind::Arrived | EventKind::Moved if ev.day < now && now - ev.day <= 30 && ev.sig >= 1 && ev.place == s => {
                let p = ev.actor;
                if !w.present(p) || w.p(p).home != s {
                    continue;
                }
                let from = if ev.kind == EventKind::Moved { n::sname(w, SettleId(ev.a.max(0) as u16)) } else { "よその土地".to_string() };
                let family = if ev.sig >= 2 && ev.reason != Reason::Marriage { "一家" } else { "" };
                ongoing.push(item("newcomer", format!("{}{family}は、{}{from}から移ってきたばかりだ。", tr(w, p), ago(now, ev.day)), &[p], Some(ev.day), Some(ev.id)));
            }
            EventKind::HouseholdFounded if ev.day < now && now - ev.day <= 30 && ev.sig >= 1 => {
                let (a, b) = (ev.actor, ev.patient);
                if !w.present(a) || w.p(a).home != s {
                    continue;
                }
                let who = if b.is_some() && w.present(b) { format!("{}と{}", tr(w, a), w.p(b).given) } else { tr(w, a) };
                ongoing.push(item("new_house", format!("{who}が、{}新しい所帯を構えたばかりだ。", ago(now, ev.day)), &[a, b], Some(ev.day), Some(ev.id)));
            }
            EventKind::TookUpWork if ev.day < now && ev.sig >= 1 => {
                let p = ev.actor;
                let x = w.p(p);
                let trade = Occupation::from_code(ev.a);
                if !w.present(p) || x.home != s || x.trade != trade {
                    continue;
                }
                let parent = if x.father.is_some() { x.father } else { x.mother };
                let who = if parent.is_some() { format!("{}の{}{}", w.p(parent).given, n::child_order(w, parent, p), x.given) } else { x.given.clone() };
                let span = n::span_text(now - ev.day);
                let text = if ev.b == 1 && ev.third.is_some() {
                    let master = if ev.third == parent { n::kin_label(w, p, ev.third).unwrap_or_default() } else { n::person_ref(w, ev.third, RefStyle::KinOf(p), now) };
                    format!("{who}が{master}のもとで{}を習いはじめて、{span}になる。", n::craft_word(trade))
                } else {
                    format!("{who}が{}ようになって、{span}になる。", n::work_phrase(trade))
                };
                ongoing.push(item("new_to_work", text, &[p, ev.third], Some(ev.day), Some(ev.id)));
            }
            _ => {}
        }
    }
    if mourning > 5 {
        ongoing.push(item("mourning_others", format!("ほかにも{}軒が喪に服している。", kanji(mourning as i32 - 5)), &[], None, None));
    }

    // a steady order: the place's troubles first, then the sick, the bereaved, the new
    const ORDER: [&str; 18] = ["shortage", "stores_low", "hard_winter", "weather", "no_trade", "ill", "bedridden", "ill_others", "failing", "mourning", "mourning_others", "newborn", "with_child", "with_child_others", "betrothed", "newcomer", "new_house", "new_to_work"];
    ongoing.sort_by_key(|i| ORDER.iter().position(|&k| k == i.kind).unwrap_or(ORDER.len()));

    // --- recent: the last fourteen days, what the standing situations above do not already tell ---
    let mut recent: Vec<Item> = Vec::new();
    for ev in window.iter().rev() {
        if ev.day >= now || now - ev.day > 14 || ev.sig < 1 {
            continue;
        }
        use EventKind::*;
        let skip = match ev.kind {
            Born | FellIll | TookToBed | BeganToFail | Betrothed | Conceived | Funeral | Widowed | HouseholdFounded | Arrived | TookUpWork => true,
            Moved => ev.place == s, // arrivals are told as newcomers; departures stay
            Died => {
                let hh = w.p(ev.actor).household;
                hh.is_some() && w.h(hh).dissolved.is_none() && w.h(hh).settle == s
            }
            _ => false,
        };
        if skip {
            continue;
        }
        let text = format!("{}、{}", n::relative_text(now, ev.day), n::render_event_with(w, ev, ev.kind == Moved));
        recent.push(event_item(w, ev, text));
        if recent.len() >= 8 {
            break;
        }
    }

    // --- heard: news from elsewhere that reached this place in the last six days ---
    let heard: Vec<Item> = news_between(w, s, now - 6, now)
        .into_iter()
        .filter(|x| !x.local)
        .map(|x| Item { kind: x.kind, text: x.text, people: tags(w, &x.actors.iter().map(|&a| PersonId(a)).collect::<Vec<_>>()), day: Some(x.day), event: Some(x.id) })
        .collect();

    let upcoming = calendar(w, s, 10);

    // --- people about ---
    let people = people_about(w, s, &window, &upcoming);

    let notable_count = today.len() + ongoing.len() + recent.len() + heard.len() + upcoming.len();
    let year_line = {
        // Only what actually happened is listed; a year with nothing yet says so.
        let mut parts: Vec<String> = Vec::new();
        if st.year_births > 0 {
            parts.push(format!("{}人が生まれ", kanji(st.year_births)));
        }
        if st.year_deaths > 0 {
            parts.push(format!("{}人が亡くなり", kanji(st.year_deaths)));
        }
        if st.year_marriages > 0 {
            parts.push(format!("{}組が夫婦になり", kanji(st.year_marriages)));
        }
        match parts.pop() {
            None => format!("今年に入って、{kind}ではまだ、生まれた子も、弔いも、祝言もない。"),
            Some(last) => {
                // The final clause closes the sentence: 「…生まれ」→「…生まれた。」
                let closed = if let Some(stem) = last.strip_suffix("生まれ") {
                    format!("{stem}生まれた。")
                } else if let Some(stem) = last.strip_suffix("亡くなり") {
                    format!("{stem}亡くなった。")
                } else {
                    format!("{}夫婦になった。", last.trim_end_matches("夫婦になり"))
                };
                let lead = if parts.is_empty() { String::new() } else { format!("{}、", parts.join("、")) };
                format!("今年に入って、{kind}では{lead}{closed}")
            }
        }
    };
    Scene {
        day: now,
        date: n::date_text(now),
        settlement: s.0,
        name: n::settle_name(st),
        season: n::season_name(season_of(now)),
        sky: sky_line(w, s),
        feel: feel_line(w, s, &todays, mourning),
        year_line,
        today,
        ongoing,
        recent,
        heard,
        upcoming,
        people,
        notable_count,
    }
}

/// What a trade's work looks like at this time of year.
fn routine(w: &World, p: &Person, st: &Settlement) -> String {
    use Occupation::*;
    let now = w.day;
    let doy = day_of_year(now);
    let month = Date::from_day(now).month;
    let harvest = economy::harvest_doy(st.id);
    let reaping = (harvest..harvest + 12).contains(&doy);
    let before = (harvest - 12..harvest).contains(&doy);
    let winter = month >= 10;
    let key = p.id.0 as u64;
    let tick = now / 6;
    let pk = |lines: &[&'static str]| pick(w, key, tick, lines).to_string();
    let someone_ill = st.residents.iter().any(|&r| matches!(w.p(r).health, Health::Ill { severity: 2..=9, .. } | Health::Bedridden { .. }));
    match p.occupation {
        Farmer => {
            if reaping {
                pk(&["朝から麦を刈っている。", "刈った麦を束ねて運んでいる。"])
            } else if before {
                pk(&["刈り入れを前に鎌を研いでいる。", "畑を見回り、穂の具合を確かめている。"])
            } else {
                match month {
                    1 => pk(&["雪の消えた畑を起こしている。", "畑に堆肥を運んでいる。"]),
                    2 => pk(&["畑で種をまいている。", "畝を整えている。"]),
                    3..=7 => pk(&["畑の草を取っている。", "畑の水まわりを直している。", "菜畑の手入れをしている。"]),
                    8 | 9 => pk(&["麦を打って脱穀している。", "麦を蔵へ運んでいる。", "来年の畑に麦をまく支度をしている。"]),
                    _ => pk(&["納屋で道具を繕っている。", "薪を割って積んでいる。", "縄をなっている。"]),
                }
            }
        }
        Herder => match month {
            1 | 2 => pk(&["生まれたばかりの子羊の世話に追われている。", "羊を日なたの斜面に出している。"]),
            4 => pk(&["羊の毛を刈っている。", "刈った羊毛を束ねている。"]),
            3 | 5..=9 => pk(&["羊を丘の草地へ追っていく。", "乳を搾り、チーズを仕込んでいる。"]),
            _ => pk(&["羊小屋へ干し草を運んでいる。", "囲いの柵を直している。"]),
        },
        Hunter => {
            if winter {
                pk(&["獲物の毛皮をなめしている。", "雪の上の足跡をたどって森へ入っていく。"])
            } else {
                pk(&["罠を見回りに森へ入っていく。", "弓の弦を張り替えている。", "獲った鳥を軒に吊るしている。"])
            }
        }
        Fisher => {
            if st.terrain == Terrain::Coast {
                pk(&["浜で網を繕っている。", "朝の漁から戻り、魚を干している。", "舟底の手入れをしている。"])
            } else {
                pk(&["川べりで網を繕っている。", "仕掛けた籠を見回っている。", "獲れた魚を干している。"])
            }
        }
        Woodcutter => {
            if winter || month == 9 {
                pk(&["薪を割って積み上げている。", "伐った木をそりで運び出している。"])
            } else {
                pk(&["森で木を伐っている。", "丸太を挽いて板にしている。"])
            }
        }
        Miller => {
            if (harvest..harvest + 60).contains(&doy) {
                pk(&["新麦を挽くのに忙しい。", "粉袋を量って積んでいる。"])
            } else {
                pk(&["水車小屋で粉を挽いている。", "石臼の目を立て直している。"])
            }
        }
        Smith => {
            if before || reaping {
                pk(&["鎌や鍬を打ち直すのに忙しい。", "持ちこまれた刃物を研いでいる。"])
            } else {
                pk(&["炉の前で鉄を打っている。", "蹄鉄を打っている。", "ふいごを踏んでいる。"])
            }
        }
        Carpenter => {
            if winter {
                pk(&["作業場で戸板や桶をこしらえている。", "雪の重みで傷んだ屋根を見て回っている。"])
            } else {
                pk(&["屋根を葺き直している。", "荷車の車輪を組んでいる。", "梁にする材を削っている。"])
            }
        }
        Weaver => {
            if (4..=6).contains(&month) {
                pk(&["刈りたての羊毛を紡いでいる。", "機を織っている。"])
            } else {
                pk(&["機を織っている。", "染めた糸を干している。", "織り上げた布を巻いている。"])
            }
        }
        Brewer => match month {
            3..=6 => pk(&["蜂蜜酒を仕込んでいる。", "樽の具合を確かめている。"]),
            8..=10 => pk(&["新麦で酒を仕込んでいる。", "樽を洗って干している。"]),
            _ => pk(&["樽の具合を確かめている。", "酒蔵の掃除をしている。"]),
        },
        Merchant => pk(&["店先で客と話しこんでいる。", "届いた荷をほどいている。", "帳面を前に勘定をしている。"]),
        Healer => {
            if someone_ill {
                pk(&["病人のいる家を回っている。", "薬を煎じている。"])
            } else if (3..=8).contains(&month) {
                pk(&["薬草を摘みに出ている。", "摘んだ薬草を軒に干している。"])
            } else {
                pk(&["干した薬草を選り分けている。", "膏薬を練っている。"])
            }
        }
        ShrineKeeper => pk(&["祠の前を掃いている。", "祠に灯をともしている。", "祠の供え物を取り替えている。"]),
        Guard => pk(&["門のあたりに立っている。", "通りを見回っている。"]),
        Clerk => {
            if (harvest..harvest + 30).contains(&doy) {
                pk(&["蔵に入る麦を数え、帳面につけている。"])
            } else {
                pk(&["帳面をつけている。", "頼まれた書きつけを代筆している。"])
            }
        }
        Laborer => {
            if reaping {
                pk(&["刈り入れの手伝いに雇われている。"])
            } else if winter {
                pk(&["薪運びの仕事をしている。", "雪かきに雇われている。"])
            } else {
                pk(&["荷運びの仕事をしている。", "頼まれた力仕事に出ている。"])
            }
        }
        Apprentice => format!("{}を習っている。", n::craft_word(p.trade)),
        Elder => {
            if winter {
                pk(&["炉端で縄をなっている。", "炉端で昔話をしている。"])
            } else {
                pk(&["戸口の日なたに腰をおろしている。", "畑の隅で菜の世話をしている。"])
            }
        }
        Child => pk(&["家の手伝いをしている。"]),
    }
}

/// A handful of named residents one would see about, each with one line
/// drawn from their state. The pick changes from day to day (keyed).
fn people_about(w: &World, s: SettleId, window: &[&Event], upcoming: &[CalendarEntry]) -> Vec<Seen> {
    let st = w.s(s);
    let now = w.day;
    let month = Date::from_day(now).month;
    // (score, id, line, category)
    let mut cands: Vec<(i32, PersonId, String, u8)> = Vec::new();
    for &r in &st.residents {
        let p = w.p(r);
        let age = p.age_on(now);
        if age < 5 || !p.health.is_up() {
            continue;
        }
        let mut rng = Rng::keyed(w.seed, r.0 as u64, now as i64, P::SCENE_PEOPLE);
        let luck = rng.below(1000) as i32;
        let hh = w.h(p.household);
        // what occupies them now, most pressing first
        let bereaved = window.iter().rev().find(|e| e.kind == EventKind::Died && e.day < now && w.p(e.actor).household == p.household && e.actor != r);
        let newborn = p.children.iter().copied().find(|&c| w.present(c) && now - w.p(c).born <= 60);
        let came = window.iter().rev().find(|e| matches!(e.kind, EventKind::Arrived | EventKind::Moved) && e.actor == r && e.place == s && e.day < now);
        let (bonus, line, cat): (i32, String, u8) = if p.betrothed.is_some() && p.wedding_day - now <= 30 {
            let d = p.wedding_day - now;
            (300, format!("{}との祝言を{}に控え、支度に追われている。", w.p(p.betrothed).given, in_days_text(d)), 1)
        } else if p.pregnancy.map_or(false, |pg| w.showing(&pg)) {
            (250, "身重の体で、ゆっくりと歩いている。".to_string(), 2)
        } else if let Some(e) = bereaved {
            let who = match n::kin_label(w, r, e.actor) {
                Some(k) => format!("{k}{}", w.p(e.actor).given),
                None => format!("同じ家の{}", w.p(e.actor).given),
            };
            (150, format!("{}{who}を亡くし、喪に服している。", ago(now, e.day)), 3)
        } else if let Some(c) = newborn {
            (250, format!("{}が生まれたばかりで、寝不足の顔をしている。", w.p(c).given), 4)
        } else if let Some(e) = came {
            let from = if e.kind == EventKind::Moved { n::sname(w, SettleId(e.a.max(0) as u16)) } else { "よその土地".to_string() };
            (250, format!("{from}から移ってきて、まだ日が浅い。"), 5)
        } else if matches!(p.health, Health::Failing { .. }) {
            (150, "杖をついて、ゆっくりと歩いている。".to_string(), 6)
        } else if age < 12 {
            let play = match month {
                1 | 2 => pick(w, r.0 as u64, now, &["ぬかるんだ道で泥だらけになって遊んでいる。", "小川に笹舟を流している。"]),
                3 | 4 => pick(w, r.0 as u64, now, &["野で花を摘んでいる。", "蝶を追いかけて走り回っている。"]),
                5 => pick(w, r.0 as u64, now, &["軒下で雨のやむのを待っている。", "水たまりを跳びこえて遊んでいる。"]),
                6 | 7 => pick(w, r.0 as u64, now, &["川で水遊びをしている。", "蝉をとろうと木を見上げている。", "日暮れどき、蛍を追いかけている。"]),
                8 => pick(w, r.0 as u64, now, &["畑で落ち穂拾いを手伝っている。", "とんぼを追いかけている。"]),
                9 => pick(w, r.0 as u64, now, &["落ち葉を集めて遊んでいる。", "木の実を拾い集めている。"]),
                _ => pick(w, r.0 as u64, now, &["雪玉を投げ合っている。", "そりで坂をすべっている。", "炉端で豆のさやをむく手伝いをしている。"]),
            };
            (-150, play.to_string(), 7)
        } else if p.occupation == Occupation::Apprentice {
            // the master, from the life trace
            let master = p.life.iter().rev().map(|&e| &w.log.events[e.ix()]).find(|e| e.kind == EventKind::TookUpWork && e.actor == r).map(|e| e.third).filter(|&m| m.is_some() && w.present(m));
            let line = match master {
                Some(m) => format!("{}のもとで{}を習っている。", n::person_ref(w, m, RefStyle::KinOf(r), now), n::craft_word(p.trade)),
                None => format!("{}を習っている。", n::craft_word(p.trade)),
            };
            (80, line, 8)
        } else if p.occupation == Occupation::Child {
            (-100, "家の手伝いをしている。".to_string(), 7)
        } else if p.occupation == Occupation::ShrineKeeper && upcoming.iter().any(|c| c.in_days <= 3 && (c.kind == "wedding" || c.kind == "funeral")) {
            let what = if upcoming.iter().any(|c| c.in_days <= 3 && c.kind == "funeral") { "弔い" } else { "祝言" };
            (300, format!("{what}の支度をしている。"), 9)
        } else if p.occupation == Occupation::Elder && hh.members.iter().any(|&m| w.p(m).age_on(now) < 6 && m != r) {
            (0, "孫の守りをしている。".to_string(), 10)
        } else {
            let head = if hh.head == r && hh.plots >= 8 { 60 } else { 0 };
            (head, routine(w, p, st), 10)
        };
        cands.push((luck + bonus, r, line, cat));
    }
    cands.sort_by_key(|c| (std::cmp::Reverse(c.0), c.1));
    let mut out: Vec<Seen> = Vec::new();
    let mut per_cat = [0u8; 16];
    for (_, r, line, cat) in cands {
        let cap = if cat == 10 { 4 } else { 1 };
        if per_cat[cat as usize] >= cap || out.iter().any(|o: &Seen| o.line == line) {
            continue;
        }
        per_cat[cat as usize] += 1;
        let p = w.p(r);
        out.push(Seen { id: r.0, name: n::full_name(w, r), label: tr(w, r), age: p.age_on(now), line });
        if out.len() >= 6 {
            break;
        }
    }
    out
}

// ----- news: what somebody staying in one place comes to know -------------------------------------------

fn news_of(w: &World, ev: &Event, heard: Day, local: bool) -> News {
    let text = if local {
        n::render_event(w, ev)
    } else {
        format!("〔{}より〕{}、{}", n::sname(w, ev.place), n::month_day_text(ev.day), n::render_event_with(w, ev, false))
    };
    News { id: ev.id.0, day: ev.day, date: n::date_text(ev.day), heard, local, sig: ev.sig, kind: kind_key(ev.kind), place: if ev.place.is_some() { ev.place.0 as i32 } else { -1 }, text, actors: ev.people().map(|p| p.0).collect() }
}

/// What a person staying in `s` comes to know during `(from, to]`: local
/// events of significance >= 1 on their day; events elsewhere of
/// significance >= 3 once the news has walked the road (one day per route
/// day). Ordered by the day heard.
pub fn news_between(w: &World, s: SettleId, from: Day, to: Day) -> Vec<News> {
    let mut out: Vec<News> = Vec::new();
    for ev in events_between(w, s, from, to) {
        if ev.sig >= 1 {
            out.push(news_of(w, ev, ev.day, true));
        }
    }
    let max_lag = w.travel_days[s.ix()].iter().copied().max().unwrap_or(0) as i32;
    // notable is ascending by id, hence by day: scan back to the earliest day that can still matter
    for &e in w.log.notable.iter().rev() {
        let ev = &w.log.events[e.ix()];
        if ev.day <= from - max_lag {
            break;
        }
        if ev.sig < 3 || ev.place.is_none() || ev.place == s {
            continue;
        }
        if ev.kind == EventKind::Moved && ev.a == s.0 as i32 {
            continue; // already known here: they left from this place
        }
        let heard = ev.day + w.travel_days[s.ix()][ev.place.ix()] as i32;
        if heard > from && heard <= to {
            out.push(news_of(w, ev, heard, false));
        }
    }
    out.sort_by_key(|x| (x.heard, x.id));
    out
}

// ----- the road -----------------------------------------------------------------------------------

/// What a traveller notices between two settlements, having walked from day
/// `left` to today: the road itself, and people the log shows moving along it.
pub fn road_notes(w: &World, from: SettleId, to: SettleId, left: Day) -> Vec<String> {
    let now = w.day;
    let (a, b) = (w.s(from), w.s(to));
    let days = now - left;
    let month = Date::from_day(now).month;
    let mut out: Vec<String> = Vec::new();
    let road = match month {
        1 => "雪解けでぬかるんだ道を",
        2 | 3 => "花の咲きはじめた道を",
        4 => "若葉の道を",
        5 => "雨に濡れた道を",
        6 | 7 => "蝉の声のふる道を",
        8 => "麦畑のあいだの道を",
        9 => "落ち葉の積もる道を",
        10 => "霜の降りた道を",
        _ => "雪の道を",
    };
    out.push(format!("{}を発ち、{road}{}歩いて、{}に着いた。", n::settle_name(a), if days <= 1 { "一日".to_string() } else { format!("{}日", kanji(days)) }, n::settle_name(b)));
    if a.terrain != b.terrain {
        let land = match b.terrain {
            Terrain::Coast => "道の先に海がひらけ、潮の匂いがしてきた。",
            Terrain::Forest => "道はしだいに深い森へ入っていった。",
            Terrain::Mountain => "道は登りになり、峰が近くなった。",
            Terrain::Hill => "なだらかな丘が続き、斜面に羊の群れが見えた。",
            Terrain::River => "道は川沿いに下り、水音が近くなった。",
            Terrain::Plain => "あたりはひらけ、畑がどこまでも続いていた。",
        };
        out.push(land.to_string());
    }
    // people the log shows on this road during the walk
    for &e in w.log.at(to).iter().rev() {
        let ev = &w.log.events[e.ix()];
        if ev.day <= left {
            break;
        }
        if ev.kind == EventKind::Moved && ev.sig >= 1 && ev.day < now {
            let (ef, et) = (ev.a, ev.b);
            let who = n::person_ref(w, ev.actor, RefStyle::Trade, ev.day);
            let family = if ev.sig >= 2 && ev.reason != Reason::Marriage { "一家" } else { "" };
            if ef == to.0 as i32 && et == from.0 as i32 {
                out.push(format!("途中、{}へ移っていく{who}{family}とすれ違った。", n::settle_name(a)));
            } else if ef == from.0 as i32 && et == to.0 as i32 {
                out.push(format!("同じ道を、{}へ移る{who}{family}が先に歩いていた。", n::settle_name(b)));
            }
        }
        if ev.kind == EventKind::Relief && ev.a == from.0 as i32 && ev.place == to {
            out.push(format!("麦を積んだ荷車が、{}へ向かって同じ道を急いでいた。", n::settle_name(b)));
        }
    }
    // the first sight of the place, from its state
    if b.shortage_since.is_some() {
        out.push(format!("{}の人々の顔は痩せ、通りは静まりかえっていた。", n::settle_name(b)));
    } else if b.hard_winter_until >= now {
        out.push(format!("{}は深い雪に埋もれていた。", n::settle_name(b)));
    } else if let Some(wk) = weather_known(w, b) {
        let harvest = year_start(year_of(now)) + economy::harvest_doy(to);
        if now < harvest {
            let sight = match wk {
                Weather::Drought => "手前の畑は乾ききり、麦は色を失っていた。",
                Weather::LongRain => "手前の畑には水がたまり、麦は倒れかけていた。",
                Weather::Flood => "手前の低い畑には、流された跡が残っていた。",
                Weather::Blight => "手前の麦畑には、黒く枯れた穂が目についた。",
                Weather::Frost | Weather::Hail => "手前の畑は、ところどころ傷んでいた。",
                _ => "",
            };
            if !sight.is_empty() {
                out.push(sight.to_string());
            }
        }
    }
    out
}

// ----- the graveyard ----------------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize)]
pub struct Grave {
    pub id: u32,
    pub name: String,
    pub born_year: i32,
    pub died_year: i32,
    /// 灯暦四一二年〜四七九年
    pub years: String,
    pub age: i32,
    pub epitaph: String,
}

/// The dead buried in `s`, newest first. Returns (total, page).
pub fn graveyard(w: &World, s: SettleId, offset: usize, limit: usize) -> (usize, Vec<Grave>) {
    let graves = &w.s(s).graves;
    let page = graves
        .iter()
        .rev()
        .skip(offset)
        .take(limit)
        .map(|&g| {
            let p = w.p(g);
            let died = p.died.unwrap_or(w.day);
            let (by, dy) = (World::era_year(p.born), World::era_year(died));
            Grave { id: g.0, name: n::full_name(w, g), born_year: by, died_year: dy, years: format!("{}{}年〜{}年", n::ERA_NAME, n::kanji_digits(by), n::kanji_digits(dy)), age: p.age_on(died), epitaph: n::epitaph(w, g) }
        })
        .collect();
    (graves.len(), page)
}
