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

fn given(w: &World, p: PersonId) -> &str {
    &w.p(p).given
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
    let p = w.p(id);
    let dead = p.died.map_or(false, |d| d < day);
    let late = if dead { "亡き" } else { "" };
    match style {
        RefStyle::Full => format!("{late}{}", full_name(w, id)),
        RefStyle::Given => format!("{late}{}", p.given),
        RefStyle::KinOf(of) => match kin_label(w, of, id) {
            Some(k) => format!("{late}{k}{}", p.given),
            None => person_ref(w, id, RefStyle::Trade, day),
        },
        RefStyle::Trade => {
            if dead {
                return format!("亡き{}", p.given);
            }
            let (occ, trade) = work_at(w, id, day);
            match occ {
                Occupation::Child => {
                    let parent = if p.father.is_some() { p.father } else { p.mother };
                    if parent.is_some() {
                        format!("{}の{}{}", given(w, parent), son_daughter(p.sex), p.given)
                    } else {
                        p.given.clone()
                    }
                }
                Occupation::Apprentice => format!("{}見習いの{}", occ_name(trade, p.sex), p.given),
                Occupation::Elder => format!("隠居の{}", p.given),
                _ => format!("{}の{}", occ_name(occ, p.sex), p.given),
            }
        }
    }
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
                (Reason::Hunger, _) => format!("{at}乏しい食事がたたり、{who}が倒れた。"),
                (Reason::Cold, _) => format!("{at}厳しい寒さがこたえ、{who}が寝込んだ。"),
                (_, 1) => [format!("{at}{who}が熱を出して寝込んだ。"), format!("{at}{who}が風邪をこじらせて床に就いた。")][v(2) as usize].clone(),
                (_, 2) => [format!("{at}{who}が重い病に倒れた。"), format!("{at}{who}が病みつき、床を離れられなくなった。")][v(2) as usize].clone(),
                _ => [format!("{at}{who}が高い熱に倒れ、家の者が夜通し付き添った。"), format!("{at}{who}が重い病の床に就いた。")][v(2) as usize].clone(),
            }
        }
        Recovered => {
            let who = tr(a);
            if ev.a == 1 {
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
            if ev.reason == Reason::Work {
                format!("{tname}のいなくなった{pl}で、見習いの{}が跡を引き受けた。", p.given)
            } else {
                format!("{at}{}は年季が明け、一人前の{tname}になった。", p.given)
            }
        }
        Retired => {
            let p = w.p(a);
            let tname = occ_name(Occupation::from_code(ev.a), p.sex);
            if th.is_some() && Occupation::from_code(ev.a) != Occupation::Laborer {
                format!("{at}{tname}の{}が仕事を{}に譲り、隠居した。", p.given, kin(a, th))
            } else if v(2) == 0 {
                format!("{at}{tname}の{}が隠居した。", p.given)
            } else {
                format!("{at}{}は長年の{tname}の仕事を退いた。", p.given)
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
                None => format!("{at}身寄りをなくした{child}を、{away}{}の家が引き取った。", tr(pt)),
            }
        }
        Moved => {
            let (from, to) = (sname(w, SettleId(ev.a.max(0) as u16)), sname(w, SettleId(ev.b.max(0) as u16)));
            let family = ev.sig >= 2;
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
                format!("{}も{}に連れられて{pl}へやって来た。", p.given, gv(th))
            } else if ev.reason == Reason::Custom {
                format!("{tname}を欠いていた{pl}に、遠方から{tname}の{}が招かれた。", p.given)
            } else if ev.sig >= 2 {
                format!("{tname}の{}一家が街道の向こうからやって来て、{pl}に居を定めた。", p.given)
            } else {
                format!("よその土地から{tname}の{}が流れてきて、{pl}に住みついた。", p.given)
            }
        }
        Left => {
            let who = tr(a);
            let family = ev.sig >= 2;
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
            if q >= 1100 {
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
            }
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
    }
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
    };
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
            FinishedApprenticeship => {
                let tname = occ_name(Occupation::from_code(ev.a), p.sex);
                line = Some(if ev.reason == Reason::Work {
                    format!("{at}、{tname}のいなくなった{}で跡を引き受けた。", kind_word(w.s(ev.place)))
                } else {
                    format!("{at}年季が明け、一人前の{tname}になった。")
                });
            }
            Betrothed => {
                let other = if is_actor { ev.patient } else { ev.actor };
                // what became of the promise?
                let later = life[ix + 1..].iter().find(|e| (e.kind == Married || e.kind == WeddingCalledOff) && (e.actor == other || e.patient == other));
                match later {
                    Some(e) if e.kind == Married => {} // told with the wedding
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
                let how = match (ev.reason, k % 2) {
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
                        None => format!("{at}、亡き{}の家を{land}継いだ。", given(w, prev)),
                    }
                });
            }
            TakenIn => {
                let other = if is_actor { ev.patient } else { ev.actor };
                let moved = if ev.a != ev.b { format!("{}の", sname(w, SettleId(ev.b.max(0) as u16))) } else { String::new() };
                line = Some(if is_actor && p.age_on(day) >= 16 {
                    format!("{at}、{moved}{}の家に身を寄せた。", kin(other))
                } else if is_actor {
                    match kin_label(w, id, other) {
                        Some(r) => format!("{at}親を亡くし、{moved}{r}の{}に引き取られた。", given(w, other)),
                        None => format!("{at}身寄りをなくし、{moved}{}の家に引き取られた。", person_ref(w, other, RefStyle::Trade, day)),
                    }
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
                    Reason::Shortage => "食い詰めて",
                    Reason::Crowding => "身の置きどころを求めて",
                    Reason::Kin => "家族とともに",
                    _ => "広い世界を見ようと",
                };
                line = Some(format!("{at}、{why}{place}を出て遠い土地へ旅立った。その後のことは伝わっていない。"));
            }
            FellIll if ev.a >= 2 && illness_lines < 3 => {
                let end = life[ix + 1..].iter().find(|e| e.kind == Recovered && e.causes.contains(&ev.id));
                if let Some(r) = end {
                    illness_lines += 1;
                    consumed.push(r.id);
                    let what = match ev.reason {
                        Reason::Hunger => "飢えで倒れた",
                        Reason::Cold => "寒さに倒れた",
                        _ => "重い病を患った",
                    };
                    line = Some(if r.a == 1 {
                        format!("{at}{what}。一命は取りとめたものの、それからは体が弱くなった。")
                    } else {
                        format!("{at}{what}が、{}ののち持ち直した。", span_text(r.b))
                    });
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
            Fire if is_actor => line = Some(format!("{at}、火事で家財の大半を失った。")),
            Died => {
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
        return if months < 1 { "生まれてひと月も経たずに世を去った。".to_string() } else { format!("生まれて{}か月で世を去った。", kanji(months)) };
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
    let family = match (sp.is_some(), kids) {
        (true, 0) => format!("{}の{role}。", given(w, sp)),
        (true, n) => format!("{}の{role}、{}人の子の{parent_word}。", given(w, sp), kanji(n)),
        (false, 0) => "生涯ひとり身だった。".to_string(),
        (false, n) => format!("{}人の子の{parent_word}。", kanji(n)),
    };
    let close = if age >= 80 && grandkids > 0 {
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
