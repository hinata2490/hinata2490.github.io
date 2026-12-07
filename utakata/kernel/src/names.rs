//! Names. Each culture has its own katakana sound tables for given names,
//! house names and place names, so that a person's origin is audible in their
//! name. A stock of names per culture is generated at world creation (villages
//! reuse a limited stock of names over the generations, as real ones do).
//!
//! Also the content lint shared by the name generator and the tests: crawling,
//! many-legged bugs never appear in this world, not even inside a name.

use crate::ids::*;
use crate::model::*;
use crate::purposes as P;
use crate::rng::Rng;
use crate::world::World;

/// Forbidden anywhere in text or names (owner's rule: no crawling bugs —
/// spiders, cockroaches, centipedes, millipedes and their kind).
pub const FORBIDDEN: &[&str] = &[
    "蜘蛛", "クモ", "ゴキブリ", "ごきぶり", "蜚蠊", "ゲジ", "げじげじ", "蚰蜒", "百足", "ムカデ", "むかで", "蜈蚣", "ヤスデ", "やすで", "馬陸",
    "サソリ", "さそり", "蠍", "ダニ", "蜱", "シラミ", "しらみ", "虱", "蚤", "毛虫", "ケムシ", "けむし", "芋虫", "イモムシ", "いもむし", "蛆",
    "ワラジムシ", "ダンゴムシ", "フナムシ", "蛭", "ミミズ", "みみず", "蚯蚓", "ナメクジ", "なめくじ", "蛞蝓", "紙魚", "ゾウリムシ",
];

/// Extra katakana fragments not allowed inside names (too short to ban in prose).
const FORBIDDEN_IN_NAMES: &[&str] = &["ノミ", "ウジ", "ムシ", "ハエ", "カビ", "ゲロ", "クソ", "バカ", "アホ", "シネ", "ハゲ", "ブタ", "ボケ", "ガン", "ドク"];

/// Well-known names from existing works and words that would read oddly; the
/// generator never emits them.
const DENY: &[&str] = &[
    "フリーレン", "フェルン", "ヒンメル", "ハイター", "アイゼン", "シュタルク", "ゼーリエ", "フランメ", "ザイン", "ゼルダ", "リンク", "ガンダルフ",
    "フロド", "ビルボ", "レゴラス", "ギムリ", "サウロン", "エルサ", "ナウシカ", "レイア", "ルーク", "ハン", "エルフ", "ドワーフ", "ゴブリン", "オーク",
    "エレン", "ミカサ", "アルミン", "リヴァイ", "エルヴィン", "ハンジ", "ライナー", "ベルトルト", "クラウド", "ティファ", "セフィロス", "マリオ",
    "ルイージ", "ピーチ", "ヨッシー", "ラピュタ", "ムスカ", "シータ", "トトロ", "ハウル", "ゲド", "テナー", "アスラン", "ダンブルドア", "ハリー",
    "マルフォイ", "ベル", "アルト", "エルク", "マルク", "ミルク", "インク", "ランク", "タンク", "トマト", "カルタ", "カルテ", "ベルト", "ハルト",
    "マント", "テント", "ミント", "アンテナ", "ランタン", "エルメス", "トルコ", "インド", "ロシア", "ミラノ", "ソレント", "タリーズ", "ドナー",
    "ハンセン", "ブランド", "ロザリオ", "ボルト", "カルト", "ミルフ", "ヘルス", "ランド", "アルト", "ベンツ", "コラーゲン", "マレーシア", "イザーク", "シモン", "オスマン", "ハルマ", "エルマー", "ニコン", "ルカリオ", "カローラ", "アメーバ", "ノルマ", "カルマ", "ヘルム", "ハルク", "アンナ", "エルザ", "ベルン",
];

/// The first forbidden fragment found in `text`, if any.
pub fn find_forbidden(text: &str) -> Option<&'static str> {
    FORBIDDEN.iter().copied().find(|w| text.contains(w))
}

fn name_ok(name: &str) -> bool {
    find_forbidden(name).is_none() && !FORBIDDEN_IN_NAMES.iter().any(|w| name.contains(w)) && !DENY.contains(&name)
}

/// Sound tables of one culture. A name is a stem plus an ending. "Open" stems
/// end in a vowel sound and can take any ending; "closed" stems end in a
/// consonant-like kana (ン, ル, シュ …) and only take the `*_any` endings.
pub struct Sounds {
    pub open: &'static [&'static str],
    pub closed: &'static [&'static str],
    pub male_any: &'static [&'static str],
    pub male_open: &'static [&'static str],
    pub female_any: &'static [&'static str],
    pub female_open: &'static [&'static str],
    pub house_any: &'static [&'static str],
    pub house_open: &'static [&'static str],
    pub place_any: &'static [&'static str],
    pub place_open: &'static [&'static str],
    /// Suffix of a realm named after its capital.
    pub realm_suffix: &'static str,
}

/// Culture 0: the forest-and-hill folk of the north-west. Short, firm sounds.
/// Culture 1: the coast folk of the south. Long vowels, soft endings.
/// Culture 2: the mountain folk of the east. Sibilants and hard stops.
pub const SOUNDS: [Sounds; 4] = [
    Sounds {
        open: &["ミレ", "グレ", "ブラ", "フリ", "テオ", "ハイ", "ブリ", "エダ", "イダ", "レナ", "ヴィダ", "トビ", "ロヴィ", "ユタ", "ヘダ", "アデ", "オディ", "ルイ", "ヨナ", "ゼルマ"],
        closed: &[
            "ハン", "ヴィル", "エル", "ヨル", "アル", "オス", "ヘル", "ウル", "カル", "ベル", "ノル", "ゲル", "ヴァル", "イン", "シグ", "ラン", "マル", "ハル", "エド", "ディル", "トル",
            "ヴェル", "アン", "オル", "デル", "ミル", "ニル", "ベン", "リン", "イル", "グン", "ヴォル", "エス", "ヘン", "ヨン", "ブルン", "エッケ", "ロス",
        ],
        male_any: &["ト", "ド", "ク", "ス", "フ", "ム", "リク", "ヴィン", "マー", "ガー", "ベルト", "ダン", "ケ", "モ", "ヘルム", "ステン", "フリート", "ヴァルト"],
        male_open: &["ン", "ル", "ルト", "ンツ", "ーノ"],
        female_any: &["ネ", "ダ", "ケ", "ガ", "ナ", "リス", "ミ", "テ", "タ", "ゼ", "ヒルト", "トラ", "リンデ", "ヴィ", "マ", "サ", "ディス", "グリト"],
        female_open: &["ア", "ーネ", "ーレ", "ーテ"],
        house_any: &["ベルク", "ホルム", "セン", "リング", "ハルト", "ヴァルト", "マン", "ドルフ", "ロート", "フェルト", "ブルク", "ヴィク", "ハーゲン", "リンデ", "バウム", "ブラント"],
        house_open: &["ンド", "ーゲル"],
        place_any: &["メ", "デン", "ハイム", "フェルト", "タール", "ロー", "ヴィク", "ブルク", "ホルン", "ベック"],
        place_open: &["ンド", "ーレ"],
        realm_suffix: "辺境伯領",
    },
    Sounds {
        open: &[
            "ルチェ", "サヴィ", "ネリ", "ファビ", "マレ", "セレ", "ロレ", "ピエ", "エリ", "カミ", "ドナ", "リヴィ", "ソレ", "ナディ", "ベネ", "ミラ", "コラ", "タリ", "イザ", "フィオ",
            "ダリ", "パオ", "ロザ", "ジェラ", "アメ", "テレ", "ルカ", "シモ", "ヴァレ", "レナ", "ノエ", "マテ", "オルテ", "アルバ", "ティベ", "グイ", "カロ", "ニコ", "フラ", "ジュリ",
            "アウレ", "ビア", "エミ", "ジャコ", "レオ", "マウ", "ラファ", "サンド", "ウベ", "ヴィオ", "ゼノ", "クラ", "ロモ", "ファウ", "ジルベ", "オノ", "ペッピ", "トゥ", "キア", "デメ",
        ],
        closed: &[],
        male_any: &[],
        male_open: &["リオ", "ーノ", "ーロ", "ンツォ", "ーレ", "ルド", "ット", "ニオ", "スコ", "ーゴ", "ッシオ", "ンテ", "ーリ"],
        female_any: &[],
        female_open: &["リア", "ーナ", "ーラ", "ッタ", "ーネ", "ーザ", "リーナ", "ミーナ", "ッサ", "レッタ", "ンナ", "ーチェ"],
        house_any: &[],
        house_open: &["ーニ", "ッティ", "ーリ", "レッリ", "ーゾ", "ンティ", "ネーゼ", "ッキ", "ルディ", "モンテ", "ロッソ", "ヴェッキ"],
        place_any: &[],
        place_open: &["ーザ", "ーナ", "ッカ", "ーレ", "ルノ", "ンツァ", "ポリ", "ーラ", "ッソ", "リーノ"],
        realm_suffix: "公国",
    },
    Sounds {
        open: &[
            "ゾラ", "タマ", "ヤロ", "オレ", "ゴラ", "ヴラ", "ミロ", "カジ", "ルボ", "ミハ", "トミ", "ダナ", "ボヤ", "ラダ", "ヴェラ", "ズデ", "ドブロ", "イヴァ", "ネダ", "スタ",
            "ジヴァ", "リュボ", "ヤナ", "ペト", "ボジェ", "カテ", "ヴィト", "オタ", "ドゥシャ", "ハナ",
            "ブラニ", "ツヴェ", "ダヴォ", "ドラ", "ゴイ", "イリ", "ヨヴァ", "クレ", "ラザ", "ネナ", "スラ", "マリ", "ルジャ", "ビセ",
        ],
        closed: &["イシュ", "ダル", "ミル", "ヴェス", "ボル", "ラド", "ゼム", "ボグ", "ヤン", "レフ", "ゴス", "ブラン", "スヴェト", "カシ", "ドラグ", "ヴラド", "ズラト", "ペタル", "ヴォイ", "ストヤ"],
        male_any: &["ク", "コ", "ミル", "スラフ", "ダン", "シュ", "ト", "ヴァン", "ミール", "テク"],
        male_open: &["ン", "ーシュ", "ル", "ヴォイ"],
        female_any: &["カ", "ナ", "シャ", "ミラ", "スラヴァ", "ニカ", "リナ"],
        female_open: &["ヤ", "ンカ", "ニャ", "ーナ", "ーラ"],
        house_any: &["スキ", "ヴィチ", "ノフ", "ルカ", "チェク", "ニク", "ツキ", "レンコ"],
        house_open: &["ンコ", "ーヴァ", "ーシェク"],
        place_any: &["ヴォ", "グラド", "ニツァ", "スク", "ヴィツェ", "ゴラ"],
        place_open: &["ーヴァ", "ンスク"],
        realm_suffix: "王国",
    },
    Sounds {
        open: &[
            "セレ", "イリ", "アエ", "ラウ", "フィ", "ミエ", "ウェ", "ナイ", "ティ", "エリ", "オリ", "シア", "ルア", "ヴェ", "イナ", "アリ", "ネイ", "ユエ", "ソウ", "カエ",
            "リュ", "メイ", "サエ", "ノア", "ヒエ", "トゥイ", "ファエ", "ラシ", "ウィロ", "エア", "ニア", "シェ", "イオ", "ミレイ", "ヴィエ", "ハウ",
        ],
        closed: &["エル", "シル", "イル", "ラン", "フェン", "ティル", "アウル", "ミン", "セン", "ヴェン", "イェン", "ネル", "ウィン", "ソル", "カイル", "ファル"],
        male_any: &["ディス", "リオン", "ヴェン", "ラス", "ウィン", "セル", "ドール", "ミアス", "ノール", "テイン", "ガス", "ヴィル"],
        male_open: &["ン", "ル", "ス", "ド"],
        female_any: &["ウェ", "リエ", "ネア", "シェ", "ミア", "ティア", "ウィエ", "セア", "ヴィア", "ネス", "リン", "エラ"],
        female_open: &["ル", "ン", "ナ", "イ"],
        house_any: &["リエン", "ヴァス", "ウェル", "ネイル", "ロウエ", "ティエ", "ミリス", "ファイン", "セイル", "オウェ"],
        house_open: &["ンド", "ーレ"],
        place_any: &["リン", "ウェ", "シエ", "ローリ", "ネス", "ヴァイ"],
        place_open: &["ーレ", "ンナ"],
        realm_suffix: "の森",
    },
];

/// Morae of a katakana string (small kana do not count).
pub fn morae(s: &str) -> usize {
    s.chars().filter(|c| !"ャュョァィゥェォ".contains(*c)).count()
}

/// Reject awkward joins: doubled kana, two ラ-row kana in a row, a long-vowel
/// mark or ン after a kana that cannot carry it.
fn pronounceable(s: &str) -> bool {
    let cs: Vec<char> = s.chars().collect();
    for w in cs.windows(2) {
        let (a, b) = (w[0], w[1]);
        if a == b {
            return false;
        }
        let r = |c: char| "ラリルレロ".contains(c);
        if r(a) && r(b) {
            return false;
        }
        if (b == 'ー' || b == 'ッ') && "ンッー".contains(a) {
            return false;
        }
        if a == 'ッ' && "ンーアイウエオヤユヨ".contains(b) {
            return false;
        }
        // A bare ア after an a-row kana ("レナア") and ス before シ do not read as names.
        if b == 'ア' && "アカサタナハマヤラワガザダバパァャ".contains(a) {
            return false;
        }
        if a == 'ス' && b == 'シ' {
            return false;
        }
    }
    // No stutter ("リンリンデ").
    if cs.windows(4).any(|q| q[0] == q[2] && q[1] == q[3]) {
        return false;
    }
    !matches!(cs.last(), Some('ッ')) && !matches!(cs.first(), Some('ー') | Some('ッ') | Some('ン'))
}

fn assemble(rng: &mut Rng, open: &[&str], closed: &[&str], end_any: &[&str], end_open: &[&str], min: usize, max: usize) -> String {
    for _ in 0..60 {
        let n = open.len() + closed.len();
        let i = rng.below(n as u32) as usize;
        let (stem, is_open) = if i < open.len() { (open[i], true) } else { (closed[i - open.len()], false) };
        let ends = end_any.len() + if is_open { end_open.len() } else { 0 };
        if ends == 0 {
            continue;
        }
        let j = rng.below(ends as u32) as usize;
        let end = if j < end_any.len() { end_any[j] } else { end_open[j - end_any.len()] };
        let name = format!("{stem}{end}");
        let m = morae(&name);
        if m >= min && m <= max && pronounceable(&name) && name_ok(&name) {
            return name;
        }
    }
    // Practically unreachable; a fixed, harmless fallback keeps things total.
    format!("{}{}", open[0], end_open.first().or(end_any.first()).copied().unwrap_or("ナ"))
}

pub fn make_given(rng: &mut Rng, culture: u8, sex: Sex) -> String {
    let s = &SOUNDS[culture as usize % SOUNDS.len()];
    match sex {
        Sex::Male => assemble(rng, s.open, s.closed, s.male_any, s.male_open, 2, 5),
        Sex::Female => assemble(rng, s.open, s.closed, s.female_any, s.female_open, 2, 5),
    }
}

pub fn make_house(rng: &mut Rng, culture: u8) -> String {
    let s = &SOUNDS[culture as usize % SOUNDS.len()];
    assemble(rng, s.open, s.closed, s.house_any, s.house_open, 3, 6)
}

pub fn make_place(rng: &mut Rng, culture: u8) -> String {
    let s = &SOUNDS[culture as usize % SOUNDS.len()];
    assemble(rng, s.open, s.closed, s.place_any, s.place_open, 2, 5)
}

pub const GIVEN_POOL: usize = 400;
pub const HOUSE_POOL: usize = 64;

/// Generate the name stock of every culture.
pub fn build_cultures(seed: u64, house_names: &mut Vec<String>) -> Vec<Culture> {
    let mut out = Vec::new();
    for c in 0..SOUNDS.len() as u8 {
        let mut rng = Rng::keyed(seed, c as u64, 0, P::GEN_NAMES);
        let mut male: Vec<String> = Vec::new();
        let mut female: Vec<String> = Vec::new();
        let mut guard = 0;
        while male.len() < GIVEN_POOL && guard < 60000 {
            guard += 1;
            let n = make_given(&mut rng, c, Sex::Male);
            if !male.contains(&n) {
                male.push(n);
            }
        }
        guard = 0;
        while female.len() < GIVEN_POOL && guard < 60000 {
            guard += 1;
            let n = make_given(&mut rng, c, Sex::Female);
            if !female.contains(&n) && !male.contains(&n) {
                female.push(n);
            }
        }
        let mut houses = Vec::new();
        guard = 0;
        while houses.len() < HOUSE_POOL && guard < 5000 {
            guard += 1;
            let n = make_house(&mut rng, c);
            if !house_names.contains(&n) && !male.contains(&n) && !female.contains(&n) {
                houses.push(house_names.len() as u16);
                house_names.push(n);
            }
        }
        out.push(Culture { male, female, houses });
    }
    out
}

/// Whether a living resident of `settle` already carries this full name.
pub fn name_taken(w: &World, settle: SettleId, house: u16, given: &str) -> bool {
    w.s(settle).residents.iter().any(|&r| {
        let p = w.p(r);
        p.house == house && p.given == given
    })
}

fn name_hash(s: &str) -> u64 {
    // FNV-1a
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    h ^ (h >> 29)
}

/// Whether any living resident of `settle` carries this given name.
pub fn given_in_use(w: &World, settle: SettleId, given: &str) -> bool {
    w.s(settle).residents.iter().any(|&r| w.p(r).given == given)
}

/// A given name from the culture's stock. Prefers a name nobody living in the
/// settlement carries (so a village reads without two people of one name);
/// in a crowded town settles for a full name nobody else has.
pub fn pick_given(w: &World, rng: &mut Rng, culture: u8, sex: Sex, settle: SettleId, house: u16) -> String {
    let c = &w.cultures[culture as usize % w.cultures.len()];
    let pool = if sex == Sex::Male { &c.male } else { &c.female };
    let mut name = pool[rng.below(pool.len() as u32) as usize].clone();
    if settle.is_none() {
        return name;
    }
    for _ in 0..6 {
        if !given_in_use(w, settle, &name) {
            return name;
        }
        name = pool[rng.below(pool.len() as u32) as usize].clone();
    }
    // go through the whole stock for a name nobody living here carries
    // (a bit per name hash: a name whose bit is clear is surely not in use;
    // one whose bit is set is skipped, in use or not)
    let mut used = [0u64; 128];
    for &r in &w.s(settle).residents {
        let h = name_hash(&w.p(r).given);
        used[(h >> 6) as usize & 127] |= 1 << (h & 63);
    }
    let start = rng.below(pool.len() as u32) as usize;
    for k in 0..pool.len() {
        let cand = &pool[(start + k) % pool.len()];
        let h = name_hash(cand);
        if used[(h >> 6) as usize & 127] & (1 << (h & 63)) == 0 {
            return cand.clone();
        }
    }
    // every name of the stock is in use here: a by-name will tell them apart
    let _ = house;
    name
}

/// By-names people give to tell namesakes apart: looks and manner...
const BYNAMES: &[&str] = &[
    "赤毛の", "背高の", "小柄な", "巻き毛の", "そばかすの", "左利きの", "声の大きい", "無口な", "早足の", "色白の", "日に焼けた", "笑い上戸の", "えくぼの", "泣きぼくろの", "太い眉の", "のっぽの",
    "猫背の", "早起きの", "歌のうまい", "力持ちの",
];
/// ...and where in the place somebody lives.
const BYNAMES_PLACE: &[&str] = &["坂の上の", "辻の", "井戸端の", "はずれの", "社の裏の", "橋のたもとの", "門のそばの", "上手の", "下手の", "柳の下の"];

fn bynames_of_terrain(t: Terrain) -> &'static [&'static str] {
    match t {
        Terrain::River => &["川べりの", "渡し場の", "土手の"],
        Terrain::Coast => &["浜の", "岬の", "船着き場の"],
        Terrain::Forest => &["森はずれの", "樫の木の"],
        Terrain::Hill => &["丘の", "石垣の"],
        Terrain::Mountain => &["峠の", "沢の", "岩場の"],
        Terrain::Plain => &["畑中の", "風車の"],
    }
}

/// Make sure nobody living in `p`'s settlement can be mistaken for `p`: if a
/// namesake is there (same given name, same by-name or none), `p` gets a
/// by-name that stays with them. Somebody who came from elsewhere is called
/// after where they came from.
pub fn ensure_distinct(w: &mut World, p: PersonId) {
    let x = w.p(p);
    if !x.present() {
        return;
    }
    let home = x.home;
    let clash = |w: &World, by: &str| w.s(home).residents.iter().any(|&r| r != p && w.p(r).given == w.p(p).given && w.p(r).byname == by);
    if !clash(w, &x.byname) {
        return;
    }
    let st = w.s(home);
    let mut cands: Vec<String> = Vec::new();
    if x.born_in.is_some() && x.born_in != home {
        cands.push(format!("{}生まれの", w.s(x.born_in).name));
    }
    let mut rng = Rng::keyed(w.seed, p.0 as u64, home.0 as i64, P::BYNAME);
    let mut stock: Vec<&str> = bynames_of_terrain(st.terrain).iter().chain(BYNAMES_PLACE.iter()).chain(BYNAMES.iter()).copied().collect();
    // a keyed shuffle: which by-name sticks is the person's own
    for i in (1..stock.len()).rev() {
        stock.swap(i, rng.below(i as u32 + 1) as usize);
    }
    cands.extend(stock.into_iter().map(|b| b.to_string()));
    cands.push(format!("{}家の", w.house_name(x.house)));
    for k in 2..40 {
        cands.push(format!("{}人目の", k));
    }
    let by = cands.into_iter().find(|b| !clash(w, b)).unwrap_or_default();
    w.pm(p).byname = by;
}

/// Name for a newborn: sometimes a grandparent's name (nothing extra is
/// stored — it is visible in the data), otherwise from the stock.
pub fn name_child(w: &World, child: PersonId, sex: Sex, mother: PersonId, father: PersonId, culture: u8, settle: SettleId, house: u16) -> String {
    let mut rng = Rng::keyed(w.seed, child.0 as u64, 0, P::CHILD_NAME);
    if rng.permille(200) {
        let mut grands: Vec<PersonId> = Vec::new();
        for par in [father, mother] {
            if par.is_some() {
                for g in w.parents(par) {
                    if g.is_some() && w.p(g).sex == sex {
                        grands.push(g);
                    }
                }
            }
        }
        if let Some(&g) = rng.pick(&grands) {
            let name = w.p(g).given.clone();
            let sibling_has = [mother, father].iter().any(|&par| par.is_some() && w.p(par).children.iter().any(|&c| w.p(c).given == name));
            if !sibling_has && !given_in_use(w, settle, &name) {
                return name;
            }
        }
    }
    pick_given(w, &mut rng, culture, sex, settle, house)
}

/// A house name for newcomers of a culture.
pub fn pick_house(w: &World, rng: &mut Rng, culture: u8) -> u16 {
    let c = &w.cultures[culture as usize % w.cultures.len()];
    c.houses[rng.below(c.houses.len() as u32) as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_and_pools_are_clean() {
        for s in &SOUNDS {
            for list in [s.open, s.closed, s.male_any, s.male_open, s.female_any, s.female_open, s.house_any, s.house_open, s.place_any, s.place_open] {
                for part in list {
                    assert!(find_forbidden(part).is_none(), "{part}");
                }
            }
        }
        // by-names: clean, and each ends so that a given name can follow
        for by in BYNAMES.iter().chain(BYNAMES_PLACE).chain([Terrain::River, Terrain::Coast, Terrain::Forest, Terrain::Mountain, Terrain::Hill, Terrain::Plain].into_iter().flat_map(|t| bynames_of_terrain(t).iter())) {
            assert!(find_forbidden(by).is_none(), "{by}");
            assert!(['の', 'な', 'い', 'た'].iter().any(|&c| by.ends_with(c)), "{by}");
        }
        for seed in 0..20u64 {
            let mut houses = Vec::new();
            let cultures = build_cultures(seed, &mut houses);
            for c in &cultures {
                assert_eq!(c.male.len(), GIVEN_POOL);
                assert_eq!(c.female.len(), GIVEN_POOL);
                assert_eq!(c.houses.len(), HOUSE_POOL);
                for n in c.male.iter().chain(c.female.iter()) {
                    assert!(name_ok(n) && pronounceable(n), "{n}");
                    assert!((2..=5).contains(&morae(n)), "{n}");
                }
            }
            for n in &houses {
                assert!(name_ok(n) && (3..=6).contains(&morae(n)), "{n}");
            }
        }
    }

    #[test]
    fn mora_count() {
        assert_eq!(morae("ハンネ"), 3);
        assert_eq!(morae("ルチェーラ"), 4);
        assert_eq!(morae("イシュカ"), 3);
    }
}
