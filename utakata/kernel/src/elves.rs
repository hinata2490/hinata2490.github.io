//! The elves' own life, derived from what they are: they live for centuries
//! and have few children, so a life is long enough for one great work and an
//! elf is known by it; nearly all of them practise, on land thick with mana;
//! they remember what humans have forgotten; and the short-lived neighbours
//! they befriend die while the work is still young.
//!
//! Each grown elf has a long work (`work_of`): what it is follows from the
//! elf's hand (healer, weather-reader, hedge-craft, or none), and when it was
//! begun and how long it takes are keyed to the elf, so it is the same work on
//! every reading and stands as far along as the years since it was begun. Its
//! milestones are logged as `Elven` events (a = 0, b = tenths done), as are
//! humans who come to the hamlet for an elf's healing (a = 1).
use crate::events::*;
use crate::folk;
use crate::gift;
use crate::ids::*;
use crate::model::*;
use crate::narrate::{self as n, RefStyle};
use crate::purposes as P;
use crate::rng::Rng;
use crate::time::*;
use crate::world::World;

pub const MILESTONE: i32 = 0;
pub const VISITOR: i32 = 1;
pub const TOOK_UP: i32 = 2;

/// A long work: what it is, the word for its matter, the stages it passes
/// through (each a noun phrase ending in ところ), and the one thing that went
/// wrong on the way and had to be redone.
pub struct WorkKind {
    pub what: &'static str,
    pub unit: &'static str,
    pub stages: [&'static str; 5],
    pub setback: &'static str,
    /// What the one making it is called: 梁替えの…
    pub by: &'static str,
}

const fn wk(by: &'static str, what: &'static str, unit: &'static str, stages: [&'static str; 5], setback: &'static str) -> WorkKind {
    WorkKind { what, unit, stages, setback, by }
}

/// Long works, by the hand that makes them.
const WORKS: [[WorkKind; 3]; 4] = [
    // healers
    [
        wk("草の書き手", "森じゅうの薬草を、生える場所と季節ごとに書き留める仕事", "書き留めた草",
            ["里のまわりの草を書き終えたところ", "北の谷の草まで書き終えたところ", "東の沢筋の草にかかったところ", "高い尾根の、夏にしか出ない草を追っているところ", "西の湿地の草を残すだけのところ"],
            "東の沢の書き付けをひと冬の湿気で駄目にして、二年かけて書き直した"),
        wk("病の覚え手", "人間の病を、出た年と土地ごとに覚えておく仕事", "覚えた病",
            ["近くの三つの村の病を覚えたところ", "川下の町の、疫病の年を書き分けたところ", "子どもの熱病を、出る年回りで並べられるようになったところ", "百年前の病を、古い者の話と突き合わせているところ", "国じゅうの病の出かたが、だいたい見えてきたところ"],
            "二つの病を同じものと思い込んでいたのに気づいて、三十年分を書き分け直した"),
        wk("根の庭の庭師", "里の古木の根の下に、薬草の庭を作る仕事", "庭",
            ["根のあいだの土を入れ替えたところ", "日陰を好む草が、ようやく根づいたところ", "庭が三段になったところ", "実をつける薬木が、はじめて花をつけたところ", "草が庭のほうで勝手に増えるようになったところ"],
            "長雨で二段目が崩れて、石を組み直した"),
    ],
    // weather-readers
    [
        wk("空の記し手", "この谷の空を、百年分つけておく仕事", "空の覚え書き",
            ["最初の十年の雲の形を書き分けたところ", "夏の嵐の来かたに、癖が見えてきたところ", "五十年分を書き終えて、半分を越えたところ", "古い冬と新しい冬を並べて見ているところ", "あと何年かで百年の帳が閉じるところ"],
            "書き付けを貸した人間が死んで十年分が戻らず、覚えているかぎりで書き起こし直した"),
        wk("霜読み", "遅霜の来る夜を、前の晩に読めるようにする仕事", "霜の読み",
            ["霜の朝の前の晩の風を、書き集めているところ", "山の雪の残りかたとの関わりに気づいたところ", "十度に六度は当てられるようになったところ", "外れた晩の空を、一つずつ見直しているところ", "十度に九度は読めるようになったところ"],
            "土台にしていた読み方が間違っていたと分かって、一からやり直した"),
        wk("樫植え", "南の斜面に、雨を呼ぶ樫を植えていく仕事", "樫の列",
            ["苗を取る母木を選んだところ", "最初の列の樫が、膝の高さに育ったところ", "最初の列が背丈を越えて、二列目を植えたところ", "斜面の半分が若い樫で埋まったところ", "古い列の樫の上に、雲がかかるようになったところ"],
            "日照りの年に若木の列をまるごと枯らして、植え直した"),
    ],
    // hedge-craft
    [
        wk("石並べ", "森の境に、獣よけの石を並べていく仕事", "石の列",
            ["北の境の石を据えたところ", "西の沢まで石が続いたところ", "南の峠に石を運び上げているところ", "石どうしの間合いを、まじないで結びはじめたところ", "東の境の石を残すだけのところ"],
            "山崩れで西の石を三つなくして、川原から選び直した"),
        wk("弓作り", "一本の弓を、三代の木を継いで作る仕事", "弓",
            ["一代目のイチイを切って、寝かせているところ", "一代目の木から弓の腕を削り出したところ", "二代目の木の弓の腕を、乾かしているところ", "三代目の木を、まだ立ち木のまま見守っているところ", "三本の木を一本に継ぐところ"],
            "二代目の弓の腕が乾くうちに裂けて、木を選び直した"),
        wk("歌織り", "古い歌を、ひとつも落とさずに織物に写す仕事", "織物",
            ["糸を染める草を集め終えたところ", "春の歌を織り終えたところ", "戦の歌にかかったところ", "忘れられかけた子守歌を、古い者から聞き集めているところ", "弔いの歌を残すだけのところ"],
            "歌の順を一つ取り違えていて、ひと幅をほどいて織り直した"),
    ],
    // no hand for it
    [
        wk("縁石積み", "泉の縁石を、ひとつずつ積み直す仕事", "縁石",
            ["崩れていた北側を積み直したところ", "苔ごと石を外して、洗っているところ", "縁の半分が積み直ったところ", "水の湧き口のまわりにかかったところ", "いちばん古い石を残すだけのところ"],
            "積んだ石が冬の凍みで浮いて、ひと並びを積み直した"),
        wk("道拓き", "森の小道を、獣道から人の道に変える仕事", "小道",
            ["里から最初の沢までの道ができたところ", "沢に石の渡りを置いたところ", "峠の上りに段を刻んでいるところ", "人間の村が見える所まで道が延びたところ", "湿地を渡る板道を残すだけのところ"],
            "大水で沢の渡りが流されて、もっと上手に据え直した"),
        wk("梁替え", "家の梁を、一本ずつ新しい木に替えていく仕事", "梁",
            ["いちばん傷んだ梁を替えたところ", "替える木を森から選んで、寝かせているところ", "梁の半分が新しい木になったところ", "屋根を支える大梁にかかったところ", "最後の一本を残すだけのところ"],
            "寝かせていた木が割れて、森で選び直した"),
    ],
];

pub struct Work {
    pub what: &'static str,
    pub unit: &'static str,
    pub begun: Day,
    pub years: i32,
    /// The stages it passes through, and the tenth at which the setback came.
    pub kind: &'static WorkKind,
    pub setback_at: i32,
}

impl Work {
    /// Tenths done, 0..=10.
    pub fn tenths(&self, day: Day) -> i32 {
        ((day - self.begun) / DAYS_PER_YEAR * 10 / self.years.max(1)).clamp(0, 10)
    }
    /// Where the work stands at so many tenths, as a noun phrase.
    pub fn stage(&self, t: i32) -> &'static str {
        if t <= 0 {
            "手をつけたばかりのところ"
        } else if t >= 10 {
            "終えたところ"
        } else {
            self.kind.stages[((t - 1) * 5 / 9) as usize]
        }
    }
}

/// What an elf household of this trade lives on. The hamlet sits on land
/// thick with mana, where groves bear without being sown and bees and deer
/// thrive, so the same place in the round of work is filled differently.
pub fn livelihood(o: Occupation) -> &'static str {
    use Occupation::*;
    match o {
        Farmer => "森畑守",
        Herder => "鹿飼い",
        Hunter => "森の射手",
        Fisher => "泉守",
        Woodcutter => "森番",
        Miller => "木の実挽き",
        Smith => "銀細工師",
        Carpenter => "木工",
        Weaver => "糸紡ぎ",
        Brewer => "蜜酒造り",
        Merchant => "取り次ぎ役",
        Healer => "薬師",
        ShrineKeeper => "古木の守り手",
        Guard => "境守",
        Clerk => "歌の書き役",
        Laborer => "蜂飼い",
        Elder => "古老",
        Apprentice => "見習い",
        Child => "子ども",
    }
}

/// What an elf of this trade is seen doing on an ordinary day in the hamlet.
pub fn doing(o: Occupation, month: i32) -> &'static [&'static str] {
    use Occupation::*;
    match o {
        Farmer => if (7..=9).contains(&month) { &["熟した木の実を籠に集めている。", "落ちた栗を、鹿より先に拾っている。"] } else { &["木の実の林の下草を刈っている。", "マナの濃い窪地に、薬草の苗を移している。", "古い林の枝を、実がつくように透かしている。"] },
        Herder => &["鹿を泉のほとりへ連れていく。", "子鹿の脚を、手のひらで温めている。", "鹿の落とした角を拾い集めている。"],
        Hunter => &["矢羽を一本ずつ整えている。", "年寄りの猪だけを選んで、森へ追っていく。"],
        Fisher => &["泉の魚を、要るだけすくっている。", "泉の底の落ち葉を掬い上げている。"],
        Woodcutter => &["倒れた古木だけを選んで、板に挽いている。", "若木のまわりの蔓を払っている。"],
        Miller => &["どんぐりを晒して、粉に挽いている。", "木の実の粉を、壺に詰めている。"],
        Smith => &["細い銀の線を、指輪に巻いている。", "月の夜に打った銀を、布で磨いている。"],
        Carpenter => &["倒木から、器を削り出している。", "木目に沿って、椀を挽いている。"],
        Weaver => &["繭から糸を引いている。", "桑の葉を摘んで、蚕棚に運んでいる。"],
        Brewer => &["巣箱から蜜を分けている。", "蜜酒の甕を、一つずつ見回っている。"],
        Merchant => &["人間の村へ持っていく薬草を、荷にまとめている。", "人間の村から届いた塩と鉄を、家ごとに分けている。"],
        Guard => &["里の境を、黙って見回っている。"],
        Clerk => &["古い歌を、新しい樹皮紙に書き写している。"],
        Laborer => &["巣箱を見回り、蜂の機嫌をうかがっている。", "花の多い斜面へ、巣箱を移している。"],
        _ => &[],
    }
}

/// An elf's long work (None for elves not yet grown, and for humans).
pub fn work_of(w: &World, p: PersonId) -> Option<Work> {
    let x = w.p(p);
    if x.folk != folk::ELF || x.years_on(w.day) < 50 {
        return None;
    }
    let hand = match gift::gift(w, p).map(|g| g.role) {
        Some(gift::R_HEALER) => 0,
        Some(gift::R_WEATHER) => 1,
        Some(gift::R_HEDGE) => 2,
        _ => 3,
    };
    let mut rng = Rng::keyed(w.seed, p.0 as u64, 0, P::ELF_WORK);
    let kind = &WORKS[hand][rng.below(3) as usize];
    let years = rng.range(80, 320) as i32;
    let setback_at = rng.range(2, 9) as i32;
    // begun when they came of age, or when the last one was finished
    let grown = x.born + 50 * DAYS_PER_YEAR;
    let age_since = (w.day - grown) / DAYS_PER_YEAR;
    let rounds = age_since / (years + 10);
    let begun = grown + rounds * (years + 10) * DAYS_PER_YEAR;
    Some(Work { what: kind.what, unit: kind.unit, begun, years, kind, setback_at })
}

/// Once a month for each elf hamlet: milestones of long works, and humans who come for healing.
pub fn monthly(w: &mut World, s: SettleId) {
    let day = w.day;
    let rs: Vec<PersonId> = w.s(s).residents.iter().copied().filter(|&p| w.present(p) && w.p(p).folk == folk::ELF).collect();
    for p in rs {
        // a grown elf takes up a hand, as nearly all do: on this land the mana is always to hand
        if w.p(p).years_on(day) >= 50 && !gift::practises(w, p) && w.p(p).health.is_up() {
            let mut rng = Rng::keyed(w.seed, p.0 as u64, day as i64, P::ELF_DAY + 1);
            if rng.permille(40) {
                let role = [gift::R_HEALER, gift::R_WEATHER, gift::R_HEDGE, gift::R_HEALER, gift::R_WEATHER][(p.0 % 5) as usize];
                let years = (w.p(p).years_on(day) - 50).max(0) / 3;
                gift::make_practitioner(w, p, role, rng.range(66, 84) as u8, years);
                if let Some(g) = w.pm(p).gift.as_mut() {
                    for k in [gift::W_FIRE_WARD, gift::W_FROST, gift::W_TIE, gift::W_FIND, gift::W_KEEP] {
                        if !g.known.contains(&k) {
                            g.known.push(k);
                        }
                    }
                }
                let mut ev = w.ev(EventKind::Elven, s).actor(p).a(TOOK_UP).b(role as i32).sig(1).reason(Reason::Custom);
                ev.witnesses = Vec::new();
                w.commit(ev);
            }
        }
        let Some(wk) = work_of(w, p) else { continue };
        let now = wk.tenths(day);
        let then = wk.tenths(day - 30);
        if now > then {
            let mut ev = w.ev(EventKind::Elven, s).actor(p).a(MILESTONE).b(now).sig(if now == 10 { 2 } else { 1 }).reason(Reason::Custom);
            ev.witnesses = w.h(w.p(p).household).members.iter().copied().filter(|&m| m != p && w.present(m)).take(3).collect();
            w.commit(ev);
        }
    }
    // a human of a nearby village, gravely ill where no human can help, is brought to the elves
    let mut rng = Rng::keyed(w.seed, s.0 as u64, day as i64, P::ELF_DAY);
    let healer = w.s(s).residents.iter().copied().find(|&p| w.present(p) && w.p(p).health.is_up() && gift::gift(w, p).map_or(false, |g| g.role == gift::R_HEALER));
    let Some(h) = healer else { return };
    for (nb, d) in w.neighbours(s) {
        if d > 4 || w.s(nb).culture >= folk::ELF_CULTURE {
            continue;
        }
        let sick = w.s(nb).residents.iter().copied().find(|&r| w.present(r) && matches!(w.p(r).health, Health::Ill { severity: 3, .. }));
        if let Some(r) = sick {
            if gift::healer_of(w, nb).is_none() && rng.permille(300) {
                let mut ev = w.ev(EventKind::Elven, s).actor(r).patient(h).a(VISITOR).b(nb.0 as i32).sig(2).reason(Reason::Custom);
                ev.witnesses = Vec::new();
                let id = w.commit(ev);
                gift::npc_cast(w, h, gift::W_TIE, s, r, id);
                return;
            }
        }
    }
}

pub fn elven_text(w: &World, ev: &Event, at: &str) -> String {
    let who = n::person_ref(w, ev.actor, RefStyle::Trade, ev.day);
    match ev.a {
        MILESTONE => {
            let Some(wk) = (if ev.actor.is_some() && ev.actor.ix() < w.persons.len() { work_of(w, ev.actor) } else { None }) else { return format!("{at}{who}の長い仕事が、少し進んだ。") };
            if ev.b >= 10 {
                format!("{at}{who}が、{}年がかりの「{}」を終えた。", n::kanji(wk.years), wk.what)
            } else {
                let t = ev.b.clamp(0, 9);
                if t == wk.setback_at {
                    format!("{at}{who}の{}で、{}。", wk.unit, wk.kind.setback)
                } else {
                    format!("{at}{who}の「{}」は、{}まで来た。", wk.what, wk.stage(t))
                }
            }
        }
        VISITOR => {
            let from = if ev.b >= 0 && (ev.b as usize) < w.settlements.len() { n::sname(w, SettleId(ev.b as u16)) } else { "近くの村".to_string() };
            format!("{at}{from}から、重い病の{who}が戸板に乗せられて運ばれてきた。{}が診た。", n::person_ref(w, ev.patient, RefStyle::Trade, ev.day))
        }
        TOOK_UP => format!("{at}{who}が、{}の手わざを本気で学びはじめた。", match ev.b as u8 {
            gift::R_HEALER => "治し手",
            gift::R_WEATHER => "空読み",
            _ => "まじない",
        }),
        _ => format!("{at}{who}は、いつものように森の仕事をした。"),
    }
}

/// What an elf has to tell of their own years since the traveller left: the
/// long work, and the humans they knew who died meanwhile.
pub fn news(w: &World, p: PersonId, since: Day) -> Vec<String> {
    let day = w.day;
    let mut v = Vec::new();
    if let Some(wk) = work_of(w, p) {
        let t = wk.tenths(day);
        if wk.begun > since {
            let years = (day - wk.begun) / DAYS_PER_YEAR;
            v.push(if t == 0 {
                format!("わたしは{}前から、{}にかかっている。まだ手をつけたばかりだ", if years > 0 { format!("{}年", n::kanji(years)) } else { "少し".to_string() }, wk.what)
            } else {
                format!("わたしは{}年前から、{}にかかっている。いまは{}だ", n::kanji(years), wk.what, wk.stage(t))
            });
        } else if t > wk.tenths(since) {
            let then = wk.tenths(since);
            let mut line = if t >= 10 {
                format!("{}を、終えた。{}年がかりだった。あなたが出ていったころは、まだ{}だった", wk.what, n::kanji(wk.years), wk.stage(then))
            } else {
                format!("わたしの{}は、あなたが出ていったころは{}だった。いまは{}だ", wk.unit, wk.stage(then), wk.stage(t))
            };
            if then < wk.setback_at && wk.setback_at <= t {
                line.push_str(&format!("。あいだに一度、{}", wk.kind.setback));
            }
            v.push(line);
        }
    }
    // the short-lived they knew
    let x = w.p(p);
    let dead: Vec<PersonId> = x.ties.iter().map(|t| t.who).filter(|&q| q.ix() < w.persons.len() && w.p(q).folk != folk::ELF && w.p(q).died.map_or(false, |d| d > since)).take(1).collect();
    for q in dead {
        v.push(format!("{}の{}が、{}年前に死んだ。人間の友だちは、いつもこうだ", n::sname(w, w.p(q).home), w.p(q).given, n::kanji(((day - w.p(q).died.unwrap()) / DAYS_PER_YEAR).max(1))));
    }
    v
}
