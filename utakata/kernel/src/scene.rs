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
use crate::mind;
use crate::model::*;
use crate::narrate::{self as n, kanji, RefStyle};
use crate::purposes as P;
use crate::rng::Rng;
use crate::time::*;
use crate::world::World;
use serde::Serialize;
use std::collections::BTreeMap;

/// Days a household is in mourning after a death.
pub const MOURNING_DAYS: i32 = 49;

#[derive(Clone, Debug, Serialize)]
pub struct PersonTag {
    pub id: u32,
    pub name: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct PlaceTag {
    pub id: u16,
    pub name: String,
}

/// Who brought a piece of news, and from where.
#[derive(Clone, Debug, Serialize)]
pub struct Via {
    pub person: Option<PersonTag>,
    pub from: PlaceTag,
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
    /// For news from elsewhere: the carrier who brought it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub via: Option<Via>,
    /// For news from elsewhere: "living" | "hearsay" | "legend".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stage: Option<&'static str>,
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
    /// Where the line comes from: "state" (their own condition), "event" (a
    /// logged dealing of the last days), "tie" (a standing tie) or "routine"
    /// (the season's work).
    pub kind: &'static str,
    /// The other person the line is about, when there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub with: Option<PersonTag>,
    /// The log event behind an "event" line.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub event: Option<u32>,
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
    /// The hour as the traveller lives it (morning, midday, evening, night).
    pub slot: &'static str,
    /// This year's sky, once it has shown itself ("drought", "long_rain", ... or "normal").
    pub weather: &'static str,
    /// The village-scale trouble here today, if any.
    pub trouble: Option<TroubleView>,
    /// People here who remember the traveller, and how.
    pub about_you: Vec<Remembers>,
    /// The remembrance day kept here today, if any.
    pub remembrance: Option<String>,
    /// People here with something to say to the traveller (and the scene).
    pub approach: Vec<Approach>,
    /// The land's mana and the traveller's own, as felt.
    pub land: &'static str,
    #[serde(rename = "self")]
    pub self_: &'static str,
    /// Those who practise magic here, as the place calls them ("治し手のゴイニカ").
    pub mages: Vec<MageView>,
    /// The power behind the shrine, as the place names it.
    pub shrine: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct MageView {
    pub person: u32,
    pub name: String,
    pub role: &'static str,
}

#[derive(Clone, Debug, Serialize)]
pub struct TroubleView {
    pub kind: &'static str,
    pub word: &'static str,
    pub since: Day,
    pub event: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Remembers {
    pub person: u32,
    pub name: String,
    /// The name they knew the traveller by (or null if never told).
    pub knew_as: Option<String>,
    pub years: i32,
    pub regard: i8,
    pub awe: u8,
    pub fear: u8,
    pub saw: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct Approach {
    pub person: u32,
    pub name: String,
    pub scene: &'static str,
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
    /// For news from elsewhere: the carrier who brought it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub via: Option<Via>,
    /// For news from elsewhere: "living" | "hearsay" | "legend".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stage: Option<&'static str>,
}

pub fn stage_key(s: Stage) -> &'static str {
    match s {
        Stage::Living => "living",
        Stage::Hearsay => "hearsay",
        Stage::Legend => "legend",
    }
}

pub fn via_of(w: &World, l: &Lore) -> Option<Via> {
    if l.from.is_none() {
        return None;
    }
    let person = if l.via.is_some() && l.via.ix() < w.persons.len() { Some(tag(w, l.via)) } else { None };
    Some(Via { person, from: PlaceTag { id: l.from.0, name: n::sname(w, l.from) } })
}

pub fn tag(w: &World, p: PersonId) -> PersonTag {
    PersonTag { id: p.0, name: n::full_name(w, p) }
}

fn tags(w: &World, ps: &[PersonId]) -> Vec<PersonTag> {
    let mut out: Vec<PersonTag> = Vec::new();
    for &p in ps {
        // (a nameless traveller has no record to point at)
        if p.is_some() && p.ix() < w.persons.len() && !out.iter().any(|t| t.id == p.0) {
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
        // (the first month of autumn: the heat lingers by day, but the year has turned)
        7 => &["朝夕の風が変わり、麦の穂が色づいてきた。", "昼はまだ暑いが、空が高くなり、畑の上をとんぼが行き交っている。", "穂が出そろい、畑は金色に変わりつつある。"],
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
    Item { kind: kind_key(ev.kind), text, people: tags(w, &people), day: Some(ev.day), event: Some(ev.id.0), via: None, stage: None }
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
        Visited => "visited",
        Gift => "gift",
        LentHand => "lent_hand",
        Quarrel => "quarrel",
        Reconciled => "reconciled",
        Inseparable => "inseparable",
        Taught => "taught",
        Helped => "helped",
        SuitRefused => "suit_refused",
        MerchantCame => "merchant_came",
        KinVisit => "kin_visit",
        WordCame => "word_came",
        EpidemicBegan => "epidemic_began",
        EpidemicEnded => "epidemic_ended",
        RoadClosed => "road_closed",
        RoadReopened => "road_reopened",
        Famine => "famine",
        Deed => "deed",
        Recognized => "recognized",
        Remembrance => "remembrance",
        Promised => "promised",
        SpellTaught => "spell_taught",
        Suspected => "suspected",
        Confided => "confided",
        Credit => "credit",
        Sojourn => "sojourn",
        Attempt => "attempt",
        Experiment => "experiment",
        Matter => "matter",
        Pact => "pact",
        Working => "working",
        Learned => "learned",
        Lost => "working_lost",
        Pupil => "pupil",
        LandThin => "land_thin",
        SpringHurt => "spring_hurt",
        Noticed => "noticed",
        Court => "court",
        Prayer => "prayer",
        Festival => "festival",
        Offer => "offer",
        Dwelt => "dwelt",
        Intrigue => "intrigue",
        Elven => "elven",
        Mislaid => "mislaid",
        Rebuilt => "rebuilt",
        Unravelled => "unravelled",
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
    let item = |kind: &'static str, text: String, people: &[PersonId], day: Option<Day>, event: Option<EventId>| Item { kind, text, people: tags(w, people), day, event: event.filter(|e| e.is_some()).map(|e| e.0), via: None, stage: None };

    // the fever, and the roads shut against it
    if st.plague_until >= now {
        if let Some(ev) = w.log.get(st.plague_event) {
            let plague = DeathCause::Plague.code();
            let dead = w.log.at(s).iter().rev().map(|&e| &w.log.events[e.ix()]).take_while(|e| e.id > ev.id).filter(|e| e.kind == EventKind::Died && e.a == plague).count() as i32;
            let down = st.residents.iter().filter(|&&r| matches!(w.p(r).health, Health::Ill { cause: Reason::Plague, .. })).count() as i32;
            let toll = if dead > 0 { format!("これまでに{}人が亡くなった。", kanji(dead)) } else { "まだ死人は出ていない。".to_string() };
            ongoing.push(item("plague", format!("流行り病が{kind}に入って{}になる。いまも{}人が熱で臥せっている。{toll}", n::span_text(now - ev.day), kanji(down)), &[], Some(ev.day), Some(ev.id)));
        }
    }
    if st.closed_until >= now {
        if let Some(ev) = w.log.get(st.closed_event) {
            ongoing.push(item("road_closed", format!("{kind}は流行り病を恐れて、{}道を閉ざしている。行商も来ず、よその知らせは入ってこない。", since_text(now, ev.day)), &[], Some(ev.day), Some(ev.id)));
        }
    }
    if let (Some(since), Some(ev)) = (st.shortage_since, w.log.get(st.famine_event)) {
        ongoing.push(item("famine", format!("蔵が空になって久しい。食べ物の不足は{}に及び、{kind}は飢えている。", n::span_text(now - since)), &[], Some(ev.day), Some(ev.id)));
    } else if let Some(since) = st.shortage_since {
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

    // people at odds: feuds everybody in the place knows about
    {
        let mut feuds: Vec<(i32, PersonId, PersonId, Mod)> = Vec::new();
        for &r in &st.residents {
            for t in &w.p(r).ties {
                if !w.present(t.who) || w.p(t.who).home != s {
                    continue;
                }
                let sum: i32 = t.mods.iter().map(|m| m.v as i32).sum();
                let back = mind::mods_sum(w, t.who, r);
                // tell each pair once, from the side that feels it more
                if sum <= mind::FEUD && (sum, r) < (back, t.who) {
                    if let Some(m) = mind::chief_mod(t) {
                        feuds.push((sum, r, t.who, m));
                    }
                }
            }
        }
        feuds.sort_by_key(|f| (f.0, f.1, f.2));
        for &(_, a, b, m) in feuds.iter().take(3) {
            let (x, y) = (tr(w, a), tr(w, b));
            let since = since_text(now, m.day);
            let ev = w.log.get(m.ev);
            let text = match (m.why, ev.map(|e| e.a)) {
                (Why::Quarrel, Some(topic)) if ev.map_or(false, |e| e.kind == EventKind::Quarrel) => format!("{x}と{y}は、{}のことで{since}仲たがいしている。道で会っても口をきかない。", n::quarrel_topic(topic)),
                (Why::Rival, _) => format!("同じ商売の{x}と{y}は、客の取り合いがもとで{since}犬猿の仲だ。"),
                (Why::InLawFriction, _) => format!("{x}と、同じ屋根の下の{}は、{since}折り合いが悪い。", n::person_ref(w, b, RefStyle::KinOf(a), now)),
                (Why::Jilted, _) => format!("{x}は、破談のことで{y}を{since}許していない。両家は行き来を絶っている。"),
                (Why::PassedOver, _) => format!("{x}は、跡目を継いだ{}と{since}口をきいていない。", n::person_ref(w, b, RefStyle::KinOf(a), now)),
                (Why::Refused, _) => format!("{x}は、縁談を阻んだ{y}を{since}恨んでいる。"),
                (Why::HarshMaster, _) => format!("{x}は、かつての師の{y}と、年季が明けてからも口をきかない。"),
                _ => format!("{x}と{y}は{since}仲たがいしていて、道で会っても口をきかない。"),
            };
            ongoing.push(item("feud", text, &[a, b], Some(m.day), Some(m.ev)));
        }
    }

    // a steady order: the place's troubles first, then the sick, the bereaved, the new
    const ORDER: [&str; 22] = [
        "plague", "road_closed", "famine", "shortage", "stores_low", "hard_winter", "weather", "no_trade", "ill", "bedridden", "ill_others", "failing", "mourning", "mourning_others", "newborn", "with_child",
        "with_child_others", "betrothed", "feud", "newcomer", "new_house", "new_to_work",
    ];
    ongoing.sort_by_key(|i| ORDER.iter().position(|&k| k == i.kind).unwrap_or(ORDER.len()));

    // --- recent: the last fourteen days, what the standing situations above do not already tell ---
    let mut recent: Vec<Item> = Vec::new();
    for ev in window.iter().rev() {
        if ev.day >= now || now - ev.day > 14 || ev.sig < 1 {
            continue;
        }
        use EventKind::*;
        let skip = match ev.kind {
            Born | FellIll | TookToBed | BeganToFail | Betrothed | Conceived | Funeral | Widowed | HouseholdFounded | Arrived | TookUpWork | EpidemicBegan | RoadClosed => true,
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
        if recent.len() >= 10 {
            break;
        }
    }

    // --- heard: news from elsewhere that reached this place in the last six days ---
    let heard: Vec<Item> = news_between(w, s, now - 6, now)
        .into_iter()
        .filter(|x| !x.local)
        .map(|x| Item { kind: x.kind, text: x.text, people: tags(w, &x.actors.iter().map(|&a| PersonId(a)).collect::<Vec<_>>()), day: Some(x.day), event: Some(x.id), via: x.via, stage: x.stage })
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
        slot: crate::mage::slot_key(w.player.slot),
        weather: weather_key(w, s),
        trouble: if s == w.player.loc { crate::mage::trouble(w, s).map(|t| TroubleView { kind: crate::mage::trouble_key(t.kind), word: crate::mage::trouble_word(t.kind), since: t.since, event: t.event.0 }) } else { None },
        about_you: st.residents.iter().filter_map(|&r| {
            let m = w.p(r).memo.as_deref()?;
            Some(Remembers { person: r.0, name: n::full_name(w, r), knew_as: if m.named { Some(crate::mage::persona_name(w, m.persona)) } else { None }, years: (now - m.last) / DAYS_PER_YEAR, regard: m.regard, awe: m.awe, fear: m.fear, saw: m.saw.len() })
        }).take(30).collect(),
        remembrance: crate::mage::feast_today(w, s).map(|f| crate::mage::feast_name(w, s, &f)),
        approach: if s == w.player.loc && w.player.travelling.is_none() { crate::talk::approaches(w).into_iter().map(|(p, sc)| Approach { person: p.0, name: n::full_name(w, p), scene: sc }).collect() } else { Vec::new() },
        land: crate::magic::land_words(w, s),
        self_: crate::magic::self_words(w),
        mages: crate::gift::practitioners(w, s).into_iter().map(|p| MageView { person: p.0, name: n::full_name(w, p), role: crate::gift::gift(w, p).map_or("", |g| crate::gift::role_name(g.role)) }).collect(),
        shrine: crate::powers::power_at(w, s).map(|k| w.powers[k as usize].name.clone()),
    }
}

fn weather_key(w: &World, s: SettleId) -> &'static str {
    let st = w.s(s);
    let shown = w.log.get(st.weather_event).map_or(false, |e| year_of(e.day) == year_of(w.day));
    if !shown {
        return "normal";
    }
    match st.weather {
        Weather::Drought => "drought",
        Weather::LongRain => "long_rain",
        Weather::Flood => "flood",
        Weather::Blight => "blight",
        Weather::Frost => "frost",
        Weather::Hail => "hail",
        _ => "normal",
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
    if p.folk == crate::folk::ELF {
        let lines = crate::elves::doing(p.occupation, month as i32);
        if !lines.is_empty() {
            return pk(lines);
        }
    }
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
/// What a recent small event leaves on someone's face: (line, the other person).
/// Only events the person took part in, and only kinds a passer-by could notice.
fn after_event(w: &World, r: PersonId, ev: &Event) -> Option<(String, PersonId)> {
    use EventKind::*;
    let now = w.day;
    let me_actor = ev.actor == r;
    let other = if me_actor { ev.patient } else { ev.actor };
    if other.is_none() && ev.kind != WordCame {
        return None;
    }
    let o = |style_of: PersonId| n::person_ref(w, other, RefStyle::KinOf(style_of), now);
    let when = ago(now, ev.day);
    let v = (ev.id.0 ^ r.0) % 2;
    let line = match (ev.kind, me_actor) {
        (Visited, true) => match ev.a {
            0 => format!("{when}、病の床にある{}を見舞い、容体を気にかけている。", o(r)),
            1 => format!("{when}も、年老いた{}の様子を見に立ち寄った。", o(r)),
            2 => format!("{when}、{}の家へ悔やみを述べに行った。", o(r)),
            3 => format!("{when}、{}の家へ赤子の顔を見に行き、その話ばかりしている。", o(r)),
            _ => format!("{when}、{}の家に寄って話しこんできた。", o(r)),
        },
        (Visited, false) => match ev.a {
            1 => format!("{when}、{}が様子を見に来てくれたと、うれしそうに話している。", o(r)),
            2 => format!("{when}、{}が悔やみに来てくれた。", o(r)),
            3 => format!("{when}、{}が赤子の顔を見に来てくれた。", o(r)),
            4 => format!("{when}、{}が訪ねてきて、久しぶりに長話をした。", o(r)),
            _ => return None,
        },
        (Gift, true) => format!("{when}、{}に{}を届けた。", o(r), n::gift_word(Occupation::from_code(ev.a), ev.day, ev.id.0)),
        (Gift, false) => {
            let what = n::gift_word(Occupation::from_code(ev.a), ev.day, ev.id.0);
            if v == 0 {
                format!("{when}、{}から{what}をもらい、会う人ごとに礼を言っている。", o(r))
            } else {
                format!("{}にもらった{what}を、家の者と分けたところだ。", o(r))
            }
        }
        (LentHand, true) => match ev.a {
            0 => format!("自分の畑を後まわしにして、{}の家の刈り入れを手伝っている。", o(r)),
            1 => format!("{when}、{}の家の屋根の繕いを手伝った。", o(r)),
            2 => format!("{when}、冬に備えて{}の家の薪割りを手伝った。", o(r)),
            _ => format!("このところ、{}の仕事をよく手伝っている。", o(r)),
        },
        (LentHand, false) => match ev.a {
            0 => format!("{}に刈り入れを手伝ってもらい、助かったと話している。", o(r)),
            1 => format!("{when}、{}に屋根を繕ってもらった。", o(r)),
            2 => format!("{when}、{}に薪を割ってもらい、軒下に積み上げたところだ。", o(r)),
            _ => return None,
        },
        (Quarrel, _) => {
            let topic = n::quarrel_topic(ev.a);
            if ev.b == 1 {
                format!("{when}、{topic}のことで{}と言い争ってから、口をきいていない。", o(r))
            } else if v == 0 {
                format!("{when}、{topic}のことで{}と言い争い、まだ腹の虫がおさまらない。", o(r))
            } else {
                format!("{topic}のことで{}とやり合ったのが{}。まだ気まずそうにしている。", o(r), n::relative_text(now, ev.day))
            }
        }
        (Reconciled, _) => format!("{when}、{}と仲直りして、晴れやかな顔をしている。", o(r)),
        (Helped, false) => {
            let what = match ev.a {
                0 => "焼け出されたところを泊めてもらい",
                1 => "病人を抱えたところに手を貸してもらい",
                2 => "麦を分けてもらい",
                _ => "流行り病のさなかに食べ物を運んでもらい",
            };
            format!("{}に{what}、恩に着ている。", o(r))
        }
        (KinVisit, false) if now - ev.day <= ev.b.max(1) => {
            let from = n::sname(w, SettleId(ev.a.max(0) as u16));
            let who = n::person_ref(w, other, RefStyle::KinOf(r), now);
            format!("{from}から{who}が訪ねてきていて、家がにぎやかだ。")
        }
        (SuitRefused, true) => format!("{}との縁組を{}に断られ、ふさぎこんでいる。", w.p(other).given, n::person_ref(w, ev.third, RefStyle::Trade, now)),
        (WordCame, true) => {
            let about = ev.patient;
            let from = n::sname(w, SettleId(ev.b.max(0) as u16));
            let who = n::person_ref(w, about, RefStyle::KinOf(r), ev.day);
            let cause = w.log.get(ev.causes[0]).map(|e| e.kind);
            match cause {
                Some(Died) => format!("{from}の{who}が亡くなったと{when}聞かされ、沈んでいる。"),
                Some(Born) => format!("{from}の{who}に子が生まれたと聞き、顔をほころばせている。"),
                Some(Married) => format!("{from}の{who}が祝言を挙げたと聞き、喜んでいる。"),
                _ => format!("{when}、{from}の{who}の消息を聞いたところだ。"),
            }
        }
        _ => return None,
    };
    Some((line, if ev.kind == WordCame { ev.patient } else { other }))
}

/// What a standing tie shows on an ordinary day: (line, the other, category).
fn tie_line(w: &World, r: PersonId, luck: u32) -> Option<(String, PersonId, u8)> {
    let now = w.day;
    let p = w.p(r);
    let age = p.age_on(now);
    let month = Date::from_day(now).month;
    let s = p.home;
    // the tie that shows most today: keyed by the day so that it changes
    let n_ties = p.ties.len();
    if n_ties == 0 {
        return None;
    }
    for k in 0..n_ties {
        let t = &p.ties[(luck as usize + k) % n_ties];
        let Some(m) = mind::chief_mod(t) else { continue };
        let other = t.who;
        let o = w.p(other);
        let here = o.present() && o.home == s;
        let sum: i32 = t.mods.iter().map(|x| x.v as i32).sum();
        let ko = n::person_ref(w, other, RefStyle::KinOf(r), now);
        let same_roof = here && o.household == p.household;
        let up = o.health.is_up();
        let line: (String, u8) = match m.why {
            Why::Grief if !o.present() && now - m.day <= 2 * DAYS_PER_YEAR => {
                let kin = n::kin_label(w, r, other).unwrap_or_default();
                let lines = [
                    format!("{}亡くした{kin}{}のことを、いまもよく口にする。", ago(now, m.day), o.given),
                    format!("亡き{kin}{}の話になると、ふっと黙りこむ。", o.given),
                ];
                (lines[luck as usize % 2].clone(), 12)
            }
            Why::Playmate if here && up && age < 13 && o.age_on(now) < 14 => {
                let play = match month {
                    1 | 2 => ["小川に笹舟を流している。", "ぬかるみを跳びこえて競争している。"],
                    3 | 4 => ["野で花を摘んでいる。", "蝶を追いかけて走り回っている。"],
                    5 => ["軒下で雨のやむのを待っている。", "水たまりを跳びこえて遊んでいる。"],
                    6 | 7 => ["川で水遊びをしている。", "日暮れどき、蛍を追いかけている。"],
                    8 => ["とんぼを追いかけている。", "畑で落ち穂拾いを手伝っている。"],
                    9 => ["木の実を拾い集めている。", "落ち葉の山に飛びこんで遊んでいる。"],
                    _ => ["雪玉を投げ合っている。", "そりで坂をすべっている。"],
                }[luck as usize % 2];
                let lead = ["いつものように", "今日も"][(luck as usize / 2) % 2];
                (format!("{lead}{}と連れ立って、{play}", o.given), 13)
            }
            Why::Playmate if here && up && age >= 13 && sum >= 10 => {
                let place = if month >= 10 { "炉端で" } else { ["井戸端で", "道ばたで", "木陰で"][luck as usize % 3] };
                (format!("幼なじみの{ko}と、{place}立ち話をしている。"), 14)
            }
            Why::Mentor if here && up => {
                let ev = w.log.get(m.ev);
                let craft = n::craft_word(Occupation::from_code(ev.map_or(0, |e| e.a)));
                if p.born < o.born {
                    if o.age_on(now) > 16 {
                        continue;
                    }
                    (format!("近所の{}をそばに座らせて、{craft}を教えている。", n::person_ref(w, other, RefStyle::Trade, now)), 15)
                } else {
                    if age > 16 {
                        continue;
                    }
                    (format!("{}のところへ通って、{craft}を教わっている。", n::person_ref(w, other, RefStyle::Trade, now)), 15)
                }
            }
            Why::InLawFriction if same_roof && sum <= -20 => (format!("{ko}とは家の切り盛りのことで折り合いが悪く、外に出て息をついている。"), 16),
            Why::InLawWarmth if same_roof && up && sum >= 20 => (format!("{ko}と気が合い、連れ立って{}。", if month >= 10 { "炉端で糸を繰っている" } else { "洗い場へ下りていく" }), 16),
            Why::Rival if here && sum <= -20 => (format!("同じ{}の{}とは客を取り合う仲で、道で会っても目を合わせない。", n::occ_name(o.trade, o.sex), o.given), 17),
            Why::Quarrel | Why::Jilted | Why::PassedOver | Why::Refused | Why::HarshMaster if here && sum <= mind::FEUD => {
                let ev = w.log.get(m.ev);
                let about = match (m.why, ev) {
                    (Why::Quarrel, Some(e)) if e.kind == EventKind::Quarrel => format!("{}のことで", n::quarrel_topic(e.a)),
                    (Why::Jilted, _) => "破談のことで".to_string(),
                    (Why::PassedOver, _) => "跡目のことで".to_string(),
                    (Why::Refused, _) => "縁談を阻まれたことで".to_string(),
                    _ => String::new(),
                };
                (format!("{about}{ko}とは仲たがいしたままで、顔を合わせないように道を選んでいる。"), 17)
            }
            Why::Helped | Why::Healed | Why::TookIn if here && now - m.day <= 3 * DAYS_PER_YEAR && sum >= 20 => {
                let what = match m.why {
                    Why::Healed => "病を看てもらった",
                    Why::TookIn => "引き取って育ててくれた",
                    _ => "苦しいときに助けてくれた",
                };
                (format!("{what}{ko}に、いまも会うたびに頭を下げる。"), 18)
            }
            Why::Kindness | Why::Reconciled | Why::Mourned | Why::Admired if here && up && !same_roof && sum >= mind::FRIEND && age >= 13 => {
                let place = if month >= 10 { "炉端で" } else { ["井戸端で", "軒先で", "畑の畦で"][luck as usize % 3] };
                (format!("仲のよい{ko}と、{place}話しこんでいる。"), 14)
            }
            _ => continue,
        };
        return Some((line.0, other, line.1));
    }
    None
}

fn people_about(w: &World, s: SettleId, window: &[&Event], upcoming: &[CalendarEntry]) -> Vec<Seen> {
    let st = w.s(s);
    let now = w.day;
    let month = Date::from_day(now).month;
    // the small dealings of the last days, by person (newest first)
    let mut acts: BTreeMap<PersonId, &Event> = BTreeMap::new();
    for ev in window.iter().rev() {
        let fresh = match ev.kind {
            EventKind::SuitRefused => 30,
            EventKind::WordCame | EventKind::KinVisit | EventKind::Quarrel | EventKind::Reconciled | EventKind::Helped => 10,
            EventKind::Visited | EventKind::Gift | EventKind::LentHand => 5,
            _ => continue,
        };
        if ev.day >= now || now - ev.day > fresh {
            continue;
        }
        for who in [ev.actor, ev.patient] {
            if who.is_some() && !acts.contains_key(&who) {
                acts.insert(who, ev);
            }
        }
    }
    // (score, id, line, category, kind, the other, event)
    let mut cands: Vec<(i32, PersonId, String, u8, &'static str, PersonId, Option<u32>)> = Vec::new();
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
        } else {
            (0, String::new(), 0)
        };
        if cat != 0 {
            cands.push((luck + bonus, r, line, cat, "state", PersonId::NONE, None));
            continue;
        }
        // something that happened between this person and another these last days
        if let Some(ev) = acts.get(&r) {
            if let Some((line, other)) = after_event(w, r, ev) {
                cands.push((luck + 260, r, line, 11, "event", other, Some(ev.id.0)));
                continue;
            }
        }
        // a tie that shows (not every day: people also simply work)
        if luck % 5 < 3 {
            if let Some((line, other, cat)) = tie_line(w, r, luck as u32 / 5) {
                cands.push((luck + 140, r, line, cat, "tie", other, None));
                continue;
            }
        }
        let (bonus, line, cat): (i32, String, u8) = if matches!(p.health, Health::Failing { .. }) {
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
        cands.push((luck + bonus, r, line, cat, "routine", PersonId::NONE, None));
    }
    cands.sort_by_key(|c| (std::cmp::Reverse(c.0), c.1));
    let mut out: Vec<Seen> = Vec::new();
    let mut per_cat = [0u8; 24];
    let mut paired: Vec<(PersonId, PersonId)> = Vec::new();
    for (_, r, line, cat, kind, other, event) in cands {
        let cap = match cat {
            10 => 3,
            11 => 3,
            14 => 2,
            _ => 1,
        };
        if per_cat[cat as usize] >= cap || out.iter().any(|o: &Seen| o.line == line) {
            continue;
        }
        // one pair, one line (not the same visit from both doors)
        if other.is_some() && paired.iter().any(|&(a, b)| (a == other && b == r) || (a == r && b == other)) {
            continue;
        }
        if event.is_some() && out.iter().any(|o| o.event == event) {
            continue;
        }
        per_cat[cat as usize] += 1;
        if other.is_some() {
            paired.push((r, other));
        }
        let p = w.p(r);
        out.push(Seen { id: r.0, name: n::full_name(w, r), label: tr(w, r), age: p.age_on(now), line, kind, with: if other.is_some() { Some(tag(w, other)) } else { None }, event });
        if out.len() >= 7 {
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
    News { id: ev.id.0, day: ev.day, date: n::date_text(ev.day), heard, local, sig: ev.sig, kind: kind_key(ev.kind), place: if ev.place.is_some() { ev.place.0 as i32 } else { -1 }, text, actors: ev.people().map(|p| p.0).collect(), via: None, stage: None }
}

/// What a person staying in `s` comes to know during `(from, to]`: local
/// events of significance >= 1 on their day; and what named carriers brought
/// from elsewhere during that time, as it is told here (it may have changed
/// on the way). A place no carrier reaches hears nothing. Ordered by the day
/// heard.
pub fn news_between(w: &World, s: SettleId, from: Day, to: Day) -> Vec<News> {
    let mut out: Vec<News> = Vec::new();
    for ev in events_between(w, s, from, to) {
        if ev.sig >= 1 {
            out.push(news_of(w, ev, ev.day, true));
        }
    }
    for l in &w.s(s).lore {
        if l.from.is_none() || l.learned <= from || l.learned > to {
            continue;
        }
        let ev = &w.log.events[l.event.ix()];
        out.push(News {
            id: ev.id.0,
            day: ev.day,
            date: n::date_text(ev.day),
            heard: l.learned,
            local: false,
            sig: ev.sig,
            kind: kind_key(ev.kind),
            place: if ev.place.is_some() { ev.place.0 as i32 } else { -1 },
            text: n::news_text(w, s, l, to),
            actors: ev.people().map(|p| p.0).collect(),
            via: via_of(w, l),
            stage: Some(stage_key(l.stage)),
        });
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
