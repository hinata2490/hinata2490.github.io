//! The mage: the player as an actor in the world.
//!
//! * The player has no `Person` record. Events name them as [`PLAYER`]; they
//!   never age. On each visit they give a persona (a name and a trade), and
//!   people remember the persona, not the truth (`Person::memo`).
//! * Spells act on real kernel state (an illness's fated end, a house fire,
//!   the year's weather, the fever). Every working is a `Deed` event with its
//!   tier, whether it was done openly, the lives it changed and who saw the
//!   caster. A death averted is recorded as a truth bit.
//! * What a place tells of a deed depends on who saw it: an open working is
//!   told of the traveller; a hidden one is credited to the shrine, to luck,
//!   to a local, or whispered of "that traveller". Small favours never become
//!   stories; a village-scale working told strongly founds a remembrance day.
//! * Someone who met the traveller ten years ago or more may know the
//!   unchanged face again: a `Recognized` event, which travels as gossip.

use crate::economy;
use crate::events::*;
use crate::ids::*;
use crate::lore;
use crate::mind;
use crate::model::*;
use crate::names;
use crate::purposes as P;
use crate::rng::Rng;
use crate::time::*;
use crate::world::{insert_sorted, World};

/// The player in events (no record behind it).
pub const PLAYER: PersonId = PersonId(u32::MAX - 2);
/// Attribution stand-ins: a deed credited to the shrine's god, or to heaven's luck.
pub const SHRINE: PersonId = PersonId(u32::MAX - 3);
pub const HEAVEN: PersonId = PersonId(u32::MAX - 4);

pub fn is_player(p: PersonId) -> bool {
    p == PLAYER
}

/// Anyone who is not a person record (the player, a nameless traveller, the shrine, heaven).
pub fn is_figure(p: PersonId) -> bool {
    p.0 >= u32::MAX - 4 && p.is_some()
}

/// Trades a persona may give: (key, name).
pub const TRADES: [(&str, &str); 6] = [("herbalist", "薬草売り"), ("scribe", "代書屋"), ("tinker", "鋳掛け屋"), ("pilgrim", "巡礼"), ("minstrel", "歌うたい"), ("scholar", "書物読み")];

pub fn trade_name(t: u8) -> &'static str {
    TRADES.get(t as usize).map_or("旅の者", |x| x.1)
}

/// Whether a persona's trade makes people take the traveller for one who knows remedies.
pub fn learned_trade(t: u8) -> bool {
    matches!(t, 0 | 1 | 5)
}

// ----- spells ----------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spell {
    Mend,
    Ease,
    Cure,
    Quench,
    SkyTurn,
    FeverSend,
    Green,
    Restore,
    Sicken,
    Sever,
    Kindle,
    Wither,
    Ruin,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// A person standing in the same place.
    Person,
    /// The place itself.
    Place,
}

pub struct SpellDef {
    pub spell: Spell,
    pub key: &'static str,
    pub name: &'static str,
    pub reading: &'static str,
    pub tier: u8,
    pub target: Target,
    /// What it does, in the grimoire's words.
    pub effect: &'static str,
    /// The trouble it was made for, who made it and where (authored for the old spells;
    /// for spells learned in play the origin is the teaching itself, see `origin_text`).
    pub origin: &'static str,
    pub learned_in_play: bool,
}

pub const SPELLS: [SpellDef; 13] = [
    SpellDef {
        spell: Spell::Mend,
        key: "mend",
        name: "繕い",
        reading: "つくろい",
        tier: 0,
        target: Target::Person,
        effect: "割れた器、折れた柄、ほつれた網。手の届く小さなものをひとつ元に戻す。失せ物の在りかも、たいていはこれで分かる。",
        origin: "四百年ほど前、ミルネの渡し場で、鋳掛け屋のハルデが編んだ。嫁入り道具の鍋が割れたと泣く娘を前に、火を使わずに継ぐ法を考えたのがはじまりだという。あなたはそれを、ハルデの孫から鍋ひとつと引き換えに教わった。",
        learned_in_play: false,
    },
    SpellDef {
        spell: Spell::Ease,
        key: "ease",
        name: "熱冷まし",
        reading: "ねつさまし",
        tier: 1,
        target: Target::Person,
        effect: "熱と痛みを外へ逃がす。治るはずの病なら床上げが早まり、病み上がりの弱りも残さない。治らない病には効かないが、別れの日を少し先へ延ばすことはできる。",
        origin: "乳母のセヴィアが、夜ごと熱を出す主家の末っ子を抱いて、眠らずに編みあげた。子守唄の形をしているのはそのためだ。冷やした布の代わりに、息で熱を外へ連れ出す。",
        learned_in_play: false,
    },
    SpellDef {
        spell: Spell::Cure,
        key: "cure",
        name: "命綱",
        reading: "いのちづな",
        tier: 2,
        target: Target::Person,
        effect: "ほどけかけた命の糸を探り当て、結び直す。死ぬと決まった病も、命を落とすはずのお産も引き戻せる。ただし老いてほどける糸だけは、結び直せない。",
        origin: "疫病の年に七人の子を亡くした薬師オルドが、八人目の子の枕もとで、ほどけかけた糸を指先で探り当てた。オルドは『結べる糸と、結べない糸がある』とだけ書き残して死んだ。",
        learned_in_play: false,
    },
    SpellDef {
        spell: Spell::Quench,
        key: "quench",
        name: "火伏せ",
        reading: "ひぶせ",
        tier: 2,
        target: Target::Place,
        effect: "燃えている火を寝かしつける。その日のうちなら、焼け落ちるはずだった家財の大半が残る。",
        origin: "ひと晩で港町の半分を焼いた大火のあと、焼け出された瓦職人の娘ネーラが考えた。火を消すのではない。火に『眠れ』と言い聞かせるのだ。",
        learned_in_play: false,
    },
    SpellDef {
        spell: Spell::SkyTurn,
        key: "sky_turn",
        name: "空返し",
        reading: "そらがえし",
        tier: 3,
        target: Target::Place,
        effect: "居すわった空を返す。日照りには雨を、降りやまぬ長雨には晴れ間を呼び戻す。刈り入れの前でなければ意味がない。土地ひとつぶんの空が動くので、誰の目にも分かる。",
        origin: "三年続いた日照りの末に、雨を待つのをやめた羊飼いの老人ディーヴァが編んだ。山の向こうに居すわった雲を呼び返すかわりに、その年、彼はひと言も口をきかなかったという。",
        learned_in_play: false,
    },
    SpellDef {
        spell: Spell::FeverSend,
        key: "fever_send",
        name: "熱送り",
        reading: "ねつおくり",
        tier: 3,
        target: Target::Place,
        effect: "土地に居すわった流行り病を、まとめて送り出す。いま熱に倒れている者のうち、死ぬはずだった者も引き戻される。",
        origin: "流行り病で閉ざされた港町で、渡し守の女アストリが編んだ。病を小舟に乗せて沖へ送り出す形をしている。送られた熱がどこへ行ったのかは、誰も知らない。",
        learned_in_play: false,
    },
    SpellDef {
        spell: Spell::Green,
        key: "green",
        name: "青葉返し",
        reading: "あおばがえし",
        tier: 3,
        target: Target::Place,
        effect: "病んだ麦、霜や雹に打たれた畑を、刈り入れまでに立ち直らせる。",
        origin: "祠の祓いの所作は、ほとんどが形ばかりだ。だがその中にひとつだけ、本物の芯が混じっていることがある。",
        learned_in_play: true,
    },
    SpellDef {
        spell: Spell::Restore,
        key: "restore",
        name: "家伝の煎じ",
        reading: "かでんのせんじ",
        tier: 1,
        target: Target::Person,
        effect: "病み上がりの弱りを抜く。長患いのあと、いつまでも力の戻らない体に効く。",
        origin: "薬師の家に伝わる煎じ薬の手順。術と呼ぶにはつつましいが、芯は本物だ。",
        learned_in_play: true,
    },
    SpellDef {
        spell: Spell::Sicken,
        key: "sicken",
        name: "病み付け",
        reading: "やみつけ",
        tier: 2,
        target: Target::Person,
        effect: "ひとりの体に重い熱を入れる。命までは取らないが、長く臥せり、床上げのあとも弱りが残る。",
        origin: "熱冷ましを裏返したもの。セヴィアの弟子のひとりが、乳母に辛くあたった主人に一度だけ使い、それきり師のもとを去った。術は、作った者の手を離れれば、どちらにも転ぶ。",
        learned_in_play: false,
    },
    SpellDef {
        spell: Spell::Sever,
        key: "sever",
        name: "命断ち",
        reading: "いのちだち",
        tier: 2,
        target: Target::Person,
        effect: "命の糸を断つ。ひと晩のうちに、その人は眠るように衰えて死ぬ。見た者には、急な病としか思えない。",
        origin: "オルドが命綱を編んだ同じ年、同じ枕もとで生まれた。結べない糸を前に、長い苦しみだけでも終わらせてやりたいと願ったのが、はじまりだった。",
        learned_in_play: false,
    },
    SpellDef {
        spell: Spell::Kindle,
        key: "kindle",
        name: "火付け",
        reading: "ひつけ",
        tier: 2,
        target: Target::Person,
        effect: "その人の家に火を起こす。家財の大半が焼ける。火伏せを知る者には、たやすい裏返しだ。",
        origin: "ネーラが火伏せを編むより前に、火に『起きろ』と言う法は、とうにあった。誰が作ったかを語る者はいない。",
        learned_in_play: false,
    },
    SpellDef {
        spell: Spell::Wither,
        key: "wither",
        name: "枯らし",
        reading: "からし",
        tier: 3,
        target: Target::Place,
        effect: "土地の実りを枯らす。刈り入れ前なら麦に病が広がり、刈り入れのあとなら蔵の麦が腐る。",
        origin: "空返しの最初の失敗から生まれた。ディーヴァが呼び返したつもりの雲は、隣の谷の雨だった。隣の谷では、その年、麦が立ち枯れた。",
        learned_in_play: false,
    },
    SpellDef {
        spell: Spell::Ruin,
        key: "ruin",
        name: "地崩し",
        reading: "じくずし",
        tier: 3,
        target: Target::Place,
        effect: "大地を揺すって家々を崩す。崩れる屋根の下で、土地の人の何割かが死ぬ。何割かは、術者が決める。",
        origin: "坑道の落盤からただひとり生き残った坑夫イェルクが、坑主の館を崩すために編んだ。館は崩れた。坑夫たちの長屋も、同じ揺れで崩れた。",
        learned_in_play: false,
    },
];

/// A working that does harm.
pub fn harmful(s: Spell) -> bool {
    matches!(s, Spell::Sicken | Spell::Sever | Spell::Kindle | Spell::Wither | Spell::Ruin)
}

impl Spell {
    pub fn code(self) -> u8 {
        self as u8
    }
    pub fn from_code(c: i32) -> Spell {
        SPELLS.get(c.max(0) as usize).map_or(Spell::Mend, |d| d.spell)
    }
    pub fn def(self) -> &'static SpellDef {
        &SPELLS[self as usize]
    }
    pub fn by_key(key: &str) -> Option<Spell> {
        SPELLS.iter().find(|d| d.key == key).map(|d| d.spell)
    }
}

pub fn tier_name(t: u8) -> &'static str {
    match t {
        0 => "ささやかな術",
        1 => "身ひとつの術",
        2 => "命にかかわる術",
        _ => "土地ひとつを動かす術",
    }
}

pub fn knows_spell(w: &World, s: Spell) -> bool {
    w.player.spells.contains(&s.code())
}

/// Where a spell came from, in words (spells learned in play name the teacher and the place).
pub fn origin_text(w: &World, s: Spell) -> String {
    let d = s.def();
    if !d.learned_in_play {
        return d.origin.to_string();
    }
    let taught = w.player.deeds.iter().chain(w.log.notable.iter()).find(|&&e| w.log.get(e).map_or(false, |ev| ev.kind == EventKind::SpellTaught && ev.a == s.code() as i32 && ev.patient == PLAYER));
    let taught = taught.and_then(|&e| w.log.get(e)).or_else(|| w.log.events.iter().rev().find(|ev| ev.kind == EventKind::SpellTaught && ev.a == s.code() as i32));
    let Some(ev) = taught else { return d.origin.to_string() };
    let t = crate::narrate::person_ref(w, ev.actor, crate::narrate::RefStyle::Trade, ev.day);
    let place = crate::narrate::sname(w, ev.place);
    let when = crate::narrate::year_text(ev.day);
    match s {
        Spell::Green => {
            let old = w.s(ev.place).lore.iter().map(|l| &w.log.events[l.event.ix()]).filter(|e| e.place == ev.place && matches!(e.kind, EventKind::Blight | EventKind::Frost | EventKind::Hail)).min_by_key(|e| e.day);
            let past = match old {
                Some(e) => format!("{}の{}のとき、祠の者が畑に跪いて見つけた所作だという。", crate::narrate::year_text(e.day), weather_word(e.kind)),
                None => "いつ、誰が見つけたのかは、祠の者にももう分からない。".to_string(),
            };
            format!("{place}の祠に伝わる祓いの所作は、ほとんどが形ばかりだった。だがその中にひとつだけ、本物の芯が混じっていた。{past}{when}、{t}がそれをあなたに見せた。")
        }
        _ => {
            let master = w.p(ev.actor).life.iter().map(|&e| &w.log.events[e.ix()]).find(|e| e.kind == EventKind::TookUpWork && e.actor == ev.actor && e.third.is_some()).map(|e| e.third);
            let line = match master {
                Some(m) => format!("{t}が師匠の{}から受け継ぎ、さらに手を入れたもの。", w.p(m).given),
                None => format!("{t}が、身内の誰からともなく受け継いだもの。"),
            };
            format!("{place}の薬師の家に伝わる煎じ薬の手順。{line}{when}、あなたはそれを教わった。術と呼ぶにはつつましいが、芯は本物だ。")
        }
    }
}

fn weather_word(k: EventKind) -> &'static str {
    match k {
        EventKind::Blight => "麦の病",
        EventKind::Frost => "遅霜",
        EventKind::Hail => "雹",
        EventKind::Drought => "日照り",
        EventKind::LongRain => "長雨",
        _ => "凶作",
    }
}

// ----- the persona -------------------------------------------------------------------------------

pub fn persona(w: &World) -> &Persona {
    &w.player.personas[w.player.persona as usize]
}

pub fn persona_name(w: &World, ix: u8) -> String {
    w.player.personas.get(ix as usize).map_or("旅の者".to_string(), |p| p.name.clone())
}

pub fn persona_trade(w: &World, ix: u8) -> u8 {
    w.player.personas.get(ix as usize).map_or(0, |p| p.trade)
}

/// 「薬草売りのリオ」
pub fn persona_label(w: &World, ix: u8) -> String {
    format!("{}の{}", trade_name(persona_trade(w, ix)), persona_name(w, ix))
}

/// Give a name and a trade (reusing an earlier persona when it is the same).
pub fn set_persona(w: &mut World, name: &str, trade: u8) -> Result<u8, String> {
    let name = name.trim();
    let chars = name.chars().count();
    if chars == 0 || chars > 12 {
        return Err("name must be 1..=12 characters".to_string());
    }
    if name.chars().any(|c| c.is_control() || "{}「」【】<>".contains(c)) || names::find_forbidden(name).is_some() {
        return Err("that name cannot be used".to_string());
    }
    if trade as usize >= TRADES.len() {
        return Err(format!("unknown trade (one of {})", TRADES.iter().map(|t| t.0).collect::<Vec<_>>().join(", ")));
    }
    let ix = match w.player.personas.iter().position(|p| p.name == name && p.trade == trade) {
        Some(i) => i,
        None => {
            if w.player.personas.len() >= 200 {
                return Err("too many names".to_string());
            }
            w.player.personas.push(Persona { name: name.to_string(), trade, since: w.day });
            w.player.personas.len() - 1
        }
    };
    w.player.persona = ix as u8;
    if let Some(st) = w.player.stays.last_mut() {
        if st.to == 0 {
            st.persona = ix as u8;
        }
    }
    Ok(ix as u8)
}

// ----- troubles -----------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TroubleKind {
    Plague,
    Famine,
    Shortage,
    Drought,
    LongRain,
    Blight,
    Frost,
    Hail,
    Flood,
    Fire,
    HardWinter,
}

#[derive(Clone, Debug)]
pub struct Trouble {
    pub kind: TroubleKind,
    pub since: Day,
    pub event: EventId,
    /// The spell that could answer it.
    pub spell: Option<Spell>,
}

pub fn trouble_key(k: TroubleKind) -> &'static str {
    match k {
        TroubleKind::Plague => "plague",
        TroubleKind::Famine => "famine",
        TroubleKind::Shortage => "shortage",
        TroubleKind::Drought => "drought",
        TroubleKind::LongRain => "long_rain",
        TroubleKind::Blight => "blight",
        TroubleKind::Frost => "frost",
        TroubleKind::Hail => "hail",
        TroubleKind::Flood => "flood",
        TroubleKind::Fire => "fire",
        TroubleKind::HardWinter => "hard_winter",
    }
}

/// The trouble in a word, as people say it (日照り / 流行り病 …).
pub fn trouble_word(k: TroubleKind) -> &'static str {
    match k {
        TroubleKind::Plague => "流行り病",
        TroubleKind::Famine => "飢饉",
        TroubleKind::Shortage => "食べ物の不足",
        TroubleKind::Drought => "日照り",
        TroubleKind::LongRain => "長雨",
        TroubleKind::Blight => "麦の病",
        TroubleKind::Frost => "遅霜",
        TroubleKind::Hail => "雹の害",
        TroubleKind::Flood => "出水",
        TroubleKind::Fire => "火事",
        TroubleKind::HardWinter => "大雪",
    }
}

fn before_harvest(w: &World, s: SettleId) -> i32 {
    year_start(year_of(w.day)) + economy::harvest_doy(s) - w.day
}

/// The dominant village-scale trouble of a place today, if any (only what its people know).
pub fn trouble(w: &World, s: SettleId) -> Option<Trouble> {
    let st = w.s(s);
    let day = w.day;
    let t = |kind, since, event, spell| Some(Trouble { kind, since, event, spell });
    if st.plague_until >= day && st.plague_event.is_some() {
        return t(TroubleKind::Plague, w.log.events[st.plague_event.ix()].day, st.plague_event, Some(Spell::FeverSend));
    }
    if let Some(e) = w.log.get(st.fire_event) {
        if e.day == day {
            return t(TroubleKind::Fire, day, e.id, Some(Spell::Quench));
        }
    }
    if let Some(since) = st.shortage_since {
        if st.famine_event.is_some() {
            return t(TroubleKind::Famine, since, st.famine_event, None);
        }
        // a shortage behind a bad year that magic can still turn is told as that year's weather
        if !(weather_now(w, s).is_some() && before_harvest(w, s) > 0) {
            return t(TroubleKind::Shortage, since, st.shortage_event, None);
        }
    }
    if let Some((kind, ev)) = weather_now(w, s) {
        if before_harvest(w, s) > 0 {
            let spell = match kind {
                TroubleKind::Drought | TroubleKind::LongRain => Some(Spell::SkyTurn),
                TroubleKind::Blight | TroubleKind::Frost | TroubleKind::Hail => Some(Spell::Green),
                _ => None,
            };
            return t(kind, w.log.events[ev.ix()].day, ev, spell);
        }
    }
    if let Some(since) = st.shortage_since {
        return t(TroubleKind::Shortage, since, st.shortage_event, None);
    }
    if st.hard_winter_until >= day && st.winter_event.is_some() {
        return t(TroubleKind::HardWinter, w.log.events[st.winter_event.ix()].day, st.winter_event, None);
    }
    None
}

/// This year's bad weather, once it has shown itself.
fn weather_now(w: &World, s: SettleId) -> Option<(TroubleKind, EventId)> {
    let st = w.s(s);
    let ev = w.log.get(st.weather_event)?;
    if year_of(ev.day) != year_of(w.day) {
        return None;
    }
    let k = match st.weather {
        Weather::Drought => TroubleKind::Drought,
        Weather::LongRain => TroubleKind::LongRain,
        Weather::Blight => TroubleKind::Blight,
        Weather::Frost => TroubleKind::Frost,
        Weather::Hail => TroubleKind::Hail,
        Weather::Flood => TroubleKind::Flood,
        _ => return None,
    };
    Some((k, ev.id))
}

/// A trouble worth starting beside: village-scale, with time left to act.
fn start_worthy(w: &World, s: SettleId) -> Option<(i32, Trouble)> {
    let tr = trouble(w, s)?;
    let st = w.s(s);
    let rank = match tr.kind {
        TroubleKind::Plague if st.plague_until - w.day >= 25 => 0,
        TroubleKind::Drought | TroubleKind::LongRain | TroubleKind::Blight | TroubleKind::Frost | TroubleKind::Hail if before_harvest(w, s) >= 25 => 1,
        TroubleKind::Famine => 2,
        TroubleKind::Shortage => 3,
        _ => return None,
    };
    let kind = match st.kind {
        SettleKind::Village => 0,
        SettleKind::Hamlet => 1,
        SettleKind::Town => 4,
    };
    Some((kind * 10 + rank, tr))
}

/// Play begins beside a real trouble: the world is run on, day by day (it
/// is not told what to do), until some village has one, and the player
/// stands there. (At most three years; then the middle-sized village.)
pub fn place_player(w: &mut World) {
    for _ in 0..3 * DAYS_PER_YEAR {
        let best = (0..w.settlements.len()).map(SettleId::from_ix).filter_map(|s| start_worthy(w, s).map(|(r, _)| (r, s))).min();
        if let Some((_, s)) = best {
            begin_play(w, s);
            return;
        }
        w.step_day();
    }
    let mut villages: Vec<(i32, SettleId)> = w.settlements.iter().filter(|s| s.kind == SettleKind::Village).map(|s| (s.residents.len() as i32, s.id)).collect();
    villages.sort();
    let loc = villages.get(villages.len() / 2).map(|&(_, id)| id).unwrap_or(SettleId(0));
    begin_play(w, loc);
}

fn begin_play(w: &mut World, loc: SettleId) {
    w.play_start = w.day;
    w.player = Player::at(loc, w.day);
    // a name from a culture not spoken here
    let mut rng = Rng::keyed(w.seed, 0, 0, P::MAGE_NAME);
    let n = w.cultures.len().max(1) as u8;
    let culture = (w.s(loc).culture + 1 + rng.below(n.max(2) as u32 - 1) as u8) % n;
    let sex = if rng.permille(500) { Sex::Female } else { Sex::Male };
    let mut name = names::make_given(&mut rng, culture, sex);
    for _ in 0..20 {
        if !names::given_in_use(w, loc, &name) {
            break;
        }
        name = names::make_given(&mut rng, culture, sex);
    }
    w.player.personas.push(Persona { name, trade: 0, since: w.day });
    w.player.spells = (0..6).chain(8..13).collect();
    w.player.slot = 2;
    w.player.stays.push(Stay { place: loc, from: w.day, to: 0, persona: 0 });
    let ev = w.ev(EventKind::Sojourn, loc).actor(PLAYER).a(0).b(-1).sig(0).reason(Reason::Custom);
    w.commit(ev);
}

/// The player reaches a settlement (after `travel`).
pub fn arrive(w: &mut World, s: SettleId, from: SettleId) {
    let day = w.day;
    if let Some(st) = w.player.stays.last_mut() {
        if st.to == 0 {
            st.to = day;
        }
    }
    let persona = w.player.persona;
    w.player.stays.push(Stay { place: s, from: day, to: 0, persona });
    w.player.slot = 2;
    w.player.conv = None;
    let ev = w.ev(EventKind::Sojourn, s).actor(PLAYER).a(persona as i32).b(from.0 as i32).sig(0).reason(Reason::Custom);
    w.commit(ev);
    // old acquaintances on the street
    let cands: Vec<PersonId> = w.s(s).residents.iter().copied().filter(|&r| w.p(r).memo.is_some()).collect();
    let mut known = 0;
    for r in cands {
        if known >= 3 {
            break;
        }
        if try_recognize(w, r, 0) {
            known += 1;
        }
    }
}

/// The stay the player is in now.
pub fn current_stay(w: &World) -> Option<Stay> {
    w.player.stays.last().copied().filter(|s| s.to == 0)
}

// ----- memory of the traveller -------------------------------------------------------------------

pub fn memo(w: &World, p: PersonId) -> Option<&Memo> {
    if is_figure(p) || p.is_none() {
        return None;
    }
    w.p(p).memo.as_deref()
}

/// `p` meets the traveller today (a conversation, a deed seen up close).
pub fn meet(w: &mut World, p: PersonId) -> &mut Memo {
    let day = w.day;
    let persona = w.player.persona;
    insert_sorted(&mut w.player.met, p);
    let x = w.pm(p);
    let m = x.memo.get_or_insert_with(|| Box::new(Memo::new(day, persona)));
    if m.last != day || m.meetings == 0 {
        m.meetings = m.meetings.saturating_add(1);
    }
    if m.persona != persona {
        m.persona = persona;
        m.named = false;
    }
    m.last = day;
    m
}

fn bump(v: i8, by: i32) -> i8 {
    (v as i32 + by).clamp(-100, 100) as i8
}

fn bump_u(v: u8, by: i32) -> u8 {
    (v as i32 + by).clamp(0, 100) as u8
}

pub fn add_regard(w: &mut World, p: PersonId, by: i32) {
    if let Some(m) = w.pm(p).memo.as_mut() {
        m.regard = bump(m.regard, by);
    }
}

pub fn add_awe(w: &mut World, p: PersonId, by: i32) {
    if let Some(m) = w.pm(p).memo.as_mut() {
        m.awe = bump_u(m.awe, by);
    }
}

pub fn add_fear(w: &mut World, p: PersonId, by: i32) {
    if let Some(m) = w.pm(p).memo.as_mut() {
        m.fear = bump_u(m.fear, by);
    }
}

/// Years since `p` last saw the traveller.
pub fn years_since_seen(w: &World, p: PersonId) -> Option<i32> {
    memo(w, p).map(|m| (w.day - m.last) / DAYS_PER_YEAR)
}

/// Someone who has not seen the traveller for ten years or more looks twice
/// at the unchanged face. Returns true when they know it again (and logs it).
pub fn try_recognize(w: &mut World, p: PersonId, salt: i64) -> bool {
    let day = w.day;
    let Some(m) = memo(w, p) else { return false };
    let x = w.p(p);
    if !x.present() || !x.health.is_up() || x.home != w.player.loc || day - m.last < 10 * DAYS_PER_YEAR || m.recognized > m.last || x.age_on(day) < 6 {
        return false;
    }
    let same_name = persona_name(w, m.persona) == persona(w).name;
    let knew = m.meetings.min(6) as i32 * 70 + m.saw.len() as i32 * 150 + m.awe as i32 * 2 + (m.regard as i32).abs() / 2;
    let chance = 80 + knew + x.traits.sociable as i32 / 2 + x.traits.bold as i32 / 4 + if same_name { 220 } else { 0 } - ((day - m.last) / DAYS_PER_YEAR - 10) * 6;
    let mut rng = Rng::keyed(w.seed, p.0 as u64, day as i64 ^ (salt << 32), P::RECOGNIZE);
    let (then, years) = (m.persona, (day - m.last) / DAYS_PER_YEAR);
    if !rng.permille(chance.clamp(40, 920) as u32) {
        return false;
    }
    let mut wit = mind::neighbours(w, p, &mut rng, 2, 10);
    wit.retain(|&q| q != p);
    let mut ev = w.ev(EventKind::Recognized, w.p(p).home).actor(p).patient(PLAYER).a(years).b(then as i32).sig(2).reason(Reason::Magic);
    ev.witnesses = wit;
    w.commit(ev);
    if let Some(m) = w.pm(p).memo.as_mut() {
        m.recognized = day;
        m.awe = bump_u(m.awe, 15);
    }
    true
}

// ----- the deed ------------------------------------------------------------------------------------

pub struct DeedInfo {
    pub spell: Spell,
    pub open: bool,
    pub averted: bool,
    pub lives: i32,
    pub persona: u8,
}

pub fn deed_b(open: bool, averted: bool, lives: i32, persona: u8) -> i32 {
    ((persona as i32) << 16) | (lives.clamp(0, 4095) << 2) | ((averted as i32) << 1) | open as i32
}

pub fn deed_info(ev: &Event) -> DeedInfo {
    DeedInfo { spell: Spell::from_code(ev.a), open: ev.b & 1 == 1, averted: ev.b & 2 == 2, lives: (ev.b >> 2) & 4095, persona: ((ev.b >> 16) & 0xff) as u8 }
}

pub fn deed_tier(ev: &Event) -> u8 {
    deed_info(ev).spell.def().tier
}

/// 0 morning, 1 midday, 2 evening, 3 night.
pub fn slot_key(s: u8) -> &'static str {
    ["morning", "midday", "evening", "night"][s.min(3) as usize]
}

pub fn slot_from_key(k: &str) -> Option<u8> {
    ["morning", "midday", "evening", "night"].iter().position(|&x| x == k).map(|i| i as u8)
}

/// Work a spell. `target` is a person standing here (for spells on a
/// person); `open`: done before people's eyes, or hidden; `slot`: the time
/// of day (default: midday when open, night when hidden).
pub fn cast(w: &mut World, spell: Spell, target: PersonId, open: bool, slot: Option<u8>) -> Result<EventId, String> {
    cast_with(w, spell, target, open, slot, 25)
}

/// `cast`, with the share (percent) of the people a calamity takes.
pub fn cast_with(w: &mut World, spell: Spell, target: PersonId, open: bool, slot: Option<u8>, share: i32) -> Result<EventId, String> {
    let here = w.player.loc;
    let day = w.day;
    if w.player.travelling.is_some() {
        return Err("on the road".to_string());
    }
    if !knows_spell(w, spell) {
        return Err(format!("you do not know {}", spell.def().name));
    }
    let def = spell.def();
    if def.target == Target::Person {
        if target.is_none() || target.ix() >= w.persons.len() {
            return Err(format!("{} needs a person to work on", def.name));
        }
        if !w.present(target) || w.p(target).home != here {
            return Err("that person is not here".to_string());
        }
    }
    let mut victims: Vec<PersonId> = Vec::new();
    let (patient, lives, averted, cause): (PersonId, i32, bool, EventId) = match spell {
        Spell::Sicken => {
            if !w.p(target).health.is_up() {
                return Err("they are already abed".to_string());
            }
            (target, 1, false, EventId::NONE)
        }
        Spell::Sever => (target, 1, false, EventId::NONE),
        Spell::Kindle => {
            let h = w.p(target).household;
            (target, w.h(h).members.len() as i32, false, EventId::NONE)
        }
        Spell::Wither => {
            let pop = w.s(here).residents.len() as i32;
            if before_harvest(w, here) <= 0 && w.s(here).food <= 0 {
                return Err("there is nothing left here to wither".to_string());
            }
            (PersonId::NONE, pop, false, EventId::NONE)
        }
        Spell::Ruin => {
            if !(5..=95).contains(&share) {
                return Err("share must be 5..=95 (percent)".to_string());
            }
            let rs = w.s(here).residents.clone();
            let mut order: Vec<(u64, PersonId)> = rs.iter().map(|&r| (crate::rng::hash4(w.seed, r.0 as u64, day as u64, P::DEED_WITNESS as u64 + 100), r)).collect();
            order.sort();
            let n = ((rs.len() as i32 * share + 50) / 100).max(1) as usize;
            victims = order.into_iter().take(n).map(|x| x.1).collect();
            victims.sort();
            (PersonId::NONE, victims.len() as i32, false, EventId::NONE)
        }
        Spell::Mend => {
            let h = w.p(target).household;
            w.hm(h).wealth += 6;
            (target, 0, false, EventId::NONE)
        }
        Spell::Ease => {
            let p = target;
            match w.p(p).health {
                Health::Ill { outcome, outcome_day, onset, .. } => {
                    let new_day = if outcome == Outcome::Die { outcome_day + 12 } else { (day + 1).min(outcome_day) };
                    reschedule(w, outcome_day, new_day, Scheduled::IllnessEnds(p));
                    if let Health::Ill { outcome: o, outcome_day: od, .. } = &mut w.pm(p).health {
                        *od = new_day;
                        if *o == Outcome::RecoverFrail {
                            *o = Outcome::Recover;
                        }
                    }
                    (p, 0, false, onset)
                }
                Health::Failing { since, bed_day, end_day, onset } => {
                    reschedule(w, bed_day, bed_day + 20, Scheduled::TakesToBed(p));
                    w.pm(p).health = Health::Failing { since, bed_day: bed_day + 20, end_day: end_day + 20, onset };
                    (p, 0, false, onset)
                }
                Health::Bedridden { since, end_day, onset } => {
                    reschedule(w, end_day, end_day + 20, Scheduled::DeclineEnds(p));
                    w.pm(p).health = Health::Bedridden { since, end_day: end_day + 20, onset };
                    (p, 0, false, onset)
                }
                _ => return Err("there is no fever or pain to ease".to_string()),
            }
        }
        Spell::Cure => {
            let p = target;
            if let Some(pg) = w.p(p).pregnancy {
                if pg.fatal {
                    w.pm(p).pregnancy = Some(Pregnancy { fatal: false, ..pg });
                    (p, 1, true, pg.conceived)
                } else if matches!(w.p(p).health, Health::Ill { .. }) {
                    cure_illness(w, p)?
                } else {
                    return Err("mother and child are well; there is no thread to tie".to_string());
                }
            } else {
                match w.p(p).health {
                    Health::Ill { .. } => cure_illness(w, p)?,
                    Health::Failing { .. } | Health::Bedridden { .. } => return Err("the thread of old age cannot be tied again".to_string()),
                    _ => return Err("no thread is coming loose".to_string()),
                }
            }
        }
        Spell::Restore => {
            if w.p(target).health != Health::Frail {
                return Err("only for lasting weakness after an illness".to_string());
            }
            w.pm(target).health = Health::Well;
            (target, 1, false, EventId::NONE)
        }
        Spell::Quench => {
            let st = w.s(here);
            let Some(fire) = w.log.get(st.fire_event).filter(|e| e.day == day).cloned() else { return Err("nothing is burning here today".to_string()) };
            if w.player.deeds.iter().any(|&d| w.log.events[d.ix()].causes.contains(&fire.id)) {
                return Err("the fire is already asleep".to_string());
            }
            let h = HouseId(fire.b.max(0) as u32);
            let back = fire.a * 2 / 3;
            w.hm(h).wealth += back;
            let n = w.h(h).members.len() as i32;
            (fire.actor, n, false, fire.id)
        }
        Spell::SkyTurn | Spell::Green => {
            let Some((kind, ev)) = weather_now(w, here) else { return Err("the sky here needs no turning".to_string()) };
            let fits = match spell {
                Spell::SkyTurn => matches!(kind, TroubleKind::Drought | TroubleKind::LongRain),
                _ => matches!(kind, TroubleKind::Blight | TroubleKind::Frost | TroubleKind::Hail),
            };
            if !fits {
                return Err(format!("{} does not answer this year's trouble", def.name));
            }
            if before_harvest(w, here) <= 0 {
                return Err("the harvest is already in".to_string());
            }
            let late = before_harvest(w, here) < 30;
            w.sm(here).weather = if late { Weather::Poor } else { Weather::Normal };
            w.sm(here).weather_event = EventId::NONE;
            let lives: i32 = w.s(here).households.iter().filter(|&&h| w.h(h).plots > 0).map(|&h| w.h(h).members.len() as i32).sum();
            (PersonId::NONE, lives, false, ev)
        }
        Spell::FeverSend => {
            let st = w.s(here);
            if st.plague_until < day || st.plague_event.is_none() {
                return Err("there is no fever here to send away".to_string());
            }
            let (until, ev) = (st.plague_until, st.plague_event);
            reschedule(w, until + 1, day + 1, Scheduled::EpidemicEnds(here));
            w.sm(here).plague_until = day;
            let mut saved = 0;
            let rs = w.s(here).residents.clone();
            for r in rs {
                if let Health::Ill { cause: Reason::Plague, outcome, .. } = &mut w.pm(r).health {
                    if *outcome == Outcome::Die {
                        *outcome = Outcome::Recover;
                        saved += 1;
                    }
                }
            }
            let pop = w.s(here).residents.len() as i32;
            (PersonId::NONE, saved + pop / 8, saved > 0, ev)
        }
    };
    let slot = slot.unwrap_or(if open { 1 } else { 3 }).min(3);
    w.player.slot = slot;
    let tier = def.tier;
    let witnesses = deed_witnesses(w, spell, if patient.is_some() { patient } else { target }, open, slot);
    let sig = match (tier, open) {
        (0, _) => 0,
        (1, _) => 1,
        (2, true) => 3,
        (2, false) => 2,
        (_, true) => 4,
        (_, false) => 3,
    };
    let persona = w.player.persona;
    let mut ev = w.ev(EventKind::Deed, here).actor(PLAYER).patient(patient).a(spell.code() as i32).b(deed_b(open, averted, lives, persona)).sig(sig).reason(Reason::Magic).cause(cause);
    ev.slot = slot;
    ev.witnesses = witnesses;
    let id = w.commit(ev);
    after_deed(w, id);
    if harmful(spell) {
        harm(w, id, spell, target, &victims);
    }
    Ok(id)
}

/// What a harmful working does, after the deed is in the log: ordinary
/// events with the deed as their cause, so that graves, succession,
/// orphans, help and lore all follow by the usual ways.
fn harm(w: &mut World, deed: EventId, spell: Spell, target: PersonId, victims: &[PersonId]) {
    let here = w.player.loc;
    let day = w.day;
    match spell {
        Spell::Sicken => {
            let mut rng = Rng::keyed(w.seed, target.0 as u64, day as i64, P::DEED_WITNESS + 7);
            let length = 30 + rng.below(30) as i32;
            let was_frail = w.p(target).health == Health::Frail;
            let ev = w.ev(EventKind::FellIll, here).actor(target).a(3).sig(1).reason(Reason::Magic).cause(deed);
            let onset = w.commit(ev);
            w.pm(target).health = Health::Ill { since: day, severity: 3, cause: Reason::Illness, outcome: Outcome::RecoverFrail, outcome_day: day + length, onset, was_frail };
            w.schedule(day + length, Scheduled::IllnessEnds(target));
        }
        Spell::Sever => {
            if w.present(target) {
                crate::life::die(w, target, DeathCause::Withered, Reason::Magic, [deed, EventId::NONE]);
            }
        }
        Spell::Kindle => {
            let h = w.p(target).household;
            let head = w.h(h).head;
            let loss = w.h(h).wealth * 8 / 10;
            w.hm(h).wealth -= loss;
            let ev = w.ev(EventKind::Fire, here).sig(3).actor(head).a(loss).b(h.0 as i32).reason(Reason::Magic).cause(deed);
            let fire = w.commit(ev);
            w.sm(here).fire_event = fire;
            if w.present(head) {
                if let Some(helper) = mind::pick_helper(w, head) {
                    mind::help(w, helper, head, 0, fire);
                }
            }
        }
        Spell::Wither => {
            if before_harvest(w, here) > 0 {
                w.sm(here).weather = Weather::Blight;
                let ev = w.ev(EventKind::Blight, here).sig(3).reason(Reason::Magic).cause(deed);
                let id = w.commit(ev);
                w.sm(here).weather_event = id;
            } else {
                let st = w.sm(here);
                st.food /= 3;
            }
        }
        Spell::Ruin => {
            // the roofs come down on the houses of the dead; then the dead
            let mut houses: Vec<HouseId> = victims.iter().map(|&v| w.p(v).household).collect();
            houses.sort();
            houses.dedup();
            for h in houses {
                let loss = w.h(h).wealth * 7 / 10;
                w.hm(h).wealth -= loss;
            }
            for &v in victims {
                if w.present(v) {
                    crate::life::die(w, v, DeathCause::Calamity, Reason::Magic, [deed, EventId::NONE]);
                }
            }
        }
        _ => {}
    }
}

fn reschedule(w: &mut World, from: Day, to: Day, item: Scheduled) {
    if from > w.day {
        w.unschedule(from, item);
    }
    if to > w.day {
        w.schedule(to, item);
    }
}

fn cure_illness(w: &mut World, p: PersonId) -> Result<(PersonId, i32, bool, EventId), String> {
    let day = w.day;
    let Health::Ill { outcome, outcome_day, onset, .. } = w.p(p).health else { return Err("no illness".to_string()) };
    let averted = outcome == Outcome::Die;
    let new_day = if averted { (day + 3).min(outcome_day.max(day + 1)) } else { (day + 1).min(outcome_day) };
    reschedule(w, outcome_day, new_day, Scheduled::IllnessEnds(p));
    if let Health::Ill { outcome: o, outcome_day: od, .. } = &mut w.pm(p).health {
        *o = Outcome::Recover;
        *od = new_day;
    }
    Ok((p, averted as i32, averted, onset))
}

/// Who saw the caster. Open: those around (the household and neighbours of
/// the one it was for; for a village-scale working, a crowd). Hidden: few or
/// none — by the hour and the size of the working; at night it is the
/// sleepless who see (children, the old).
fn deed_witnesses(w: &World, spell: Spell, anchor: PersonId, open: bool, slot: u8) -> Vec<PersonId> {
    let day = w.day;
    let here = w.player.loc;
    let tier = spell.def().tier;
    let mut rng = Rng::keyed(w.seed, (spell.code() as u64) << 32 | anchor.0 as u64, day as i64, P::DEED_WITNESS);
    let rs = &w.s(here).residents;
    let able = |q: PersonId| w.present(q) && w.p(q).health.is_up() && w.p(q).age_on(day) >= 6 && q != anchor;
    let mut out: Vec<PersonId> = Vec::new();
    // someone in the place to stand beside, for a working on the place itself
    let anchor = if anchor.is_some() && w.present(anchor) {
        anchor
    } else if rs.is_empty() {
        return out;
    } else {
        rs[rng.below(rs.len() as u32) as usize]
    };
    if open {
        if spell.def().target == Target::Person {
            for &m in &w.h(w.p(anchor).household).members {
                if able(m) && out.len() < 5 {
                    out.push(m);
                }
            }
            for q in mind::neighbours(w, anchor, &mut rng, if tier >= 2 { 5 } else { 2 }, 6) {
                if able(q) && !out.contains(&q) {
                    out.push(q);
                }
            }
        } else {
            let want = if tier >= 3 { 12 } else { 6 };
            for _ in 0..want * 4 {
                if out.len() >= want || rs.is_empty() {
                    break;
                }
                let q = rs[rng.below(rs.len() as u32) as usize];
                if able(q) && !out.contains(&q) && (slot != 3 || w.p(q).age_on(day) >= 14) {
                    out.push(q);
                }
            }
        }
        if w.present(anchor) && anchor != PersonId::NONE && spell.def().target == Target::Place && !out.contains(&anchor) && able(anchor) {
            out.push(anchor);
        }
        return out;
    }
    // hidden
    let chance = match (tier, slot) {
        (0 | 1, 3) => 30,
        (0 | 1, _) => 180,
        (2, 3) => 180,
        (2, _) => 420,
        (_, 3) => 260,
        _ => 520,
    };
    let n = if rng.permille(chance) { 1 + rng.permille(chance / 3) as usize } else { 0 };
    for _ in 0..12 {
        if out.len() >= n {
            break;
        }
        let near = mind::neighbours(w, anchor, &mut rng, 3, 6);
        // at night the wakeful see: a child at the window, the old who cannot sleep
        let pick = if slot == 3 { near.iter().copied().find(|&q| { let a = w.p(q).age_on(day); a < 14 || a >= 60 }) } else { None }.or_else(|| near.first().copied());
        if let Some(q) = pick {
            if able(q) && !out.contains(&q) {
                out.push(q);
            }
        }
    }
    out
}

/// Those who saw it, and the house it was done for, make of it what they will.
fn after_deed(w: &mut World, id: EventId) {
    let ev = w.log.events[id.ix()].clone();
    let info = deed_info(&ev);
    let tier = info.spell.def().tier as i32;
    let day = w.day;
    w.player.deeds.push(id);
    for &q in &ev.witnesses {
        let t = w.p(q).traits;
        let close = ev.patient.is_some() && (ev.patient == q || w.p(q).household == w.p(ev.patient).household);
        let m = meet(w, q);
        if m.saw.len() >= 4 {
            m.saw.remove(0);
        }
        m.saw.push(id);
        if harmful(info.spell) {
            // terror and hatred, aimed at the face they saw
            m.regard = bump(m.regard, if close { -90 } else { -60 });
            m.fear = bump_u(m.fear, 50 + tier * 10);
            m.awe = bump_u(m.awe, 20);
            continue;
        }
        let thanks = if close { [8, 15, 45, 30][tier as usize] } else { [2, 4, 12, 25][tier as usize] };
        m.regard = bump(m.regard, thanks);
        m.awe = bump_u(m.awe, [3, 8, 30, 45][tier as usize]);
        // what the old ways call it: those who hold to them are afraid of it
        if tier >= 2 && t.traditional > 25 {
            m.fear = bump_u(m.fear, (t.traditional as i32 - 15) / 2 + if info.open { 10 } else { 20 });
            m.regard = bump(m.regard, -(t.traditional as i32) / 5);
        }
    }
    // the one it was done for, when they knew it (open, or awake to see it)
    if harmful(info.spell) {
        return;
    }
    if info.open && ev.patient.is_some() && w.present(ev.patient) {
        let m = meet(w, ev.patient);
        m.regard = bump(m.regard, [10, 20, 60, 40][tier as usize]);
        m.awe = bump_u(m.awe, [2, 6, 30, 40][tier as usize]);
        if !m.saw.contains(&id) {
            if m.saw.len() >= 4 {
                m.saw.remove(0);
            }
            m.saw.push(id);
        }
    }
    // a family story: the house knows (it saw, or it had spoken with the traveller just before)
    if ev.patient.is_some() && w.present(ev.patient) && tier >= 1 {
        let h = w.p(ev.patient).household;
        let knew = info.open || w.h(h).members.iter().any(|&m| ev.witnesses.contains(&m) || memo(w, m).map_or(false, |x| day - x.last <= 10));
        if knew && !w.h(h).tales.contains(&id) {
            let hh = w.hm(h);
            if hh.tales.len() >= 3 {
                hh.tales.remove(0);
            }
            hh.tales.push(id);
        }
    }
}

// ----- deeds in lore -------------------------------------------------------------------------------

/// How strongly a place takes up a deed: by its size, how many lives it
/// changed, who saw it, and how rare such a thing is there. Small favours
/// never become stories (`None`).
pub fn deed_lore(w: &World, ev: &Event, rarity: u8) -> Option<Lore> {
    let info = deed_info(ev);
    let tier = info.spell.def().tier;
    if tier < 2 {
        return None;
    }
    let adults = ev.witnesses.iter().filter(|&&q| w.p(q).age_on(ev.day) >= 16).count() as i32;
    let mut s = if tier >= 3 { 110 } else { 55 };
    s += (info.lives * 6).min(60) + if info.averted { 10 } else { 0 };
    s += if info.open { 30 + (ev.witnesses.len() as i32).min(12) * 3 } else { adults * 8 };
    s += if rarity == 255 { 20 } else { (rarity as i32).min(20) };
    let var = attribution(w, ev, &info, adults);
    Some(Lore { event: ev.id, var, strength: s.clamp(10, 250) as u8, stage: Stage::Living, learned: ev.day, via: PersonId::NONE, from: SettleId::NONE, hops: 0, rarity })
}

/// Whom the place credits with a deed. Open: the traveller (the truth). Hidden:
/// if a grown witness saw the caster, the traveller is whispered of (the
/// truth, told as rumour); otherwise someone or something else is credited —
/// the local healer who sat by the bed, the shrine keeper whose prayers were
/// said, the shrine's god, or heaven's luck — or, where people had just been
/// talking with a learned stranger, "that traveller".
fn attribution(w: &World, ev: &Event, info: &DeedInfo, adult_witnesses: i32) -> Variant {
    if info.open || adult_witnesses > 0 {
        return Variant::TRUE;
    }
    let day = ev.day;
    let here = ev.place;
    let mut rng = Rng::keyed(w.seed, ev.id.0 as u64, day as i64, P::ATTRIBUTION);
    let who = |p: PersonId| Variant { op: VarOp::WhoSwap, n: 0, who: p };
    if harmful(info.spell) {
        // a harm nobody saw done: somebody's curse (the victim's enemy), the mountain's god, or fate
        if matches!(info.spell, Spell::Sicken | Spell::Sever | Spell::Kindle) && ev.patient.is_some() {
            if let Some((foe, _)) = mind::enemy_at_home(w, ev.patient) {
                if rng.permille(550) {
                    return who(foe);
                }
            }
        }
        return match info.spell {
            Spell::Wither | Spell::Ruin if rng.permille(550) => who(SHRINE),
            _ => who(HEAVEN),
        };
    }
    let talked = w.s(here).residents.iter().any(|&r| memo(w, r).map_or(false, |m| day - m.last <= 10 && m.named) && (ev.patient.is_none() || w.p(r).household == w.p(ev.patient).household));
    if talked && learned_trade(persona_trade(w, info.persona)) && rng.permille(650) {
        return who(crate::lore::UNKNOWN_TRAVELLER);
    }
    let of_trade = |o: Occupation| -> Option<PersonId> { w.s(here).residents.iter().copied().filter(|&r| w.p(r).occupation == o && w.p(r).age_on(day) >= 20).min_by_key(|&r| (w.p(r).born, r)) };
    match info.spell {
        Spell::Cure | Spell::Ease | Spell::Restore => {
            if let Some(h) = of_trade(Occupation::Healer).filter(|_| rng.permille(550)) {
                return who(h);
            }
        }
        _ => {
            if let Some(k) = of_trade(Occupation::ShrineKeeper).filter(|_| rng.permille(600)) {
                return who(k);
            }
        }
    }
    if rng.permille(500) {
        who(SHRINE)
    } else {
        who(HEAVEN)
    }
}

/// A retelling of a deed across a road or a generation: the credit drifts
/// (to the shrine, to a famous name of the place, to "a traveller" whose name
/// is forgotten), or a moral is added; far away it may be told as local.
pub fn mutate_deed(w: &World, here: SettleId, l: &Lore, generation: bool, rng: &mut Rng) -> Variant {
    let ev = &w.log.events[l.event.ix()];
    let famous = w.s(here).lore.iter().filter(|x| x.strength >= 70 && x.event != l.event).map(|x| w.log.events[x.event.ix()].actor).find(|&x| x.is_some() && x.ix() < w.persons.len() && w.p(x).home == here && w.p(x).born + 16 * DAYS_PER_YEAR <= ev.day);
    let foreign = l.from.is_some() && ev.place != here;
    let ws = [
        if generation { 30 } else { 10 },                        // the name is forgotten: "a traveller"
        if generation { 26 } else { 8 },                         // the shrine's god did it
        if famous.is_some() { 18 } else { 0 },                   // a famous local did it
        if foreign && generation { 18 } else { 0 },              // it happened here
        24,                                                      // a moral
    ];
    let var = |op, n, who| Variant { op, n, who };
    match rng.weighted(&ws) {
        Some(0) => var(VarOp::WhoSwap, 0, crate::lore::UNKNOWN_TRAVELLER),
        Some(1) => var(VarOp::WhoSwap, 0, SHRINE),
        Some(2) => var(VarOp::WhoSwap, 0, famous.unwrap_or(SHRINE)),
        Some(3) => var(VarOp::PlaceLocal, here.0 as i32, PersonId::NONE),
        _ => var(VarOp::Moralized, 1 + rng.below(4) as i32, PersonId::NONE),
    }
}

/// The lore entry of a deed in a place, if it is still told there.
pub fn deed_told(w: &World, s: SettleId, deed: EventId) -> Option<&Lore> {
    w.s(s).lore.iter().find(|l| l.event == deed)
}

// ----- remembrance days ----------------------------------------------------------------------------

/// Once a day: a village-scale deed still told strongly on its first
/// anniversary founds a remembrance day; each later anniversary is kept
/// while the story lives (keeping it keeps the story alive), and lapses
/// when it is forgotten.
pub fn daily(w: &mut World) {
    let day = w.day;
    if w.player.deeds.is_empty() {
        return;
    }
    let deeds = w.player.deeds.clone();
    for d in deeds {
        let ev = &w.log.events[d.ix()];
        if ev.day + DAYS_PER_YEAR != day || deed_tier(ev) < 3 {
            continue;
        }
        let s = ev.place;
        if w.s(s).feasts.iter().any(|f| f.event == d) {
            continue;
        }
        if deed_told(w, s, d).map_or(false, |l| l.strength >= 140) {
            w.sm(s).feasts.push(Feast { event: d, founded: day });
            let ev = w.ev(EventKind::Remembrance, s).a(1).b(1).sig(2).reason(Reason::Custom).cause(d);
            w.commit(ev);
        }
    }
    for i in 0..w.settlements.len() {
        let s = SettleId::from_ix(i);
        if w.s(s).feasts.is_empty() {
            continue;
        }
        let feasts = w.s(s).feasts.clone();
        for f in feasts {
            let ev_day = w.log.events[f.event.ix()].day;
            if day <= f.founded || (day - ev_day) % DAYS_PER_YEAR != 0 {
                continue;
            }
            let told = w.s(s).lore.iter().position(|l| l.event == f.event);
            match told {
                Some(ix) => {
                    let l = &mut w.sm(s).lore[ix];
                    l.strength = l.strength.saturating_add(6).min(250);
                    let ev = w.ev(EventKind::Remembrance, s).a(0).b((day - ev_day) / DAYS_PER_YEAR).sig(1).reason(Reason::Custom).cause(f.event);
                    w.commit(ev);
                }
                None => w.sm(s).feasts.retain(|x| x.event != f.event),
            }
        }
    }
}

/// The remembrance day of a place that falls today, if any.
pub fn feast_today(w: &World, s: SettleId) -> Option<Feast> {
    w.s(s).feasts.iter().copied().find(|f| {
        let d = w.log.events[f.event.ix()].day;
        w.day >= f.founded && (w.day - d) % DAYS_PER_YEAR == 0
    })
}

/// The name a place gives its remembrance day, from the story as told there.
pub fn feast_name(w: &World, s: SettleId, f: &Feast) -> String {
    let ev = &w.log.events[f.event.ix()];
    let info = deed_info(ev);
    let told = deed_told(w, s, f.event).map_or(Variant::TRUE, |l| l.var);
    let what = match info.spell {
        Spell::SkyTurn => {
            let cause = ev.causes.iter().filter_map(|&c| w.log.get(c)).next().map(|e| e.kind);
            if cause == Some(EventKind::LongRain) {
                "晴れ"
            } else {
                "雨"
            }
        }
        Spell::FeverSend => "熱送り",
        Spell::Green => "青葉",
        Spell::Quench => "火伏せ",
        _ => "恵み",
    };
    let who = if told.op == VarOp::WhoSwap { told.who } else { PLAYER };
    if harmful(info.spell) {
        let what = match info.spell {
            Spell::Ruin => "崩れ",
            Spell::Wither => "立ち枯れ",
            _ => "災い",
        };
        return match who {
            PLAYER => format!("{}の{what}の弔い日", persona_name(w, info.persona)),
            SHRINE => "山鎮めの日".to_string(),
            HEAVEN => if info.spell == Spell::Ruin { "星落ちの弔い日".to_string() } else { format!("{what}の弔い日") },
            p if p.ix() < w.persons.len() => format!("{}の祟りの弔い日", w.p(p).given),
            _ => format!("{what}の弔い日"),
        };
    }
    match who {
        PLAYER => format!("{}の{what}の日", persona_name(w, info.persona)),
        SHRINE => match info.spell {
            Spell::SkyTurn => "雨乞いの祭り".to_string(),
            Spell::FeverSend => "熱送りの祭り".to_string(),
            _ => format!("祠の{what}の祭り"),
        },
        HEAVEN => format!("恵みの{what}の日"),
        p if p == crate::lore::UNKNOWN_TRAVELLER => format!("旅人の{what}の日"),
        p if p.ix() < w.persons.len() => format!("{}の{what}の日", w.p(p).given),
        _ => format!("{what}の日"),
    }
}

// ----- what people here say of the traveller -------------------------------------------------------

/// A trouble the player stood by and let run its course here: (the trouble's
/// event, the deaths it brought while the player was about or after).
pub fn idle_through(w: &World, s: SettleId) -> Option<(EventId, i32)> {
    for stay in w.player.stays.iter().rev().filter(|st| st.place == s) {
        let to = if stay.to == 0 { w.day } else { stay.to };
        let acted = w.player.deeds.iter().any(|&d| {
            let e = &w.log.events[d.ix()];
            e.place == s && e.day >= stay.from && e.day <= to && deed_tier(e) >= 2
        });
        if acted {
            continue;
        }
        let trouble = w.log.at(s).iter().map(|&e| &w.log.events[e.ix()]).filter(|e| e.day <= to && e.day + 200 >= stay.from && matches!(e.kind, EventKind::EpidemicBegan | EventKind::Drought | EventKind::LongRain | EventKind::Blight | EventKind::Famine | EventKind::ShortageBegan)).last();
        if let Some(t) = trouble {
            let deaths = w.log.at(s).iter().map(|&e| &w.log.events[e.ix()]).filter(|e| e.kind == EventKind::Died && e.day >= t.day && e.day <= t.day + DAYS_PER_YEAR && matches!(DeathCause::from_code(e.a), DeathCause::Plague | DeathCause::Hunger | DeathCause::Illness | DeathCause::Cold)).count() as i32;
            if deaths > 0 {
                return Some((t.id, deaths));
            }
        }
    }
    None
}

/// The player's deeds done in a place, oldest first.
pub fn deeds_at(w: &World, s: SettleId) -> Vec<EventId> {
    w.player.deeds.iter().copied().filter(|&d| w.log.events[d.ix()].place == s).collect()
}

/// Whether `p` knows of the player's deed `d` (saw it, it was done for their house, or it is told here).
pub fn knows_deed(w: &World, p: PersonId, d: EventId) -> bool {
    if memo(w, p).map_or(false, |m| m.saw.contains(&d)) {
        return true;
    }
    if w.present(p) && w.h(w.p(p).household).tales.contains(&d) {
        return true;
    }
    lore::knows(w, p, d)
}
