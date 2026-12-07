//! Japanese text, rendered from data. Nothing is asserted here that is not in
//! the world state or the event log; phrasing varies by a keyed hash so the
//! same event always reads the same way.
//!
//! Calendar scheme: the era is 灯暦 (year = years since day 0 + 301). The year
//! begins with the thaw; the twelve months of thirty days are named by season:
//! spring 雪解けの月・芽吹きの月・花の月, summer 若葉の月・雨の月・蛍の月,
//! autumn 穂の月・刈り入れの月・落ち葉の月, winter 霜の月・雪の月・凍ての月.
//! A week is six days.

use crate::events::*;
use crate::ids::*;
use crate::lore;
use crate::mind;
use crate::model::*;
use crate::purposes as P;
use crate::rng::Rng;
use crate::time::*;
use crate::world::World;

pub const ERA_NAME: &str = "灯暦";

pub const MONTH_NAMES: [&str; 12] =
    ["雪解けの月", "芽吹きの月", "花の月", "若葉の月", "雨の月", "蛍の月", "穂の月", "刈り入れの月", "落ち葉の月", "霜の月", "雪の月", "凍ての月"];

// ----- numbers and dates ---------------------------------------------------------------

const DIGITS: [&str; 10] = ["〇", "一", "二", "三", "四", "五", "六", "七", "八", "九"];

/// 0..=9999 in kanji (二十三, 百五, 千二百).
pub fn kanji(n: i32) -> String {
    if n <= 0 {
        return "〇".to_string();
    }
    let n = n.min(9999);
    let mut s = String::new();
    for (unit, name) in [(1000, "千"), (100, "百"), (10, "十")] {
        let d = n / unit % 10;
        if d > 0 {
            if d > 1 {
                s.push_str(DIGITS[d as usize]);
            }
            s.push_str(name);
        }
    }
    if n % 10 > 0 {
        s.push_str(DIGITS[(n % 10) as usize]);
    }
    s
}

/// Positional kanji digits for years (四五一).
pub fn kanji_digits(n: i32) -> String {
    n.max(0).to_string().chars().map(|c| DIGITS[c.to_digit(10).unwrap() as usize]).collect()
}

pub fn season_name(s: Season) -> &'static str {
    match s {
        Season::Spring => "春",
        Season::Summer => "夏",
        Season::Autumn => "秋",
        Season::Winter => "冬",
    }
}

pub fn month_name(day: Day) -> &'static str {
    MONTH_NAMES[(Date::from_day(day).month - 1) as usize]
}

/// 灯暦四五一年
pub fn year_text(day: Day) -> String {
    format!("{}{}年", ERA_NAME, kanji_digits(World::era_year(day)))
}

/// 花の月十二日
pub fn month_day_text(day: Day) -> String {
    format!("{}{}日", month_name(day), kanji(Date::from_day(day).day))
}

/// 灯暦四五一年 花の月十二日
pub fn date_text(day: Day) -> String {
    format!("{} {}", year_text(day), month_day_text(day))
}

/// How long ago `then` was, seen from `now`: 今日 / 昨日 / 三日前 / 先月 / 去年の秋 / 三年前の冬.
pub fn relative_text(now: Day, then: Day) -> String {
    let diff = now - then;
    let years = year_of(now) - year_of(then);
    let season = season_name(season_of(then));
    if diff < 0 {
        let d = -diff;
        return match d {
            1 => "明日".to_string(),
            2 => "明後日".to_string(),
            _ => format!("{}日後", kanji(d)),
        };
    }
    match diff {
        0 => "今日".to_string(),
        1 => "昨日".to_string(),
        2 => "一昨日".to_string(),
        3..=29 => format!("{}日前", kanji(diff)),
        _ if years == 0 => {
            let months = Date::from_day(now).month - Date::from_day(then).month;
            match months {
                0 | 1 => "先月".to_string(),
                _ => format!("今年の{season}"),
            }
        }
        _ if years == 1 => {
            if diff < 60 {
                "先月".to_string()
            } else {
                format!("去年の{season}")
            }
        }
        _ if years == 2 => format!("一昨年の{season}"),
        _ => format!("{}年前の{season}", kanji(years)),
    }
}

/// A span of days as people would say it: 五日 / 三週 / 四か月 / 二年.
pub fn span_text(days: i32) -> String {
    match days {
        i32::MIN..=13 => format!("{}日", kanji(days.max(1))),
        14..=59 => format!("{}週", kanji(days / 6)),
        60..=539 => format!("{}か月", kanji(days / 30)),
        _ => format!("{}年", kanji(days / 360)),
    }
}

/// A small child's age: 三つ; older: 十二.
pub fn child_age_text(age: i32) -> String {
    const TSU: [&str; 10] = ["", "一つ", "二つ", "三つ", "四つ", "五つ", "六つ", "七つ", "八つ", "九つ"];
    if (1..=9).contains(&age) {
        TSU[age as usize].to_string()
    } else {
        kanji(age)
    }
}

// ----- places ---------------------------------------------------------------------------------

/// トルメ村 / ハルデンの町 / ミルヴォの里
pub fn settle_name(st: &Settlement) -> String {
    match st.kind {
        SettleKind::Town => format!("{}の町", st.name),
        SettleKind::Village => format!("{}村", st.name),
        SettleKind::Hamlet => format!("{}の里", st.name),
    }
}

/// 村 / 町 / 里 — how people living there speak of their own place.
pub fn kind_word(st: &Settlement) -> &'static str {
    match st.kind {
        SettleKind::Town => "町",
        SettleKind::Village => "村",
        SettleKind::Hamlet => "里",
    }
}

pub fn terrain_epithet(t: Terrain) -> &'static str {
    match t {
        Terrain::Plain => "野辺の",
        Terrain::Hill => "丘の",
        Terrain::Forest => "森かげの",
        Terrain::Coast => "浜辺の",
        Terrain::River => "川辺の",
        Terrain::Mountain => "山あいの",
    }
}

pub fn sname(w: &World, s: SettleId) -> String {
    if s.is_none() || s.ix() >= w.settlements.len() {
        return "よその土地".to_string();
    }
    settle_name(w.s(s))
}

/// 川辺のトルメ村
pub fn sname_long(w: &World, s: SettleId) -> String {
    let st = w.s(s);
    format!("{}{}", terrain_epithet(st.terrain), settle_name(st))
}

// ----- people -----------------------------------------------------------------------------------

pub fn occ_name(occ: Occupation, sex: Sex) -> &'static str {
    use Occupation::*;
    match occ {
        Child => "子ども",
        Farmer => {
            if sex == Sex::Male {
                "農夫"
            } else {
                "農婦"
            }
        }
        Herder => "羊飼い",
        Hunter => "猟師",
        Fisher => "漁師",
        Woodcutter => "木こり",
        Miller => "粉挽き",
        Smith => "鍛冶屋",
        Carpenter => "大工",
        Weaver => "機織り",
        Brewer => "酒造り",
        Merchant => "商人",
        Healer => "薬師",
        ShrineKeeper => "祠守",
        Guard => "衛兵",
        Clerk => "書記",
        Laborer => "日雇い",
        Apprentice => "見習い",
        Elder => "隠居",
    }
}

/// What a trade's daily work is called: 畑に出る / 羊を追う ...
pub fn work_phrase(occ: Occupation) -> &'static str {
    use Occupation::*;
    match occ {
        Farmer => "畑に出る",
        Herder => "羊を追う",
        Hunter => "猟に出る",
        Fisher => "漁に出る",
        Woodcutter => "森で木を伐る",
        Laborer => "日雇いの仕事に出る",
        _ => "働きに出る",
    }
}

/// The craft itself, as something learned or handed on: 鍛冶 / 商い / 機織り ...
pub fn craft_word(occ: Occupation) -> &'static str {
    use Occupation::*;
    match occ {
        Farmer => "畑仕事",
        Herder => "羊飼いの仕事",
        Hunter => "猟",
        Fisher => "漁",
        Woodcutter => "木こりの仕事",
        Miller => "粉挽き",
        Smith => "鍛冶",
        Carpenter => "大工仕事",
        Weaver => "機織り",
        Brewer => "酒造り",
        Merchant => "商い",
        Healer => "薬師の仕事",
        ShrineKeeper => "祠守の務め",
        Guard => "衛兵の務め",
        Clerk => "書記の仕事",
        Laborer => "日雇いの仕事",
        _ => "仕事",
    }
}

/// 畑を耕している / 鍛冶屋を営んでいる ...
pub fn doing_phrase(occ: Occupation) -> &'static str {
    use Occupation::*;
    match occ {
        Farmer => "畑を耕している",
        Herder => "羊を飼っている",
        Hunter => "猟をして暮らしている",
        Fisher => "漁をして暮らしている",
        Woodcutter => "木を伐って暮らしている",
        Miller => "粉挽きをしている",
        Smith => "鍛冶屋を営んでいる",
        Carpenter => "大工をしている",
        Weaver => "機を織っている",
        Brewer => "酒を造っている",
        Merchant => "商いをしている",
        Healer => "薬師をしている",
        ShrineKeeper => "祠を守っている",
        Guard => "衛兵を務めている",
        Clerk => "書記を務めている",
        Laborer => "日雇いの仕事で暮らしている",
        _ => "暮らしている",
    }
}

/// ハンネ・ブラント
pub fn full_name(w: &World, p: PersonId) -> String {
    let x = w.p(p);
    format!("{}・{}", x.given, w.house_name(x.house))
}

/// The name people call someone by: the given name, with the by-name that
/// tells them from a namesake where they have one (川べりのラダン).
pub fn given(w: &World, p: PersonId) -> String {
    let x = w.p(p);
    format!("{}{}", x.byname, x.given)
}

/// (stage, trade) of a person as of `day`, read from their life trace.
pub fn work_at(w: &World, p: PersonId, day: Day) -> (Occupation, Occupation) {
    let (mut occ, mut trade) = (Occupation::Child, Occupation::Child);
    for &e in &w.p(p).life {
        let ev = &w.log.events[e.ix()];
        if ev.day > day {
            break;
        }
        if ev.actor != p {
            continue;
        }
        match ev.kind {
            EventKind::Founder | EventKind::Arrived => {
                occ = Occupation::from_code(ev.a);
                trade = Occupation::from_code(ev.b);
            }
            EventKind::TookUpWork => {
                trade = Occupation::from_code(ev.a);
                occ = if ev.b == 1 { Occupation::Apprentice } else { trade };
            }
            EventKind::FinishedApprenticeship => occ = trade,
            EventKind::Retired => occ = Occupation::Elder,
            _ => {}
        }
    }
    (occ, trade)
}

fn son_daughter(sex: Sex) -> &'static str {
    if sex == Sex::Male {
        "息子"
    } else {
        "娘"
    }
}

/// 長男 / 次女 / … : place of `child` among `parent`'s children of the same sex.
pub fn child_order(w: &World, parent: PersonId, child: PersonId) -> String {
    let c = w.p(child);
    let mut same: Vec<PersonId> = w.p(parent).children.iter().copied().filter(|&x| w.p(x).sex == c.sex).collect();
    same.sort_by_key(|&x| (w.p(x).born, x));
    let i = same.iter().position(|&x| x == child).unwrap_or(0);
    let suffix = if c.sex == Sex::Male { "男" } else { "女" };
    match i {
        0 => format!("長{suffix}"),
        1 => format!("次{suffix}"),
        2..=8 => format!("{}{suffix}", DIGITS[i + 1]),
        _ => son_daughter(c.sex).to_string(),
    }
}

fn is_spouse_of(w: &World, a: PersonId, b: PersonId) -> bool {
    w.p(a).spouse == b || w.p(b).spouse == a || w.p(a).life.iter().any(|&e| {
        let ev = &w.log.events[e.ix()];
        ev.kind == EventKind::Married && (ev.actor == b || ev.patient == b)
    })
}

/// What `who` is to `of`: 父 / 妻 / 長男 / 姉 / 祖母 / 叔父 / 甥 / 義母 / 婿 …
pub fn kin_label(w: &World, of: PersonId, who: PersonId) -> Option<String> {
    if of.is_none() || who.is_none() || of == who {
        return None;
    }
    let (o, x) = (w.p(of), w.p(who));
    let male = x.sex == Sex::Male;
    if o.mother == who {
        return Some("母".into());
    }
    if o.father == who {
        return Some("父".into());
    }
    if o.children.contains(&who) {
        return Some(child_order(w, of, who));
    }
    if is_spouse_of(w, of, who) {
        return Some(if male { "夫" } else { "妻" }.into());
    }
    let shares_parent = |a: &Person, b: &Person| (a.mother.is_some() && a.mother == b.mother) || (a.father.is_some() && a.father == b.father);
    if shares_parent(o, x) {
        let older = (x.born, who) < (o.born, of);
        return Some(match (older, male) {
            (true, true) => "兄",
            (true, false) => "姉",
            (false, true) => "弟",
            (false, false) => "妹",
        }
        .into());
    }
    let parents_of = |a: &Person| [a.mother, a.father];
    for par in parents_of(o) {
        if par.is_none() {
            continue;
        }
        let pp = w.p(par);
        if pp.mother == who || pp.father == who {
            return Some(if male { "祖父" } else { "祖母" }.into());
        }
        if shares_parent(pp, x) {
            let older = x.born < pp.born;
            return Some(match (older, male) {
                (true, true) => "伯父",
                (true, false) => "伯母",
                (false, true) => "叔父",
                (false, false) => "叔母",
            }
            .into());
        }
    }
    for par in parents_of(x) {
        if par.is_none() {
            continue;
        }
        let pp = w.p(par);
        if pp.mother == of || pp.father == of {
            return Some("孫".into());
        }
        if shares_parent(pp, o) {
            return Some(if male { "甥" } else { "姪" }.into());
        }
    }
    // in-laws
    for &c in &o.children {
        if is_spouse_of(w, c, who) && w.p(c).spouse == who {
            return Some(if male { "婿" } else { "嫁" }.into());
        }
    }
    if o.spouse.is_some() {
        let sp = w.p(o.spouse);
        if sp.mother == who {
            return Some("義母".into());
        }
        if sp.father == who {
            return Some("義父".into());
        }
    }
    for pa in parents_of(o) {
        for pb in parents_of(x) {
            if pa.is_some() && pb.is_some() && pa != pb && shares_parent(w.p(pa), w.p(pb)) {
                return Some("いとこ".into());
            }
        }
    }
    None
}

/// How to refer to someone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefStyle {
    /// 粉挽きのハンネ (children: トマの娘ミレア)
    Trade,
    /// ハンネ・ブラント
    Full,
    /// ハンネ
    Given,
    /// 妻ミレア — relative to another person (falls back to `Trade`)
    KinOf(PersonId),
}

/// Refer to a person as of `day` (their trade then; 亡き… if they were already dead).
pub fn person_ref(w: &World, id: PersonId, style: RefStyle, day: Day) -> String {
    if id.is_none() {
        return "名も知れぬ人".to_string();
    }
    if id == crate::mage::PLAYER {
        return traveller(w, w.player.persona);
    }
    if id == crate::mage::SHRINE {
        return "祠の神さま".to_string();
    }
    if id == crate::mage::HEAVEN {
        return "天の巡り合わせ".to_string();
    }
    if id == lore::UNKNOWN_TRAVELLER || id.ix() >= w.persons.len() {
        return "旅の者".to_string();
    }
    let p = w.p(id);
    let dead = p.died.map_or(false, |d| d < day);
    let late = if dead { "亡き" } else { "" };
    let name = given(w, id);
    match style {
        RefStyle::Full => format!("{late}{}", full_name(w, id)),
        RefStyle::Given => format!("{late}{name}"),
        RefStyle::KinOf(of) => match kin_label(w, of, id) {
            Some(k) => format!("{late}{k}{}", p.given),
            None => person_ref(w, id, RefStyle::Trade, day),
        },
        RefStyle::Trade => {
            if dead {
                return format!("亡き{name}");
            }
            if !p.byname.is_empty() {
                return name; // the by-name already says which one
            }
            let (occ, trade) = work_at(w, id, day);
            if let Some(label) = known_as(w, id, occ, trade, day) {
                return format!("{label}の{}", p.given);
            }
            match occ {
                Occupation::Child => {
                    let parent = if p.father.is_some() { p.father } else { p.mother };
                    if parent.is_some() {
                        format!("{}の{}{}", given(w, parent), son_daughter(p.sex), p.given)
                    } else {
                        name
                    }
                }
                Occupation::Apprentice => format!("{}見習いの{}", occ_name(trade, p.sex), p.given),
                Occupation::Elder => format!("隠居の{}", p.given),
                _ => format!("{}の{}", occ_name(occ, p.sex), p.given),
            }
        }
    }
}

/// What a grown person is known by when it is not their trade: a practitioner
/// by the craft their neighbours come to them for (a guild or court mage is
/// that first, whatever else they do), and an elf by their hand, their long
/// work, or what their household lives on in the forest.
fn known_as(w: &World, id: PersonId, occ: Occupation, trade: Occupation, day: Day) -> Option<String> {
    use crate::gift as g;
    let p = w.p(id);
    if occ == Occupation::Child {
        return None;
    }
    let elf = p.folk == crate::folk::ELF;
    if let Some(gf) = p.gift.as_deref() {
        if day >= gf.trained {
            let hand = match gf.role {
                g::R_COURT => Some("宮廷魔法使い"),
                g::R_GUILD => Some("組合の魔法使い"),
                g::R_WEATHER if occ != Occupation::ShrineKeeper => Some(if elf { "空読み" } else { "天気読み" }),
                g::R_HEALER if occ != Occupation::Healer || elf => Some(if elf { "薬師" } else { "治し手" }),
                g::R_HEDGE => Some(if elf { "まじない手" } else { "まじない師" }),
                g::R_PUPIL if !elf => Some("魔法使いの弟子"),
                _ => None,
            };
            if let Some(h) = hand {
                return Some(h.to_string());
            }
        }
    }
    if !elf {
        return None;
    }
    if day >= w.day - 30 {
        if let Some(wk) = crate::elves::work_of(w, id) {
            return Some(wk.kind.by.to_string());
        }
    }
    Some(match occ {
        Occupation::Apprentice => format!("{}見習い", crate::elves::livelihood(trade)),
        o => crate::elves::livelihood(o).to_string(),
    })
}

fn variant(w: &World, key: u64, n: u32) -> u32 {
    Rng::keyed(w.seed, key, 0, P::TEXT_VARIANT).below(n)
}

fn cause_event<'a>(w: &'a World, ev: &Event, kind: EventKind) -> Option<&'a Event> {
    ev.causes.iter().filter_map(|&c| w.log.get(c)).find(|e| e.kind == kind)
}

fn was_married_before(w: &World, p: PersonId, before: EventId) -> bool {
    w.p(p).life.iter().any(|&e| e < before && w.log.events[e.ix()].kind == EventKind::Married)
}

/// 病で / 老いで / お産で … for "lost X to …" sentences.
fn cause_word(c: DeathCause) -> &'static str {
    match c {
        DeathCause::OldAge => "",
        DeathCause::Illness => "病で",
        DeathCause::Childbirth => "お産で",
        DeathCause::Hunger => "飢えで",
        DeathCause::Cold => "厳しい冬の寒さで",
        DeathCause::Drowning => "水の事故で",
        DeathCause::Fall => "転落の事故で",
        DeathCause::Mishap => "不慮の事故で",
        DeathCause::Plague => "流行り病で",
        DeathCause::Withered => "急な衰えで",
        DeathCause::Calamity => "地崩れで",
    }
}

/// What a quarrel was about, for 「…のことで」.
pub fn quarrel_topic(topic: i32) -> &'static str {
    match topic {
        0 => "井戸の水汲みの順番",
        1 => "畑の境",
        2 => "貸した麦の返し",
        3 => "畑を荒らした家畜",
        4 => "陰口",
        5 => "客の取り合い",
        6 => "家の切り盛り",
        7 => "親の遺したものの分け方",
        _ => "祝言の支度",
    }
}

/// Something a person of this trade has to give, by season.
pub fn gift_word(trade: Occupation, day: Day, v: u32) -> &'static str {
    use Occupation::*;
    let season = season_of(day);
    match trade {
        Farmer => match season {
            Season::Spring => "摘みたての若菜",
            Season::Summer => "もぎたての瓜",
            Season::Autumn => "新麦の粉",
            Season::Winter => "干した豆",
        },
        Herder => ["羊の乳で作った乾酪", "刈ったばかりの羊毛"][v as usize % 2],
        Hunter => ["兎の肉", "鹿の干し肉"][v as usize % 2],
        Fisher => ["朝のうちに揚がった魚", "干し魚"][v as usize % 2],
        Woodcutter => "薪をひと束",
        Miller => "挽きたての粉",
        Smith => "研ぎ直した鎌",
        Carpenter => ["手製の腰掛け", "木の匙"][v as usize % 2],
        Weaver => "手織りの布",
        Brewer => "麦酒をひと瓶",
        Merchant => "町で仕入れた塩",
        Healer => "煎じ薬にする草",
        ShrineKeeper => "祠の供え物のお下がり",
        _ => match season {
            Season::Spring => "蜂蜜の小壺",
            Season::Summer => "森の木苺",
            Season::Autumn => "拾い集めた木の実",
            Season::Winter => "焼きたてのパン",
        },
    }
}

/// How a quarrel is told, by its topic.
fn quarrel_text(w: &World, ev: &Event, v: u32) -> String {
    let day = ev.day;
    let (a, b) = (ev.actor, ev.patient);
    let tr = |p: PersonId| person_ref(w, p, RefStyle::Trade, day);
    let (ta, tb) = (tr(a), tr(b));
    let kb = person_ref(w, b, RefStyle::KinOf(a), day);
    match (ev.a, v % 2) {
        (0, 0) => format!("{ta}と{tb}が、井戸の水汲みの順番をめぐって言い争った"),
        (0, _) => format!("用水の引き方をめぐり、{ta}と{tb}が声を荒らげた"),
        (1, 0) => format!("{ta}と{tb}が、畑の境の杭をめぐって言い争った"),
        (1, _) => format!("畑の境が動いていると、{ta}が{tb}に詰め寄った"),
        (2, 0) => format!("貸した麦が返らないと、{ta}が{tb}を責めた"),
        (2, _) => format!("{ta}と{tb}が、貸し借りの勘定のことで揉めた"),
        (3, _) => {
            // whose beasts: the herder's, if one of them keeps a herd
            let (owner, other) = if w.p(b).occupation == Occupation::Herder && w.p(a).occupation != Occupation::Herder { (tb, ta) } else { (ta, tb) };
            if w.p(a).occupation == Occupation::Herder || w.p(b).occupation == Occupation::Herder {
                format!("{owner}の羊が畑を荒らしたと、{other}が怒鳴り込んだ")
            } else {
                format!("{owner}の家の山羊が{other}の畑に入り、二人は言い争いになった")
            }
        }
        (4, 0) => format!("陰口を言った言わないで、{ta}と{tb}が口論になった"),
        (4, _) => format!("{ta}が、{tb}に悪い噂を立てられたと腹を立てた"),
        (5, 0) => format!("同じ{}どうしの{}と{}が、客の取り合いで言い争った", occ_name(w.p(a).occupation, w.p(a).sex), given(w, a), given(w, b)),
        (5, _) => format!("安値で仕事を取ったと、{ta}が{tb}をなじった"),
        (6, 0) => format!("{ta}と{kb}が、家の切り盛りのことで言い合いになった"),
        (6, _) => format!("台所のことで、{ta}と{kb}のあいだに角が立った"),
        (7, _) => format!("親の遺したものの分け方をめぐり、{ta}と{kb}が言い争った"),
        (_, 0) => format!("祝言の支度をめぐって、{ta}と{tb}が言い争った"),
        _ => format!("子らの祝言を前に、{ta}と{tb}が持たせる品のことで揉めた"),
    }
}

/// Where a person lived on `day` (their home may have changed since).
pub fn home_on(w: &World, p: PersonId, day: Day) -> SettleId {
    let mut home = w.p(p).home;
    for &e in w.p(p).life.iter().rev() {
        let x = &w.log.events[e.ix()];
        if x.day <= day {
            break;
        }
        if x.actor == p && matches!(x.kind, EventKind::Moved | EventKind::TakenIn) && x.a >= 0 {
            home = SettleId(x.a as u16);
        }
    }
    home
}

/// The one who brought a piece of news to `here` from `from`, as people
/// introduce them: 「ダルグラドの町から来た商人のヤナニカ」.
pub fn carrier_ref(w: &World, c: PersonId, from: SettleId, here: SettleId, day: Day) -> String {
    let f = sname(w, from);
    if c.is_none() || c == lore::UNKNOWN_TRAVELLER {
        return format!("{f}から来た旅の者");
    }
    let name = given(w, c);
    let (occ, _) = work_at(w, c, day);
    let merchant = occ == Occupation::Merchant;
    let lives_here = home_on(w, c, day) == here;
    let moved_in = w.p(c).life.iter().rev().map(|&e| &w.log.events[e.ix()]).take_while(|e| e.day >= day).any(|e| e.day == day && e.actor == c && e.kind == EventKind::Moved && e.place == here);
    if moved_in {
        format!("{f}から移ってきた{name}")
    } else if lives_here && merchant {
        format!("{f}での商いから戻った{name}")
    } else if lives_here && from.is_some() && from.ix() < w.settlements.len() && w.s(from).kind == SettleKind::Town {
        format!("{f}の市から戻った{name}")
    } else if lives_here {
        format!("{f}へ出かけていた{name}")
    } else if merchant {
        format!("{f}から来た商人の{name}")
    } else {
        format!("{f}から身内を訪ねてきた{name}")
    }
}

// ----- chronicle sentences ---------------------------------------------------------------------------

/// One chronicle sentence with date and place, e.g.
/// 「花の月十二日、川辺のトルメ村で、粉挽きのハンネと…」
pub fn render_event(w: &World, ev: &Event) -> String {
    format!("{}、{}", month_day_text(ev.day), render_event_with(w, ev, true))
}

/// The sentence without the date. With `place == false` the settlement is not
/// named (for readers standing in it): it becomes 村 / 町 / 里.
pub fn render_event_with(w: &World, ev: &Event, place: bool) -> String {
    use EventKind::*;
    let v = |n: u32| variant(w, ev.id.0 as u64, n);
    let day = ev.day;
    let st = if ev.place.is_some() { Some(w.s(ev.place)) } else { None };
    // the settlement as named inside a sentence
    let pl: String = match st {
        Some(s) if place => settle_name(s),
        Some(s) => kind_word(s).to_string(),
        None => "この地".to_string(),
    };
    let at = if place { format!("{pl}で、") } else { String::new() };
    let tr = |p: PersonId| person_ref(w, p, RefStyle::Trade, day);
    let gv = |p: PersonId| person_ref(w, p, RefStyle::Given, day);
    let kin = |of: PersonId, who: PersonId| person_ref(w, who, RefStyle::KinOf(of), day);
    let (a, pt, th) = (ev.actor, ev.patient, ev.third);
    if EventKind::MAGE.contains(&ev.kind) {
        return mage_event(w, ev, &at);
    }
    match ev.kind {
        Founder => {
            if w.p(a).age_on(day) < 16 {
                format!("{}は親に連れられ、開拓の年に{pl}へやって来た。", gv(a))
            } else {
                format!("{}は{pl}を拓いた最初の家々のひとりである。", gv(a))
            }
        }
        SettlementFounded => format!("最初の家々が建ち、{}の歴史が始まった。", st.map(|s| sname_long(w, s.id)).unwrap_or(pl)),
        Conceived => format!("{at}{}が身ごもった。", tr(a)),
        Born => {
            let c = w.p(a);
            let boy_girl = if c.sex == Sex::Male { "男の子" } else { "女の子" };
            let order_parent = if th.is_some() { th } else { pt };
            let order = if order_parent.is_some() { child_order(w, order_parent, a) } else { son_daughter(c.sex).to_string() };
            if ev.a == 2 {
                return format!("{at}{}は{}と双子で生まれた。", c.given, given(w, PersonId(ev.b.max(0) as u32)));
            }
            let father_dead = th.is_some() && w.p(th).died.map_or(false, |d| d < day);
            let namesake = [pt, th].iter().filter(|x| x.is_some()).flat_map(|&x| w.parents(x)).find(|&g| g.is_some() && w.p(g).given == c.given);
            if ev.a == 1 {
                let other = given(w, PersonId(ev.b.max(0) as u32));
                return if th.is_some() && !father_dead {
                    format!("{at}{}と{}の間に双子が生まれた。{}と{}である。", tr(th), given(w, pt), c.given, other)
                } else {
                    format!("{at}{}が双子を産んだ。{}と{}である。", tr(pt), c.given, other)
                };
            }
            if father_dead {
                return format!("{at}亡き{}の忘れ形見として、{}が{}{}を産んだ。", given(w, th), given(w, pt), son_daughter(c.sex), c.given);
            }
            if th.is_none() {
                return format!("{at}{}に{}{}が生まれた。", tr(pt), son_daughter(c.sex), c.given);
            }
            if let Some(g) = namesake {
                let gk = if w.p(g).sex == Sex::Male { "祖父" } else { "祖母" };
                return format!("{at}{}と{}の間に{order}が生まれ、{gk}の名をもらって{}と名づけられた。", tr(th), given(w, pt), c.given);
            }
            match v(3) {
                0 => format!("{at}{}と{}の間に{order}{}が生まれた。", tr(th), given(w, pt), c.given),
                1 => format!("{at}{}の家に{boy_girl}が生まれ、{}と名づけられた。", tr(th), c.given),
                _ => format!("{at}{}の妻{}が{boy_girl}を産んだ。名は{}。", tr(th), given(w, pt), c.given),
            }
        }
        Died => render_death(w, ev, &at, st),
        Funeral => {
            let d = w.p(a);
            let age = d.age_on(d.died.unwrap_or(day));
            let who = if age < 12 { gv_plain(w, a) } else { dead_ref(w, a) };
            let mourner = if pt.is_some() { Some(person_ref(w, pt, RefStyle::KinOf(a), day)) } else { None };
            match (mourner, v(3)) {
                (Some(m), 0) => format!("{at}{who}の弔いが営まれ、{m}が喪主をつとめた。"),
                (Some(m), 1) => format!("{at}{who}が{pl2}の墓地に葬られた。{m}が最後まで付き添った。", pl2 = st.map(kind_word).unwrap_or("村")),
                (Some(m), _) => format!("{at}{m}らに見送られ、{who}が土に還った。"),
                (None, _) => format!("{at}{who}の弔いが営まれ、{pl2}の人々が見送った。", pl2 = st.map(kind_word).unwrap_or("村")),
            }
        }
        FellIll => {
            let who = tr(a);
            match (ev.reason, ev.a) {
                (Reason::Plague, 3) => format!("{at}{who}が流行り病の高い熱に倒れた。"),
                (Reason::Plague, _) => [format!("{at}{who}も流行り病で床に就いた。"), format!("{at}{who}が流行り病にかかった。")][v(2) as usize].clone(),
                (Reason::Hunger, _) => format!("{at}乏しい食事がたたり、{who}が倒れた。"),
                (Reason::Cold, _) => format!("{at}厳しい寒さがこたえ、{who}が寝込んだ。"),
                (_, 1) => [format!("{at}{who}が熱を出して寝込んだ。"), format!("{at}{who}が風邪をこじらせて床に就いた。")][v(2) as usize].clone(),
                (_, 2) => [format!("{at}{who}が重い病に倒れた。"), format!("{at}{who}が病みつき、床を離れられなくなった。")][v(2) as usize].clone(),
                _ => [format!("{at}{who}が高い熱に倒れ、家の者が夜通し付き添った。"), format!("{at}{who}が重い病の床に就いた。")][v(2) as usize].clone(),
            }
        }
        Recovered => {
            let who = tr(a);
            if th.is_some() {
                let healer = tr(th);
                if ev.a == 1 {
                    format!("{at}{healer}の手当てで{who}は一命を取りとめたが、体はすっかり弱った。")
                } else if v(2) == 0 {
                    format!("{at}{healer}が{}のあいだ通って看た{who}の病が、ようやく癒えた。", span_text(ev.b))
                } else {
                    format!("{at}{who}が{}ぶりに床を上げた。{healer}の薬が効いたという。", span_text(ev.b))
                }
            } else if ev.reason == Reason::Plague {
                format!("{at}流行り病に倒れていた{who}が、{}で持ち直した。", span_text(ev.b))
            } else if ev.a == 1 {
                format!("{at}{who}は一命を取りとめたが、体はすっかり弱った。")
            } else if v(2) == 0 {
                format!("{at}{who}の病が癒え、{}ぶりに床を上げた。", span_text(ev.b))
            } else {
                format!("{at}{who}が{}ぶりに起き上がれるようになった。", span_text(ev.b))
            }
        }
        BeganToFail => {
            if v(2) == 0 {
                format!("{at}{}は寄る年波で足腰が弱り、杖が手放せなくなった。", tr(a))
            } else {
                format!("{at}{}に老いの衰えが目立ちはじめた。", tr(a))
            }
        }
        TookToBed => {
            if v(2) == 0 {
                format!("{at}{}が床に就いたきりになった。", tr(a))
            } else {
                format!("{at}{}は起き上がれなくなり、家の者が付き添うようになった。", tr(a))
            }
        }
        CameOfAge => {
            let p = w.p(a);
            let parent = if p.father.is_some() { p.father } else { p.mother };
            if parent.is_some() && v(2) == 0 {
                format!("{at}{}の{}{}が十六になり、成人を迎えた。", given(w, parent), child_order(w, parent, a), p.given)
            } else {
                format!("{at}{}が成人の祝いを受けた。", p.given)
            }
        }
        TookUpWork => {
            let p = w.p(a);
            let trade = Occupation::from_code(ev.a);
            let tname = occ_name(trade, p.sex);
            let who = child_ref(w, a);
            // "トマの娘ミレアが父のもとで…": do not name the parent twice
            let named_parent = if p.father.is_some() { p.father } else { p.mother };
            let master = if th.is_some() && th == named_parent { kin_label(w, a, th).unwrap_or_default() } else if th.is_some() { kin(a, th) } else { String::new() };
            if ev.b == 1 {
                if th.is_none() {
                    format!("{at}{who}が{tname}の見習いになった。")
                } else if ev.reason == Reason::Kin {
                    format!("{at}{who}が{master}のもとで{}の手ほどきを受けはじめた。", craft_word(trade))
                } else {
                    format!("{at}{who}が{}に弟子入りした。", tr(th))
                }
            } else if th.is_some() {
                format!("{at}{who}が{master}について{}ようになった。", work_phrase(trade))
            } else {
                format!("{at}{who}が{}ようになった。", work_phrase(trade))
            }
        }
        FinishedApprenticeship => {
            let p = w.p(a);
            let tname = occ_name(Occupation::from_code(ev.a), p.sex);
            let kin_master = th.is_some() && (p.mother == th || p.father == th);
            if ev.reason == Reason::Work {
                format!("{tname}のいなくなった{pl}で、見習いの{}が跡を引き受けた。", gv(a))
            } else if th.is_some() && !kin_master && ev.b == 1 {
                format!("{at}{}は年季が明けて{tname}になったが、師の{}とは最後まで反りが合わず、礼もそこそこに別れた。", gv(a), gv(th))
            } else if th.is_some() && !kin_master {
                [format!("{at}{}は{}のもとでの年季が明け、一人前の{tname}になった。", gv(a), tr(th)), format!("{at}{}が{}を一人前の{tname}に育て上げ、年季明けを祝った。", tr(th), gv(a))][v(2) as usize].clone()
            } else {
                format!("{at}{}は年季が明け、一人前の{tname}になった。", gv(a))
            }
        }
        Retired => {
            let p = w.p(a);
            let tname = occ_name(Occupation::from_code(ev.a), p.sex);
            if th.is_some() && Occupation::from_code(ev.a) != Occupation::Laborer {
                format!("{at}{tname}の{}が仕事を{}に譲り、隠居した。", gv(a), kin(a, th))
            } else if v(2) == 0 {
                format!("{at}{tname}の{}が隠居した。", gv(a))
            } else {
                format!("{at}{}は長年の{tname}の仕事を退いた。", gv(a))
            }
        }
        Betrothed => {
            let month = month_name(ev.a);
            let (hm, hf) = (home_at_event(w, a, ev), ev.place);
            if hm != hf {
                let (pm, pf) = (sname(w, hm), sname(w, hf));
                if ev.reason == Reason::Arranged {
                    format!("{pm}の{}と{pf}の{}の縁談がまとまった。祝言は{month}。", tr(a), tr(pt))
                } else {
                    format!("{pm}の{}と{pf}の{}が言い交わした。祝言は{month}。", tr(a), tr(pt))
                }
            } else if ev.reason == Reason::Arranged {
                [format!("{at}{}と{}の縁談がまとまった。祝言は{month}。", tr(a), tr(pt)), format!("{at}両家の話し合いで、{}と{}の縁組が決まった。祝言は{month}。", tr(a), tr(pt))][v(2) as usize].clone()
            } else if cause_event(w, ev, Inseparable).is_some() {
                [
                    format!("{at}幼いころから一緒に育った{}と{}が言い交わし、{month}に祝言を挙げることになった。", tr(a), tr(pt)),
                    format!("{at}幼なじみの{}と{}が、とうとう言い交わした。祝言は{month}。", tr(a), tr(pt)),
                ][v(2) as usize]
                    .clone()
            } else {
                format!("{at}{}と{}が言い交わし、{month}に祝言を挙げることになった。", tr(a), tr(pt))
            }
        }
        Married => {
            let m_again = was_married_before(w, a, ev.id);
            let f_again = was_married_before(w, pt, ev.id);
            if ev.a == 2 {
                format!("{at}{}が{}の家に婿入りした。", tr(a), tr(pt))
            } else if m_again {
                format!("{at}連れ合いを亡くしていた{}が、{}を後添いに迎えた。", tr(a), tr(pt))
            } else if f_again {
                format!("{at}{}が、夫を亡くしていた{}と所帯を持った。", tr(a), tr(pt))
            } else {
                match (v(3), ev.reason) {
                    (0, _) => format!("{at}{}と{}が祝言を挙げた。", tr(a), tr(pt)),
                    (1, _) => format!("{at}{}が{}を妻に迎えた。", tr(a), tr(pt)),
                    (_, Reason::Arranged) => format!("{at}縁談のとおり、{}と{}が祝言を挙げた。", tr(a), tr(pt)),
                    _ => format!("{at}想い合っていた{}と{}が、晴れて夫婦になった。", tr(a), tr(pt)),
                }
            }
        }
        WeddingCalledOff if ev.reason == Reason::Feud => {
            // a: whose house broke it off, pt: the one left standing, th: the head who broke it
            if th == a || th.is_none() {
                format!("{at}祝言の支度をめぐる言い争いの末、{}は{}との縁組を自分から取りやめた。", tr(a), tr(pt))
            } else if v(2) == 0 {
                format!("{at}祝言を前に両家が支度のことで揉め、{}の{}が、{}との縁組を取りやめにした。", gv(a), person_ref(w, th, RefStyle::KinOf(a), day), tr(pt))
            } else {
                format!("{at}{}と{}の祝言は、両家の言い争いがもとで破談になった。取りやめを言い出したのは{}である。", tr(a), tr(pt), tr(th))
            }
        }
        WeddingCalledOff => {
            if v(2) == 0 {
                format!("{at}祝言を前に{}が亡くなり、{}との縁組は果たされなかった。", given(w, pt), tr(a))
            } else {
                format!("{at}{}の死で、{}との祝言は取りやめになった。", given(w, pt), tr(a))
            }
        }
        Widowed => {
            let sp = if w.p(pt).sex == Sex::Male { "夫" } else { "妻" };
            format!("{at}{}は{sp}{}に先立たれた。", tr(a), given(w, pt))
        }
        HouseholdFounded => match (ev.reason, pt.is_some()) {
            (Reason::Marriage, _) => format!("{at}{}と{}が新しく所帯を構えた。", tr(a), gv(pt)),
            (Reason::Crowding, _) => format!("{at}{}一家が手狭になった{}の家を出て、竈を分けた。", tr(a), kin(a, th)),
            (Reason::Custom, _) => format!("{at}{}と{}が{}の家を出て、自分たちの家を構えた。", tr(a), gv(pt), kin(a, th)),
            (_, true) => format!("{}一家が{pl}に家を構えた。", tr(a)),
            (_, false) => format!("{}が{pl}に家を構えた。", tr(a)),
        },
        HouseholdDissolved => {
            let last = gv_plain(w, a);
            let male = a.is_some() && w.p(a).sex == Sex::Male;
            match ev.reason {
                Reason::Death => format!("{at}{last}が亡くなり、その家は住む者のない空き家になった。"),
                Reason::Marriage => format!("{at}{last}が{}、もとの家は畳まれた。", if male { "婿に入り" } else { "嫁ぎ" }),
                Reason::Kin => format!("{at}{last}が身内の家に身を寄せ、もとの家は畳まれた。"),
                _ => format!("{at}{last}が去り、その家は空き家になった。"),
            }
        }
        Inherited => {
            let heir = tr(a);
            let rel = kin_label(w, a, pt);
            if ev.reason != Reason::Inheritance {
                let how = if w.p(pt).sex == Sex::Male { "婿に出た" } else { "嫁いだ" };
                return format!("{at}{}が{how}あと、{heir}が家を預かることになった。", person_ref(w, pt, RefStyle::KinOf(a), day));
            }
            let land = if ev.b > 0 { format!("継ぎ、畑{}枚を受け継いだ", kanji(ev.b)) } else { "継いだ".to_string() };
            if ev.reason == Reason::Favour && th.is_some() {
                let r = rel.clone().unwrap_or_default();
                return format!(
                    "{at}{heir}が亡き{r}{}の跡を{land}。{}は生前、折り合いの悪かった{}を差し置いて、{}を跡取りに名指ししていた。",
                    given(w, pt),
                    given(w, pt),
                    person_ref(w, th, RefStyle::KinOf(pt), day),
                    w.p(a).given
                );
            }
            if rel.is_none() {
                // no kin of the dead was left under the roof
                return format!("{at}身寄りのなかった亡き{}の家は、同じ屋根の下で暮らしてきた{heir}が{land}。", given(w, pt));
            }
            match rel.as_deref() {
                Some("夫") | Some("妻") => format!("{at}{}{}亡きあと、{heir}が家を守ることになった。", rel.as_deref().unwrap_or(""), given(w, pt)),
                Some(r) => format!("{at}{heir}が亡き{r}{}の跡を{land}。", given(w, pt)),
                None => format!("{at}{heir}が亡き{}の家を{land}。", given(w, pt)),
            }
        }
        TakenIn => {
            let moved = ev.a != ev.b;
            if w.p(a).age_on(day) >= 16 {
                let host = person_ref(w, pt, RefStyle::KinOf(a), day);
                if ev.reason == Reason::Feud && th.is_some() {
                    let avoided = person_ref(w, th, RefStyle::KinOf(a), day);
                    return format!("{at}ひとり暮らしになっていた{}は、折り合いの悪い{avoided}の家を避け、{host}のもとに身を寄せた。", tr(a));
                }
                return if moved {
                    format!("ひとり暮らしになっていた{}が、{}に住む{host}の家に身を寄せた。", tr(a), sname(w, SettleId(ev.b as u16)))
                } else {
                    format!("{at}ひとり暮らしになっていた{}が、{host}の家に身を寄せた。", tr(a))
                };
            }
            let child = gv(a);
            let away = if moved { format!("{}の", sname(w, SettleId(ev.b as u16))) } else { String::new() };
            match kin_label(w, a, pt) {
                Some(k) => format!("{at}親を亡くした{child}は、{away}{k}の{}に引き取られた。", given(w, pt)),
                None if ev.reason == Reason::Friendship && th.is_some() => format!("{at}親を亡くした{child}を、亡き{}と親しかった{}が引き取った。", w.p(th).given, tr(pt)),
                None => format!("{at}身寄りをなくした{child}を、{away}{}の家が引き取った。", tr(pt)),
            }
        }
        Moved => {
            let (from, to) = (sname(w, SettleId(ev.a.max(0) as u16)), sname(w, SettleId(ev.b.max(0) as u16)));
            let family = ev.sig >= 2 && has_followers(w, ev);
            let who = tr(a);
            match ev.reason {
                Reason::Marriage => {
                    if w.p(a).sex == Sex::Female {
                        format!("{who}は{}に嫁ぐため、{from}から{to}へ移った。", gv(th))
                    } else {
                        format!("{who}は{}と所帯を持つため、{from}から{to}へ移った。", gv(th))
                    }
                }
                Reason::Kin => {
                    if cause_event(w, ev, Moved).is_some() || th.is_none() {
                        format!("{}も家族とともに{from}から{to}へ移った。", gv(a))
                    } else {
                        format!("{who}は{}を頼って、{from}から{to}へ移った。", kin(a, th))
                    }
                }
                Reason::Feud if family => format!("{who}一家は、{}との諍いに嫌気がさし、{from}を引き払って{to}へ移った。", tr(th)),
                Reason::Feud => format!("{}との不和がもとで、{who}は{from}を出て{to}へ移った。", tr(th)),
                Reason::Shortage if family => format!("食い詰めた{who}一家が{from}を捨て、{to}へ移った。"),
                Reason::Shortage => format!("{from}では食べていけず、{who}は{to}へ移った。"),
                Reason::Crowding if family => format!("{who}一家が手狭な{from}を出て、{to}へ移った。"),
                Reason::Crowding => format!("身の置きどころのない{from}を出て、{who}が{to}へ移った。"),
                _ if family => format!("{who}一家が{from}から{to}へ移り住んだ。"),
                _ => format!("{who}が働き口を求めて、{from}から{to}へ移った。"),
            }
        }
        Arrived => {
            let p = w.p(a);
            let tname = occ_name(Occupation::from_code(ev.b), p.sex);
            if th.is_some() {
                format!("{}も{}に連れられて{pl}へやって来た。", gv(a), gv(th))
            } else if ev.reason == Reason::Custom {
                format!("{tname}を欠いていた{pl}に、遠方から{tname}の{}が招かれた。", gv(a))
            } else if ev.sig >= 2 {
                format!("{tname}の{}一家が街道の向こうからやって来て、{pl}に居を定めた。", gv(a))
            } else {
                format!("よその土地から{tname}の{}が流れてきて、{pl}に住みついた。", gv(a))
            }
        }
        Left => {
            let who = tr(a);
            let family = ev.sig >= 2 && has_followers(w, ev);
            if ev.reason == Reason::Feud {
                return if family {
                    format!("{who}一家は、{}との諍いに嫌気がさし、{pl}を捨てて遠い土地へ去った。", tr(th))
                } else {
                    format!("{}との不和がもとで、{who}は{pl}を出て、遠い土地へ去った。", tr(th))
                };
            }
            if th.is_some() {
                return format!("{}も家族とともに{pl}を去った。", gv(a));
            }
            match ev.reason {
                Reason::Shortage if family => format!("食い詰めた{who}一家が{pl}を捨て、街道の向こうへ去った。"),
                Reason::Shortage => format!("{pl}では食べていけず、{who}は遠い土地へ旅立った。"),
                Reason::Crowding if family => format!("{who}一家が手狭な{pl}を離れ、遠い土地へ移っていった。"),
                Reason::Crowding => format!("{pl}に身の置きどころのない{who}は、運を求めて遠い土地へ旅立った。"),
                _ if family => format!("{who}一家が{pl}を離れ、遠い土地へ移っていった。"),
                _ => format!("{who}が広い世界を見ようと、{pl}を出ていった。"),
            }
        }
        Harvest => {
            let q = ev.a;
            let cause = ev.causes.iter().filter_map(|&c| w.log.get(c)).next().map(|e| e.kind);
            let tenths = kanji((q / 100).clamp(1, 9));
            // drained land: what anyone could see in the ears
            let thin = ev.reason == Reason::Magic;
            let tail = if thin { "土の力が抜けたように、どの穂も軽かった。" } else { "" };
            let text = if q >= 1100 {
                [format!("この年は豊作で、{pl}の蔵は麦で満ちた。"), format!("穂は重く垂れ、{pl}は豊かな刈り入れを迎えた。")][v(2) as usize].clone()
            } else if q >= 850 {
                [format!("{pl}の刈り入れは例年並みに終わった。"), format!("{pl}で刈り入れが済み、蔵に新麦が納められた。")][v(2) as usize].clone()
            } else if q >= 680 {
                let why = match cause {
                    Some(Frost) => "春の遅霜がたたり、",
                    Some(Hail) => "雹に打たれた畑は実りが薄く、",
                    Some(Flood) => "水に浸かった畑は実りが薄く、",
                    Some(Blight) => "穂の病のせいで、",
                    Some(LongRain) => "長雨のせいで、",
                    Some(Drought) => "日照りのせいで、",
                    _ if thin => "土の力が抜けたように穂が軽く、",
                    _ => "夏の天気がすぐれず、",
                };
                format!("{why}{pl}の刈り入れは例年の{tenths}割ほどにとどまった。")
            } else {
                match cause {
                    Some(Drought) => format!("日照りのせいで麦は立ち枯れ、{pl}の刈り入れは例年の{}割にも届かなかった。", kanji((q / 100 + 1).clamp(2, 9))),
                    Some(LongRain) => format!("長雨で麦が腐り、{pl}の蔵は年を越せぬほどに痩せた。"),
                    Some(Blight) => format!("穂の病のせいで、{pl}の麦は半ば近くが刈る前に枯れた。"),
                    Some(Flood) => format!("水に流された畑は戻らず、{pl}の刈り入れは例年の{tenths}割ほどに終わった。"),
                    Some(Hail) => format!("雹に打たれた畑は立ち直らず、{pl}の刈り入れは例年の{tenths}割ほどに終わった。"),
                    Some(Frost) => format!("遅霜に芽をやられ、{pl}の刈り入れは例年の{tenths}割ほどに終わった。"),
                    _ => format!("{pl}は凶作に見舞われ、刈り入れは例年の{tenths}割ほどに終わった。"),
                }
            };
            if thin && !text.contains("土の力") { format!("{text}{tail}") } else { text }
        }
        ShortageBegan => {
            let harvest = cause_event(w, ev, Harvest);
            let winter = cause_event(w, ev, HardWinter);
            if winter.is_some() && harvest.is_none() {
                format!("厳しい冬に蓄えを食いつぶし、{pl}では食べ物が足りなくなった。")
            } else if let Some(h) = harvest {
                let when = if year_of(h.day) < year_of(day) { "前の年の不作" } else { "この秋の不作" };
                format!("{when}がたたり、{pl}の蔵が底を見せた。どの家も粥を薄くしてしのぐようになった。")
            } else {
                format!("{pl}の蔵が底を見せ、どの家も粥を薄くしてしのぐようになった。")
            }
        }
        ShortageEnded => {
            if ev.reason == Reason::Relief {
                let from = cause_event(w, ev, Relief).map(|r| sname(w, SettleId(r.a.max(0) as u16)));
                match from {
                    Some(f) => format!("{f}から届いた麦のおかげで、{pl}はひと息ついた。"),
                    None => format!("よそから届いた麦のおかげで、{pl}はひと息ついた。"),
                }
            } else if ev.b == 1 {
                format!("新麦が蔵に入り、{}に及んだ{pl}の飢饉はようやく終わった。", span_text(ev.a))
            } else {
                format!("新麦が蔵に入り、{pl}の飢えはようやく去った。")
            }
        }
        Relief => format!("{}から麦を積んだ荷車が届き、{pl}の人々に分けられた。", sname(w, SettleId(ev.a.max(0) as u16))),
        HardWinter => [format!("その冬は雪が深く、{pl}では薪も蓄えも乏しくなった。"), format!("例年にない寒さが{pl}を襲い、井戸も凍りついた。")][v(2) as usize].clone(),
        Drought => [format!("夏のあいだ雨が降らず、{pl}の畑は乾ききった。"), format!("日照りが続き、{pl}の井戸は水かさが減った。")][v(2) as usize].clone(),
        LongRain => [format!("長雨が続き、{pl}の畑は水に浸かった。"), format!("幾日も雨が降りやまず、{pl}の麦は根から傷みはじめた。")][v(2) as usize].clone(),
        Flood => {
            let coast = st.map_or(false, |s| s.terrain == Terrain::Coast);
            if coast {
                format!("高波が{pl}の浜を洗い、畑に潮が入った。")
            } else if Date::from_day(day).month <= 3 {
                format!("雪解け水で川があふれ、{pl}の低い畑が流された。")
            } else {
                format!("大雨で川があふれ、{pl}の低い畑が流された。")
            }
        }
        Blight => format!("{pl}の麦畑に病が広がり、穂が黒く枯れはじめた。"),
        Frost => format!("遅霜が降り、{pl}の若い芽が傷んだ。"),
        Hail => format!("雹が降り、{pl}の畑が打たれた。"),
        Fire => format!("{pl}で{}の家から火が出て、家財の大半が焼けた。", tr(a)),
        Cleared => {
            let how = match st.map(|s| s.terrain) {
                Some(Terrain::Forest) => "森を伐り拓き",
                Some(Terrain::Hill) | Some(Terrain::Mountain) => "斜面を拓き",
                _ => "荒れ地を起こし",
            };
            format!("{pl}の人々が{how}、新しい畑を{}枚ひらいた。", kanji(ev.a))
        }
        Visited => {
            let (x, y) = (tr(a), tr(pt));
            let dear = if ev.reason == Reason::Friendship { "親しい" } else { "" };
            match (ev.a, v(3)) {
                (0, 0) => format!("{at}{x}が、病で臥せっている{dear}{y}を見舞った。"),
                (0, 1) => format!("{at}{x}が粥を持って、寝込んでいる{y}の枕もとを訪ねた。"),
                (0, _) => format!("{at}{y}の病を案じて、{x}が様子を見に行った。"),
                (1, 0) => format!("{at}{x}が年老いた{y}の家に顔を出し、話し相手になった。"),
                (1, 1) => format!("{at}{x}が{y}の様子を見に寄り、水汲みを済ませて帰った。"),
                (1, _) => format!("{at}{y}は足が弱って外へ出られない。{x}が訪ねて、{}の近ごろの話を聞かせた。", st.map(kind_word).unwrap_or("村")),
                (2, 0) => format!("{at}{x}が、身内を亡くしたばかりの{y}を訪ね、悔やみを述べた。"),
                (2, _) => format!("{at}{x}が{y}の家へ悔やみに行き、しばらく黙って座っていた。"),
                (3, 0) => format!("{at}{x}が、赤子の生まれた{y}の家に祝いを持っていった。"),
                (3, _) => format!("{at}{x}が{y}の家の赤子の顔を見に行った。"),
                (_, 0) => format!("{at}{x}が{dear}{y}の家に立ち寄り、日が傾くまで話しこんだ。"),
                (_, 1) => format!("{at}{x}と{y}が、戸口で長いこと立ち話をしていた。"),
                _ => format!("{at}{x}が{y}を訪ね、炉端でしばらく過ごして帰った。"),
            }
        }
        Gift => {
            let what = gift_word(Occupation::from_code(ev.a), day, v(2));
            let (x, y) = (tr(a), tr(pt));
            if ev.reason == Reason::Friendship {
                [format!("{at}{x}が、親しい{y}に{what}を分けた。"), format!("{at}{x}がいつものように、{y}の家へ{what}を持っていった。")][v(2) as usize].clone()
            } else {
                match v(3) {
                    0 => format!("{at}{x}が{y}の家に{what}を届けた。"),
                    1 => format!("{at}{x}が{what}を持って{y}を訪ねた。"),
                    _ => format!("{at}{x}から{y}へ、{what}のお裾分けがあった。"),
                }
            }
        }
        LentHand => {
            let (x, y) = (tr(a), tr(pt));
            let ky = kin(a, pt);
            match (ev.a, v(2)) {
                (0, 0) => format!("{at}{x}が{y}の畑の刈り入れを手伝った。"),
                (0, _) => format!("{at}刈り入れの忙しいさなか、{x}が{y}の畑に手を貸した。"),
                (1, 0) => format!("{at}{x}が{y}の家の屋根の繕いを手伝った。"),
                (1, _) => format!("{at}{x}が{y}の垣根の直しに手を貸した。"),
                (2, 0) => format!("{at}{x}が、冬支度の薪割りを{y}の家の分まで引き受けた。"),
                (2, _) => format!("{at}{x}が{y}の薪小屋を満たすのを手伝った。"),
                (_, 0) => format!("{at}{x}と{ky}が、並んで夕餉の支度をしていた。近ごろは二人で台所に立つことが多い。"),
                _ => format!("{at}{x}が{ky}の繕い物を引き受け、二人は遅くまで話をしていた。"),
            }
        }
        Quarrel => {
            let body = quarrel_text(w, ev, v(2));
            let seen = match ev.witnesses.first() {
                Some(&wt) if ev.a <= 5 && v(3) == 0 => format!("{}が間に入って、その場は収まった。", person_ref(w, wt, RefStyle::Trade, day)),
                _ => String::new(),
            };
            if ev.b == 1 {
                format!("{at}{body}。これを境に、二人は口もきかなくなった。")
            } else if ev.reason == Reason::Feud && ev.a != 8 {
                format!("{at}かねて折り合いの悪い二人のことである。{body}。{seen}")
            } else {
                format!("{at}{body}。{seen}")
            }
        }
        Reconciled => {
            let (x, y) = (tr(a), tr(pt));
            let span = span_text(ev.a);
            if th.is_some() {
                format!("{at}{}のとりなしで、{x}と{y}が{span}ぶりに言葉を交わし、仲直りした。", tr(th))
            } else if v(2) == 0 {
                format!("{at}{x}が{y}の家を訪ねて頭を下げ、{span}続いた不和が解けた。")
            } else {
                format!("{at}{span}のあいだ口をきかなかった{x}と{y}が、ようやく杯を交わした。")
            }
        }
        Inseparable => {
            let (x, y) = (child_ref(w, a), child_ref(w, pt));
            match (v(3), season_of(day)) {
                (0, _) => format!("{at}{x}と{y}は、どこへ行くにも一緒の仲良しになった。"),
                (1, Season::Summer) => format!("{at}{x}と{y}が、毎日のように連れ立って川へ水遊びに行くようになった。"),
                (1, Season::Winter) => format!("{at}{x}と{y}が、雪のなかを朝から晩まで一緒に駆けまわっている。"),
                (1, _) => format!("{at}{x}と{y}が、朝から晩まで連れ立って遊ぶようになった。"),
                _ => format!("{at}{x}は近ごろ、{y}のあとばかりついて歩いている。"),
            }
        }
        Taught => {
            let craft = craft_word(Occupation::from_code(ev.a));
            let (x, y) = (tr(a), child_ref(w, pt));
            match v(3) {
                0 => format!("{at}{x}が、近所の{y}に{craft}の手ほどきをするようになった。"),
                1 => format!("{at}{y}が、{x}のもとへ通って{craft}を習いはじめた。"),
                _ => format!("{at}{x}は近ごろ、{y}をつかまえては{craft}のこつを話して聞かせている。"),
            }
        }
        Helped => {
            let (x, y) = (tr(a), tr(pt));
            let friend = ev.reason == Reason::Friendship;
            let lead = if friend { format!("{}と親しい{x}", gv(pt)) } else { x.clone() };
            match (ev.a, v(2)) {
                (0, 0) => format!("{at}焼け出された{y}一家を、{lead}が家に泊め、当座の暮らしの面倒を見た。"),
                (0, _) => format!("{at}{lead}が、火事で家財を失った{y}に鍋釜と麦を分けた。"),
                (1, 0) => format!("{at}{y}が重い病で倒れているあいだ、{lead}が畑と家の面倒を見た。"),
                (1, _) => format!("{at}{lead}が、病人を抱えた{y}の家に通い、水汲みと煮炊きを引き受けた。"),
                (2, 0) => format!("{at}{lead}が、食べる物に困った{y}の家に麦を分けた。"),
                (2, _) => format!("{at}蔵の乏しいなか、{lead}は{y}の家に自分のところの麦を届けた。"),
                (_, 0) => format!("{at}流行り病を恐れて誰も近づかないなか、{lead}が{y}の家に食べ物を運んだ。"),
                _ => format!("{at}{lead}が、熱病に倒れた{y}の家の世話を買って出た。"),
            }
        }
        SuitRefused => {
            let because = match w.log.get(ev.causes[0]).map(|c| (c.kind, c.a)) {
                Some((Quarrel, topic)) => format!("両家には、{}をめぐる諍いが尾を引いている。", quarrel_topic(topic)),
                Some((WeddingCalledOff, _)) => "両家のあいだには、以前の破談のしこりが残っている。".to_string(),
                Some((SuitRefused, _)) => "両家のあいだには、前にも縁談を断った断られたの因縁がある。".to_string(),
                Some((Inherited, _)) => "跡目をめぐるわだかまりが、まだ消えていない。".to_string(),
                _ => "両家の仲がよくないためである。".to_string(),
            };
            let (x, y) = (tr(a), tr(pt));
            let wife = if w.p(a).sex == Sex::Male { "妻" } else { "夫" };
            if th.is_some() && w.present(th) && w.p(th).household == w.p(a).household && th != a {
                format!("{at}{x}は{y}を{wife}に望んだが、{}が許さなかった。{because}", person_ref(w, th, RefStyle::KinOf(a), day))
            } else if th.is_some() {
                format!("{at}{x}が{y}との縁組を申し込んだが、{}は首を縦に振らなかった。{because}", person_ref(w, th, RefStyle::KinOf(pt), day))
            } else {
                format!("{at}{x}と{y}の縁組は、まとまらなかった。{because}")
            }
        }
        MerchantCame => {
            let from = sname(w, SettleId(ev.a.max(0) as u16));
            let x = gv(a);
            match v(4) {
                0 => format!("{from}から商人の{x}が荷を担いでやって来て、{pl}の広場に店を広げた。"),
                1 => format!("{from}の商人{x}が、塩と布を積んで{pl}に着いた。"),
                2 => format!("いつもの{from}の商人{x}が、{pl}に回ってきた。"),
                _ => format!("{from}から商人の{x}が来た。{pl}の人々は品を見がてら、よその話を聞きに集まった。"),
            }
        }
        KinVisit => {
            let from = sname(w, SettleId(ev.a.max(0) as u16));
            let stay = if ev.b >= 4 { format!("{}日ほど泊まっていくという。", kanji(ev.b)) } else { "二、三日で帰るという。".to_string() };
            if v(2) == 0 {
                format!("{at}{from}から{}が、{}を訪ねてきた。{stay}", gv(a), kin(a, pt))
            } else {
                format!("{at}{}の家に、{from}に住む{}が訪ねてきた。{stay}", tr(pt), kin(pt, a))
            }
        }
        WordCame => {
            let from = SettleId(ev.b.max(0) as u16);
            let carrier = carrier_ref(w, th, from, ev.place, day);
            let who = tr(a);
            let k = kin(a, pt);
            let ago = if ev.a <= 2 { "つい先日".to_string() } else { format!("{}前", span_text(ev.a)) };
            match w.log.get(ev.causes[0]) {
                Some(c) if c.kind == Died => {
                    let dc = cause_word(DeathCause::from_code(c.a));
                    if v(2) == 0 {
                        format!("{at}{carrier}が、{who}に{k}の死を伝えた。{}で{dc}亡くなったのは、{ago}のことだという。", sname(w, c.place))
                    } else {
                        format!("{at}{who}は、{}にいた{k}が{dc}亡くなったと、{carrier}から聞かされた。{ago}のことだった。", sname(w, c.place))
                    }
                }
                Some(c) if c.kind == Married => format!("{at}{carrier}の話で、{who}は{k}が{}で祝言を挙げたと知った。", sname(w, c.place)),
                Some(c) if c.kind == Born => {
                    let label = kin_label(w, a, pt).unwrap_or_else(|| "身内".to_string());
                    let _ = c;
                    format!("{at}{who}のもとに、{}で{label}が生まれたとの知らせが届いた。伝えたのは{carrier}である。", sname(w, from))
                }
                _ => format!("{at}{carrier}が、{who}に{k}の消息を伝えた。"),
            }
        }
        EpidemicBegan => {
            if ev.a >= 0 {
                let from = sname(w, SettleId(ev.a as u16));
                if a.is_some() && home_on(w, a, day) == ev.place {
                    format!("{from}から{}が戻って間もなく、{pl}でも熱に倒れる者が出はじめた。{from}の流行り病が入ったのである。", tr(a))
                } else if a.is_some() {
                    format!("{from}から{}が来て間もなく、{pl}でも熱に倒れる者が出はじめた。{from}の流行り病が入ったのである。", tr(a))
                } else {
                    format!("{from}の流行り病が、{pl}にも入った。")
                }
            } else if v(2) == 0 {
                format!("遠くの街道筋から流行り病が{pl}に入り、熱に倒れる者が相次いだ。")
            } else {
                format!("{pl}に、街道の向こうから熱病が入った。日を追って寝込む家が増えていく。")
            }
        }
        EpidemicEnded => {
            let span = span_text(ev.b);
            match ev.a {
                0 => format!("{span}にわたって{pl}を騒がせた流行り病が去った。幸い、命を落とした者はなかった。"),
                n if n >= 10 => format!("{span}にわたって{pl}を苦しめた流行り病が、ようやく下火になった。亡くなった者は{}人にのぼる。墓地には同じ年の墓が並んだ。", kanji(n)),
                n => format!("{span}にわたって{pl}を苦しめた流行り病が、ようやく下火になった。亡くなった者は{}人。", kanji(n)),
            }
        }
        RoadClosed => {
            let whence = sname(w, SettleId(ev.a.max(0) as u16));
            if v(2) == 0 {
                format!("{whence}で流行り病が出たと聞き、{pl}は道に縄を張って、よそ者の出入りを止めた。")
            } else {
                format!("{whence}の流行り病の知らせに、{pl}の人々は寄り合いを開き、街道への道を閉ざすと決めた。")
            }
        }
        RoadReopened => {
            let span = span_text(ev.b);
            if ev.a == 1 {
                format!("{span}ぶりに{pl}の道が開かれた。道を閉ざしたおかげで、流行り病はついに入らなかった。")
            } else {
                format!("{pl}は{span}ぶりに道を開いた。閉ざしたかいもなく、病は入りこんでいた。")
            }
        }
        Famine => {
            let span = span_text(ev.a);
            if v(2) == 0 {
                format!("{pl}の蔵はとうに空になり、飢えが始まった。草の根を掘り、種麦にまで手をつける家が出ている。")
            } else {
                format!("{span}続いた食糧不足は、ついに飢饉となった。{pl}では弱い者から倒れていく。")
            }
        }
        Deed | Recognized | Remembrance | Promised | SpellTaught | Suspected | Confided | Credit | Sojourn | Attempt | Experiment | Matter | Pact => mage_event(w, ev, &at),
        Working | Learned | Lost | Pupil | LandThin | SpringHurt | Noticed | Court | Prayer | Festival | Offer | Dwelt => crate::gift::event_text(w, ev, &at),
        Intrigue => crate::court::intrigue_text(w, ev, &at),
        Elven => crate::elves::elven_text(w, ev, &at),
        Mislaid => crate::gift::mislaid_text(w, ev, &at),
        Rebuilt => crate::presence::rebuilt_text(w, ev, &at),
        Unravelled => crate::powers::unravelled_text(w, ev, &at),
    }
}

/// Whether a household followed the one who moved or left (their own moves cite this one).
fn has_followers(w: &World, ev: &Event) -> bool {
    w.log.events[ev.id.ix() + 1..].iter().take(80).take_while(|n| n.day == ev.day).any(|n| n.kind == ev.kind && n.third == ev.actor && n.causes.contains(&ev.id))
}

/// Where a person lived when an event happened (their home may have changed since).
fn home_at_event(w: &World, p: PersonId, ev: &Event) -> SettleId {
    let mut home = w.p(p).home;
    // undo later moves, newest first
    for &e in w.p(p).life.iter().rev() {
        if e <= ev.id {
            break;
        }
        let x = &w.log.events[e.ix()];
        if x.actor == p && matches!(x.kind, EventKind::Moved | EventKind::TakenIn) && x.a >= 0 {
            home = SettleId(x.a as u16);
        }
    }
    home
}

fn gv_plain(w: &World, p: PersonId) -> String {
    if p.is_none() {
        "住んでいた者".to_string()
    } else {
        w.p(p).given.clone()
    }
}

/// A child as people speak of one: トマの娘ミレア.
fn child_ref(w: &World, p: PersonId) -> String {
    let x = w.p(p);
    let parent = if x.father.is_some() { x.father } else { x.mother };
    if parent.is_some() {
        format!("{}の{}{}", given(w, parent), son_daughter(x.sex), x.given)
    } else {
        x.given.clone()
    }
}

/// The dead as they were in life: 鍛冶屋のヴィルト.
fn dead_ref(w: &World, p: PersonId) -> String {
    let x = w.p(p);
    let day = x.died.unwrap_or(w.day);
    person_ref(w, p, RefStyle::Trade, day)
}

fn render_death(w: &World, ev: &Event, at: &str, st: Option<&Settlement>) -> String {
    let v = |n: u32| variant(w, ev.id.0 as u64, n);
    let p = w.p(ev.actor);
    let day = ev.day;
    let age = ev.b;
    let cause = DeathCause::from_code(ev.a);
    let coast = st.map_or(false, |s| s.terrain == Terrain::Coast);
    let (occ, _) = work_at(w, ev.actor, day);
    if age < 13 {
        let who = child_ref(w, ev.actor);
        let months = (day - p.born) / 30;
        if age < 1 {
            let lived = if months < 1 { "生まれてひと月も経たずに".to_string() } else { format!("生まれて{}か月で", kanji(months)) };
            return format!("{at}{who}が、{lived}息を引き取った。");
        }
        let still = format!("まだ{}だった。", child_age_text(age));
        return match cause {
            DeathCause::Hunger => format!("{at}食べ物の乏しいなか、{who}が衰えて亡くなった。{still}"),
            DeathCause::Cold => format!("{at}厳しい寒さに耐えられず、{who}が亡くなった。{still}"),
            DeathCause::Drowning => format!("{at}{who}が{}で溺れて亡くなった。{still}", if coast { "海" } else { "川" }),
            DeathCause::Fall => format!("{at}{who}が高い所から落ちて亡くなった。{still}"),
            DeathCause::Mishap => format!("{at}{who}が不慮の事故で亡くなった。{still}"),
            DeathCause::Plague => format!("{at}{who}が流行り病で亡くなった。{still}"),
            _ => format!("{at}{who}が病で亡くなった。{still}"),
        };
    }
    let who = person_ref(w, ev.actor, RefStyle::Trade, day);
    let years = format!("享年{}。", kanji(age));
    let ill = cause_event(w, ev, EventKind::FellIll);
    let winter = day_of_year(day) >= 270 || day_of_year(day) < 20;
    let mut s = match cause {
        DeathCause::OldAge => {
            let long_abed = cause_event(w, ev, EventKind::TookToBed).map_or(false, |b| day - b.day >= 30);
            if long_abed && v(2) == 0 {
                format!("{at}長く床に就いていた{who}が、静かに息を引き取った。{years}")
            } else if age < 65 {
                match v(2) {
                    0 => format!("{at}このところ急に衰えていた{who}が、そのまま帰らぬ人となった。{years}"),
                    _ => format!("{at}めっきり弱っていた{who}が、静かに息を引き取った。{years}"),
                }
            } else if age >= 75 {
                match v(3) {
                    0 => format!("{at}{who}が天寿を全うした。{years}"),
                    1 => format!("{at}{who}が老いには勝てず、眠るように世を去った。{years}"),
                    _ => format!("{at}{who}が長い生涯を閉じた。{years}"),
                }
            } else {
                match v(2) {
                    0 => format!("{at}{who}が老いには勝てず、眠るように世を去った。{years}"),
                    _ => format!("{at}老いの衰えが進んでいた{who}が、静かに息を引き取った。{years}"),
                }
            }
        }
        DeathCause::Illness => match (v(3), ill) {
            (0, Some(i)) if day - i.day >= 6 => format!("{at}{}あまり病みついていた{who}が、ついに帰らぬ人となった。{years}", span_text(day - i.day)),
            (1, _) if winter => format!("{at}{who}は病が癒えぬまま、春を待たずに逝った。{years}"),
            (2, _) => format!("{at}病の床にあった{who}が逝った。{years}"),
            _ => format!("{at}{who}が病の末に亡くなった。{years}"),
        },
        DeathCause::Hunger => {
            if v(2) == 0 {
                format!("{at}食べ物の乏しいなか、{who}が飢えと衰えで亡くなった。{years}")
            } else {
                format!("{at}粥も薄い日々が続き、弱っていた{who}が息を引き取った。{years}")
            }
        }
        DeathCause::Cold => format!("{at}その冬の寒さがこたえ、{who}は春を待たずに逝った。{years}"),
        DeathCause::Childbirth => {
            let child = cause_event(w, ev, EventKind::Born).map(|b| b.actor);
            match child {
                Some(c) => format!("{at}{who}はお産が重く、{}{}を遺して亡くなった。{years}", son_daughter(w.p(c).sex), given(w, c)),
                None => format!("{at}{who}はお産が重く、帰らぬ人となった。{years}"),
            }
        }
        DeathCause::Drowning => {
            if occ == Occupation::Fisher {
                format!("{at}漁に出た{who}が{}にのまれ、帰らなかった。{years}", if coast { "波" } else { "流れ" })
            } else {
                format!("{at}{who}が{}に落ちて亡くなった。{years}", if coast { "海" } else { "川" })
            }
        }
        DeathCause::Fall => match occ {
            Occupation::Woodcutter | Occupation::Hunter => format!("{at}{who}が山で足を滑らせ、命を落とした。{years}"),
            Occupation::Carpenter => format!("{at}{who}が屋根から落ちて命を落とした。{years}"),
            _ => format!("{at}{who}が高い所から落ちて命を落とした。{years}"),
        },
        DeathCause::Mishap => {
            if occ.is_working() {
                format!("{at}{who}が仕事中の事故で命を落とした。{years}")
            } else {
                format!("{at}{who}が不慮の事故で命を落とした。{years}")
            }
        }
        DeathCause::Plague => match (v(3), ill) {
            (0, Some(i)) => format!("{at}流行り病に倒れた{who}が、{}で息を引き取った。{years}", span_text(day - i.day)),
            (1, _) => format!("{at}{who}も流行り病に連れていかれた。{years}"),
            _ => format!("{at}{who}が流行り病で亡くなった。{years}"),
        },
        DeathCause::Withered => match v(2) {
            0 => format!("{at}前の晩まで変わりのなかった{who}が、朝には冷たくなっていた。{years}"),
            _ => format!("{at}{who}がひと晩のうちに枯れるように衰え、息を引き取った。{years}"),
        },
        DeathCause::Calamity => match v(3) {
            0 => format!("{at}大地が揺れて家々が崩れ、{who}が梁の下敷きになって亡くなった。{years}"),
            1 => format!("{at}崩れた屋根の下から、{who}は息のないまま運び出された。{years}"),
            _ => format!("{at}地崩れの日、{who}も帰らぬ人となった。{years}"),
        },
    };
    if cause.is_accident() {
        if let Some(&wt) = ev.witnesses.first() {
            s.push_str(&format!("居合わせた{}にも、どうすることもできなかった。", person_ref(w, wt, RefStyle::Trade, day)));
        }
    }
    if cause != DeathCause::Childbirth && p.pregnancy.is_some() {
        s.push_str("お腹の子も助からなかった。");
    }
    let small = p.children.iter().filter(|&&c| {
        let x = w.p(c);
        x.born <= day && x.died.map_or(true, |d| d > day) && x.age_on(day) < 13
    });
    let n = small.count() as i32;
    if n > 0 && age < 50 {
        s.push_str(&format!("幼い子が{}人遺された。", kanji(n)));
    }
    s
}

// ----- biography ---------------------------------------------------------------------------------------

fn age_phrase(w: &World, p: PersonId, day: Day, style: u32) -> String {
    let age = w.p(p).age_on(day);
    if age < 10 {
        return format!("{}のとき", child_age_text(age.max(1)));
    }
    match style % 3 {
        0 => format!("{}の年に", kanji(age)),
        1 => format!("{}歳のとき", kanji(age)),
        _ => format!("{}のとき", kanji(age)),
    }
}

/// The person's life as ordered sentences, told from their side of events.
pub fn biography(w: &World, id: PersonId) -> Vec<String> {
    use EventKind::*;
    let p = w.p(id);
    let life: Vec<&Event> = p.life.iter().map(|&e| &w.log.events[e.ix()]).collect();
    // timeline: (day, tie-break, sentence)
    let mut items: Vec<(Day, u32, String)> = Vec::new();
    let mut births: Vec<(Day, String)> = Vec::new(); // pending run of children's births
    let full = full_name(w, id);
    let flush_births = |births: &mut Vec<(Day, String)>, items: &mut Vec<(Day, u32, String)>| {
        if births.is_empty() {
            return;
        }
        let day = births[0].0;
        let n = births.len();
        let mut s = String::new();
        for (i, (_, part)) in births.iter().enumerate() {
            s.push_str(part);
            s.push_str(if i + 1 < n { "、" } else { "授かった。" });
        }
        items.push((day, 50, s));
        births.clear();
    };
    let mut illness_lines = 0;
    let (mut feud_lines, mut help_lines, mut taught_lines, mut pupil_lines, mut word_lines) = (0, 0, 0, 0, 0);
    let mut consumed: Vec<EventId> = Vec::new();
    let mut mourned: Vec<PersonId> = Vec::new();
    let mut took_over = false;
    for (ix, ev) in life.iter().enumerate() {
        if consumed.contains(&ev.id) {
            continue;
        }
        let day = ev.day;
        let k = ev.id.0;
        let at = age_phrase(w, id, day, k);
        let kin = |who: PersonId| person_ref(w, who, RefStyle::KinOf(id), day);
        let is_actor = ev.actor == id;
        let mut line: Option<String> = None;
        match ev.kind {
            Born if is_actor => {
                let place = sname(w, ev.place);
                let (m, f) = (ev.patient, ev.third);
                let order_parent = if f.is_some() { f } else { m };
                let order = if order_parent.is_some() { child_order(w, order_parent, id) } else { son_daughter(p.sex).to_string() };
                let when = format!("{}{}", year_text(day), month_name(day));
                let mut s = if f.is_some() && w.p(f).died.map_or(false, |d| d < day) {
                    format!("{full}は{when}、{place}で亡き{}の忘れ形見として生まれた。母は{}。", given(w, f), given(w, m))
                } else if f.is_some() {
                    format!("{full}は{when}、{place}で{}と{}の{order}として生まれた。", person_ref(w, f, RefStyle::Trade, day), given(w, m))
                } else {
                    format!("{full}は{when}、{place}で{}の{order}として生まれた。", given(w, m))
                };
                if ev.a != 0 && ev.b >= 0 {
                    s.push_str(&format!("{}とは双子である。", given(w, PersonId(ev.b as u32))));
                }
                let namesake = [m, f].iter().filter(|x| x.is_some()).flat_map(|&x| w.parents(x)).find(|&g| g.is_some() && w.p(g).given == p.given);
                if let Some(g) = namesake {
                    s.push_str(&format!("名は{}にちなむ。", if w.p(g).sex == Sex::Male { "祖父" } else { "祖母" }));
                }
                items.push((day, 0, s));
            }
            Born => {
                // a child of this person
                let c = ev.actor;
                if ev.a == 2 {
                    continue;
                }
                let age = kanji(p.age_on(day));
                let part = if ev.a == 1 && ev.b >= 0 {
                    format!("{age}の年に双子の{}と{}を", given(w, c), given(w, PersonId(ev.b as u32)))
                } else {
                    format!("{age}の年に{}{}を", child_order(w, id, c), given(w, c))
                };
                births.push((day, part));
                continue;
            }
            Founder => {
                let place = sname(w, ev.place);
                let age = p.age_on(day);
                let s = if age < 16 {
                    format!("{full}は{place}を拓いた家の子で、開拓の年（{}）には{}だった。", year_text(day), child_age_text(age.max(1)))
                } else {
                    let trade = Occupation::from_code(ev.b);
                    let was = if trade.is_working() { format!("{}歳の{}だった", kanji(age), occ_name(trade, p.sex)) } else { format!("{}歳だった", kanji(age)) };
                    format!("{full}は{}、{place}を拓いた最初の家々のひとりである。そのとき{was}。", year_text(day))
                };
                items.push((day, 0, s));
                if let Some(f) = came_with(w, id, day, &format!("新しい{}づくりに加わった", kind_word(w.s(ev.place)))) {
                    items.push((day, 1, f));
                }
            }
            Arrived if is_actor => {
                let place = sname(w, ev.place);
                let age = p.age_on(day);
                let tname = occ_name(Occupation::from_code(ev.b), p.sex);
                let s = if ev.third.is_some() {
                    let head = kin(ev.third);
                    if age < 16 {
                        format!("{full}はよその土地に生まれ、{}のとき{head}に連れられて{place}へ来た。", child_age_text(age.max(1)))
                    } else {
                        format!("{full}はよその土地の生まれで、{}、{head}とともに{place}へ来た。", year_text(day))
                    }
                } else if ev.reason == Reason::Custom {
                    format!("{full}はよその土地の生まれで、{}、{}歳のとき{tname}として{place}に招かれた。", year_text(day), kanji(age))
                } else {
                    format!("{full}はよその土地の生まれで、{}、{}歳のとき{place}にやって来て{tname}として住みついた。", year_text(day), kanji(age))
                };
                items.push((day, 0, s));
                if ev.third.is_none() {
                    if let Some(f) = came_with(w, id, day, "移り住んだ") {
                        items.push((day, 1, f));
                    }
                }
            }
            TookUpWork if is_actor => {
                let trade = Occupation::from_code(ev.a);
                let tname = occ_name(trade, p.sex);
                line = Some(if ev.b == 1 {
                    if ev.third.is_none() {
                        format!("{at}{tname}の見習いになった。")
                    } else if ev.reason == Reason::Kin {
                        format!("{at}、{}のもとで{}の修業を始めた。", kin(ev.third), craft_word(trade))
                    } else {
                        format!("{at}{}に弟子入りした。", person_ref(w, ev.third, RefStyle::Trade, day))
                    }
                } else if ev.third.is_some() {
                    format!("{at}、{}について{}ようになった。", kin(ev.third), work_phrase(trade))
                } else {
                    format!("{at}、{}ようになった。", work_phrase(trade))
                });
            }
            FinishedApprenticeship if is_actor => {
                let tname = occ_name(Occupation::from_code(ev.a), p.sex);
                let master = ev.third;
                let own = master.is_some() && (p.mother == master || p.father == master);
                line = Some(if ev.reason == Reason::Work {
                    format!("{at}、{tname}のいなくなった{}で跡を引き受けた。", kind_word(w.s(ev.place)))
                } else if master.is_some() && !own && ev.b == 1 {
                    format!("{at}年季が明けて{tname}になったが、師の{}とは最後まで反りが合わなかった。", given(w, master))
                } else if master.is_some() && !own {
                    let years = cause_event(w, ev, TookUpWork).map_or(0, |t| (day - t.day) / DAYS_PER_YEAR);
                    if years >= 2 {
                        format!("{}のもとで{}年のあいだ腕を磨き、{at}一人前の{tname}になった。", given(w, master), kanji(years))
                    } else {
                        format!("{at}、{}のもとでの年季が明け、一人前の{tname}になった。", given(w, master))
                    }
                } else {
                    format!("{at}年季が明け、一人前の{tname}になった。")
                });
            }
            FinishedApprenticeship if pupil_lines < 2 && ev.reason != Reason::Work => {
                // as the master
                pupil_lines += 1;
                let x = ev.actor;
                let tname = occ_name(Occupation::from_code(ev.a), w.p(x).sex);
                line = Some(if let Some(kin) = kin_label(w, id, x).filter(|_| w.is_kin(id, x)) {
                    format!("{at}、{kin}{}を一人前の{tname}に育て上げた。", w.p(x).given)
                } else if ev.b == 1 {
                    format!("{at}、弟子の{}の年季が明けた。最後まで反りの合わない師弟だった。", given(w, x))
                } else {
                    format!("{at}、弟子の{}を一人前の{tname}に育て上げた。", given(w, x))
                });
            }
            Betrothed => {
                let other = if is_actor { ev.patient } else { ev.actor };
                // what became of the promise?
                let later = life[ix + 1..].iter().find(|e| (e.kind == Married || e.kind == WeddingCalledOff) && (e.actor == other || e.patient == other));
                match later {
                    Some(e) if e.kind == Married => {} // told with the wedding
                    Some(e) if e.reason == Reason::Feud => {
                        consumed.push(e.id);
                        let who_broke = if e.third == id || (e.actor == id && e.third == id) {
                            "自分から縁組を取りやめた".to_string()
                        } else if e.actor == id {
                            format!("{}が縁組を取りやめにした", kin(e.third))
                        } else {
                            format!("先方の{}に縁組を取りやめにされた", person_ref(w, e.third, RefStyle::KinOf(other), day))
                        };
                        line = Some(format!("{at}{}と言い交わしたが、祝言の支度をめぐって両家が揉め、{who_broke}。", given(w, other)));
                    }
                    Some(e) => {
                        consumed.push(e.id);
                        let dc = w.p(other).death_cause.map(cause_word).unwrap_or("");
                        line = Some(format!("{at}{}と言い交わしたが、祝言を前に{}は{dc}亡くなった。", given(w, other), given(w, other)));
                    }
                    None => {}
                }
            }
            Married => {
                let other = if is_actor { ev.patient } else { ev.actor };
                let again = was_married_before(w, id, ev.id);
                let betrothal = cause_event(w, ev, Betrothed);
                let playmates = life[..ix].iter().any(|e| e.kind == Inseparable && (e.actor == other || e.patient == other));
                let how = match (ev.reason, k % 2) {
                    _ if playmates => "幼なじみの",
                    (Reason::Arranged, 0) => "親の決めた縁で、",
                    (Reason::Love, 0) => "想い合って、",
                    _ => "",
                };
                // was the partner from another settlement?
                let other_home = betrothal.map(|b| if b.actor == other { home_at_event(w, other, b) } else { b.place });
                let my_home = betrothal.map(|b| if b.actor == id { home_at_event(w, id, b) } else { b.place });
                let from_away = match (other_home, my_home) {
                    (Some(o), Some(m)) if o != m => format!("{}の", sname(w, o)),
                    _ => String::new(),
                };
                let other_ref = format!("{from_away}{}", if p.sex == Sex::Male { given(w, other).to_string() } else { person_ref(w, other, RefStyle::Trade, day) });
                let mut s = match (p.sex, ev.a, again) {
                    (Sex::Male, 2, _) => format!("{at}{how}{other_ref}の家へ婿に入った"),
                    (Sex::Male, _, true) => format!("{at}{other_ref}を後添いに迎えた"),
                    (Sex::Male, _, false) => format!("{at}{how}{other_ref}を妻に迎えた"),
                    (Sex::Female, 2, _) => format!("{at}{how}{other_ref}を婿に迎えた"),
                    (Sex::Female, _, true) => format!("{at}{other_ref}と再び縁づいた"),
                    (Sex::Female, _, false) => format!("{at}{how}{other_ref}に嫁いだ"),
                };
                // same-day consequences: the move, the new hearth
                for e in life[ix + 1..].iter().take_while(|e| e.day == day) {
                    if e.kind == Moved && e.actor == id && e.reason == Reason::Marriage {
                        s = format!("{}、{}へ移り住んだ", s.replace("嫁いだ", "嫁ぎ").replace("迎えた", "迎え").replace("入った", "入り").replace("縁づいた", "縁づき"), sname(w, e.place));
                        consumed.push(e.id);
                    } else if e.kind == HouseholdFounded && (e.actor == id || e.patient == id) {
                        s = format!("{}、新しく所帯を構えた", s.replace("嫁いだ", "嫁ぎ").replace("迎えた", "迎え").replace("移り住んだ", "移り住み").replace("縁づいた", "縁づき"));
                        consumed.push(e.id);
                    }
                }
                s.push('。');
                line = Some(s);
            }
            Widowed if is_actor => {
                let d = ev.patient;
                let dc = w.p(d).death_cause.map(cause_word).unwrap_or("");
                let mut s = if w.p(d).death_cause == Some(DeathCause::OldAge) { format!("{at}{}を看取った", kin(d)) } else { format!("{at}{}を{dc}亡くした", kin(d)) };
                if let Some(e) = life[ix + 1..].iter().take_while(|e| e.day == day).find(|e| e.kind == Inherited && e.actor == id) {
                    consumed.push(e.id);
                    s.push_str("。その後は家を守った");
                }
                s.push('。');
                line = Some(s);
            }
            HouseholdFounded if is_actor && matches!(ev.reason, Reason::Crowding | Reason::Custom) => {
                line = Some(format!("{at}、{}の家を出て自分の家を構えた。", kin(ev.third)));
            }
            Inherited if ev.third == id => {
                // passed over
                let prev = ev.patient;
                mourned.push(prev);
                let label = kin_label(w, id, prev).unwrap_or_default();
                let dc = w.p(prev).death_cause.map(cause_word).unwrap_or("");
                line = Some(format!("{at}{label}{}を{dc}亡くした。跡取りには{}が名指しされ、家は継げなかった。{label}とは折り合いが悪かった。", w.p(prev).given, kin(ev.actor)));
            }
            Inherited if is_actor && ev.reason == Reason::Favour => {
                let prev = ev.patient;
                mourned.push(prev);
                let label = kin_label(w, id, prev).unwrap_or_default();
                let land = if ev.b > 0 { format!("畑{}枚とともに", kanji(ev.b)) } else { String::new() };
                line = Some(format!("{at}{label}{}を亡くし、{}を差し置いて跡取りに名指しされ、{land}家を継いだ。", w.p(prev).given, kin(ev.third)));
            }
            Inherited if is_actor => {
                let prev = ev.patient;
                let is_parent = prev == p.mother || prev == p.father;
                line = Some(if ev.reason == Reason::Inheritance && is_parent && w.p(prev).died == Some(day) {
                    // told together with the parent's death
                    mourned.push(prev);
                    let x = w.p(prev);
                    let label = kin_label(w, id, prev).unwrap_or_default();
                    let land = if ev.b > 0 { format!("畑{}枚とともに", kanji(ev.b)) } else { String::new() };
                    if x.death_cause == Some(DeathCause::OldAge) {
                        format!("{at}{label}{}を見送り、{land}その跡を継いだ。", x.given)
                    } else {
                        format!("{at}{label}{}を{}亡くし、{land}その跡を継いだ。", x.given, x.death_cause.map(cause_word).unwrap_or(""))
                    }
                } else if ev.reason != Reason::Inheritance {
                    format!("{at}、{}が家を出たあとの家を預かった。", kin(prev))
                } else {
                    let land = if ev.b > 0 { format!("畑{}枚とともに", kanji(ev.b)) } else { String::new() };
                    match kin_label(w, id, prev) {
                        Some(r) => format!("{at}、亡き{r}の跡を{land}継いだ。"),
                        None => format!("{at}、同じ屋根の下で暮らしてきた{}が亡くなり、その家を{land}継いだ。", given(w, prev)),
                    }
                });
            }
            TakenIn => {
                let other = if is_actor { ev.patient } else { ev.actor };
                let moved = if ev.a != ev.b { format!("{}の", sname(w, SettleId(ev.b.max(0) as u16))) } else { String::new() };
                if ev.third == id {
                    continue; // the one whose roof was passed by, or the dead friend: not their line
                }
                line = Some(if is_actor && p.age_on(day) >= 16 && ev.reason == Reason::Feud && ev.third.is_some() {
                    format!("{at}、折り合いの悪い{}の家を避けて、{moved}{}のもとに身を寄せた。", kin(ev.third), kin(other))
                } else if is_actor && p.age_on(day) >= 16 {
                    format!("{at}、{moved}{}の家に身を寄せた。", kin(other))
                } else if is_actor {
                    match kin_label(w, id, other) {
                        Some(r) => format!("{at}親を亡くし、{moved}{r}の{}に引き取られた。", given(w, other)),
                        None if ev.reason == Reason::Friendship && ev.third.is_some() => format!("{at}親を亡くし、{moved}亡き{}の友だった{}に引き取られて育った。", kin_label(w, id, ev.third).unwrap_or_default(), person_ref(w, other, RefStyle::Trade, day)),
                        None => format!("{at}身寄りをなくし、{moved}{}の家に引き取られた。", person_ref(w, other, RefStyle::Trade, day)),
                    }
                } else if w.p(other).age_on(day) < 16 && ev.reason == Reason::Friendship && ev.third.is_some() {
                    format!("{at}、亡き友{}の遺した{}を引き取って育てた。", w.p(ev.third).given, given(w, other))
                } else if w.p(other).age_on(day) >= 16 {
                    format!("{at}、ひとりになった{}を家に迎えた。", kin(other))
                } else {
                    match kin_label(w, id, other) {
                        Some(r) => format!("{at}、親を亡くした{r}の{}を引き取った。", given(w, other)),
                        None => format!("{at}、身寄りをなくした{}を家に引き取った。", given(w, other)),
                    }
                });
            }
            Moved if is_actor => {
                let (from, to) = (sname(w, SettleId(ev.a.max(0) as u16)), sname(w, SettleId(ev.b.max(0) as u16)));
                line = Some(match ev.reason {
                    Reason::Feud => format!("{at}、{}との不和がもとで{from}にいづらくなり、{to}へ移った。", person_ref(w, ev.third, RefStyle::Trade, day)),
                    Reason::Marriage => format!("{at}、{}と所帯を持つために{to}へ移った。", given(w, ev.third)),
                    Reason::Kin if cause_event(w, ev, Moved).is_some() || ev.third.is_none() => format!("{at}、家族とともに{from}から{to}へ移った。"),
                    Reason::Kin => format!("{at}、{}を頼って{to}へ移った。", kin(ev.third)),
                    Reason::Shortage => format!("{at}、食い詰めて{from}を離れ、{to}へ移った。"),
                    Reason::Crowding => format!("{at}、手狭な{from}を出て{to}へ移った。"),
                    _ => format!("{at}、働き口を求めて{to}へ移った。"),
                });
            }
            Left if is_actor => {
                let place = sname(w, ev.place);
                let why = match ev.reason {
                    Reason::Feud => format!("{}との不和がもとで、", person_ref(w, ev.third, RefStyle::Trade, day)),
                    Reason::Shortage => "食い詰めて".to_string(),
                    Reason::Crowding => "身の置きどころを求めて".to_string(),
                    Reason::Kin => "家族とともに".to_string(),
                    _ => "広い世界を見ようと".to_string(),
                };
                line = Some(format!("{at}、{why}{place}を出て遠い土地へ旅立った。その後のことは伝わっていない。"));
            }
            // illnesses: only the ones that marked the life
            FellIll if is_actor && (ev.a >= 3 || (ev.a >= 2 && matches!(ev.reason, Reason::Plague | Reason::Hunger))) => {
                let end = life[ix + 1..].iter().find(|e| e.kind == Recovered && e.causes.contains(&ev.id));
                if let Some(r) = end {
                    let marked = r.a == 1 || r.third.is_some() || ev.reason != Reason::Illness;
                    if illness_lines < 2 && marked {
                        illness_lines += 1;
                        consumed.push(r.id);
                        let what = match ev.reason {
                            Reason::Hunger => "飢えで倒れた".to_string(),
                            Reason::Cold => "寒さに倒れた".to_string(),
                            Reason::Plague => format!("{}を襲った流行り病にかかった", sname(w, ev.place)),
                            _ => "重い病を患った".to_string(),
                        };
                        let healer = if r.third.is_some() { format!("{}の手当てを受け、", person_ref(w, r.third, RefStyle::Trade, r.day)) } else { String::new() };
                        line = Some(if r.a == 1 {
                            format!("{at}{what}。{healer}一命は取りとめたものの、それからは体が弱くなった。")
                        } else {
                            format!("{at}{what}が、{healer}{}ののち持ち直した。", span_text(r.b))
                        });
                    }
                }
            }
            Inseparable => {
                // one sentence for the friends of childhood, at the first of them
                let mates: Vec<PersonId> = life.iter().filter(|e| e.kind == Inseparable).map(|e| if e.actor == id { e.patient } else { e.actor }).collect();
                let other = if is_actor { ev.patient } else { ev.actor };
                if mates.first() == Some(&other) && life.iter().position(|e| e.kind == Inseparable) == Some(ix) {
                    let a = &w.p(other).given;
                    let place = kind_word(w.s(ev.place));
                    line = Some(match (mates.get(1), k % 2) {
                        (Some(&b), 0) => format!("幼いころは{a}や{}といつも連れ立って、{place}じゅうを駆けまわって育った。", w.p(b).given),
                        (Some(&b), _) => format!("{at}、{a}と大の仲良しになり、どこへ行くにも一緒だった。やがて{}とも離れがたい仲になった。", w.p(b).given),
                        (None, 0) => format!("{at}、{a}と大の仲良しになり、どこへ行くにも一緒だった。"),
                        (None, _) => format!("幼いころは{a}といつも連れ立って、{place}じゅうを駆けまわって育った。"),
                    });
                }
            }
            Taught if taught_lines < 2 => {
                taught_lines += 1;
                let craft = craft_word(Occupation::from_code(ev.a));
                line = Some(if is_actor {
                    format!("{at}、近所の子{}に{craft}を教えるようになった。", w.p(ev.patient).given)
                } else {
                    format!("{at}、近所の{}のもとへ通い、{craft}を教わった。", person_ref(w, ev.actor, RefStyle::Trade, day))
                });
            }
            Quarrel if (ev.b == 1 || ev.sig >= 2) && feud_lines < 2 => {
                feud_lines += 1;
                let other = if is_actor { ev.patient } else { ev.actor };
                let made_up = life[ix + 1..].iter().find(|e| e.kind == Reconciled && (e.actor == other || e.patient == other));
                let topic = quarrel_topic(ev.a);
                let mut s = if ev.b == 1 {
                    format!("{at}、{topic}のことで{}と言い争い、それきり口をきかなくなった。", kin(other))
                } else {
                    format!("{at}、{topic}のことで{}と激しく言い争った。", kin(other))
                };
                if let Some(r) = made_up {
                    consumed.push(r.id);
                    let by = if r.third.is_some() { format!("{}のとりなしで", person_ref(w, r.third, RefStyle::Trade, r.day)) } else { String::new() };
                    s.push_str(&format!("{by}二人が仲直りしたのは、{}後のことである。", span_text(r.day - day)));
                } else if p.present() && w.present(other) && mind::mods_sum(w, id, other) <= -20 {
                    s.push_str("いまも仲は戻っていない。");
                }
                line = Some(s);
            }
            Reconciled if ev.third != id && ev.sig >= 2 => {
                let other = if is_actor { ev.patient } else { ev.actor };
                line = Some(format!("{at}、{}のあいだ仲たがいしていた{}と仲直りした。", span_text(ev.a), kin(other)));
            }
            Helped if help_lines < 3 && ev.a != 0 => {
                help_lines += 1;
                let other = if is_actor { ev.patient } else { ev.actor };
                line = Some(if is_actor {
                    let what = match ev.a {
                        1 => "重い病で倒れた",
                        2 => "食べる物に困った",
                        _ => "流行り病に倒れた",
                    };
                    format!("{at}、{what}{}の一家を助けた。", person_ref(w, other, RefStyle::Trade, day))
                } else {
                    let what = match ev.a {
                        1 => "重い病で倒れたとき",
                        2 => "食べる物に困ったとき",
                        _ => "流行り病に倒れたとき",
                    };
                    format!("{at}、{what}、{}に助けられた。その恩は長く忘れなかった。", person_ref(w, other, RefStyle::Trade, day))
                });
            }
            Helped if is_actor && help_lines < 3 => {
                help_lines += 1;
                line = Some(format!("{at}、火事で焼け出された{}の一家を家に泊め、暮らしの立つまで面倒を見た。", person_ref(w, ev.patient, RefStyle::Trade, day)));
            }
            SuitRefused => {
                let wife = if p.sex == Sex::Male { "妻" } else { "夫" };
                line = Some(if is_actor {
                    format!("{at}{}を{wife}に望んだが、{}に許されず、かなわなかった。", given(w, ev.patient), kin(ev.third))
                } else if ev.patient == id {
                    format!("{at}{}に望まれたが、{}が首を縦に振らなかった。", person_ref(w, ev.actor, RefStyle::Trade, day), kin(ev.third))
                } else {
                    format!("{at}、{}と{}の縁組を許さなかった。", kin(ev.actor), kin(ev.patient))
                });
            }
            WeddingCalledOff if ev.third == id && ev.actor != id && ev.reason == Reason::Feud => {
                line = Some(format!("{at}、祝言の支度のことで先方と揉め、{}と{}の縁組を取りやめにした。", kin(ev.actor), given(w, ev.patient)));
            }
            WordCame if is_actor && word_lines < 2 => {
                if let Some(c) = w.log.get(ev.causes[0]) {
                    if c.kind == Died {
                        word_lines += 1;
                        let d = ev.patient;
                        mourned.push(d);
                        let dc = cause_word(DeathCause::from_code(c.a));
                        let late = if ev.a >= 6 { format!("{}遅れて", span_text(ev.a)) } else { "ほどなく".to_string() };
                        line = Some(format!("{at}、{}にいた{}が{dc}亡くなった。その知らせを聞いたのは{late}、{}の口からだった。", sname(w, c.place), kin(d), given(w, ev.third)));
                    }
                }
            }
            BeganToFail => line = Some(format!("{at}、老いの衰えが見えはじめた。")),
            Retired if is_actor => {
                let craft = craft_word(Occupation::from_code(ev.a));
                line = Some(if ev.third.is_some() && ev.a != Occupation::Laborer.code() { format!("{at}{craft}を{}に譲り、隠居した。", kin(ev.third)) } else { format!("{at}{craft}から身を引き、隠居した。") });
            }
            Retired if ev.a != Occupation::Laborer.code() && !took_over => {
                took_over = true;
                let craft = craft_word(Occupation::from_code(ev.a));
                line = Some(format!("{at}、隠居する{}から{craft}を引き継いだ。", kin(ev.actor)));
            }
            Fire if is_actor => {
                let helped = life[ix + 1..].iter().find(|e| e.kind == Helped && e.patient == id && e.causes.contains(&ev.id));
                line = Some(match helped {
                    Some(h) => format!("{at}、火事で家財の大半を失ったが、{}が一家を家に泊め、立ち直るまで助けてくれた。", person_ref(w, h.actor, RefStyle::Trade, day)),
                    None => format!("{at}、火事で家財の大半を失った。"),
                });
            }
            Died if is_actor => {
                let cause = DeathCause::from_code(ev.a);
                let age = ev.b;
                let place = sname(w, ev.place);
                let bed = life.iter().find(|e| e.kind == TookToBed);
                let ill = cause_event(w, ev, FellIll);
                let why = match cause {
                    DeathCause::OldAge => match bed {
                        Some(b) => format!("{}ほど床に就いたのち、", span_text(day - b.day)),
                        None => "老いには勝てず、".to_string(),
                    },
                    DeathCause::Illness => match ill {
                        Some(i) if day - i.day >= 12 => format!("{}あまりの病の末に、", span_text(day - i.day)),
                        _ => "病のため、".to_string(),
                    },
                    DeathCause::Hunger => "飢えと衰えのため、".to_string(),
                    DeathCause::Cold => "厳しい冬の寒さがこたえ、".to_string(),
                    DeathCause::Childbirth => match cause_event(w, ev, Born) {
                        Some(b) => format!("{}を産んだお産が重く、", given(w, b.actor)),
                        None => "お産が重く、".to_string(),
                    },
                    DeathCause::Drowning => "水の事故で、".to_string(),
                    DeathCause::Fall => "転落の事故で、".to_string(),
                    DeathCause::Mishap => "不慮の事故で、".to_string(),
                    DeathCause::Plague => format!("{}を襲った流行り病にかかり、", kind_word(w.s(ev.place))),
                    DeathCause::Withered => "ひと晩のうちに理由の分からぬ衰えに襲われ、".to_string(),
                    DeathCause::Calamity => format!("{}の家々を崩した大揺れで、", kind_word(w.s(ev.place))),
                };
                let mut s = format!("{}、{why}{place}で世を去った。", date_text(day));
                if age < 1 {
                    s.push_str("ひとつの歳も数えぬ短い命だった。");
                } else if age < 13 {
                    s.push_str(&format!("まだ{}だった。", child_age_text(age)));
                } else {
                    s.push_str(&format!("享年{}。", kanji(age)));
                }
                // who was left behind
                let kids = p.children.iter().filter(|&&c| w.p(c).died.map_or(true, |d| d > day)).count() as i32;
                let sp = p.spouse;
                let sp_alive = sp.is_some() && w.p(sp).died.map_or(true, |d| d > day);
                if sp_alive && kids > 0 {
                    s.push_str(&format!("{}と{}人の子が遺された。", person_ref(w, sp, RefStyle::KinOf(id), day), kanji(kids)));
                } else if sp_alive {
                    s.push_str(&format!("{}が遺された。", person_ref(w, sp, RefStyle::KinOf(id), day)));
                } else if kids > 0 {
                    s.push_str(&format!("{}人の子が遺された。", kanji(kids)));
                }
                let grandkids = p.children.iter().map(|&c| w.p(c).children.iter().filter(|&&g| w.p(g).born <= day).count() as i32).sum::<i32>();
                if age >= 55 && grandkids > 0 {
                    s.push_str(&format!("孫は{}人を数えた。", kanji(grandkids)));
                }
                flush_births(&mut births, &mut items);
                items.push((day, 90, s));
                continue;
            }
            _ => {}
        }
        if let Some(s) = line {
            flush_births(&mut births, &mut items);
            items.push((day, 50, s));
        }
    }
    flush_births(&mut births, &mut items);
    // bereavements that leave no entry in the person's own trace: parents and children
    let end = p.died.or(p.left).unwrap_or(w.day);
    for (who, is_child) in p.children.iter().map(|&c| (c, true)).chain([p.mother, p.father].into_iter().filter(|x| x.is_some()).map(|x| (x, false))) {
        let x = w.p(who);
        let Some(d) = x.died else { continue };
        if d < p.born || d > end || (d == end && p.died.is_some()) || mourned.contains(&who) {
            continue;
        }
        let at = age_phrase(w, id, d, who.0);
        let dc = x.death_cause.map(cause_word).unwrap_or("");
        let label = kin_label(w, id, who).unwrap_or_default();
        let s = if is_child {
            let cage = x.age_on(d);
            if cage < 1 {
                format!("{at}、生まれて間もない{label}{}を亡くした。", x.given)
            } else if cage < 16 {
                format!("{at}、{label}{}を{dc}亡くした。{}はまだ{}だった。", x.given, x.given, child_age_text(cage))
            } else {
                format!("{at}、{label}{}に先立たれた。", x.given)
            }
        } else if p.age_on(d) < 16 {
            format!("{at}{label}{}を{dc}亡くした。", x.given)
        } else if x.death_cause == Some(DeathCause::OldAge) {
            format!("{at}{label}{}を見送った。", x.given)
        } else {
            format!("{at}{label}{}を{dc}亡くした。", x.given)
        };
        items.push((d, 60, s));
    }
    // the first grandchild
    let first_grandchild = p.children.iter().flat_map(|&c| w.p(c).children.iter().copied()).min_by_key(|&g| (w.p(g).born, g));
    if let Some(g) = first_grandchild {
        let d = w.p(g).born;
        if d < end && p.life.first().map_or(false, |&e| w.log.events[e.ix()].day <= d) {
            let at = age_phrase(w, id, d, g.0);
            items.push((d, 55, format!("{at}、初孫の{}が生まれた。", w.p(g).given)));
        }
    }
    // a quiet life is told through the brothers and sisters it was lived beside
    if items.len() < 6 {
        let mut told = 0;
        for sib in w.siblings(id) {
            let x = w.p(sib);
            let Some(d) = x.died else { continue };
            if d <= p.born + 5 * 360 || d >= end || told >= 2 {
                continue;
            }
            told += 1;
            let at = age_phrase(w, id, d, sib.0);
            let label = kin_label(w, id, sib).unwrap_or_default();
            let dc = x.death_cause.map(cause_word).unwrap_or("");
            items.push((d, 60, format!("{at}{label}{}を{dc}亡くした。", x.given)));
        }
    }
    if items.len() < 5 {
        if let Some(ev) = life.iter().find(|e| e.kind == CameOfAge && e.actor == id) {
            items.push((ev.day, 40, format!("十六の年、{}で成人の祝いを受けた。", sname(w, ev.place))));
        }
    }
    let never_wed = !p.life.iter().any(|&e| w.log.events[e.ix()].kind == EventKind::Married) && p.spouse.is_none();
    if let Some(d) = p.died {
        if never_wed && p.age_on(d) >= 35 {
            items.push((d, 80, "生涯ひとり身で通した。".to_string()));
        }
    }
    // a long companionship: whoever the small kindnesses of this life went back and forth with
    {
        let mut with: Vec<(PersonId, i32, Day, Day)> = Vec::new();
        for ev in life.iter().filter(|e| matches!(e.kind, Visited | Gift | LentHand | Helped)) {
            let other = if ev.actor == id { ev.patient } else { ev.actor };
            if other.is_none() || other == id || ev.third == id {
                continue;
            }
            match with.iter_mut().find(|x| x.0 == other) {
                Some(x) => {
                    x.1 += 1;
                    x.3 = ev.day;
                }
                None => with.push((other, 1, ev.day, ev.day)),
            }
        }
        with.retain(|x| x.1 >= 5 && x.3 - x.2 >= 2 * DAYS_PER_YEAR && kin_label(w, id, x.0).is_none());
        with.sort_by_key(|x| (std::cmp::Reverse(x.1), x.0));
        for &(other, _, first, last) in with.iter().take(2) {
            let age = p.age_on(first);
            let at = if age < 13 { "子どものころ".to_string() } else { format!("{}の", kanji(age / 5 * 5)).replace("の", "のころ") };
            let at = if age >= 13 && age % 5 != 0 { format!("{}を過ぎたころ", kanji(age / 5 * 5)) } else { at };
            let who = person_ref(w, other, RefStyle::Trade, first);
            let years = kanji((last - first) / DAYS_PER_YEAR);
            let s = if p.present() && w.present(other) && w.day - last <= 3 * DAYS_PER_YEAR {
                format!("{at}から{who}とは物を分け合い、手を貸し合う仲で、そのつきあいは{years}年を越えていまも続いている。")
            } else {
                format!("{at}から{who}とは物を分け合い、手を貸し合う仲で、そのつきあいは{years}年に及んだ。")
            };
            items.push((first, 56, s));
        }
    }
    // a healer is remembered by those they brought through
    let healed: Vec<&&Event> = life.iter().filter(|e| e.kind == Recovered && e.third == id).collect();
    if healed.len() >= 3 {
        let last = healed[healed.len() - 1].day;
        items.push((last, 57, format!("薬師として、重い病に倒れた者を{}人、床から立ち直らせた。", kanji(healed.len() as i32))));
    }
    // a child born after the father's death is told before it, not after the end
    if let Some(d) = p.died {
        for it in items.iter_mut() {
            if it.0 > d {
                it.0 = d;
                it.1 = 0;
            }
        }
    }
    items.sort_by_key(|x| (x.0, x.1));
    let mut out: Vec<String> = items.into_iter().map(|x| x.2).collect();
    if p.present() {
        out.push(present_line(w, id));
    }
    out
}

/// Who came along when a founder or a newcomer arrived: the spouse (when the
/// log holds no wedding of theirs, the marriage is older than their arrival)
/// and the children already born.
fn came_with(w: &World, id: PersonId, day: Day, verb: &str) -> Option<String> {
    let p = w.p(id);
    let wed_here = p.life.iter().any(|&e| w.log.events[e.ix()].kind == EventKind::Married);
    let kids = p.children.iter().filter(|&&c| w.p(c).born < day).count() as i32;
    let sp = if !wed_here && p.spouse.is_some() && w.p(p.spouse).born + 16 * 360 <= day { p.spouse } else { PersonId::NONE };
    let role = if p.sex == Sex::Male { "妻" } else { "夫" };
    match (sp.is_some(), kids) {
        (true, 0) => Some(format!("{role}{}とともに{verb}。", given(w, sp))),
        (true, n) => Some(format!("{role}{}、{}人の子とともに{verb}。", given(w, sp), kanji(n))),
        (false, 0) => None,
        (false, n) => Some(format!("{}人の子とともに{verb}。", kanji(n))),
    }
}

/// A state-derived closing line for the living: age, place, what they do, how they are.
pub fn present_line(w: &World, id: PersonId) -> String {
    let p = w.p(id);
    let age = w.age(id);
    let place = sname(w, p.home);
    let mut s = if age < 12 {
        format!("いまは{}。{place}で暮らしている。", if age < 1 { "生まれたばかり".to_string() } else { child_age_text(age) })
    } else {
        let doing = match p.occupation {
            Occupation::Child => "家の手伝いをしている".to_string(),
            Occupation::Apprentice => format!("{}の修業をしている", occ_name(p.trade, p.sex)),
            Occupation::Elder => "隠居の身である".to_string(),
            o => doing_phrase(o).to_string(),
        };
        format!("いまは{}歳。{place}で{doing}。", kanji(age))
    };
    match p.health {
        Health::Ill { .. } => s.push_str("このところ病で臥せっている。"),
        Health::Bedridden { .. } => s.push_str("もう床を離れられずにいる。"),
        Health::Failing { .. } => s.push_str("近ごろは足腰が弱っている。"),
        Health::Frail => s.push_str("体はあまり丈夫ではない。"),
        Health::Well => {}
    }
    if p.betrothed.is_some() {
        s.push_str(&format!("{}と言い交わしており、{}に祝言を控えている。", given(w, p.betrothed), month_name(p.wedding_day)));
    }
    if let Some(pg) = p.pregnancy {
        if w.showing(&pg) {
            s.push_str(&format!("身重で、{}のうちに産み月を迎える。", month_name(pg.due)));
        }
    }
    s
}

/// One epitaph-like line for a gravestone, drawn from the life.
pub fn epitaph(w: &World, id: PersonId) -> String {
    let p = w.p(id);
    let Some(died) = p.died else { return present_line(w, id) };
    let age = p.age_on(died);
    let place = sname(w, p.home);
    if age < 1 {
        let months = (died - p.born) / 30;
        // an infant's stone still says what year it was, when the year had a name
        let year = match p.death_cause {
            Some(DeathCause::Plague) => "流行り病の年に、",
            Some(DeathCause::Hunger) => "飢えの年に、",
            _ => "",
        };
        return if months < 1 { format!("{year}生まれてひと月も経たずに世を去った。") } else { format!("{year}生まれて{}か月で世を去った。", kanji(months)) };
    }
    let parent = if p.father.is_some() { p.father } else { p.mother };
    if age < 16 {
        let dc = p.death_cause.map(cause_word).unwrap_or("");
        return if parent.is_some() {
            format!("{}の{}。{}のとき、{dc}世を去った。", given(w, parent), child_order(w, parent, id), child_age_text(age))
        } else {
            format!("{}のとき、{dc}世を去った。", child_age_text(age))
        };
    }
    let (_, trade) = work_at(w, id, died);
    let tname = occ_name(trade, p.sex);
    let kids = p.children.len() as i32;
    let grandkids: i32 = p.children.iter().map(|&c| w.p(c).children.iter().filter(|&&g| w.p(g).born <= died).count() as i32).sum();
    let sp = p.spouse;
    let role = if p.sex == Sex::Male { "夫" } else { "妻" };
    let parent_word = if p.sex == Sex::Male { "父" } else { "母" };
    if p.death_cause == Some(DeathCause::Childbirth) {
        let of = if sp.is_some() { format!("{}の{role}。", given(w, sp)) } else { String::new() };
        return format!("{place}の{tname}。{of}子を産んで世を去った。享年{}。", kanji(age));
    }
    // a widow or widower lies beside the one who went before
    let late = if sp.is_none() && p.late_spouse.is_some() { p.late_spouse } else { PersonId::NONE };
    let family = match (sp.is_some(), late.is_some(), kids) {
        (true, _, 0) => format!("{}の{role}。", w.p(sp).given),
        (true, _, n) => format!("{}の{role}、{}人の子の{parent_word}。", w.p(sp).given, kanji(n)),
        (false, true, 0) => format!("亡き{}の{role}。", w.p(late).given),
        (false, true, n) => format!("亡き{}の{role}、{}人の子の{parent_word}。", w.p(late).given, kanji(n)),
        (false, false, 0) => "生涯ひとり身だった。".to_string(),
        (false, false, n) => format!("{}人の子の{parent_word}。", kanji(n)),
    };
    let close = if p.death_cause == Some(DeathCause::Plague) {
        format!("{}の流行り病で世を去った。享年{}。", year_text(died), kanji(age))
    } else if p.death_cause == Some(DeathCause::Hunger) {
        format!("{}の飢えのなかで世を去った。享年{}。", year_text(died), kanji(age))
    } else if age >= 80 && grandkids > 0 {
        format!("{}人の孫を見て、{}まで生きた。", kanji(grandkids), kanji(age))
    } else if p.death_cause.map_or(false, |c| c.is_accident()) {
        format!("{}世を去った。享年{}。", cause_word(p.death_cause.unwrap()), kanji(age))
    } else {
        format!("享年{}。", kanji(age))
    };
    format!("{place}の{tname}。{family}{close}")
}

/// Notable events of a settlement (significance >= `min_sig`), newest last,
/// each with its full date.
pub fn settlement_story(w: &World, s: SettleId, min_sig: u8, limit: usize) -> Vec<String> {
    let ids: Vec<EventId> = w.log.at(s).iter().rev().copied().filter(|&e| w.log.events[e.ix()].sig >= min_sig).take(limit).collect();
    ids.into_iter()
        .rev()
        .map(|e| {
            let ev = &w.log.events[e.ix()];
            format!("{}、{}", date_text(ev.day), render_event_with(w, ev, false))
        })
        .collect()
}

/// A few words on a person's nature, from their traits (strong ones only).
pub fn traits_text(t: Traits) -> Vec<&'static str> {
    let pairs: [(i8, &str, &str); 6] = [
        (t.sociable, "人づきあいがよい", "口数が少ない"),
        (t.kind, "情に厚い", "人に厳しい"),
        (t.bold, "肝が据わっている", "用心深い"),
        (t.diligent, "働き者", "のんびり屋"),
        (t.honest, "正直者", "抜け目がない"),
        (t.traditional, "昔気質", "新しいもの好き"),
    ];
    let mut out = Vec::new();
    for (v, hi, lo) in pairs {
        if v >= 40 {
            out.push(hi);
        } else if v <= -40 {
            out.push(lo);
        }
    }
    out
}

/// How someone is, in a word or two — never their fate.
pub fn health_text(w: &World, id: PersonId) -> String {
    let p = w.p(id);
    if p.died.is_some() {
        return "故人".to_string();
    }
    if p.left.is_some() {
        return "この土地を去った".to_string();
    }
    match p.health {
        Health::Well => "達者".to_string(),
        Health::Frail => "体があまり丈夫でない".to_string(),
        Health::Ill { since, severity, .. } => format!("{}で臥せっている（{}から）", if severity >= 3 { "重い病" } else { "病" }, relative_text(w.day, since)),
        Health::Failing { .. } => "老いの衰えが進んでいる".to_string(),
        Health::Bedridden { since, .. } => format!("床に就いたきり（{}から）", relative_text(w.day, since)),
    }
}

// ----- ties in words ----------------------------------------------------------------------------------

/// One tie as the person themself might put it.
#[derive(Clone, Debug)]
pub struct TieText {
    pub who: PersonId,
    /// What the other is to them and how they feel: 「幼なじみ。かけがえなく思っている。」
    pub feeling: String,
    /// Why: the event behind the weightiest reason.
    pub because: String,
    /// Opinion, -100..=100 (kin and household baseline included).
    pub value: i32,
    pub why: Why,
}

fn degree_word(op: i32) -> &'static str {
    match op {
        60..=i32::MAX => "かけがえなく思っている",
        35..=59 => "深く信頼している",
        15..=34 => "親しみを感じている",
        1..=14 => "悪くは思っていない",
        -14..=0 => "少しわだかまりがある",
        -34..=-15 => "快く思っていない",
        -59..=-35 => "顔も見たくないと思っている",
        _ => "憎んでいる",
    }
}

/// What the other is to the holder, by the reason that weighs most.
pub fn tie_label(w: &World, holder: PersonId, other: PersonId, m: Mod) -> &'static str {
    let older = w.p(holder).born < w.p(other).born;
    match m.why {
        Why::Playmate => "幼なじみ",
        Why::GoodMaster => "恩のある師匠",
        Why::HarshMaster => "わだかまりの残る師匠",
        Why::Pupil => {
            if m.v >= 0 {
                "目をかけた弟子"
            } else {
                "反りの合わなかった弟子"
            }
        }
        Why::Helped => "苦しいときに助けてくれた恩人",
        Why::Admired => "一目置いている相手",
        Why::PassedOver => "跡目を取られた相手",
        Why::Jilted => "破談でこじれた相手",
        Why::Rival => "商売敵",
        Why::InLawFriction => "折り合いの悪い身内",
        Why::InLawWarmth => "気の合う身内",
        Why::Mourned => "ともに弔いに立った仲",
        Why::Healed => "病を看てくれた薬師",
        Why::Quarrel => "仲たがいの相手",
        Why::Reconciled => "仲直りした相手",
        Why::Grief => "亡くして悼んでいる人",
        Why::Kindness => {
            if m.v >= 0 {
                "よくしてくれる人"
            } else {
                "世話を焼かされた相手"
            }
        }
        Why::Mentor => {
            if older {
                "かわいがっている子"
            } else {
                "手ほどきをしてくれた人"
            }
        }
        Why::Refused => "縁談を阻んだ人",
        Why::TookIn => "育ての親",
    }
}

/// The reason in a sentence, from the event behind the modifier.
pub fn tie_because(w: &World, holder: PersonId, other: PersonId, m: Mod) -> String {
    let now = w.day;
    let when = relative_text(now, m.day);
    let ev = w.log.get(m.ev);
    let (kind, a) = ev.map_or((EventKind::Founder, 0), |e| (e.kind, e.a));
    let is_actor = ev.map_or(false, |e| e.actor == holder);
    let is_patient = ev.map_or(false, |e| e.patient == holder);
    let o = w.p(other);
    match m.why {
        Why::Playmate => "子どものころ、どこへ行くにも一緒だった。".to_string(),
        Why::GoodMaster => format!("見習いのあいだ、{}を一から仕込んでもらった。", craft_word(Occupation::from_code(a))),
        Why::HarshMaster => "見習いのあいだ、つらく当たられた。".to_string(),
        Why::Pupil => {
            if m.v >= 0 {
                format!("{when}、一人前になるまで手もとで育てた。")
            } else {
                "見習いのころから反りが合わず、けんか別れのように年季が明けた。".to_string()
            }
        }
        Why::Helped => {
            let what = match a {
                0 => "火事で焼け出されたとき、家に泊めてもらった",
                1 => "家の者が重い病で倒れたとき、畑と家の面倒を見てもらった",
                2 => "食べる物に困ったとき、麦を分けてもらった",
                _ => "流行り病のさなかに、食べ物を運んでもらった",
            };
            format!("{when}、{what}。")
        }
        Why::Admired => {
            if kind == EventKind::Reconciled {
                format!("{when}、仲たがいを取りなしてくれた。")
            } else {
                format!("{when}、困っている人を助けるのをこの目で見た。")
            }
        }
        Why::PassedOver => format!("{when}、自分を差し置いて家の跡を継いだ。"),
        Why::Jilted => {
            if is_actor {
                format!("{when}、祝言を前に、こちらの家から縁組を取りやめた。")
            } else {
                format!("{when}、祝言を前に、縁組を取りやめにされた。")
            }
        }
        Why::Rival => format!("同じ{}として、客を取り合っている。", occ_name(o.trade, o.sex)),
        Why::InLawFriction => "ひとつ屋根の下で、家のやり方をめぐってたびたび角が立つ。".to_string(),
        Why::InLawWarmth => "ひとつ屋根の下で、よく助け合っている。".to_string(),
        Why::Mourned => {
            let dead = ev.map(|e| e.actor).filter(|d| d.is_some());
            match dead {
                Some(d) => format!("{when}、{}の弔いにともに立った。", w.p(d).given),
                None => format!("{when}、同じ弔いにともに立った。"),
            }
        }
        Why::Healed => {
            if is_actor {
                format!("{when}、重い病を看てもらい、命を拾った。")
            } else {
                format!("{when}、家の者の重い病を看てもらった。")
            }
        }
        Why::Quarrel => {
            if kind == EventKind::Quarrel && (is_actor || is_patient) {
                format!("{when}、{}のことで言い争った。", quarrel_topic(a))
            } else {
                format!("{when}、身内と言い争った相手である。")
            }
        }
        Why::Reconciled => format!("{when}、長い不和ののちに仲直りした。"),
        Why::Grief => {
            let dc = o.death_cause.map(cause_word).unwrap_or("");
            if kind == EventKind::WordCame {
                format!("{when}、{dc}亡くなったとの知らせを受けた。")
            } else {
                format!("{when}、{dc}亡くした。")
            }
        }
        Why::Kindness => match kind {
            EventKind::Visited if a == 0 => format!("{when}、病のとき見舞ってくれた。"),
            EventKind::Visited if a == 2 => format!("{when}、身内を亡くしたとき悔やみに来てくれた。"),
            EventKind::Visited => "よく顔を見せてくれる。".to_string(),
            EventKind::Gift => "折にふれて物を分けてくれる。".to_string(),
            EventKind::LentHand if a == 0 => format!("{when}、刈り入れを手伝ってくれた。"),
            EventKind::LentHand => "手の足りないとき、力を貸してくれる。".to_string(),
            EventKind::KinVisit => format!("{when}、遠くから訪ねてきてくれた。"),
            EventKind::TakenIn => "年をとってから、家に迎えてくれた。".to_string(),
            EventKind::Helped => format!("{when}、困っているのを見かねて手を貸した。"),
            _ => "日ごろから行き来がある。".to_string(),
        },
        Why::Mentor => {
            let craft = craft_word(Occupation::from_code(a));
            if is_actor {
                format!("近所の子で、{craft}を教えてやっている。")
            } else {
                format!("子どものころ、{craft}を教わった。")
            }
        }
        Why::Refused => {
            if is_actor {
                format!("{when}、望んだ縁組を許してもらえなかった。")
            } else {
                format!("{when}、身内の縁談を断られた。")
            }
        }
        Why::TookIn => "親を亡くしたとき、引き取って育ててくれた。".to_string(),
    }
}

/// A person's ties in words, weightiest first (at most `limit`).
pub fn ties_text(w: &World, id: PersonId, limit: usize) -> Vec<TieText> {
    let mut out: Vec<TieText> = Vec::new();
    for t in &w.p(id).ties {
        let Some(m) = mind::chief_mod(t) else { continue };
        let op = mind::opinion(w, id, t.who);
        let label = tie_label(w, id, t.who, m);
        let because = tie_because(w, id, t.who, m);
        // a quarrel with someone who is dear all the same (a husband, a mother): the bond is named first
        let (feeling, because) = if m.why == Why::Grief {
            (format!("{label}。いまも忘れられずにいる。"), because)
        } else if (m.v < 0) != (op < 0) && m.v < 0 {
            let bond = kin_label(w, id, t.who).unwrap_or_else(|| "同じ屋根の下で暮らす人".to_string());
            (format!("{bond}。{}。", degree_word(op)), format!("{because}それでも、縁の切れる相手ではない。"))
        } else {
            (format!("{label}。{}。", degree_word(op)), because)
        };
        out.push(TieText { who: t.who, feeling, because, value: op, why: m.why });
    }
    out.sort_by_key(|t| (std::cmp::Reverse(t.value.abs()), t.who));
    out.truncate(limit);
    out
}

// ----- lore: what a place tells -------------------------------------------------------------------------

/// How far back a story lies, in the words of those who tell it.
pub fn age_word(w: &World, here: SettleId, then: Day, now: Day) -> String {
    let years = (now - then) / DAYS_PER_YEAR;
    let st = w.s(here);
    match years {
        i32::MIN..=1 => "近ごろ".to_string(),
        2..=7 => "数年前".to_string(),
        8..=14 => "ひと昔前".to_string(),
        15..=24 => "ふた昔前".to_string(),
        25..=44 => "親の代".to_string(),
        45..=74 => "祖父の代".to_string(),
        75..=110 => "曾祖父の代".to_string(),
        _ if then - st.founded <= 25 * DAYS_PER_YEAR => format!("{}ができて間もないころ", kind_word(st)),
        _ => "遠い昔".to_string(),
    }
}

/// 「祖父の代の話」「ふた昔前」
pub fn age_label(w: &World, here: SettleId, then: Day, now: Day) -> String {
    let a = age_word(w, here, then, now);
    if a.ends_with('前') {
        a
    } else {
        format!("{a}の話")
    }
}

fn moral_of(ev: &Event, n: i32) -> &'static str {
    use EventKind::*;
    // what the old add of their own accord, whatever the story
    match n {
        3 => return "あれは祠をおろそかにした報いだと言う年寄りもいる。",
        4 => return "あの年は春になっても燕が来なかった、と言い足す者もいる。",
        _ => {}
    }
    let alt = n == 2;
    match ev.kind {
        Fire if alt => "以来、風の強い晩には、どの家も早めに炉の火を落とす。",
        Fire => "寝る前には火の始末を二度確かめろ、と年寄りは言う。",
        Flood if alt => "だから川べりの畑は、いまも安く譲られる。",
        Flood => "水の出る低い土地に畑を広げるな、と年寄りは言う。",
        HardWinter if alt => "それからは、どの家も軒の下いっぱいに薪を積むようになった。",
        HardWinter => "薪は秋のうちに二冬ぶん割っておけ、と年寄りは言う。",
        EpidemicBegan | EpidemicEnded if alt => "見知らぬ荷車が着くと、いまも年寄りは顔を曇らせる。",
        EpidemicBegan | EpidemicEnded => "よそで病が出たら、情けをかけずに道を閉ざせ、と年寄りは言う。",
        Died => match DeathCause::from_code(ev.a) {
            DeathCause::Drowning => "水を甘く見るな、と子どもらは今も言い聞かされる。",
            DeathCause::Fall => "高い所では決して急ぐな、と若い者は今も言い聞かされる。",
            _ => "慣れた仕事ほど気を抜くな、と若い者は今も言い聞かされる。",
        },
        Famine | ShortageBegan if alt => "ひもじさを知る者は、いまも麦のひと粒を拾って歩く。",
        _ => "豊かな年こそ蔵を空けるな、と年寄りは言う。",
    }
}

/// The story itself as a plain-past stem without the final 。 — `ev` is the
/// event as the variant tells it; `legend` names people as a legend does
/// (ヴィルトという鍛冶屋); `here` decides whether the place is named.
fn lore_body(w: &World, ev: &Event, here: SettleId, legend: bool) -> Option<String> {
    use EventKind::*;
    let day = ev.day;
    let who = |p: PersonId| -> String {
        if p.is_none() || p == lore::UNKNOWN_TRAVELLER || p.ix() >= w.persons.len() {
            return "旅の者".to_string();
        }
        let x = w.p(p);
        let (occ, trade) = work_at(w, p, day);
        if legend {
            match occ {
                Occupation::Child => format!("{}という子", x.given),
                Occupation::Elder | Occupation::Apprentice => format!("{}という{}", x.given, occ_name(trade, x.sex)),
                o => format!("{}という{}", x.given, occ_name(o, x.sex)),
            }
        } else {
            person_ref(w, p, RefStyle::Trade, day)
        }
    };
    let st = if ev.place.is_some() && ev.place.ix() < w.settlements.len() { Some(w.s(ev.place)) } else { None };
    let (a, pt, th) = (ev.actor, ev.patient, ev.third);
    // which of a stem's wordings: each place has its own way of telling a thing
    let sv = variant(w, (ev.id.0 as u64).wrapping_mul(31) ^ ((here.0 as u64) << 36), 3) as usize;
    let body = match ev.kind {
        SettlementFounded => "最初の家々がこの地に建ち、暮らしが始まった".to_string(),
        Fire => format!("{}の家から火が出て、家財の大半が焼けた", who(a)),
        Flood => {
            if st.map_or(false, |s| s.terrain == Terrain::Coast) {
                "高波が浜を洗い、畑に潮が入った".to_string()
            } else {
                "川があふれ、低い畑がすっかり流された".to_string()
            }
        }
        Drought => ["夏じゅう雨が降らず、畑が乾ききった", "日照りが続いて川が細り、麦が立ち枯れた", "ひと夏、雨らしい雨が降らなかった"][sv].to_string(),
        LongRain => ["長雨が続き、麦が根から腐った", "幾日も雨がやまず、刈った麦まで芽を吹いた", "夏のあいだ空が晴れず、穂が実らなかった"][sv].to_string(),
        Blight => "麦に病が広がり、穂が黒く枯れた".to_string(),
        Frost => "遅霜が降りて、若い芽がやられた".to_string(),
        Hail => "雹が降って、畑が打たれた".to_string(),
        HardWinter => ["雪が深く、井戸まで凍る冬があった", "ひと冬じゅう雪に閉ざされ、薪が尽きかけた", "軒まで雪に埋もれる、厳しい冬になった"][sv].to_string(),
        Harvest => {
            if ev.a >= 1100 {
                "蔵に入りきらぬほどの豊作だった".to_string()
            } else if ev.a < 680 {
                format!("刈り入れが例年の{}割にも届かない凶作だった", kanji((ev.a / 100 + 1).clamp(2, 9)))
            } else if ev.a < 850 {
                "刈り入れが薄く、蔵が心もとなかった".to_string()
            } else {
                "刈り入れは例年並みだった".to_string()
            }
        }
        ShortageBegan => ["蔵が底をつき、どの家も粥を薄くしてしのいだ", "麦が足りなくなり、日に二度の食事が一度になった", "春を待たずに蔵が空になり、皆が腹を空かせた"][sv].to_string(),
        ShortageEnded => format!("{}続いた食べ物の不足が、ようやく終わった", span_text(ev.a)),
        Famine => ["飢饉になり、種麦にまで手をつける家が出た", "食べる物が尽き、草の根まで掘って食いつないだ", "ひどい飢饉で、痩せた子らが落ち穂を探して畑を歩いた"][sv].to_string(),
        Relief => format!("{}から麦を積んだ荷車が届き、皆が救われた", sname(w, SettleId(ev.a.max(0) as u16))),
        EpidemicBegan => {
            let origin = if ev.a >= 0 { sname(w, SettleId(ev.a as u16)) } else { "遠くの街道筋".to_string() };
            match (sv, a.is_some() && a.ix() < w.persons.len()) {
                (0, true) => format!("{origin}からの道を歩いてきた{}が熱を出し、それから流行り病が広がった", who(a)),
                (1, _) => format!("{origin}から流行り病が入り、熱に倒れる者が相次いだ"),
                _ => format!("{origin}の流行り病が、人の行き来について入ってきた"),
            }
        }
        EpidemicEnded => {
            let span = span_text(ev.b.max(14));
            if ev.a <= 0 {
                "流行り病が出たが、死人は出ずに済んだ".to_string()
            } else {
                match sv {
                    0 => format!("流行り病で{}人が亡くなった", kanji(ev.a)),
                    1 => format!("流行り病が{span}も居すわり、{}人の墓が増えた", kanji(ev.a)),
                    _ => format!("熱の病が家から家へ移り、{span}のうちに{}人が帰らぬ人となった", kanji(ev.a)),
                }
            }
        }
        RoadClosed => format!("{}の流行り病を恐れて、道を閉ざした", sname(w, SettleId(ev.a.max(0) as u16))),
        RoadReopened => {
            if ev.a == 1 {
                "道を閉ざしたおかげで、流行り病は入らずに済んだ".to_string()
            } else {
                "道を閉ざしたが、流行り病は防げなかった".to_string()
            }
        }
        Cleared => {
            let how = match st.map(|s| s.terrain) {
                Some(Terrain::Forest) => "森を伐り拓いて",
                Some(Terrain::Hill) | Some(Terrain::Mountain) => "斜面を拓いて",
                _ => "荒れ地を起こして",
            };
            format!("皆で{how}、新しい畑を{}枚ひらいた", kanji(ev.a))
        }
        Died => {
            let x = who(a);
            let age = ev.b;
            let aged = if age < 13 { format!("まだ{}の", child_age_text(age.max(1))) } else { String::new() };
            let water = if st.map_or(false, |s| s.terrain == Terrain::Coast) { "海" } else { "川" };
            match DeathCause::from_code(ev.a) {
                DeathCause::OldAge => format!("{x}が{}まで生きて、眠るように世を去った", kanji(age)),
                DeathCause::Illness => format!("{aged}{x}が{}病で亡くなった", if age >= 13 { format!("{}で", kanji(age)) } else { String::new() }),
                DeathCause::Childbirth => format!("{x}がお産で亡くなり、赤子が遺された"),
                DeathCause::Hunger => format!("{aged}{x}が飢えて亡くなった"),
                DeathCause::Cold => format!("{aged}{x}が冬の寒さで亡くなった"),
                DeathCause::Drowning => format!("{aged}{x}が{water}にのまれて亡くなった"),
                DeathCause::Fall => format!("{aged}{x}が高い所から落ちて命を落とした"),
                DeathCause::Mishap => format!("{aged}{x}が不慮の事故で命を落とした"),
                DeathCause::Plague => format!("{aged}{x}が流行り病で亡くなった"),
                DeathCause::Withered => format!("{aged}{x}がひと晩で枯れるように死んだ"),
                DeathCause::Calamity => format!("{aged}{x}が地崩れで命を落とした"),
            }
        }
        Quarrel => format!("{}と{}が{}のことで仲たがいした", who(a), who(pt), quarrel_topic(ev.a)),
        Reconciled => format!("{}も口をきかなかった{}と{}が、仲直りした", span_text(ev.a), who(a), who(pt)),
        Helped => {
            let what = match ev.a {
                0 => "火事で焼け出された",
                1 => "病人を抱えた",
                2 => "食べる物に困った",
                _ => "流行り病に倒れた",
            };
            format!("{}が、{what}{}の一家を助けた", who(a), who(pt))
        }
        SuitRefused => format!("{}と{}の縁組が、{}の反対で流れた", who(a), who(pt), who(th)),
        WeddingCalledOff => {
            if ev.reason == Reason::Feud {
                format!("{}と{}の祝言が、両家の諍いで破談になった", who(a), who(pt))
            } else {
                format!("祝言を前に{}が亡くなり、{}がひとり遺された", who(pt), who(a))
            }
        }
        Inherited => {
            if ev.reason == Reason::Favour && th.is_some() {
                format!("{}が、{}を差し置いて{}の跡を継いだ", who(a), who(th), w.p(pt).given)
            } else {
                format!("{}が{}の跡を継いだ", who(a), w.p(pt).given)
            }
        }
        TakenIn => {
            if w.p(a).age_on(day) < 16 {
                format!("親を亡くした{}を、{}が引き取った", w.p(a).given, who(pt))
            } else {
                return None;
            }
        }
        Arrived => {
            if th.is_some() {
                return None;
            }
            let x = w.p(a);
            let tname = occ_name(Occupation::from_code(ev.b), x.sex);
            let name = if legend { format!("{}という{tname}", x.given) } else { format!("{tname}の{}", x.given) };
            if ev.reason == Reason::Custom {
                format!("{name}が遠方から招かれて来た")
            } else {
                format!("{name}が街道の向こうからやって来て住みついた")
            }
        }
        Born => {
            if ev.a == 1 && ev.b >= 0 {
                format!("{}の家に双子が生まれた", who(if th.is_some() { th } else { pt }))
            } else {
                return None;
            }
        }
        Moved | Left => {
            if ev.reason == Reason::Feud {
                format!("{}が、{}との不和がもとで出ていった", who(a), who(th))
            } else {
                return None;
            }
        }
        Deed => {
            let (active, passive) = deed_phrase(w, ev)?;
            let info = crate::mage::deed_info(ev);
            match a {
                x if x == crate::mage::PLAYER => {
                    let t = crate::mage::trade_name(crate::mage::persona_trade(w, info.persona));
                    let n = crate::mage::persona_name(w, info.persona);
                    if legend {
                        format!("{n}と名のる旅の{t}が{active}")
                    } else {
                        format!("旅の{t}の{n}が{active}")
                    }
                }
                x if x == crate::mage::SHRINE => {
                    if info.harm {
                        format!("山の神が怒って{active}")
                    } else {
                        format!("祠の神さまが{active}")
                    }
                }
                x if x == crate::mage::HEAVEN => format!("{}{passive}", ["どういうわけか、", "誰が何をしたというのでもなく、", "ある朝ふと気づくと、", "不思議なことに、"][ev.id.0 as usize % 4]),
                x if x == lore::UNKNOWN_TRAVELLER => format!("通りがかりの旅の者が{active}"),
                x if x.ix() < w.persons.len() => {
                    if info.harm {
                        format!("{}の呪いで、{passive}", who(x))
                    } else {
                        format!("{}の祈りが通じて、{passive}", who(x))
                    }
                }
                _ => format!("{}{passive}", ["どういうわけか、", "誰の手とも知れず、", "いつのまにか、"][ev.id.0 as usize % 3]),
            }
        }
        Recognized => format!("{}が、{}年前とまるで同じ顔の旅の者に出会った", who(a), kanji(ev.a.max(10))),
        _ => return None,
    };
    Some(body)
}

/// One lore entry in words: (as told in `here` today, the true version when it differs).
pub fn lore_text(w: &World, here: SettleId, l: &Lore, now: Day) -> (String, Option<String>) {
    let told = tell(w, here, l, l.var, now, false);
    let truth = if l.var.op != VarOp::None { Some(tell(w, here, l, Variant::TRUE, now, false)) } else { None };
    let truth = truth.filter(|t| *t != told);
    (told, truth)
}

/// A piece of news as the carrier's listeners repeat it:
/// 「ダルグラドの町から来た商人のヤナニカの話では、…という。」
pub fn news_text(w: &World, here: SettleId, l: &Lore, now: Day) -> String {
    tell(w, here, l, l.var, now, true)
}

fn tell(w: &World, here: SettleId, l: &Lore, var: Variant, now: Day, by_carrier: bool) -> String {
    let truth = &w.log.events[l.event.ix()];
    let ev = lore::apply(var, truth);
    let v = variant(w, l.event.0 as u64 ^ ((here.0 as u64) << 40), 3);
    let local = ev.place == here;
    let legend = l.stage == Stage::Legend;
    let hk = kind_word(w.s(here));
    let place = if local { format!("この{hk}で") } else { format!("{}で", sname(w, ev.place)) };
    let moral = if var.op == VarOp::Moralized { moral_of(&ev, var.n) } else { "" };
    let body = lore_body(w, &ev, here, legend);
    // news fresh off the road: who brought it comes first
    if by_carrier && l.from.is_some() {
        let carrier = carrier_ref(w, l.via, l.from, here, l.learned);
        let when = relative_text(l.learned, ev.day);
        let when = if when == "今日" { "つい先ごろ".to_string() } else { when };
        let b = body.unwrap_or_else(|| render_event_with(w, &ev, false).trim_end_matches('。').to_string());
        let far = if l.hops >= 2 { "人づての話だがと断ったうえで、" } else { "" };
        return match v {
            0 => format!("{carrier}の話では、{far}{place}{when}、{b}という。{moral}"),
            1 => format!("{carrier}が伝えたところでは、{far}{place}{when}、{b}そうだ。{moral}"),
            _ => format!("{carrier}によると、{far}{place}{when}、{b}らしい。{moral}"),
        };
    }
    let body = match body {
        Some(b) => b,
        None => {
            // no lore template: told as the chronicle tells it, while living memory lasts
            return format!("{}、{}{moral}", relative_text(now, ev.day), render_event_with(w, &ev, !local));
        }
    };
    let age = age_word(w, here, ev.day, now);
    // a story from elsewhere told as this place's own says so, where the place's own would not
    let pl = if var.op == VarOp::PlaceLocal { format!("この{hk}で") } else if local { String::new() } else { place.clone() };
    match l.stage {
        Stage::Living => {
            let when = relative_text(now, ev.day);
            if local {
                format!("{when}、{pl}{body}。{moral}")
            } else {
                match v {
                    0 => format!("{when}、{pl}{body}という。{moral}"),
                    1 => format!("{when}のこと、{pl}{body}そうだ。{moral}"),
                    _ => format!("{pl}{when}、{body}と聞く。{moral}"),
                }
            }
        }
        Stage::Hearsay => match v {
            0 => format!("{age}、{pl}{body}という。{moral}"),
            1 => format!("{age}のことだが、{pl}{body}そうだ。{moral}"),
            _ => format!("{age}、{pl}{body}と聞いている。{moral}"),
        },
        Stage::Legend => {
            let pl = if local { format!("この{hk}では、") } else { format!("{}では、", sname(w, ev.place)) };
            match v {
                0 => format!("{age}、{pl}{body}と伝えられている。{moral}"),
                1 => format!("{age}のこと。{pl}{body}と、いまも語り継がれている。{moral}"),
                _ => format!("古い話である。{age}、{pl}{body}という。{moral}"),
            }
        }
    }
}

// ----- the travelling mage in words ------------------------------------------------------------------

/// The traveller under the persona a deed or visit was done in: 「薬草売りのリオ」.
fn traveller(w: &World, persona: u8) -> String {
    crate::mage::persona_label(w, persona)
}

/// How many died of a deed (the Died events it caused).
pub fn deed_deaths(w: &World, ev: &Event) -> i32 {
    w.log.at(ev.place).iter().map(|&e| &w.log.events[e.ix()]).filter(|e| e.kind == EventKind::Died && e.day >= ev.day && e.day <= ev.day + 2 && e.causes.contains(&ev.id)).count() as i32
        + w.log.at(ev.place).iter().map(|&e| &w.log.events[e.ix()]).filter(|e| e.kind == EventKind::Fire && e.causes.contains(&ev.id)).map(|f| w.log.at(ev.place).iter().map(|&e| &w.log.events[e.ix()]).filter(|e| e.kind == EventKind::Died && e.causes.contains(&f.id)).count() as i32).sum::<i32>()
}

/// What a deed did, as a stem: (done by someone — 「雨を呼んだ」; happened by itself — 「雨が降った」).
/// None for workings no one perceives (memory, feeling, the land's mana, knowing).
pub fn deed_phrase(w: &World, ev: &Event) -> Option<(String, String)> {
    use crate::magic::*;
    let info = crate::mage::deed_info(ev);
    let c = info.comp;
    let day = ev.day;
    let pt = ev.patient;
    let person = pt.is_some() && pt.ix() < w.persons.len();
    let them = if person { person_ref(w, pt, RefStyle::Trade, day) } else { String::new() };
    let cause = ev.causes.iter().filter_map(|&x| w.log.get(x)).next().map(|e| e.kind);
    let dead = deed_deaths(w, ev);
    let s = |a: &str, b: &str| Some((a.to_string(), b.to_string()));
    match (c.quantity, info.harm) {
        (Q_WATER, false) => match (c.op, cause) {
            (O_REMOVE, _) | (_, Some(EventKind::LongRain)) => s("居すわった長雨を止めた", "居すわっていた長雨がふっと止んだ"),
            (O_HOLD, _) => s("その年の空を次の年までつなぎとめた", "よい空が次の年まで続いた"),
            (_, Some(EventKind::Drought)) => s("日照りの空に雨を呼んだ", "日照りの空から、急に雨が落ちてきた"),
            _ => s("畑に雨を呼んだ", "ちょうどよく雨が降った"),
        },
        (Q_WATER, true) => s("空を荒らして畑をだめにした", "空が荒れて畑がだめになった"),
        (Q_GROWTH, false) => {
            if ev.causes.iter().any(|&x| x.is_some()) || c.duration >= D_SEASON {
                match cause {
                    Some(EventKind::Hail) => s("雹に打たれた麦を刈り入れまでに起き直らせた", "雹に打たれた麦が、刈り入れまでに起き直った"),
                    Some(EventKind::Frost) => s("霜に焼けた芽を立ち直らせた", "霜に焼けた芽が、もう一度青く伸びた"),
                    Some(EventKind::Drought) => s("日照りに萎れた麦を立ち直らせた", "日照りに萎れていた麦が、刈り入れまでに持ち直した"),
                    Some(EventKind::Flood) => s("水に浸かった畑の麦を立ち直らせた", "水に浸かった畑の麦が、刈り入れまでに持ち直した"),
                    _ => {
                        // what was in the fields that day: nothing standing between the harvest and the sowing
                        let mo = crate::time::Date::from_day(day).month;
                        let yr = crate::time::year_of(day);
                        let blight = w.log.at(ev.place).iter().map(|&e| &w.log.events[e.ix()]).any(|e| e.kind == EventKind::Blight && crate::time::year_of(e.day) == yr && e.day <= day);
                        if c.duration == D_LASTING {
                            s("畑の土を長く肥えさせた", "畑の土が黒々と肥え、そのまま痩せなかった")
                        } else if !(3..=8).contains(&mo) {
                            s("休んでいる畑の土を肥やした", "休んでいた畑の土が、春を待たずに黒く肥えた")
                        } else if blight {
                            s("病んだ麦を刈り入れまでに立ち直らせた", "病んでいた麦が、刈り入れまでに持ち直した")
                        } else {
                            s("麦の伸びを早めた", "麦がいつになく勢いよく伸びた")
                        }
                    }
                }
            } else {
                s("空の蔵を麦で満たした", "空だった蔵に、いつの間にか麦が満ちていた")
            }
        }
        (Q_GROWTH, true) => s("畑の麦を枯らした", "畑の麦が一夜で立ち枯れた"),
        (Q_FEVER, false) if !c.person_level() => s("居すわった流行り病を送り出した", "流行り病が、潮が引くように去った"),
        (Q_FEVER, false) => Some((format!("{them}の熱を払った"), format!("{them}の熱が、ひと晩で引いた"))),
        (Q_FEVER, true) if !c.person_level() => s("流行り病を呼び込んだ", "どこからともなく流行り病が入った"),
        (Q_FEVER, true) => Some((format!("{them}に病を入れた"), format!("{them}が重い病に倒れた"))),
        (Q_WARMTH, false) if !c.person_level() => s("厳しい冬をやわらげた", "居すわっていた寒さが急にゆるんだ"),
        (Q_WARMTH, false) => Some((format!("{them}の熱を冷ました"), format!("{them}の熱がすっと下がった"))),
        (Q_WARMTH, true) if !c.person_level() => s("季節外れの寒さを呼んだ", "季節外れの寒さが居すわった"),
        (Q_WARMTH, true) => Some((format!("{them}の体から温みを抜いた"), format!("{them}の体が氷のように冷えた"))),
        (Q_LIFE, false) if info.averted => Some((format!("死にかけていた{them}を引き戻した"), format!("死にかけていた{them}が持ち直した"))),
        (Q_LIFE, false) => Some((format!("{them}の弱った体を癒やした"), format!("{them}の弱った体が、元に戻った"))),
        (Q_LIFE, true) if !c.person_level() => Some((format!("{}人の命を吸い取った", kanji(dead.max(1))), format!("{}人がわけもなく衰えて死んだ", kanji(dead.max(1))))),
        (Q_LIFE, true) if dead > 0 => Some((format!("{them}の命を断った"), format!("{them}が眠るように死んだ"))),
        (Q_LIFE, true) => Some((format!("{them}の命を細らせた"), format!("{them}が急に弱りはじめた"))),
        (Q_FIRE, false) => {
            let f = ev.causes.iter().filter_map(|&x| w.log.get(x)).find(|e| e.kind == EventKind::Fire);
            match f {
                Some(f) => Some((format!("燃える{}の家の火を鎮めた", person_ref(w, f.actor, RefStyle::Trade, day)), format!("燃えていた{}の家の火が、ふっと寝入るように消えた", person_ref(w, f.actor, RefStyle::Trade, day)))),
                None => s("家々に火伏せをかけた", "しばらく火事がひとつも出なかった"),
            }
        }
        (Q_FIRE, true) if c.person_level() && person => {
            if dead > 0 {
                Some((format!("{them}の家に火を放ち、{}人を焼き殺した", kanji(dead)), format!("{them}の家から火が出て、{}人が焼け死んだ", kanji(dead))))
            } else {
                Some((format!("{them}の家に火を放った"), format!("{them}の家から火が出た")))
            }
        }
        (Q_FIRE, true) => {
            if dead > 0 {
                Some((format!("家々に火を放ち、{}人を焼き殺した", kanji(dead)), format!("家々から次々に火が出て、{}人が焼け死んだ", kanji(dead))))
            } else {
                s("家々に火を放った", "家々から次々に火が出た")
            }
        }
        (Q_GROUND, true) if !c.person_level() => {
            if dead > 0 {
                Some((format!("大地を揺すって家々を崩し、{}人を下敷きにした", kanji(dead)), format!("大地が揺れて家々が崩れ、{}人が下敷きになった", kanji(dead))))
            } else {
                s("大地を揺すって家々を崩した", "大地が揺れて家々が崩れた")
            }
        }
        (Q_GROUND, true) => Some((format!("{them}の足もとの地を崩した"), format!("{them}の足もとの地が崩れた"))),
        (Q_GROUND, false) => s("土地を肥やした", "土がひとりでに肥えた"),
        (Q_MATTER, _) if c.op == O_CHANGE => {
            let sub = w.substances.iter().find(|x| x.made == ev.id);
            let what = sub.map_or("塊".to_string(), |x| crate::magic::substance_short(x));
            Some((format!("見たこともない{what}を生み出した"), format!("見たこともない{what}が、どこからともなく現れた")))
        }
        (Q_MATTER, false) => Some((format!("{them}の家の壊れた道具を元どおりにした"), format!("{them}の家の壊れた道具が、いつの間にか直っていた"))),
        (Q_MATTER, true) => Some((format!("{them}の家の物を消し去った"), format!("{them}の家の物が、いつの間にか消えていた"))),
        _ => None,
    }
}

/// What no one in the world knows about a deed: whose working it was, when it
/// was done unseen. Only for omniscient fields; public text never carries it.
pub fn deed_aside(w: &World, ev: &Event) -> Option<String> {
    if ev.kind != EventKind::Deed {
        return None;
    }
    let info = crate::mage::deed_info(ev);
    if info.seen || deed_phrase(w, ev).is_none() {
        return None;
    }
    Some(format!("{}の術だった", traveller(w, info.persona)))
}

/// A deed as a chronicle sentence (without 。).
fn deed_sentence(w: &World, ev: &Event, at: &str) -> String {
    let info = crate::mage::deed_info(ev);
    let who = traveller(w, info.persona);
    match deed_phrase(w, ev) {
        Some((active, passive)) => {
            if info.seen {
                format!("{at}{who}が{active}")
            } else {
                format!("{at}{passive}")
            }
        }
        None => format!("{at}{who}が、誰にも気づかれずに術をひとつ使った"),
    }
}

fn mage_event(w: &World, ev: &Event, at: &str) -> String {
    use EventKind::*;
    let day = ev.day;
    let tr = |p: PersonId| person_ref(w, p, RefStyle::Trade, day);
    let (a, pt, th) = (ev.actor, ev.patient, ev.third);
    match ev.kind {
        Deed => {
            format!("{}。", deed_sentence(w, ev, at).trim_end_matches('。'))
        }
        Recognized => format!("{at}{}が、{}年前に会った{}の顔を見分けた。少しも老いていなかった。", tr(a), kanji(ev.a.max(10)), traveller(w, ev.b.max(0) as u8)),
        Remembrance => {
            let f = Feast { event: ev.causes[0], founded: day };
            let name = if ev.causes[0].is_some() { crate::mage::feast_name(w, ev.place, &f) } else { "記念の日".to_string() };
            match ev.a {
                1 if th.is_some() => format!("{at}{}の申し出で、{name}を毎年守ることになった。{}は最後まで渋い顔をしていた。", tr(a), tr(th)),
                1 => format!("{at}{}の申し出で、{name}を毎年守ることになった。", tr(a)),
                3 if th.is_some() => format!("{at}{}が、あの日を毎年の{name}にしようと言い出したが、{}らが首を振り、話は立ち消えになった。", tr(a), tr(th)),
                3 => format!("{at}{}が、あの日を毎年の{name}にしようと言い出したが、話は立ち消えになった。", tr(a)),
                4 => format!("{at}{name}は、いつしか守られなくなった。"),
                _ => format!("{at}{}年目の{name}が営まれた。", kanji(ev.b.max(1))),
            }
        }
        Promised if ev.a == 1 => format!("{at}{}が{}に、やれるだけのことをしてみると言った。", traveller(w, ev.b.max(0) as u8), tr(pt)),
        Promised => format!("{at}{}が{}に、また来ると約束した。", traveller(w, ev.b.max(0) as u8), tr(pt)),
        SpellTaught => {
            let name = crate::magic::FOLK.get(ev.a.max(0) as usize).map_or("言い伝えの所作", |f| f.name);
            format!("{at}{}が、{}に「{name}」を見せた。", tr(a), traveller(w, ev.b.max(0) as u8))
        }
        Suspected => match ev.a {
            0 => format!("{at}{}が、旅の者を妖しい術を使う者ではないかと疑った。", tr(a)),
            1 => format!("{at}{}が、旅の者の話を嘘ではないかと疑った。", tr(a)),
            _ if w.log.get(EventId(ev.b.max(0) as u32)).map_or(false, |x| x.kind == EventKind::Promised) => format!("{at}{}は、旅の者が「やれるだけのことをしてみる」と言ったきり何もしなかったのを、忘れなかった。", tr(a)),
            _ => format!("{at}{}が、旅の者は見ていただけで何もしなかったと恨んだ。", tr(a)),
        },
        Confided => format!("{at}旅の者が{}に、自分のことを少しだけ明かした。", tr(pt)),
        Credit => {
            if ev.b == 1 {
                format!("{at}{}が、あれは自分の祈りが通じたのだと言った。", tr(a))
            } else {
                format!("{at}{}が、あれは自分の手柄ではないと言った。", tr(a))
            }
        }
        Sojourn => format!("{at}{}がやって来た。", traveller(w, ev.a.max(0) as u8)),
        Attempt => {
            let c = crate::model::Comp::unpack(ev.a & 0x7f_ffff);
            let seen = match crate::magic::Outcome::from_code(ev.b) {
                crate::magic::Outcome::Collapsed => match c.quantity {
                    crate::magic::Q_WATER => "空に雲が寄り、すぐにほどけて散った",
                    crate::magic::Q_FIRE => "火の粉がひとつ宙に浮かび、消えた",
                    crate::magic::Q_GROUND => "地面がかすかに鳴った",
                    _ => "あたりの空気が一瞬ゆがみ、元に戻った",
                },
                crate::magic::Outcome::Rebound => "旅の者が、何かに胸を突かれたようによろめいた",
                crate::magic::Outcome::Spilled => "旅の者の手もとから何かがそれていった",
                _ => "旅の者が何かを唱えたが、何も起こらなかった",
            };
            format!("{at}{seen}。")
        }
        Experiment => {
            let who = if pt.is_some() { tr(pt) } else { "近所の者".to_string() };
            match ev.b {
                0 => format!("{at}{who}の家の井戸が、わけもなく溢れた。"),
                1 => format!("{at}{who}の家の物置から火が出た。"),
                2 => format!("{at}季節外れの霜が畑に降りた。"),
                3 => format!("{at}畑の隅の草が、一晩で腰の高さまで伸びた。"),
                5 => format!("{at}{who}が軽い熱を出した。"),
                6 => format!("{at}{who}の家の鍋が、妙な色に変わった。"),
                7 => format!("{at}{who}が、その朝のことをまるで覚えていなかった。"),
                8 => format!("{at}{who}が、旅の者を気味悪がりはじめた。"),
                9 => format!("{at}{who}の家の壁に、ひびが入った。"),
                10 => format!("{at}あたりの気が、急に薄くなった。"),
                _ => format!("{at}旅の者が、何かを試していた。"),
            }
        }
        Matter => {
            let sub = w.substances.get(ev.a.max(0) as usize);
            let words = sub.map_or("塊".to_string(), crate::magic::substance_short);
            let name = sub.map(|s| s.name.clone()).filter(|n| !n.is_empty());
            let called = name.clone().map_or(format!("その{words}"), |n| format!("「{n}」"));
            match ev.b {
                1 => format!("{at}{}が、家にいつの間にかあった{words}を「{}」と呼びはじめた。", tr(a), name.unwrap_or_else(|| "名無し".to_string())),
                2 => format!("{at}{}が{called}を打って、{}の家の飾りにした。", tr(a), tr(pt)),
                3 => format!("{at}{}が{called}を打とうとしたが、槌を受けつけなかった。", tr(a)),
                4 => format!("{at}{}が{called}を見て、ひとかけ銀{}枚の値をつけた。", tr(a), kanji(sub.map_or(1, |s| s.price.max(1)))),
                5 => format!("{at}{}が、{called}の半分を{}に売った。", tr(pt), tr(a)),
                7 => format!("{at}{}{}の家にあった{called}が、{}の手に渡った。", if ev.patient.is_some() && ev.patient.ix() < w.persons.len() && w.p(ev.patient).died.map_or(false, |d| d <= ev.day) { "亡き" } else { "家をたたんだ" }, tr(pt), tr(a)),
                _ => format!("{at}{}が、{called}をひとかけ{}に贈った。", tr(a), tr(pt)),
            }
        }
        Pact => format!("{at}旅の者が、ある約定の代価を払った。"),
        _ => String::new(),
    }
}
