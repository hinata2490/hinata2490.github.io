//! Magic in society: the gift on three axes, the people who practise it, the
//! workings they hand on, and what peers make of the traveller.
//!
//! * Talent is inborn and heritable (a blend of the parents' plus chance,
//!   pulled toward the common mean); perception is nearly all inborn and runs
//!   higher in children born on dense land. Most people have a speck of a
//!   vessel and no record here; those with a gift worth speaking of carry a
//!   `Gift`. The vessel grows with training, most when it begins in childhood;
//!   understanding grows with practice, slowly, and slower past what the
//!   talent carries easily. Elves practise for centuries.
//! * Practitioners are people of the world with trades: the village healer
//!   (the `Healer` trade, when the healer has the gift), the weather-reader
//!   (a gifted shrine keeper, or a gifted neighbour where the keeper has none),
//!   the town guild, the court. Others with the gift who learned a little are
//!   hedge practitioners. Masters take gifted children as pupils.
//! * Workings are named compositions (`World::workings`), each someone's
//!   trouble fossilised. They are taught master to pupil, learned by watching
//!   when the watcher can read what they see, and lost when the last one who
//!   knew them dies.
//! * They cast for reasons, through the same interpreter, laws and mana as the
//!   player (`magic::Caster::Npc`): a healer tends the gravely ill, a
//!   weather-reader works the sky in a bad year (the rain dance pulls the next
//!   valley's rain), someone who knows the fire ward fights a house fire, a
//!   town that has a fever-sender sends the fever away, a court draws on the
//!   densest land within reach every year. Every working is a logged event
//!   with witnesses. Where a capable healer lives, fewer die.
//! * The traveller's degree: any mage nearby feels a working; what a peer reads
//!   is its scale against the land drawn for it. An ordinary witness sees a
//!   capable herbalist. A peer who reads what no mage they know could do tells
//!   their own, and word reaches a court: summons, an offer of marriage, envy,
//!   an attempt on the traveller's life. Each is a logged event.

use crate::events::*;
use crate::ids::*;
use crate::magic::{self, Args, Caster, Outcome};
use crate::mage::PLAYER;
use crate::mana::UNIT;
use crate::model::*;
use crate::purposes as P;
use crate::rng::Rng;
use crate::time::*;
use crate::world::World;

/// (key, name) of what a gifted person does with it.
pub const ROLES: [(&str, &str); 7] = [("none", "持て余している"), ("healer", "治し手"), ("weather", "天気読み"), ("guild", "組合の魔法使い"), ("court", "宮廷の魔法使い"), ("pupil", "見習い"), ("hedge", "まじない師")];
pub const R_NONE: u8 = 0;
pub const R_HEALER: u8 = 1;
pub const R_WEATHER: u8 = 2;
pub const R_GUILD: u8 = 3;
pub const R_COURT: u8 = 4;
pub const R_PUPIL: u8 = 5;
pub const R_HEDGE: u8 = 6;

pub fn role_name(r: u8) -> &'static str {
    ROLES.get(r as usize).map_or("", |x| x.1)
}

/// A working the world began with: who made it, and why.
pub struct Craft {
    pub name: &'static str,
    pub comp: (u8, u8, u8, u8, u8),
    /// Level of understanding it asks of whoever would learn it.
    pub level: u8,
    pub origin: &'static str,
}

use crate::magic::{D_DAY, D_INSTANT, D_SEASON, O_ADD, O_HOLD, O_KNOW, O_MOVE, O_REMOVE, Q_MATTER, S_THING, Q_FEVER, Q_FIRE, Q_GROUND, Q_GROWTH, Q_LIFE, Q_MANA, Q_WARMTH, Q_WATER, S_HOUSE, S_PERSON, S_PLACE};

pub const W_FEVER_SONG: u16 = 0;
pub const W_BREW: u16 = 1;
pub const W_RAIN_DANCE: u16 = 2;
pub const W_GREEN: u16 = 3;
pub const W_FIRE_WARD: u16 = 4;
pub const W_TIE: u16 = 5;
pub const W_SEND_FEVER: u16 = 6;
pub const W_FROST: u16 = 7;
pub const W_CALL_RAIN: u16 = 8;
pub const W_GATHER: u16 = 9;
pub const W_BREAK: u16 = 10;
// the small workings of villages: each made where and because someone needed it,
// and kept in the line that learned it (some in more than one shape, by region)
pub const W_BIRTH: [u16; 3] = [11, 12, 13];
pub const W_FOLD: [u16; 2] = [14, 15];
pub const W_WELL: u16 = 16;
pub const W_KEEP: u16 = 17;
pub const W_FIND: u16 = 18;
pub const W_BOUND: [u16; 2] = [19, 20];
pub const W_MEND: u16 = 21;

pub const CRAFT: [Craft; 22] = [
    Craft { name: "熱冷ましの歌", comp: (O_REMOVE, Q_WARMTH, S_PERSON, D_DAY, 1), level: 1, origin: "乳母が熱を出す子を抱いて歌った子守唄が、いつのまにか治し手の手わざになった。歌詞は土地ごとに違うが、息を吐く長さだけはどこでも同じだ。" },
    Craft { name: "家伝の煎じ", comp: (O_ADD, Q_LIFE, S_PERSON, D_INSTANT, 1), level: 2, origin: "七種の草を決まった順に鍋へ落とす。草の大半は香りづけで、芯は鍋に手をかざして数を数える間にある。どこの家の伝えかは、もう誰も知らない。" },
    Craft { name: "雨乞いの舞", comp: (O_MOVE, Q_WATER, S_PLACE, D_SEASON, 1), level: 2, origin: "隣の谷のほうへ三度頭を下げる舞。雨を呼ぶのではなく、隣の谷の雨を引く。最初に舞った祠守は、それを知っていたのかどうか。" },
    Craft { name: "青葉の祓い", comp: (O_ADD, Q_GROWTH, S_PLACE, D_SEASON, 1), level: 2, origin: "病んだ麦の穂を一本抜いて祠に供え、畦を素足で歩く。歩みの拍子が、土地の気を麦へ流す。" },
    Craft { name: "火伏せの印", comp: (O_REMOVE, Q_FIRE, S_HOUSE, D_INSTANT, 2), level: 2, origin: "港町を焼いた大火のあと、焼け出された瓦職人の娘が、火に『眠れ』と言い聞かせる形を考えた。印はその手の形を写したものだ。" },
    Craft { name: "命結び", comp: (O_ADD, Q_LIFE, S_PERSON, D_INSTANT, 2), level: 3, origin: "疫病の年に七人の子を亡くした薬師が、八人目の枕もとで、ほどけかけた糸を指先で探り当てた。町の組合は、これを教えるのに十年の奉公を求める。" },
    Craft { name: "熱送り", comp: (O_REMOVE, Q_FEVER, S_PLACE, D_INSTANT, 2), level: 3, origin: "流行り病で閉ざされた港町で、渡し守の女が病を小舟に乗せて沖へ送り出す形に編んだ。町は一度ごとに組合へ銀を払う。" },
    Craft { name: "霜除け", comp: (O_HOLD, Q_WARMTH, S_PLACE, D_DAY, 2), level: 2, origin: "遅霜で三年続けて芽をやられた村で、畑の真ん中に夜通し座っていた老人がいた。翌年から、その村の春の夜は少しだけ温い。" },
    Craft { name: "雨呼び", comp: (O_ADD, Q_WATER, S_PLACE, D_SEASON, 2), level: 3, origin: "隣の谷から盗むのでなく、気から雨そのものを編む。宮廷の魔法使いが、雨乞いの舞のせいで隣国と揉めたあとに編み直したものだという。" },
    Craft { name: "気寄せ", comp: (O_MOVE, Q_MANA, S_PLACE, D_INSTANT, 2), level: 3, origin: "宮廷が戦の備えに土地の気を石へ溜めるための術。汲まれた谷の者は、その年の実りでそれを知る。" },
    Craft { name: "地崩し", comp: (O_REMOVE, Q_GROUND, S_PLACE, D_INSTANT, 3), level: 4, origin: "坑道の落盤からただひとり生き残った坑夫が、坑主の館を崩すために編んだ。館は崩れた。坑夫たちの長屋も、同じ揺れで崩れた。宮廷はいまも、これを知る者を手放さない。" },
    Craft { name: "臍の緒結び", comp: (O_ADD, Q_LIFE, S_PERSON, D_INSTANT, 1), level: 1, origin: "辺境の開拓村で、産婆が三人続けて母親を亡くした冬に、臍の緒を結ぶ手つきのまま母親の側の糸も結んでみた。以来、この地方の産婆は結び目を二つ作る。" },
    Craft { name: "産屋の灯", comp: (O_ADD, Q_LIFE, S_PERSON, D_INSTANT, 1), level: 1, origin: "公国の川沿いの村々では、産屋に灯をひとつ置き、産婆がその炎越しに母親の息を数える。灯を絶やした晩に母親が死んだという話から始まった。" },
    Craft { name: "母子の糸", comp: (O_ADD, Q_LIFE, S_PERSON, D_INSTANT, 1), level: 1, origin: "王国の山あいでは、生まれる子の祖母が糸巻きを持って産屋に座る。産婆は難産になると糸を一本引き出し、母親の手首に巻く。糸そのものには何の力もないと、産婆たちは知っている。" },
    Craft { name: "群れ寄せの笛", comp: (O_ADD, Q_MATTER, S_THING, D_INSTANT, 1), level: 1, origin: "丘の羊飼いが、狼に散らされた群れを呼び戻すのに吹いた笛の節。春の子産みの前に吹くと、その年は子羊がよく立つ。" },
    Craft { name: "牛の背なで", comp: (O_ADD, Q_MATTER, S_THING, D_INSTANT, 1), level: 1, origin: "平らな土地の牛飼いの家に伝わる。疫病で牛を半分失った年、残った牛の背を毎朝なでて回った嫁がいた。その手順が残った。" },
    Craft { name: "水脈読み", comp: (O_KNOW, Q_WATER, S_PLACE, D_INSTANT, 1), level: 1, origin: "日照りの年ごとに井戸が涸れる村で、ハシバミの枝を持って畑を歩いた祠守がいた。枝はただの目印で、読んでいたのは地の下の水の気だった。" },
    Craft { name: "蔵の封じ", comp: (O_ADD, Q_MATTER, S_THING, D_INSTANT, 1), level: 1, origin: "冬のさなかに蔵の麦が芽を吹いて腐った年があった。粉屋の女房が、麦の気を秋のまま留めておく形を考えた。蔵の戸に指で印を描く。" },
    Craft { name: "失せ物の糸", comp: (O_KNOW, Q_MATTER, S_HOUSE, D_INSTANT, 1), level: 1, origin: "物をなくしてばかりいた鍛冶屋の祖父のために、孫娘が考えた。なくした者の手から、なくした物へ細い糸が伸びているのを見る。" },
    Craft { name: "境見", comp: (O_KNOW, Q_GROUND, S_PLACE, D_INSTANT, 1), level: 1, origin: "畦を勝手に動かした動かさないで血を見た村で、昔の杭がどこにあったか、土に残る踏み跡の気から読み取った祠守がいた。以来、境の争いには祠守が呼ばれる。" },
    Craft { name: "杭の声", comp: (O_KNOW, Q_GROUND, S_PLACE, D_INSTANT, 1), level: 1, origin: "王国の開墾地では、境の杭を打つときに祠守が名を吹きこむ。争いになると、杭に名を言わせる。最初に杭を打った開拓者たちが、互いを信じなかった名残りだという。" },
    Craft { name: "刃継ぎ", comp: (O_ADD, Q_MATTER, S_THING, D_INSTANT, 1), level: 1, origin: "鍛冶屋のない村で、欠けた鎌を町まで持っていく暇のない刈り入れどきに、治し手が骨を継ぐ要領で刃を継いだ。継ぎ目は一年もつ。" },
];

/// The small workings a practitioner of this place learned where they grew up:
/// the shape of a working follows the region it was made in, and the work of
/// the place (herds on hills and plains, wells where the land is dry).
fn local_known(w: &World, s: SettleId, role: u8) -> Vec<u16> {
    let st = w.s(s);
    let c = (st.culture as usize).min(2);
    let herding = st.residents.iter().any(|&r| w.p(r).occupation == Occupation::Herder);
    let smith = st.residents.iter().any(|&r| w.p(r).occupation == Occupation::Smith);
    let mut v = Vec::new();
    match role {
        R_HEALER => {
            v.push(W_BIRTH[c]);
            if !smith || st.kind != SettleKind::Town {
                v.push(W_MEND);
            }
        }
        R_WEATHER => {
            v.push(W_BOUND[if c == 2 { 1 } else { 0 }]);
            if !matches!(st.terrain, Terrain::Coast | Terrain::River) {
                v.push(W_WELL);
            }
            // one who reads the year for the fields reads it for the flock and the barn too
            if herding {
                v.push(W_FOLD[if matches!(st.terrain, Terrain::Hill | Terrain::Mountain) { 0 } else { 1 }]);
            }
            v.push(W_KEEP);
        }
        R_HEDGE => {
            v.extend([W_FIND, W_KEEP]);
            if herding {
                v.push(W_FOLD[if matches!(st.terrain, Terrain::Hill | Terrain::Mountain) { 0 } else { 1 }]);
            }
            if !smith {
                v.push(W_MEND);
            }
        }
        R_GUILD => v.extend([W_KEEP, W_FIND, W_BIRTH[c]]),
        _ => {}
    }
    v
}

/// Practitioners of a place know its small workings.
fn add_local(w: &mut World, s: SettleId) {
    let rs = w.s(s).residents.clone();
    for p in rs {
        let Some(role) = gift(w, p).map(|g| g.role) else { continue };
        for k in local_known(w, s, role) {
            let g = w.pm(p).gift.as_mut().unwrap();
            if !g.known.contains(&k) {
                g.known.push(k);
            }
        }
    }
}

/// What each role knows at the founding.
fn first_known(role: u8) -> Vec<u16> {
    match role {
        R_HEALER => vec![W_FEVER_SONG, W_BREW],
        R_WEATHER => vec![W_RAIN_DANCE, W_GREEN, W_FROST],
        R_GUILD => vec![W_FEVER_SONG, W_BREW, W_FIRE_WARD, W_TIE, W_SEND_FEVER],
        R_COURT => vec![W_TIE, W_SEND_FEVER, W_CALL_RAIN, W_GATHER, W_BREAK, W_FIRE_WARD],
        R_HEDGE => vec![W_FIRE_WARD, W_FROST],
        _ => Vec::new(),
    }
}

/// The world's workings at the start.
pub fn first_workings() -> Vec<Working> {
    CRAFT.iter().enumerate().map(|(i, c)| Working { name: c.name.to_string(), comp: Comp::new(c.comp.0, c.comp.1, c.comp.2, c.comp.3, c.comp.4), craft: i as i32, event: EventId::NONE, by: PersonId::NONE, lost: 0 }).collect()
}

pub fn level_needed(w: &World, k: u16) -> u8 {
    let wk = &w.workings[k as usize];
    if wk.craft >= 0 {
        CRAFT[wk.craft as usize].level
    } else {
        magic::needs(&wk.comp, 0).iter().filter(|x| x.0 != magic::T_PRECISION).map(|x| x.1).max().unwrap_or(2)
    }
}

// ----- talent ----------------------------------------------------------------------------------------

/// The talent and perception of someone with no record (most people): small, from their own draw.
fn common(w: &World, p: PersonId) -> (i32, i32) {
    let mut rng = Rng::keyed(w.seed, p.0 as u64, 1, P::TALENT);
    (rng.bell(30, 12).clamp(0, 54), rng.bell(22, 10).clamp(0, 44))
}

pub fn talent_of(w: &World, p: PersonId) -> (i32, i32) {
    if p.is_none() || p.ix() >= w.persons.len() {
        return (30, 22);
    }
    match w.p(p).gift.as_deref() {
        Some(g) => (g.talent as i32, g.sight as i32),
        None => common(w, p),
    }
}

/// The vessel a talent grows to when trained from childhood (hundredths of a unit).
pub fn potential(talent: u8) -> i32 {
    const T: [(i32, i32); 8] = [(0, 1), (40, 10), (55, 50), (65, 150), (75, 500), (85, 3_000), (93, 10_000), (100, 100_000)];
    let t = talent.min(100) as i32;
    for win in T.windows(2) {
        let ((t0, v0), (t1, v1)) = (win[0], win[1]);
        if t <= t1 {
            return v0 + (v1 - v0) * (t - t0) / (t1 - t0).max(1);
        }
    }
    100_000
}

/// At birth (or arrival): the inborn gift, from the parents and chance.
pub fn endow(w: &mut World, p: PersonId) {
    let x = w.p(p);
    let (mother, father, born_in) = (x.mother, x.father, x.born_in);
    let mut rng = Rng::keyed(w.seed, p.0 as u64, 0, P::TALENT);
    let parents = [mother, father].iter().filter(|q| q.is_some()).count();
    let (t, s) = if parents == 0 {
        (rng.bell(30, 14), rng.bell(22, 12))
    } else {
        let (tm, sm) = talent_of(w, mother);
        let (tf, sf) = talent_of(w, father);
        let (pt, ps) = if parents == 2 { ((tm + tf) / 2, (sm + sf) / 2) } else if mother.is_some() { (tm, sm) } else { (tf, sf) };
        (pt * 6 / 10 + 12 + rng.bell(0, 13), ps * 6 / 10 + 9 + rng.bell(0, 11))
    };
    // children born where the land is dense sense it more often
    let place = if born_in.is_some() { born_in } else { w.p(p).home };
    let s = s + [0, 0, 8, 14][w.s(place).land.min(3) as usize];
    let (t, s) = (t.clamp(0, 100) as u8, s.clamp(0, 100) as u8);
    if t >= 52 || s >= 42 {
        let v = potential(t) / 10;
        w.pm(p).gift = Some(Box::new(Gift { talent: t, sight: s, vessel: v.max(1), mana: v.max(1), understanding: 0, role: R_NONE, master: PersonId::NONE, trained: 0, known: Vec::new() }));
    }
}

/// Make someone a practitioner of a role (founders, or a court seat filled from beyond).
pub fn make_practitioner(w: &mut World, p: PersonId, role: u8, talent: u8, years: i32) {
    let day = w.day;
    let mut rng = Rng::keyed(w.seed, p.0 as u64, 7, P::TALENT);
    let sight = w.p(p).gift.as_deref().map_or(rng.bell(40, 12), |g| g.sight as i32).max(match role {
        R_COURT => 55,
        R_GUILD => 45,
        _ => 25,
    }) as u8;
    let talent = w.p(p).gift.as_deref().map_or(talent, |g| g.talent.max(talent));
    let pot = potential(talent);
    let und = (years.clamp(0, 60) * (300 + talent as i32 * 3)).min(cap_points(talent) as i32 + 600) as u16;
    let known = first_known(role);
    w.pm(p).gift = Some(Box::new(Gift { talent, sight, vessel: pot, mana: pot, understanding: und, role, master: PersonId::NONE, trained: day - years * DAYS_PER_YEAR, known }));
}

/// The understanding a talent carries easily (growth slows past it).
fn cap_points(talent: u8) -> u16 {
    ((talent as i32 - 30).max(0) * 80) as u16
}

/// Seed the founders' practitioners: each village's healer and keeper, the
/// town guild, the court. (Called once, after the founding.)
pub fn seed_founders(w: &mut World) {
    w.workings = first_workings();
    for i in 0..w.settlements.len() {
        let s = SettleId::from_ix(i);
        let rs = w.s(s).residents.clone();
        let mut rng = Rng::keyed(w.seed, i as u64, 3, P::TALENT);
        let town = w.s(s).kind == SettleKind::Town;
        let capital = w.realms.iter().any(|r| r.capital == s);
        let mut guild = 0;
        let mut court = false;
        if w.s(s).culture == crate::folk::ELF_CULTURE {
            // the elves: many of them practise, and have for centuries
            let mut n = 0;
            for p in rs {
                let stage = w.p(p).age_on(w.day);
                if stage < 18 || !(w.p(p).gift.is_some() || rng.permille(300)) {
                    continue;
                }
                let years = (w.p(p).years_on(w.day) - 40).max(0);
                let role = [R_HEALER, R_WEATHER, R_HEALER, R_HEDGE, R_WEATHER][n % 5];
                make_practitioner(w, p, role, rng.range(68, 86) as u8, years);
                if let Some(g) = w.pm(p).gift.as_mut() {
                    g.known.extend([W_FIRE_WARD, W_FROST, W_TIE].iter().copied().filter(|k| !first_known(role).contains(k)));
                    if role == R_HEALER {
                        g.known.push(W_TIE);
                        g.known.dedup();
                    }
                }
                n += 1;
            }
            continue;
        }
        for p in rs {
            let age = w.p(p).age_on(w.day);
            let years = (age - 18).max(0);
            match w.p(p).occupation {
                Occupation::Healer if !town || guild >= 2 => make_practitioner(w, p, R_HEALER, rng.range(58, 70) as u8, years),
                Occupation::Healer => {
                    make_practitioner(w, p, R_GUILD, rng.range(72, 82) as u8, years);
                    guild += 1;
                }
                Occupation::ShrineKeeper if !w.s(s).residents.iter().any(|&q| gift(w, q).map_or(false, |g| g.role == R_WEATHER)) && rng.permille(if town { 400 } else { 750 }) => make_practitioner(w, p, R_WEATHER, rng.range(55, 68) as u8, years),
                Occupation::Clerk if capital && !court && age >= 35 => {
                    make_practitioner(w, p, R_COURT, rng.range(84, 90) as u8, years);
                    court = true;
                }
                _ => {}
            }
        }
        add_local(w, s);
    }
    // every known working has a knower
    for k in 0..w.workings.len() {
        if !knowers(w, k as u16).is_empty() {
            continue;
        }
        let r = w.realms.first().map(|r| r.capital).unwrap_or(SettleId(0));
        if let Some(&p) = w.s(r).residents.iter().find(|&&q| w.p(q).gift.as_deref().map_or(false, |g| g.role == R_COURT || g.role == R_GUILD)) {
            w.pm(p).gift.as_mut().unwrap().known.push(k as u16);
        }
    }
}

pub fn gift(w: &World, p: PersonId) -> Option<&Gift> {
    if p.is_none() || p.ix() >= w.persons.len() {
        return None;
    }
    w.p(p).gift.as_deref()
}

/// Practising (not a pupil, not idle).
pub fn practises(w: &World, p: PersonId) -> bool {
    gift(w, p).map_or(false, |g| matches!(g.role, R_HEALER | R_WEATHER | R_GUILD | R_COURT | R_HEDGE)) && w.present(p)
}

pub fn knows(w: &World, p: PersonId, k: u16) -> bool {
    gift(w, p).map_or(false, |g| g.known.contains(&k))
}

/// Everyone living who knows a working (ascending ids).
pub fn knowers(w: &World, k: u16) -> Vec<PersonId> {
    let mut v: Vec<PersonId> = w.settlements.iter().flat_map(|s| s.residents.iter().copied()).filter(|&p| knows(w, p, k)).collect();
    v.sort();
    v
}

/// The healer of a place: who practises a healing working there, the most capable first.
pub fn healer_of(w: &World, s: SettleId) -> Option<PersonId> {
    w.s(s).residents.iter().copied().filter(|&p| practises(w, p) && (knows(w, p, W_BREW) || knows(w, p, W_TIE) || knows(w, p, W_FEVER_SONG)) && w.p(p).health.is_up()).max_by_key(|&p| (gift(w, p).map_or(false, |g| g.role == R_HEALER), knows(w, p, W_TIE), gift(w, p).map_or(0, |g| g.understanding), std::cmp::Reverse(p)))
}

/// The people of a place who practise, for the scene view.
pub fn practitioners(w: &World, s: SettleId) -> Vec<PersonId> {
    w.s(s).residents.iter().copied().filter(|&p| practises(w, p) || gift(w, p).map_or(false, |g| g.role == R_PUPIL)).collect()
}

// ----- casting -----------------------------------------------------------------------------------------

/// What an ordinary mage's working came to.
pub struct NpcCast {
    pub event: EventId,
    pub outcome: Outcome,
    pub land: i32,
}

/// An ordinary mage works a working they know, at a place, for a reason.
/// The same interpreter and the same laws as the player's; the result is
/// what happened. They do not attempt what they know they cannot pay for.
pub fn npc_cast(w: &mut World, who: PersonId, k: u16, here: SettleId, target: PersonId, why: EventId) -> Option<NpcCast> {
    let wk = w.workings.get(k as usize)?.clone();
    let c = wk.comp;
    let a = Args { target, ..Args::default() };
    if c.person_level() && target.is_none() {
        return None;
    }
    let e = magic::effects_at(w, here, &c, &a).ok()?;
    if e.beyond.is_some() {
        return None;
    }
    let caster = Caster::Npc(who);
    let law = magic::law_at(w, here).clone();
    let cost = magic::cost_for(w, caster, here, &law, &c, &e);
    // they know their own vessel and the land they stand on
    let land_avail: i32 = magic::places_at(w, here, c.scope).iter().map(|&s| if magic::level_of(w, caster, Q_MANA) == 0 { 0 } else { (w.s(s).mana.max(0) as i64 * law.draw as i64 / 1000 * (5 + magic::level_of(w, caster, Q_MANA) as i64) / 10) as i32 }).sum();
    let mine = magic::mana_of(w, caster);
    if (mine as i64 + land_avail as i64) < cost as i64 {
        return None;
    }
    // the true cause, as for anyone
    let mut outcome = Outcome::Took;
    if !magic::law_gripped(&law, c.quantity) {
        outcome = Outcome::Dispersed;
    } else {
        for (t, need) in magic::needs(&c, 0) {
            if magic::level_of(w, caster, t) < need.min(5) {
                outcome = if t == magic::T_PRECISION { Outcome::Spilled } else { Outcome::Collapsed };
                if outcome == Outcome::Collapsed {
                    break;
                }
            }
        }
    }
    let spend = if outcome == Outcome::Collapsed { cost / 2 } else { cost };
    let self_part = spend.min(mine);
    let mut land_left = spend - self_part;
    let mut land = 0;
    for s in magic::places_at(w, here, c.scope) {
        if land_left <= 0 {
            break;
        }
        let t = land_left.min(w.s(s).mana.max(0));
        w.sm(s).mana -= t;
        land += t;
        land_left -= t;
    }
    magic::set_mana_of(w, caster, mine - self_part);
    let mut rng = Rng::keyed(w.seed, who.0 as u64, w.day as i64, P::NPC_WORK);
    let mut spilled = PersonId::NONE;
    if outcome == Outcome::Spilled {
        let others: Vec<PersonId> = w.s(here).residents.iter().copied().filter(|&r| r != target && r != who && w.present(r)).collect();
        if let Some(&o) = rng.pick(&others) {
            spilled = o;
        }
    }
    // who saw: the house it was for, a neighbour or two; a place-wide working, whoever was about
    let mut wit: Vec<PersonId> = Vec::new();
    if target.is_some() && w.present(target) {
        for &m in &w.h(w.p(target).household).members {
            if m != who && w.present(m) && w.p(m).age_on(w.day) >= 6 && wit.len() < 4 {
                wit.push(m);
            }
        }
    }
    if !c.person_level() {
        let rs = w.s(here).residents.clone();
        for _ in 0..12 {
            if wit.len() >= 5 || rs.is_empty() {
                break;
            }
            let q = rs[rng.below(rs.len() as u32) as usize];
            if q != who && w.present(q) && w.p(q).age_on(w.day) >= 8 && !wit.contains(&q) {
                wit.push(q);
            }
        }
    }
    let sig = match (outcome, c.person_level()) {
        (Outcome::Took, false) => 2,
        (Outcome::Took, true) => 1,
        (_, false) => 1,
        _ => 0,
    };
    let mut ev = w.ev(EventKind::Working, here).actor(who).patient(target).third(spilled).a(c.pack() | ((k as i32).min(255) << 23)).b(outcome as i32 | ((land / UNIT).min(1 << 20)) << 3).sig(sig).reason(Reason::Magic);
    if why.is_some() {
        ev = ev.cause(why);
    }
    ev.witnesses = wit;
    let id = w.commit(ev);
    match outcome {
        Outcome::Took => magic::apply_by(w, caster, id, &c, &e),
        Outcome::Spilled if spilled.is_some() => {
            let c2 = Comp { power: 1, scope: S_PERSON.max(c.scope.min(S_HOUSE)), ..c };
            if let Ok(e2) = magic::effects_at(w, here, &c2, &Args { target: spilled, ..Args::default() }) {
                if e2.beyond.is_none() && !e2.harm {
                    magic::apply_by(w, caster, id, &c2, &e2);
                }
            }
        }
        _ => {}
    }
    // a mage nearby who can read it may take it in
    watched(w, id, who, k, here);
    Some(NpcCast { event: id, outcome, land })
}

/// Someone gifted who felt a working done near them may learn it by watching,
/// if they can read it and do not know it yet.
fn watched(w: &mut World, ev: EventId, by: PersonId, k: u16, here: SettleId) {
    let rs: Vec<PersonId> = w.s(here).residents.iter().copied().filter(|&r| r != by && w.present(r) && gift(w, r).map_or(false, |g| g.sight >= 50 && !g.known.contains(&k) && g.role != R_NONE)).collect();
    let need = level_needed(w, k);
    for r in rs {
        let g = gift(w, r).unwrap();
        if (g.understanding / 1000) as u8 + 1 < need {
            continue;
        }
        let mut rng = Rng::keyed(w.seed, r.0 as u64, w.day as i64, P::STEAL);
        if rng.permille(g.sight as u32 * 3) {
            learn(w, r, k, by, 1, ev);
        }
    }
}

fn learn(w: &mut World, who: PersonId, k: u16, from: PersonId, how: i32, cause: EventId) {
    if knows(w, who, k) {
        return;
    }
    if let Some(g) = w.pm(who).gift.as_mut() {
        g.known.push(k);
    }
    let home = w.p(who).home;
    let mut ev = w.ev(EventKind::Learned, home).actor(who).patient(from).a(k as i32).b(how).sig(if how == 0 { 1 } else { 2 }).reason(Reason::Magic);
    if cause.is_some() {
        ev = ev.cause(cause);
    }
    ev.witnesses = Vec::new();
    w.commit(ev);
    if w.workings[k as usize].lost != 0 {
        w.workings[k as usize].lost = 0;
    }
}

// ----- reasons to cast -----------------------------------------------------------------------------------

/// Someone fell ill: the place's healer goes to them if it is grave.
pub fn on_illness(w: &mut World, sick: PersonId, onset: EventId) {
    let Health::Ill { severity, outcome, .. } = w.p(sick).health else { return };
    if severity < 2 {
        return;
    }
    let home = w.p(sick).home;
    let Some(h) = healer_of(w, home).filter(|&h| h != sick) else { return };
    let g = gift(w, h).unwrap();
    // they are sent for when it looks grave (and one who can feel the thread fraying knows when it is)
    if severity < 3 && !(outcome == crate::model::Outcome::Die && g.sight >= 30) {
        return;
    }
    // a healer who can feel the thread coming undone reaches for the stronger working, if they have it
    let grave = outcome == crate::model::Outcome::Die && g.sight >= 30 || severity >= 3;
    let order: [u16; 3] = if grave { [W_TIE, W_BREW, W_FEVER_SONG] } else { [W_BREW, W_FEVER_SONG, W_TIE] };
    for k in order {
        if knows(w, h, k) && npc_cast(w, h, k, home, sick, onset).is_some() {
            return;
        }
    }
}

/// This year's bad sky shows itself: the weather-reader works it.
pub fn on_weather(w: &mut World, s: SettleId, ev: EventId) {
    let weather = w.s(s).weather;
    let wanted: &[u16] = match weather {
        Weather::Drought => &[W_CALL_RAIN, W_RAIN_DANCE],
        Weather::Frost => &[W_FROST, W_GREEN],
        Weather::Blight | Weather::Hail | Weather::Poor => &[W_GREEN],
        _ => return,
    };
    // in a dry year, one who reads water finds where a new well will reach it
    if weather == Weather::Drought {
        let dowser = w.s(s).residents.iter().copied().find(|&p| practises(w, p) && w.p(p).health.is_up() && knows(w, p, W_WELL));
        if let Some(p) = dowser {
            if let Some(c) = npc_cast(w, p, W_WELL, s, PersonId::NONE, ev).filter(|c| c.outcome == Outcome::Took) {
                let n = w.s(s).residents.len() as i32;
                w.sm(s).food += n * 2;
                let _ = c;
            }
        }
    }
    let mut cands: Vec<PersonId> = w.s(s).residents.iter().copied().filter(|&p| practises(w, p) && w.p(p).health.is_up() && wanted.iter().any(|&k| knows(w, p, k))).collect();
    cands.sort_by_key(|&p| (std::cmp::Reverse(gift(w, p).map_or(0, |g| (g.role == R_WEATHER) as u16 * 10_000 + g.understanding)), p));
    if let Some(&p) = cands.first() {
        for &k in wanted {
            if knows(w, p, k) && npc_cast(w, p, k, s, PersonId::NONE, ev).is_some() {
                return;
            }
        }
    }
}

/// A house is burning: whoever here knows the fire ward goes to it.
pub fn on_fire(w: &mut World, s: SettleId, fire: EventId) {
    let head = w.log.events[fire.ix()].actor;
    if head.is_none() || !w.present(head) {
        return;
    }
    let cands: Vec<PersonId> = w.s(s).residents.iter().copied().filter(|&p| knows(w, p, W_FIRE_WARD) && w.p(p).health.is_up() && practises(w, p)).collect();
    if let Some(&p) = cands.first() {
        // put out in time, the house still stands
        if npc_cast(w, p, W_FIRE_WARD, s, head, fire).map_or(false, |c| c.outcome == Outcome::Took) {
            let h = HouseId(w.log.events[fire.ix()].b as u32);
            if h.ix() < w.households.len() {
                w.hm(h).burnt = 0;
            }
        }
    }
}

// ----- the week of a gifted person ------------------------------------------------------------------------

/// Once a day, for the places whose week it is: the gifted fill, grow, take
/// pupils, teach, take up their roles; a town sends a fever away; a court
/// draws its yearly share; workings no one knows any more are lost; and what
/// courts make of the traveller moves on.
pub fn daily(w: &mut World) {
    let day = w.day;
    if w.workings.is_empty() {
        return;
    }
    for i in 0..w.settlements.len() {
        if (day + i as i32) % 30 == 0 {
            month(w, SettleId::from_ix(i));
        }
        if (day + i as i32) % 6 == 0 && w.settlements[i].plague_until >= day {
            send_fever(w, SettleId::from_ix(i));
        }
    }
    if day_of_year(day) == 7 {
        losses(w);
    }
    if day_of_year(day) == 100 {
        court_draws(w);
    }
    if !w.player.pursuits.is_empty() || !w.player.tellings.is_empty() {
        crate::court::daily(w);
    }
}

fn month(w: &mut World, s: SettleId) {
    let day = w.day;
    let refill = crate::mana::refill_factor(w, s);
    let rs: Vec<PersonId> = w.s(s).residents.iter().copied().filter(|&p| w.p(p).gift.is_some()).collect();
    for p in rs {
        let age = w.p(p).age_on(day);
        let stage = crate::folk::stage_age(w.p(p), day);
        let occ = w.p(p).occupation;
        let g = w.pm(p).gift.as_mut().unwrap();
        // the vessel fills (a week's worth)
        if g.mana < g.vessel {
            g.mana = (g.mana as i64 + g.vessel as i64 * crate::mana::VESSEL_DAILY as i64 * 30 / 1000 * refill as i64 / 1000).min(g.vessel as i64) as i32;
        }
        // training grows the vessel: fully when it began in childhood
        if g.trained != 0 {
            let began = (g.trained - w.persons[p.ix()].born) / DAYS_PER_YEAR;
            let began_stage = if w.persons[p.ix()].folk == 0 { began } else { began * 2 / 5 };
            let pct = if began_stage <= 14 { 100 } else if began_stage <= 20 { 75 } else { 50 };
            let g = w.pm(p).gift.as_mut().unwrap();
            let target = potential(g.talent) * pct / 100;
            if g.vessel < target {
                g.vessel += ((target - g.vessel) / 12).max(1);
            }
            // understanding grows with practice (slower past what the talent carries)
            if g.role != R_NONE {
                let cap = cap_points(g.talent);
                let gain = if g.understanding < cap { 20 + g.talent as u16 / 5 } else { 1 };
                g.understanding = (g.understanding + gain).min(5_999);
            }
        }
        let g = w.p(p).gift.as_deref().unwrap();
        let role = g.role;
        let talent = g.talent;
        // a gifted child is taken as a pupil
        if role == R_NONE && (8..=16).contains(&stage) && talent >= 60 && room_for_more(w, s) {
            take_pupil(w, p, s);
            continue;
        }
        // a grown pupil takes up the work
        if role == R_PUPIL && stage >= 18 && day - g.trained >= 5 * DAYS_PER_YEAR {
            let r = settle_role(w, p, s, occ);
            w.pm(p).gift.as_mut().unwrap().role = r;
            // the place's own small workings, learned from the neighbours who use them
            for k in local_known(w, s, r).into_iter().take(1) {
                let g = w.pm(p).gift.as_mut().unwrap();
                if !g.known.contains(&k) {
                    g.known.push(k);
                }
            }
            continue;
        }
        // a gifted adult who took up the healer's or the keeper's trade practises it
        if role == R_NONE && age >= 18 && matches!(occ, Occupation::Healer | Occupation::ShrineKeeper) {
            let readers = w.s(s).residents.iter().filter(|&&q| gift(w, q).map_or(false, |g| g.role == R_WEATHER)).count();
            let g = w.pm(p).gift.as_mut().unwrap();
            g.role = if occ == Occupation::Healer { R_HEALER } else if readers < 2 { R_WEATHER } else { R_HEDGE };
            g.trained = day;
            let known = first_known(g.role);
            for k in known.into_iter().take(1) {
                if !g.known.contains(&k) {
                    g.known.push(k);
                }
            }
            let r = g.role;
            for k in local_known(w, s, r).into_iter().take(1) {
                let g = w.pm(p).gift.as_mut().unwrap();
                if !g.known.contains(&k) {
                    g.known.push(k);
                }
            }
            continue;
        }
        // a master teaches, about once a year
        // a master teaches, about once a year — a pupil, and a journeyman still near their master
        let master = w.p(p).gift.as_deref().map_or(PersonId::NONE, |g| g.master);
        if (role == R_PUPIL || master.is_some()) && (day / 30 + p.0 as i32) % 12 == 0 {
            teach(w, p);
        }
    }
    crate::presence::monthly(w, s);
    if w.s(s).culture == crate::folk::ELF_CULTURE {
        crate::elves::monthly(w, s);
    } else {
        village_work(w, s);
    }
}

/// The small work of a place's practitioners, when it is called for: a birth
/// going wrong, the flock's lambing, the stores after harvest, a broken blade
/// where there is no smith, something lost.
fn village_work(w: &mut World, s: SettleId) {
    let day = w.day;
    let mo = Date::from_day(day).month;
    let mut rng = Rng::keyed(w.seed, s.0 as u64, day as i64, P::CRAFT_WORK);
    let pr: Vec<PersonId> = w.s(s).residents.iter().copied().filter(|&p| practises(w, p) && w.p(p).health.is_up()).collect();
    let knower = |w: &World, ks: &[u16], not: PersonId| -> Option<(PersonId, u16)> { pr.iter().filter(|&&p| p != not).find_map(|&p| ks.iter().copied().find(|&k| knows(w, p, k)).map(|k| (p, k))) };
    let heads: Vec<PersonId> = w.s(s).households.iter().copied().filter(|&h| w.h(h).dissolved.is_none() && w.present(w.h(h).head)).map(|h| w.h(h).head).collect();
    // a birth that will go badly, near its time: the midwife is sent for
    let mothers: Vec<(PersonId, EventId)> = w.s(s).residents.iter().copied().filter_map(|m| w.p(m).pregnancy.filter(|pg| pg.fatal && pg.due >= day && pg.due - day <= 30).map(|pg| (m, pg.conceived))).collect();
    for (m, why) in mothers {
        if let Some((p, k)) = knower(w, &W_BIRTH, m) {
            npc_cast(w, p, k, s, m, why);
        }
    }
    // the lambing and calving of spring, in houses that keep herds
    if (2..=4).contains(&mo) && rng.permille(400) {
        let herders: Vec<PersonId> = heads.iter().copied().filter(|&h| w.p(h).occupation == Occupation::Herder).collect();
        if let Some(&h) = rng.pick(&herders) {
            if let Some((p, k)) = knower(w, &W_FOLD, h) {
                if rng.permille(500) {
                    npc_cast(w, p, k, s, h, EventId::NONE);
                }
            }
        }
    }
    // the stores, sealed after the harvest against the damp
    if (8..=10).contains(&mo) && rng.permille(150) {
        if let Some(&h) = rng.pick(&heads) {
            if let Some((p, k)) = knower(w, &[W_KEEP], h) {
                npc_cast(w, p, k, s, h, EventId::NONE);
            }
        }
    }
    // a blade broken at sowing or harvest, and no smith nearer than the town
    // (or the smith has more blades than days at harvest)
    if matches!(mo, 3 | 4 | 7 | 8) && rng.permille(300) && (!w.s(s).residents.iter().any(|&r| w.p(r).occupation == Occupation::Smith) || mo >= 7 && rng.permille(300)) {
        let farmers: Vec<PersonId> = heads.iter().copied().filter(|&h| w.p(h).occupation == Occupation::Farmer).collect();
        if let Some(&h) = rng.pick(&farmers) {
            if let Some((p, k)) = knower(w, &[W_MEND], h) {
                npc_cast(w, p, k, s, h, EventId::NONE);
            }
        }
    }
    // something mislaid
    if rng.permille(50) {
        let adults: Vec<PersonId> = w.s(s).residents.iter().copied().filter(|&r| w.present(r) && w.p(r).age_on(day) >= 10).collect();
        if let Some(&who) = rng.pick(&adults) {
            let item = rng.below(MISLAID.len() as u32) as i32;
            let mut ev = w.ev(EventKind::Mislaid, s).actor(who).a(item).b(0).sig(1).reason(Reason::Chance);
            ev.witnesses = w.h(w.p(who).household).members.iter().copied().filter(|&m| m != who && w.present(m)).take(3).collect();
            let lost = w.commit(ev);
            let found = knower(w, &[W_FIND], who).and_then(|(p, k)| npc_cast(w, p, k, s, who, lost).filter(|c| c.outcome == Outcome::Took).map(|c| (p, c.event)));
            match found {
                Some((p, cast)) => {
                    let mut ev = w.ev(EventKind::Mislaid, s).actor(who).third(p).a(item).b(1).sig(1).reason(Reason::Magic).cause(cast);
                    ev.witnesses = Vec::new();
                    w.commit(ev);
                }
                None => {
                    // not found: what it was worth is gone
                    if MISLAID[item as usize].1 > 0 {
                        let h = w.p(who).household;
                        let by = MISLAID[item as usize].1.min(w.h(h).wealth);
                        w.hm(h).wealth -= by;
                    }
                }
            }
        }
    }
}

/// Things people lose, and what losing them costs the house.
pub const MISLAID: [(&str, i32); 8] = [("納屋の鍵", 0), ("母親の形見の櫛", 0), ("鎌", 1), ("山羊", 2), ("銀貨の入った巾着", 3), ("嫁入りの指輪", 2), ("仔牛", 3), ("祖父の煙管", 0)];

/// A quarrel over a boundary or water, in a place where someone can read the ground.
pub fn on_quarrel(w: &mut World, q: EventId) {
    let ev = w.log.events[q.ix()].clone();
    let ks: Vec<u16> = match ev.a {
        1 => W_BOUND.to_vec(),
        0 => vec![W_WELL],
        _ => return,
    };
    let s = ev.place;
    let who = w.s(s).residents.iter().copied().filter(|&p| p != ev.actor && p != ev.patient && practises(w, p) && w.p(p).health.is_up()).find_map(|p| ks.iter().copied().find(|&k| knows(w, p, k)).map(|k| (p, k)));
    let Some((p, k)) = who else { return };
    let mut rng = Rng::keyed(w.seed, q.0 as u64, w.day as i64, P::CRAFT_WORK + 1);
    // they are asked when it has gone far enough; and what the ground says settles it, mostly
    if !rng.permille(450) {
        return;
    }
    if let Some(c) = npc_cast(w, p, k, s, PersonId::NONE, q).filter(|c| c.outcome == Outcome::Took) {
        if rng.permille(700) {
            let ev2 = w.ev(EventKind::Reconciled, s).actor(ev.actor).patient(ev.patient).third(p).a(0).sig(1).cause(c.event).reason(Reason::Magic);
            w.commit(ev2);
        }
    }
}

/// Something lost, and maybe found.
pub fn mislaid_line(w: &World, ev: &Event, at: &str) -> String {
    let day = ev.day;
    let who = crate::narrate::person_ref(w, ev.actor, crate::narrate::RefStyle::Trade, day);
    let what = MISLAID.get(ev.a.max(0) as usize).map_or("物", |m| m.0);
    match ev.b {
        1 if ev.third.is_some() && ev.third.ix() < w.persons.len() => format!("{at}{}が「失せ物の糸」をたどり、{who}がなくした{what}を見つけ出した。", crate::narrate::person_ref(w, ev.third, crate::narrate::RefStyle::Trade, day)),
        1 => format!("{at}{who}がなくした{what}が見つかった。"),
        _ => format!("{at}{who}が{what}をなくした。"),
    }
}

/// A fever in a place where someone can send it away.
fn send_fever(w: &mut World, s: SettleId) {
    let day = w.day;
    if w.s(s).plague_event.is_some() {
        let fever = w.s(s).plague_event;
        let began = w.log.events[fever.ix()].day;
        if day - began >= 6 && !w.log.at(s).iter().rev().take_while(|&&e| w.log.events[e.ix()].day >= began).any(|&e| w.log.events[e.ix()].kind == EventKind::Working && (w.log.events[e.ix()].a >> 23) as u16 == W_SEND_FEVER) {
            let cands: Vec<PersonId> = w.s(s).residents.iter().copied().filter(|&p| knows(w, p, W_SEND_FEVER) && practises(w, p) && w.p(p).health.is_up()).collect();
            // the town pays the guild for it, if it can; a village rarely has anyone who can
            if let Some(&p) = cands.first() {
                if Rng::keyed(w.seed, s.0 as u64, day as i64, P::NPC_WORK).permille(450) {
                    npc_cast(w, p, W_SEND_FEVER, s, PersonId::NONE, fever);
                }
            }
        }
    }
}

/// A place keeps as many practitioners as it has work for.
fn room_for_more(w: &World, s: SettleId) -> bool {
    let cap = match w.s(s).kind {
        SettleKind::Town => 9,
        SettleKind::Village => 4,
        SettleKind::Hamlet => if w.s(s).culture == crate::folk::ELF_CULTURE { 12 } else { 2 },
    };
    practitioners(w, s).len() < cap
}

fn settle_role(w: &World, p: PersonId, s: SettleId, occ: Occupation) -> u8 {
    if w.s(s).kind == SettleKind::Town {
        let guild = w.s(s).residents.iter().filter(|&&q| gift(w, q).map_or(false, |g| g.role == R_GUILD)).count();
        return if guild < 6 { R_GUILD } else { R_HEDGE };
    }
    match occ {
        Occupation::Healer => R_HEALER,
        Occupation::ShrineKeeper => R_WEATHER,
        _ => {
            let has_reader = w.s(s).residents.iter().filter(|&&q| q != p && gift(w, q).map_or(false, |g| g.role == R_WEATHER)).count() >= 1;
            if has_reader {
                R_HEDGE
            } else {
                R_WEATHER
            }
        }
    }
}

fn take_pupil(w: &mut World, child: PersonId, s: SettleId) {
    let day = w.day;
    let masters: Vec<PersonId> = w.s(s).residents.iter().copied().filter(|&m| practises(w, m) && w.p(m).health.is_up() && m != child).collect();
    let free = |m: PersonId| !w.s(s).residents.iter().any(|&q| gift(w, q).map_or(false, |g| g.role == R_PUPIL && g.master == m));
    let Some(m) = masters.iter().copied().filter(|&m| free(m)).max_by_key(|&m| (gift(w, m).map_or(0, |g| g.understanding), std::cmp::Reverse(m))) else { return };
    {
        let g = w.pm(child).gift.as_mut().unwrap();
        g.role = R_PUPIL;
        g.master = m;
        g.trained = day;
    }
    let role = gift(w, m).map_or(0, |g| g.role);
    let ev = w.ev(EventKind::Pupil, s).actor(m).patient(child).a(role as i32).sig(1).reason(Reason::Magic);
    w.commit(ev);
    teach(w, child);
}

fn teach(w: &mut World, pupil: PersonId) {
    let Some(g) = gift(w, pupil) else { return };
    let m = g.master;
    if m.is_none() || !w.present(m) {
        return;
    }
    let lvl = (g.understanding / 1000) as u8;
    // a court mage drills their successor harder
    let reach = if gift(w, m).map_or(false, |x| x.role == R_COURT) { 2 } else { 1 };
    let mk = gift(w, m).map(|x| x.known.clone()).unwrap_or_default();
    let next = mk.into_iter().find(|&k| !knows(w, pupil, k) && level_needed(w, k) <= lvl + reach);
    if let Some(k) = next {
        learn(w, pupil, k, m, 0, EventId::NONE);
    }
}

/// Workings the last knower of which has died.
fn losses(w: &mut World) {
    let day = w.day;
    for k in 0..w.workings.len() {
        if w.workings[k].lost != 0 {
            continue;
        }
        let ks = knowers(w, k as u16);
        if !ks.is_empty() {
            continue;
        }
        // the last who knew it: whoever who knew it died most recently
        let last = w.persons.iter().filter(|p| !p.present() && p.gift.as_deref().map_or(false, |g| g.known.contains(&(k as u16)))).max_by_key(|p| (p.died.or(p.left), p.id)).map(|p| (p.id, p.home));
        w.workings[k].lost = day;
        if let Some((p, home)) = last {
            // (the last who knew it is the patient: the dead do not act)
            let ev = w.ev(EventKind::Lost, home).patient(p).a(k as i32).sig(2).reason(Reason::Magic);
            w.commit(ev);
        }
    }
}

/// Each court draws on the densest land within reach of its capital once a
/// year, into the realm's stores — unless the land is already below half.
/// Where two courts reach the same valley, it is drawn twice.
fn court_draws(w: &mut World) {
    succession(w);
    for r in 0..w.realms.len() {
        let cap = w.realms[r].capital;
        if w.s(cap).culture >= 3 {
            continue;
        }
        let Some(court) = w.s(cap).residents.iter().copied().filter(|&p| gift(w, p).map_or(false, |g| g.role == R_COURT) && knows(w, p, W_GATHER) && w.p(p).health.is_up()).max_by_key(|&p| (gift(w, p).unwrap().understanding, std::cmp::Reverse(p))) else { continue };
        let target = w.settlements.iter().filter(|s| s.land == 2 && s.culture < 3 && w.travel_days[cap.ix()][s.id.ix()] <= 5).filter(|s| crate::mana::fill(w, s.id) >= 500).map(|s| (s.mana, s.id)).max();
        if let Some((_, s)) = target {
            npc_cast(w, court, W_GATHER, s, PersonId::NONE, EventId::NONE);
            // what the court mage cannot hold goes into the realm's stores
            let g = w.pm(court).gift.as_mut().unwrap();
            if g.mana > g.vessel {
                let extra = g.mana - g.vessel;
                g.mana = g.vessel;
                w.realms[r].store = w.realms[r].store.saturating_add(extra);
            }
        }
    }
}

/// Each court keeps a mage and raises a successor. An empty seat is filled
/// by the most capable mage of the capital; a court mage without a
/// successor takes the most gifted young person of the capital into service.
fn succession(w: &mut World) {
    let day = w.day;
    for r in 0..w.realms.len() {
        let cap = w.realms[r].capital;
        if w.s(cap).culture >= 3 {
            continue;
        }
        let court = court_of(w, RealmId(r as u8));
        let court = match court {
            Some(c) => c,
            None => {
                let best = w.s(cap).residents.iter().copied().filter(|&p| practises(w, p) && w.p(p).health.is_up() && w.p(p).age_on(day) >= 25).max_by_key(|&p| (gift(w, p).unwrap().understanding, std::cmp::Reverse(p)));
                let Some(b) = best else { continue };
                w.pm(b).gift.as_mut().unwrap().role = R_COURT;
                let ev = w.ev(EventKind::Pupil, cap).actor(b).patient(b).a(R_COURT as i32).sig(2).reason(Reason::Magic);
                w.commit(ev);
                b
            }
        };
        let has_heir = w.s(cap).residents.iter().any(|&p| gift(w, p).map_or(false, |g| g.master == court && g.role != R_NONE));
        if has_heir {
            continue;
        }
        let heir = w.s(cap).residents.iter().copied().filter(|&p| p != court && (12..=30).contains(&w.p(p).age_on(day)) && gift(w, p).map_or(false, |g| g.talent >= 62 && g.master.is_none())).max_by_key(|&p| (gift(w, p).unwrap().talent, std::cmp::Reverse(p)));
        if let Some(h) = heir {
            {
                let g = w.pm(h).gift.as_mut().unwrap();
                if g.role == R_NONE || g.trained == 0 {
                    g.trained = day;
                }
                g.role = R_PUPIL;
                g.master = court;
            }
            let ev = w.ev(EventKind::Pupil, cap).actor(court).patient(h).a(R_COURT as i32).sig(1).reason(Reason::Magic);
            w.commit(ev);
            teach(w, h);
        }
    }
}

// ----- what peers make of the traveller --------------------------------------------------------------------

/// The most a mage of this role has seen anyone hold (hundredths of a unit):
/// what they would believe a working could be paid from, besides the land.
fn plausible(role: u8) -> i32 {
    match role {
        R_COURT => 300 * UNIT,
        R_GUILD => 40 * UNIT,
        _ => 6 * UNIT,
    }
}

/// After the traveller's working held: those with the gift near enough to
/// feel it read its scale against the land drawn for it. An ordinary witness
/// sees nothing but a capable herbalist; a peer may see what no mage they
/// know could do. `ordinary` is what an ordinary practitioner would have
/// spent here; `land` what was actually drawn.
pub fn peers_notice(w: &mut World, deed: EventId, c: &Comp, _self_drawn: i32, land: i32, ordinary: i32, how: &magic::How) {
    let here = w.player.loc;
    let day = w.day;
    let wit = w.log.events[deed.ix()].witnesses.clone();
    let mut peers: Vec<PersonId> = w.s(here).residents.iter().copied().filter(|&r| w.present(r) && w.p(r).age_on(day) >= 12 && gift(w, r).map_or(false, |g| g.sight >= 35 || (g.sight >= 20 && wit.contains(&r)))).collect();
    // the two who read it best (practitioners first: they know what to look for)
    peers.sort_by_key(|&r| (std::cmp::Reverse((practises(w, r) as i32) * 100 + gift(w, r).map_or(0, |g| g.sight as i32)), r));
    peers.truncate(2);
    // a working on the land's own store draws it openly: nothing there is unexplained
    if peers.is_empty() || c.quantity == magic::Q_MANA {
        return;
    }
    let unexplained = (ordinary - land).max(0) / if how.hide == 2 { 3 } else { 1 };
    for q in peers {
        let g = gift(w, q).unwrap().clone();
        let saw = wit.contains(&q);
        // without seeing who did it, they suspect the stranger only if they know there is one
        // (a traveller lodging in the village a day or more is known to be there)
        let knows_stranger = saw || crate::mage::memo(w, q).is_some() || day - w.player.arrived >= 1;
        if !knows_stranger {
            continue;
        }
        let pl = plausible(g.role);
        let level = if g.sight < 35 {
            // a dim sense feels only that it was very large
            (ordinary > 2000 * UNIT && land * 10 < ordinary) as i32
        } else if unexplained > pl * 10 || unexplained > 1000 * UNIT {
            2
        } else if unexplained > pl {
            1
        } else {
            0
        };
        if level == 0 {
            continue;
        }
        // one reading a day: a second working the same day only confirms the first
        let n = w.log.events.len();
        if w.log.events[n.saturating_sub(400)..].iter().any(|e| e.kind == EventKind::Noticed && e.day == day && e.actor == q) {
            continue;
        }
        let mut ev = w.ev(EventKind::Noticed, here).actor(q).patient(PLAYER).a(level).b(deed.0 as i32).sig(2).reason(Reason::Magic).cause(deed);
        ev.witnesses = Vec::new();
        let id = w.commit(ev);
        {
            let m = crate::mage::meet(w, q);
            m.awe = (m.awe as i32 + 25 * level).min(100) as u8;
            m.fear = (m.fear as i32 + 10 * level).min(100) as u8;
        }
        // a peer who reads it may take the working in, under their own name for it
        if g.sight >= 55 && (g.understanding / 1000) as u8 + 1 >= magic::needs(c, 0).iter().filter(|x| x.0 != magic::T_PRECISION).map(|x| x.1).max().unwrap_or(2) {
            copy_working(w, q, c, deed);
        }
        // word goes to whoever they would tell
        let belief = if level == 2 && unexplained > pl * 30 { 3 } else { level as u8 };
        crate::court::peer_read(w, q, id, belief);
    }
}

/// A peer who read the traveller's working keeps it, under a name of their place.
fn copy_working(w: &mut World, who: PersonId, c: &Comp, deed: EventId) {
    let k = match w.workings.iter().position(|x| x.comp.op == c.op && x.comp.quantity == c.quantity && x.comp.scope == c.scope && x.comp.duration == c.duration) {
        Some(k) => k as u16,
        None => {
            let place = crate::narrate::sname(w, w.player.loc);
            let bare = w.s(w.player.loc).name.clone();
            let _ = place;
            let word = crate::mage::deed_word(w, &w.log.events[deed.ix()]);
            let name = format!("{bare}の{word}");
            w.workings.push(Working { name, comp: *c, craft: -1, event: deed, by: PLAYER, lost: 0 });
            (w.workings.len() - 1) as u16
        }
    };
    learn(w, who, k, PLAYER, 2, deed);
}

pub fn court_of(w: &World, r: RealmId) -> Option<PersonId> {
    let cap = w.realms.get(r.ix())?.capital;
    w.s(cap).residents.iter().copied().filter(|&p| gift(w, p).map_or(false, |g| g.role == R_COURT) && w.present(p)).max_by_key(|&p| (gift(w, p).unwrap().understanding, std::cmp::Reverse(p)))
}

/// Stages of a court's interest, as the summary names them (`court::STAGES`).
pub const PURSUIT: [&str; 14] = crate::court::STAGES;

// ----- words ---------------------------------------------------------------------------------------------

/// 「天気読みの」「組合の魔法使いの」: how people call a practitioner, or None.
pub fn role_word(w: &World, p: PersonId) -> Option<&'static str> {
    let g = gift(w, p)?;
    match g.role {
        R_WEATHER if w.p(p).occupation != Occupation::ShrineKeeper => Some("天気読み"),
        R_GUILD => Some("組合の魔法使い"),
        R_COURT => Some("宮廷魔法使い"),
        R_HEDGE => Some("まじない師"),
        _ => None,
    }
}

/// The name of a working.
pub fn working_name(w: &World, k: u16) -> String {
    w.workings.get(k as usize).map_or("名のない術".to_string(), |x| x.name.clone())
}

/// A working event in words.
pub fn working_text(w: &World, ev: &Event, at: &str) -> String {
    let day = ev.day;
    let who = crate::narrate::person_ref(w, ev.actor, crate::narrate::RefStyle::Trade, day);
    let k = ((ev.a >> 23) & 255) as u16;
    let name = working_name(w, k);
    let c = Comp::unpack(ev.a & 0x7f_ffff);
    let target = if ev.patient.is_some() && ev.patient.ix() < w.persons.len() { Some(crate::narrate::person_ref(w, ev.patient, crate::narrate::RefStyle::Trade, day)) } else { None };
    let place = crate::narrate::sname(w, ev.place);
    let out = Outcome::from_code(ev.b & 7);
    let land = (ev.b >> 3) as i32;
    let craft = w.workings.get(k as usize).map_or(-1, |x| x.craft);
    let t = target.clone().unwrap_or_else(|| "その家".to_string());
    if out == Outcome::Took && craft >= 11 {
        let ck = craft as u16;
        return if W_BIRTH.contains(&ck) {
            format!("{at}{who}が{t}のお産に呼ばれ、「{name}」で難産を越えさせた。")
        } else if W_FOLD.contains(&ck) {
            format!("{at}{who}が{t}の家の家畜に「{name}」をかけた。子産みの季節だった。")
        } else if ck == W_WELL {
            format!("{at}{who}が「{name}」で畑を歩き、新しい井戸を掘る場所を示した。")
        } else if ck == W_KEEP {
            format!("{at}{who}が{t}の家の蔵に「{name}」を施した。")
        } else if ck == W_FIND {
            format!("{at}{who}が{t}に頼まれ、「{name}」で失せ物を探した。")
        } else if W_BOUND.contains(&ck) {
            format!("{at}{who}が「{name}」で、昔の境がどこを通っていたかを読んだ。")
        } else if ck == W_MEND {
            format!("{at}{who}が{t}の欠けた鎌の刃を「{name}」で継いだ。")
        } else {
            format!("{at}{who}が「{name}」を行った。")
        };
    }
    match out {
        Outcome::Took => match (c.quantity, target) {
            (Q_LIFE | Q_WARMTH | Q_FEVER, Some(t)) => format!("{at}{who}が{t}の枕もとで「{name}」を施した。"),
            (Q_FIRE, Some(t)) => format!("{at}{who}が「{name}」で{t}の家の火を鎮めた。"),
            (Q_MANA, _) => format!("{at}{who}が{place}の土地から気を汲み上げていった（およそ{}）。", crate::mana::units_text(land * UNIT)),
            (Q_WATER, _) if c.op == O_MOVE => format!("{at}{who}が「{name}」を舞った。隣の谷のほうから雲が寄ってきた。"),
            (Q_WATER, _) => format!("{at}{who}が「{name}」を行い、空が動いた。"),
            (Q_FEVER, _) => format!("{at}{who}が「{name}」を行った。病が{place}から出ていった。"),
            _ => format!("{at}{who}が「{name}」を行った。"),
        },
        Outcome::Collapsed => format!("{at}{who}が「{name}」を試みたが、形になりかけて崩れた。"),
        Outcome::Spilled => {
            let other = if ev.third.is_some() && ev.third.ix() < w.persons.len() { crate::narrate::person_ref(w, ev.third, crate::narrate::RefStyle::Trade, day) } else { "そばにいた者".to_string() };
            format!("{at}{who}の「{name}」が狙いをそれ、{other}のほうへ落ちた。")
        }
        Outcome::Dispersed => format!("{at}{who}が「{name}」を行ったが、気は何にも触れずに抜けていった。"),
        _ => format!("{at}{who}が「{name}」を試みたが、途中で力が尽きた。"),
    }
}

/// A master (or the traveller) teaches a pupil one working.
pub fn teach_from(w: &mut World, pupil: PersonId, k: u16, from: PersonId) {
    learn(w, pupil, k, from, 0, EventId::NONE);
}

/// Words for the kinds this stage added (the chronicle's sentence).
pub fn event_text(w: &World, ev: &Event, at: &str) -> String {
    use crate::narrate::{person_ref, sname, RefStyle};
    let day = ev.day;
    let tr = |p: PersonId| person_ref(w, p, RefStyle::Trade, day);
    let pl = sname(w, ev.place);
    match ev.kind {
        EventKind::Working => working_text(w, ev, at),
        EventKind::Learned => {
            let name = working_name(w, ev.a as u16);
            match ev.b {
                0 if ev.patient == PLAYER => format!("{at}{}が{}から「{name}」を教わった。", tr(ev.actor), tr(PLAYER)),
                0 => format!("{at}{}が{}から「{name}」を教わった。", tr(ev.actor), tr(ev.patient)),
                1 => format!("{at}{}が、{}の手もとを見ていて「{name}」の形を覚えた。", tr(ev.actor), tr(ev.patient)),
                _ => format!("{at}{}が、旅の者の術を見て、その形を「{name}」として書きとめた。", tr(ev.actor)),
            }
        }
        EventKind::Lost => {
            let x = w.p(ev.patient);
            let gone = if x.died.is_some() { "世を去って" } else { "この地を去って" };
            let long = if day - x.died.or(x.left).unwrap_or(day) > DAYS_PER_YEAR / 2 { "しばらくたち" } else { "" };
            format!("{at}{}が{gone}{long}、「{}」を知る者はいなくなった。", tr(ev.patient), working_name(w, ev.a as u16))
        }
        EventKind::Pupil if ev.actor == PLAYER => format!("{at}{}が{}を弟子にとった。", tr(PLAYER), tr(ev.patient)),
        EventKind::Pupil => format!("{at}{}が{}を見習いにとった。", tr(ev.actor), tr(ev.patient)),
        EventKind::LandThin => format!("{at}{pl}の土地の気が薄くなった。分かる者には分かった。"),
        EventKind::SpringHurt => format!("{at}{pl}の土地の湧きが傷んだ。この先、長く戻らない。"),
        EventKind::Noticed => {
            if ev.a >= 2 {
                format!("{at}{}は、旅の者の術がどこから汲まれたのか分からなかった。術の大きさに見合うほど、土地が減っていなかった。", tr(ev.actor))
            } else {
                format!("{at}{}は、旅の者の術の汲み方が妙に少ないことに気づいた。", tr(ev.actor))
            }
        }
        EventKind::Court => {
            let tr = |p: PersonId| crate::court::who(w, p, ev.day);
            let you = tr(PLAYER);
            let realm = w.realms.get((ev.b & 255).max(0) as usize).map_or("どこかの国".to_string(), |r| r.name.clone());
            match ev.a {
                1 if ev.actor.is_some() => format!("{at}{realm}の{}のもとに、桁の違う魔法使いの話が届いた。", tr(ev.actor)),
                1 => format!("{at}宮廷に、桁の違う魔法使いの話が届いた（{realm}）。"),
                2 if ev.third.is_some() => format!("{at}{realm}の使いとして{}が来て、{you}に宮廷へ上がるよう告げた。", tr(ev.third)),
                2 => format!("{at}{realm}の使いが来て、{you}に宮廷へ上がるよう告げた。"),
                3 if ev.third.is_some() => format!("{at}{realm}の宮廷の口ききで、{}との縁組みの話が{you}に持ちこまれた。術の才が濃く出た家の者だった。", tr(ev.third)),
                3 => format!("{at}{realm}から、{you}に縁組みの話が持ちこまれた。"),
                // an attempt: the one who came (who sent them is not in the sentence)
                4 if ev.actor.is_some() && ev.actor != PLAYER => {
                    let gone = !w.present(ev.actor) || w.p(ev.actor).home != ev.place;
                    let after = if gone { "気配を悟られ、そのまま姿を消した" } else { "気配を悟られ、刃物を取り落として逃げ帰った" };
                    format!("{at}{}が、夜更けに{you}の宿へ刃物を持って近づいた。{after}。", tr(ev.actor))
                }
                4 if ev.third.is_some() => format!("{at}{}が、夜更けに{you}の宿へ刃物を持って近づいた。気配を悟られ、そのまま姿を消した。", tr(ev.third)),
                5 => match ev.b >> 8 & 15 {
                    crate::court::T_RAIN => format!("{at}{realm}の宮廷が、仕える{you}に、日照りのこの地へ雨を呼ぶよう求めた。"),
                    crate::court::T_HEAL => format!("{at}{realm}の宮廷が、仕える{you}に、{}を診るよう求めた。", tr(ev.patient)),
                    _ => format!("{at}{realm}の宮廷が、仕える{you}に、この季節は宮廷に詰めているよう求めた。"),
                },
                6 if ev.b & 1 == 1 => format!("{at}{}は、{you}が求めに応えたことを喜んだ。", tr(ev.actor)),
                6 => format!("{at}{}は、{you}が求めに応えなかったことを、口には出さずに覚えた。", tr(ev.actor)),
                _ => format!("{at}宮廷の奥で、{you}を除くべきだという声が上がった（{realm}）。"),
            }
        }
        EventKind::Prayer => crate::powers::prayer_text(w, ev, at),
        EventKind::Festival => {
            let name = w.powers.get(ev.a.max(0) as usize).map_or("祠".to_string(), |p| p.name.clone());
            format!("{at}{pl}で{name}の祭りがあった。")
        }
        EventKind::Offer => {
            let name = w.powers.get(ev.a.max(0) as usize).map_or("何か".to_string(), |p| p.name.clone());
            format!("{at}{name}が、旅の者に取引を持ちかけた。")
        }
        EventKind::Dwelt => crate::dwell::dwelt_text(w, ev, at),
        _ => String::new(),
    }
}

/// Something mislaid in words.
pub fn mislaid_text(w: &World, ev: &Event, at: &str) -> String {
    mislaid_line(w, ev, at)
}
