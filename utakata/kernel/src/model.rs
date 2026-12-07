//! Plain data of the world: people, households, settlements, routes, realms,
//! the player's presence and the dated queue. No behaviour beyond tiny
//! accessors lives here, so later layers (minds, politics, the mage) can
//! attach to these structs without rewriting them.

use crate::events::Reason;
use crate::ids::*;
use crate::time::Day;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sex {
    Male,
    Female,
}

/// What a person does. `Apprentice` and `Elder` are stages: the craft itself is
/// kept in `Person::trade`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Occupation {
    Child,
    Farmer,
    Herder,
    Hunter,
    Fisher,
    Woodcutter,
    Miller,
    Smith,
    Carpenter,
    Weaver,
    Brewer,
    Merchant,
    Healer,
    ShrineKeeper,
    Guard,
    Clerk,
    Laborer,
    Apprentice,
    Elder,
}

impl Occupation {
    pub const COUNT: usize = 19;
    pub const ALL: [Occupation; Occupation::COUNT] = [
        Occupation::Child,
        Occupation::Farmer,
        Occupation::Herder,
        Occupation::Hunter,
        Occupation::Fisher,
        Occupation::Woodcutter,
        Occupation::Miller,
        Occupation::Smith,
        Occupation::Carpenter,
        Occupation::Weaver,
        Occupation::Brewer,
        Occupation::Merchant,
        Occupation::Healer,
        Occupation::ShrineKeeper,
        Occupation::Guard,
        Occupation::Clerk,
        Occupation::Laborer,
        Occupation::Apprentice,
        Occupation::Elder,
    ];
    #[inline]
    pub fn code(self) -> i32 {
        self as i32
    }
    pub fn from_code(c: i32) -> Occupation {
        Occupation::ALL.get(c.max(0) as usize).copied().unwrap_or(Occupation::Child)
    }
    /// Trades learned as an apprentice under a master (the rest are picked up
    /// by simply working alongside the family).
    pub fn is_craft(self) -> bool {
        use Occupation::*;
        matches!(self, Miller | Smith | Carpenter | Weaver | Brewer | Merchant | Healer | ShrineKeeper | Guard | Clerk)
    }
    /// Trades that bring in food from field, pasture, wood or water.
    pub fn is_wild(self) -> bool {
        matches!(self, Occupation::Herder | Occupation::Hunter | Occupation::Fisher)
    }
    pub fn is_working(self) -> bool {
        !matches!(self, Occupation::Child | Occupation::Apprentice | Occupation::Elder)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeathCause {
    OldAge,
    Illness,
    Childbirth,
    Hunger,
    Cold,
    Drowning,
    Fall,
    Mishap,
    /// The travelling fever (M1b).
    Plague,
    /// Struck down by a working: wasted away within a night.
    Withered,
    /// Died when a working brought the houses down.
    Calamity,
}

impl DeathCause {
    pub const ALL: [DeathCause; 11] = [
        DeathCause::OldAge,
        DeathCause::Illness,
        DeathCause::Childbirth,
        DeathCause::Hunger,
        DeathCause::Cold,
        DeathCause::Drowning,
        DeathCause::Fall,
        DeathCause::Mishap,
        DeathCause::Plague,
        DeathCause::Withered,
        DeathCause::Calamity,
    ];
    pub fn code(self) -> i32 {
        self as i32
    }
    pub fn from_code(c: i32) -> DeathCause {
        DeathCause::ALL.get(c.max(0) as usize).copied().unwrap_or(DeathCause::Illness)
    }
    pub fn is_accident(self) -> bool {
        matches!(self, DeathCause::Drowning | DeathCause::Fall | DeathCause::Mishap)
    }
}

/// How an illness is fated to end. Drawn at onset and stored: it is real
/// state (a later milestone lets the mage change it).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Outcome {
    Recover,
    RecoverFrail,
    Die,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Health {
    Well,
    /// Lastingly weakened by a past illness.
    Frail,
    /// An illness arc with its dated, fated outcome. `onset` is the `FellIll` event.
    Ill { since: Day, severity: u8, cause: Reason, outcome: Outcome, outcome_day: Day, onset: EventId, was_frail: bool },
    /// Old age: failing; takes to bed on `bed_day`, dies on `end_day`. `onset` is the `BeganToFail` event.
    Failing { since: Day, bed_day: Day, end_day: Day, onset: EventId },
    /// Old age, last stage. `onset` is the `TookToBed` event.
    Bedridden { since: Day, end_day: Day, onset: EventId },
}

impl Health {
    /// Up and about (able to court, travel, conceive).
    pub fn is_up(self) -> bool {
        matches!(self, Health::Well | Health::Frail)
    }
}

/// Six personality traits, each -100..=100. Inherited as a blend plus noise.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Traits {
    pub sociable: i8,
    pub kind: i8,
    pub bold: i8,
    pub diligent: i8,
    pub honest: i8,
    pub traditional: i8,
}

impl Traits {
    pub fn as_array(self) -> [i8; 6] {
        [self.sociable, self.kind, self.bold, self.diligent, self.honest, self.traditional]
    }
    pub fn from_array(a: [i8; 6]) -> Traits {
        Traits { sociable: a[0], kind: a[1], bold: a[2], diligent: a[3], honest: a[4], traditional: a[5] }
    }
}

/// A pregnancy with its due date and its fate, drawn at conception.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pregnancy {
    pub due: Day,
    pub father: PersonId,
    pub twins: bool,
    /// The mother will not survive the birth (unless something intervenes).
    pub fatal: bool,
    pub conceived: EventId,
}

/// Why one person thinks of another as they do. Every opinion modifier
/// carries one of these, a value, the day and the event that caused it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Why {
    /// Grew up inseparable.
    Playmate,
    /// The holder learned a craft under the other, and was treated well.
    GoodMaster,
    /// ...or harshly.
    HarshMaster,
    /// The holder's apprentice (the value says how it went).
    Pupil,
    /// The other helped the holder's house in fire, illness, shortage or the fever.
    Helped,
    /// The holder saw the other do right by someone.
    Admired,
    /// The other was named heir over the holder.
    PassedOver,
    /// A broken betrothal between the two houses.
    Jilted,
    /// Rivals in a trade the place cannot feed twice.
    Rival,
    InLawFriction,
    InLawWarmth,
    /// Mourned the same dead together.
    Mourned,
    /// The other, a healer, saw the holder through an illness.
    Healed,
    Quarrel,
    Reconciled,
    /// The other is dead and missed (the survivor's side of a tie).
    Grief,
    /// Small kindnesses: visits, gifts of food, a hand lent.
    Kindness,
    /// An old hand teaching a neighbour's child (held by both).
    Mentor,
    /// The other refused consent to a match the holder wanted.
    Refused,
    /// The other took the holder in as an orphan.
    TookIn,
}

impl Why {
    pub const ALL: [Why; 20] = [
        Why::Playmate,
        Why::GoodMaster,
        Why::HarshMaster,
        Why::Pupil,
        Why::Helped,
        Why::Admired,
        Why::PassedOver,
        Why::Jilted,
        Why::Rival,
        Why::InLawFriction,
        Why::InLawWarmth,
        Why::Mourned,
        Why::Healed,
        Why::Quarrel,
        Why::Reconciled,
        Why::Grief,
        Why::Kindness,
        Why::Mentor,
        Why::Refused,
        Why::TookIn,
    ];
}

/// One reason-carrying piece of an opinion.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "ModRow", into = "ModRow")]
pub struct Mod {
    pub why: Why,
    pub v: i8,
    pub day: Day,
    pub ev: EventId,
}

type ModRow = (Why, i8, Day, EventId);

impl From<Mod> for ModRow {
    fn from(m: Mod) -> ModRow {
        (m.why, m.v, m.day, m.ev)
    }
}

impl From<ModRow> for Mod {
    fn from(r: ModRow) -> Mod {
        Mod { why: r.0, v: r.1, day: r.2, ev: r.3 }
    }
}

/// What one person holds toward another: a short list of modifiers. The
/// opinion is their sum on top of a kin / household baseline (`mind::opinion`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "TieRow", into = "TieRow")]
pub struct Tie {
    pub who: PersonId,
    pub mods: Vec<Mod>,
}

type TieRow = (PersonId, Vec<Mod>);

impl From<Tie> for TieRow {
    fn from(t: Tie) -> TieRow {
        (t.who, t.mods)
    }
}

impl From<TieRow> for Tie {
    fn from(r: TieRow) -> Tie {
        Tie { who: r.0, mods: r.1 }
    }
}

/// Something a person knows that their settlement at large does not (yet):
/// word of kin that a named carrier brought.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "BeliefRow", into = "BeliefRow")]
pub struct Belief {
    pub event: EventId,
    pub learned: Day,
    pub via: PersonId,
}

type BeliefRow = (EventId, Day, PersonId);

impl From<Belief> for BeliefRow {
    fn from(b: Belief) -> BeliefRow {
        (b.event, b.learned, b.via)
    }
}

impl From<BeliefRow> for Belief {
    fn from(r: BeliefRow) -> Belief {
        Belief { event: r.0, learned: r.1, via: r.2 }
    }
}

/// How far a story has drifted from those who saw it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Stage {
    /// People who lived through it are still telling it.
    Living,
    /// Told at second hand: a generation on, or two roads away.
    Hearsay,
    /// Nobody alive saw it.
    Legend,
}

/// The motivated ways a story changes in the retelling.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum VarOp {
    None,
    /// A number (an age, a count) has grown or shrunk.
    NumberDrift,
    /// The cause has been swapped for a likelier-sounding one.
    CauseSwap,
    /// The deed is told of someone better known or closer to hand.
    WhoSwap,
    /// A story from elsewhere is told as having happened here.
    PlaceLocal,
    /// A moral has been attached.
    Moralized,
}

impl VarOp {
    pub const ALL: [VarOp; 6] = [VarOp::None, VarOp::NumberDrift, VarOp::CauseSwap, VarOp::WhoSwap, VarOp::PlaceLocal, VarOp::Moralized];
}

/// A variant is data: which operator, and the value it put in place of the
/// truth (`n`: the drifted number, the swapped cause code, the local
/// settlement id or the moral's index; `who`: the substituted person).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Variant {
    pub op: VarOp,
    pub n: i32,
    pub who: PersonId,
}

impl Variant {
    pub const TRUE: Variant = Variant { op: VarOp::None, n: 0, who: PersonId::NONE };
}

/// One story a settlement tells.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "LoreRow", into = "LoreRow")]
pub struct Lore {
    pub event: EventId,
    pub var: Variant,
    pub strength: u8,
    pub stage: Stage,
    pub learned: Day,
    /// Who brought it (`NONE`: it happened here).
    pub via: PersonId,
    /// Where the carrier came from (`NONE`: it happened here).
    pub from: SettleId,
    pub hops: u8,
    /// Years since the same kind of thing last happened where it happened (255: never before).
    pub rarity: u8,
}

type LoreRow = (EventId, VarOp, i32, PersonId, u8, Stage, Day, PersonId, SettleId, u8, u8);

impl From<Lore> for LoreRow {
    fn from(l: Lore) -> LoreRow {
        (l.event, l.var.op, l.var.n, l.var.who, l.strength, l.stage, l.learned, l.via, l.from, l.hops, l.rarity)
    }
}

impl From<LoreRow> for Lore {
    fn from(r: LoreRow) -> Lore {
        Lore { event: r.0, var: Variant { op: r.1, n: r.2, who: r.3 }, strength: r.4, stage: r.5, learned: r.6, via: r.7, from: r.8, hops: r.9, rarity: r.10 }
    }
}

fn is_zero(d: &Day) -> bool {
    *d == 0
}

fn eid_is_none(e: &EventId) -> bool {
    e.is_none()
}

fn id_is_none(p: &PersonId) -> bool {
    p.is_none()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Person {
    pub id: PersonId,
    pub given: String,
    /// Index into `World::house_names`: the house the person belongs to now.
    pub house: u16,
    /// The house they were born into.
    pub born_house: u16,
    pub sex: Sex,
    pub born: Day,
    pub died: Option<Day>,
    pub death_cause: Option<DeathCause>,
    /// Day they left the region for the outside world (they are then no longer simulated).
    pub left: Option<Day>,
    pub mother: PersonId,
    pub father: PersonId,
    /// Living spouse; for the dead, the spouse they had when they died.
    pub spouse: PersonId,
    pub betrothed: PersonId,
    /// The `Betrothed` event while betrothed.
    pub betrothal: EventId,
    pub wedding_day: Day,
    pub widowed: Option<Day>,
    pub children: Vec<PersonId>,
    /// Current household (for the dead and the departed: their last one).
    pub household: HouseId,
    pub home: SettleId,
    /// `NONE` for people born outside the region.
    pub born_in: SettleId,
    pub occupation: Occupation,
    /// The craft practised, being learned (`Apprentice`) or formerly practised (`Elder`).
    pub trade: Occupation,
    pub work_since: Day,
    pub skill: u8,
    pub adult: bool,
    pub traits: Traits,
    pub frailty: i8,
    pub health: Health,
    pub culture: u8,
    pub pregnancy: Option<Pregnancy>,
    pub last_birth: Day,
    /// This person's trace: ids of the events they took part in, ascending.
    pub life: Vec<EventId>,
    /// The spouse this person outlived (the latest one).
    #[serde(default, skip_serializing_if = "id_is_none")]
    pub late_spouse: PersonId,
    /// A by-name people use to tell this person from a namesake (`川べりの`), or empty.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub byname: String,
    /// Ties to other people, each with its reasons (at most `mind::MAX_TIES`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ties: Vec<Tie>,
    /// Word of kin elsewhere, not yet common knowledge at home (a few, newest last).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub beliefs: Vec<Belief>,
    /// What this person remembers of the travelling mage (only for those who met them).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memo: Option<Box<Memo>>,
    /// Events a working took out of this person's memory.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub forgot: Vec<EventId>,
    /// The people they belong to (`folk::FOLKS`: 0 human, 1 elf).
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub folk: u8,
    /// A gift for magic worth speaking of (most people have none: see `gift`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gift: Option<Box<Gift>>,
}

fn is_zero_u8(x: &u8) -> bool {
    *x == 0
}

/// A person's gift for magic, on the three axes: the vessel (how much mana
/// they hold), perception (how finely they sense it), understanding (what
/// they have learned of it). Mana is counted in hundredths of a unit
/// (`mana::UNIT`): one unit is what a village healer holds when full.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gift {
    /// Inborn talent score 0..=100 (heritable; the vessel it can grow to follows from it).
    pub talent: u8,
    /// Perception 0..=100: nearly all inborn.
    pub sight: u8,
    /// The vessel now (it grows with training, most in childhood) and what is in it.
    pub vessel: i32,
    pub mana: i32,
    /// Understanding in points (level = points / 1000), from practice and teaching.
    pub understanding: u16,
    /// What they do with it (`gift::ROLES`).
    pub role: u8,
    /// Who taught them (NONE: nobody, or self-taught).
    pub master: PersonId,
    /// Day training began (0: never trained).
    pub trained: Day,
    /// Workings they know (indices into `World::workings`).
    pub known: Vec<u16>,
}

/// What one person remembers of the player: the face, the name they were
/// given, what they saw. People remember the persona, not the truth.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Memo {
    /// First and last day they spoke with or saw the traveller.
    pub first: Day,
    pub last: Day,
    /// The persona (index into `Player::personas`) they last knew the traveller as.
    pub persona: u8,
    /// Whether they were told that persona's name.
    pub named: bool,
    /// Days on which they met.
    pub meetings: u8,
    /// The player's deeds they saw done (event ids, at most four).
    pub saw: Vec<EventId>,
    /// -100..=100: what they think of the traveller.
    pub regard: i8,
    /// 0..=100: wonder at what the traveller can do.
    pub awe: u8,
    /// 0..=100: fear of it (the traditional call it witchcraft).
    pub fear: u8,
    /// The traveller let them glimpse the truth.
    pub secret: bool,
    /// Day they recognised the unchanged face (0: never).
    pub recognized: Day,
    /// A promise the traveller made them (the `Promised` event), or `NONE`.
    pub promise: EventId,
}

impl Memo {
    pub fn new(day: Day, persona: u8) -> Memo {
        Memo { first: day, last: day, persona, named: false, meetings: 0, saw: Vec::new(), regard: 0, awe: 0, fear: 0, secret: false, recognized: 0, promise: EventId::NONE }
    }
}

/// A name and a trade the player gives on a visit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Persona {
    pub name: String,
    /// Index into `mage::TRADES`.
    pub trade: u8,
    /// Day it was first used.
    pub since: Day,
}

/// Understanding, in points (level = points / 1000, 0..=5): per quantity,
/// per operation, of scale (how large) and of precision (how fine).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grasp {
    pub quantity: Vec<u16>,
    pub op: Vec<u16>,
    pub scale: u16,
    pub precision: u16,
}

/// A composition: operation x quantity x scope x duration (+ the share of a
/// place's people or houses it falls on; 0 = all). Codes of `magic::*`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Comp {
    pub op: u8,
    pub quantity: u8,
    pub scope: u8,
    pub duration: u8,
    /// 1 faint, 2 firm, 3 overwhelming.
    pub power: u8,
    pub share: u8,
}

/// A named composition in the grimoire, with where it came from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Saved {
    pub name: String,
    pub comp: Comp,
    /// Index into `magic::OLD_WORKINGS` for those the player carried in from before (or -1).
    pub old: i32,
    /// The event it came from (a teaching, the player's own first casting), or NONE.
    pub event: EventId,
    pub day: Day,
}

/// What a working of knowing showed: about whom or which place, and two numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Insight {
    pub day: Day,
    pub quantity: u8,
    pub subject: u32,
    pub a: i32,
    pub b: i32,
}

/// A substance: a bundle of properties (each 0..=100, colour a hue code).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Substance {
    /// What people call it ("" until someone names it). Natural ones carry their word.
    pub name: String,
    /// [density, hardness, lustre, colour, melting ease, corrosion resistance, workability, abundance]
    pub props: [u8; 8],
    /// The working that made it (NONE for what the world always had).
    pub made: EventId,
    pub place: SettleId,
    /// Coin per unit once a merchant has priced it (0: not yet).
    pub price: i32,
    /// Whether smiths have found it takes the hammer (0 untried, 1 yes, 2 no).
    pub worked: u8,
    /// Steps of its life so far (`magic::MatterStep` codes done, a bit each).
    pub steps: u16,
}

/// Goods a household holds of a substance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Holding {
    pub sub: u16,
    pub qty: i32,
}

/// The parameters of the laws of magic. The world holds the true ones (with
/// local overrides); the mage holds a theory of them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LawParams {
    /// Base cost per quantity (`magic::Q*`).
    pub base: Vec<u16>,
    /// Multipliers by scope, by duration, by power.
    pub scope: [u16; 5],
    pub dur: [u16; 5],
    pub power: [u16; 3],
    /// Permille of cost by operation.
    pub op: [u16; 6],
    /// Percent of cost by season (spring, summer, autumn, winter).
    pub season: [u16; 4],
    /// Bit per quantity: whether mana takes hold of it.
    pub grip: u32,
    /// Permille of the caster's most that comes back each day.
    pub regen_self: u16,
    /// Permille of the land's own level that comes back each month.
    pub regen_land: u16,
    /// Permille of the land's mana one working may draw.
    pub draw: u16,
}

/// The true laws: one table for the world, and local overrides (some lasting,
/// some lent by a power for a while).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Laws {
    pub global: LawParams,
    pub local: Vec<LocalLaw>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalLaw {
    pub place: SettleId,
    pub params: LawParams,
    /// 0: for good.
    pub until: Day,
}

/// A power's permission to go beyond mortal craft in its domain.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dispensation {
    /// Opaque id of the power (none are built yet).
    pub grantor: u32,
    /// The domain it holds (`magic::DOMAINS`).
    pub domain: u8,
    /// The quantity and operation it permits (255: any).
    pub quantity: u8,
    pub op: u8,
    /// The widest scope it covers.
    pub scope: u8,
    pub until: Day,
    pub uses: u8,
    /// The price: what is taken (`magic::PRICES`) and how much.
    pub price: u8,
    pub amount: i32,
    /// The terms, as a key for text written later.
    pub terms: String,
    /// 0 offered, 1 held, 2 spent, 3 broken.
    pub state: u8,
}

/// One dated line in the mage's notebook: what was tried, with what, and
/// what was seen. Never a conclusion. `truth` is omniscient only.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Observation {
    pub day: Day,
    pub place: SettleId,
    /// 0 a working, 1 days of study, 2 an experiment during study, 3 a folk working taken apart.
    pub kind: u8,
    pub comp: Comp,
    pub target: PersonId,
    /// What the mage expected: 0 it would hold, 1 unsure; expected cost.
    pub expected: u8,
    pub expected_cost: i32,
    /// Outcome class (`magic::Outcome`), mana that left the caster, and the land.
    pub outcome: u8,
    pub drawn: i32,
    pub land_drawn: i32,
    pub event: EventId,
    /// Study topic or experiment mishap, when kind is 1 or 2.
    pub topic: u8,
    pub days: u16,
    /// Omniscient: the true cause (`magic::Cause`). Never shown to the player.
    pub truth: u8,
}

/// One stay of the player in a settlement (`to == 0` while it lasts).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stay {
    pub place: SettleId,
    pub from: Day,
    pub to: Day,
    pub persona: u8,
}

/// The conversation in progress.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Conv {
    pub person: PersonId,
    pub scene: String,
    pub beat: String,
    pub day: Day,
    /// Other people the scene has cast (role name, person).
    pub roles: Vec<(String, PersonId)>,
}

/// An annual remembrance day founded by a deed that entered lore strongly.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Feast {
    pub event: EventId,
    pub founded: Day,
}

impl Person {
    /// Alive and in the region.
    #[inline]
    pub fn present(&self) -> bool {
        self.died.is_none() && self.left.is_none()
    }
    #[inline]
    pub fn age_on(&self, day: Day) -> i32 {
        // the stage of life: for an elf, not the years lived (`folk`)
        let y = (day - self.born).max(0) / 360;
        if self.folk == 0 {
            y
        } else {
            crate::folk::stage(self.folk, y)
        }
    }
    /// Years actually lived (differs from `age_on` for elves).
    #[inline]
    pub fn years_on(&self, day: Day) -> i32 {
        (day - self.born).max(0) / 360
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Household {
    pub id: HouseId,
    pub settle: SettleId,
    pub head: PersonId,
    /// Living members, ascending ids.
    pub members: Vec<PersonId>,
    pub house: u16,
    /// Abstract coin.
    pub wealth: i32,
    /// Farmland units held.
    pub plots: u16,
    pub craft: Option<Occupation>,
    pub founded: Day,
    pub dissolved: Option<Day>,
    /// The day the house burned, while it stands burnt (the family lodges elsewhere meanwhile); 0 when it has a roof.
    #[serde(default)]
    pub burnt: Day,
    /// Deeds of the travelling mage done for this house: a family story (event ids).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tales: Vec<EventId>,
    /// Substances held (beyond the coin of `wealth`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub goods: Vec<Holding>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SettleKind {
    Hamlet,
    Village,
    Town,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Terrain {
    Plain,
    Hill,
    Forest,
    Coast,
    River,
    Mountain,
}

/// The growing season's weather, fated at the turn of the year. Harmful kinds
/// become public through a dated event (`Settlement::weather_event`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Weather {
    Good,
    Normal,
    Poor,
    Drought,
    LongRain,
    Flood,
    Blight,
    Frost,
    Hail,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct YearRow {
    pub year: i32,
    pub pop: i32,
    pub births: i32,
    pub deaths: i32,
    pub marriages: i32,
    /// Harvest quality in permille of a normal year.
    pub harvest: i32,
    pub prosperity: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settlement {
    pub id: SettleId,
    /// Bare name (`トルメ`); display adds 村 / の町 / の里.
    pub name: String,
    pub kind: SettleKind,
    pub x: i16,
    pub y: i16,
    pub realm: RealmId,
    pub culture: u8,
    pub terrain: Terrain,
    /// Permille.
    pub fertility: u16,
    pub plots_total: u16,
    /// How far the fields can ever be extended by clearing.
    pub plots_max: u16,
    /// Food in store, in tenths of a person-week.
    pub food: i32,
    pub shortage_since: Option<Day>,
    pub shortage_event: EventId,
    /// 0..=1000.
    pub prosperity: i16,
    pub weather: Weather,
    /// The event through which this year's bad weather became known (`NONE` otherwise).
    pub weather_event: EventId,
    pub hard_winter_until: Day,
    pub winter_event: EventId,
    pub last_harvest: EventId,
    pub last_quality: i32,
    pub last_relief: EventId,
    /// Market town that takes a share of the harvest (`NONE` for towns).
    pub market: SettleId,
    pub market_share: u16,
    /// Food per year bought from beyond the map (towns).
    pub import: i32,
    /// Food per year from pasture, wood and water when fully worked.
    pub wild: i32,
    /// People a normal year feeds (recomputed each new year).
    pub capacity: i32,
    /// Live households, ascending ids.
    pub households: Vec<HouseId>,
    /// Living residents, ascending ids.
    pub residents: Vec<PersonId>,
    /// The dead buried here, in order of death.
    pub graves: Vec<PersonId>,
    pub founded: Day,
    pub year_births: i32,
    pub year_deaths: i32,
    pub year_marriages: i32,
    pub history: Vec<YearRow>,
    /// What this place tells: its own notable past and what carriers brought.
    pub lore: Vec<Lore>,
    /// Day each kind of thing last happened here (index: `lore::kind_slot`), for rarity.
    pub last_kind: Vec<Day>,
    /// The fever is in the place until this day (`plague_event` began it).
    pub plague_until: Day,
    pub plague_event: EventId,
    /// Those who lived through the last fever keep it out until this day.
    pub plague_immune_until: Day,
    /// The roads are shut against the fever until this day.
    pub closed_until: Day,
    pub closed_event: EventId,
    /// The `Famine` event of the present shortage (`NONE` otherwise).
    pub famine_event: EventId,
    /// Remembrance days kept here.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub feasts: Vec<Feast>,
    /// Mana in the land, and its own level when rested.
    #[serde(default)]
    pub mana: i32,
    #[serde(default)]
    pub mana_base: i32,
    /// No hard winter takes hold here before this day.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub mild_until: Day,
    /// No house here catches fire before this day (a working's ward).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub ward_until: Day,
    /// This year's weather, held by a working into the next year: (weather, the year it applies to).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held_weather: Option<(Weather, i32)>,
    /// The last house fire here (event), so that someone present the same day can fight it.
    #[serde(default, skip_serializing_if = "eid_is_none")]
    pub fire_event: EventId,
    /// What kind of land it is for mana (`mana::LAND_CLASSES`: 0 thin, 1 ordinary, 2 dense, 3 a spring).
    #[serde(default)]
    pub land: u8,
    /// Health of the spring the land's mana wells from, permille (drained to nothing, it is hurt).
    #[serde(default = "full_spring")]
    pub spring: u16,
    /// The day the spring was last hurt, and how (0 none, 1 a battle before the founding, 2 drawn dry).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub wound: Day,
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub wound_how: u8,
    /// The `SpringHurt` event of the last time it was drawn dry.
    #[serde(default, skip_serializing_if = "eid_is_none")]
    pub wound_event: EventId,
    /// The power behind this place's shrine (index into `World::powers`; NONE_POWER: none).
    #[serde(default = "no_power")]
    pub power: u16,
    /// The land's fullness (permille) when the place last took stock of it (`mana::daily`).
    #[serde(default = "full_spring")]
    pub seen_fill: u16,
}

fn full_spring() -> u16 {
    1000
}

pub const NONE_POWER: u16 = u16::MAX;

fn no_power() -> u16 {
    NONE_POWER
}

/// A named working that people know and hand on: someone's trouble, fossilised.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Working {
    pub name: String,
    pub comp: Comp,
    /// Index into `gift::CRAFT` for those the world began with (-1: made or copied since).
    pub craft: i32,
    /// The event it was first done in (or copied from), and by whom.
    pub event: EventId,
    pub by: PersonId,
    /// Day the last one who knew it died (0: someone still knows it).
    pub lost: Day,
}

/// Something behind a shrine: a power with a domain, a temper and a store of mana.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Power {
    pub name: String,
    /// Domain (`powers::DOMAINS`).
    pub domain: u8,
    /// Temper (`powers::TEMPERS`): how it takes what is brought and asked.
    pub temper: u8,
    /// Mana it holds (centi-units), fed by festivals and its land.
    pub store: i32,
    /// Its seat.
    pub seat: SettleId,
    /// Whether something above it holds it back this year (omniscient: no one below knows).
    pub held_until: Day,
    /// Day it last answered, and last refused, a prayer.
    pub answered: Day,
    /// Favour toward the traveller, -100..=100.
    pub favour: i8,
    /// An old power: one whose domain lies beyond mortal craft (time, death).
    /// There are very few, and they are not behind every shrine.
    #[serde(default)]
    pub elder: bool,
    /// The older power this one answers to (`NONE_POWER`: none). A vassal can
    /// carry its lord's word, never lend what is the lord's on its own.
    #[serde(default = "no_power")]
    pub liege: u16,
    /// What an old power wants for itself (`powers::WANTS`; 0: nothing, and
    /// then it deals with no one).
    #[serde(default)]
    pub wants: u8,
    /// Unravellings it allowed: (the day left behind, the day gone back to).
    /// It remembers them; it is outside the thread it unpicked.
    #[serde(default)]
    pub unravelled: Vec<(Day, Day)>,
}

/// What peers have made of the traveller's degree, and what follows from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pursuit {
    /// The realm whose court took notice.
    pub realm: RealmId,
    /// 0 word reached the court, 1 summoned, 2 an offer of marriage, 3 envy, 4 an attempt on the traveller's life, 5 settled.
    pub stage: u8,
    pub next: Day,
    /// The court mage behind it.
    pub by: PersonId,
    /// The event that set it going (the peer's notice).
    pub cause: EventId,
    /// What this court believes of the traveller: 0 a capable herbalist, 1 a strong
    /// mage, 2 beyond the court's own mage, 3 beyond anyone they have heard of.
    #[serde(default)]
    pub belief: u8,
    /// The ruler's wish to have the traveller (use, prestige, war), 0..=100.
    #[serde(default)]
    pub want: i16,
    /// The sitting court mage's fear for their place, 0..=100.
    #[serde(default)]
    pub dread: i16,
    /// Slights the crown holds against the traveller (refusals, lies found out, threats).
    #[serde(default)]
    pub offence: i16,
    /// The ruler who decides (as of the last move).
    #[serde(default)]
    pub lord: PersonId,
    /// Where things stand (`court::STATUS`).
    #[serde(default)]
    pub status: u8,
    /// Who keeps an eye on the traveller for this court (NONE: nobody).
    #[serde(default)]
    pub watcher: PersonId,
    /// The plot against the traveller now in hand (its instigator is the plot event's actor).
    #[serde(default)]
    pub plot: EventId,
    /// The last move this court made, and what answer it waits for (`court::AWAIT`).
    #[serde(default)]
    pub last: EventId,
    #[serde(default)]
    pub awaiting: u8,
    /// Times the traveller has put the court off.
    #[serde(default)]
    pub stalls: u8,
    /// What the ruler wants the traveller for (`court::MOTIVES`).
    #[serde(default)]
    pub motive: u8,
    /// The degree the traveller claimed when they made light of it (0: never did).
    #[serde(default)]
    pub claimed: u8,
    /// The one reached to do it, and how far the plot has gone (0 none, 1 laid, 2 an agent found).
    #[serde(default)]
    pub agent: PersonId,
    #[serde(default)]
    pub plot_step: u8,
    /// The last attempt on the traveller's life, and how far its trail has been followed.
    #[serde(default)]
    pub attempt: EventId,
    #[serde(default)]
    pub traced: u8,
    /// While in service: the court's standing request of the traveller (a Court event), if any.
    #[serde(default)]
    pub task: EventId,
}

/// Word of the traveller passing from one person to another (due on `day`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Telling {
    pub from: PersonId,
    pub to: PersonId,
    pub day: Day,
    /// What the teller believes (as `Pursuit::belief`).
    pub belief: u8,
    /// The reading that began it.
    pub cause: EventId,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Route {
    pub a: SettleId,
    pub b: SettleId,
    pub days: u8,
}

/// Inert in M1a; M3 gives realms a life.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Realm {
    pub id: RealmId,
    pub name: String,
    pub capital: SettleId,
    /// Mana the court has gathered and keeps (stones and stores), centi-units.
    #[serde(default)]
    pub store: i32,
    /// The one who rules from the capital (NONE until the first court business needs one).
    #[serde(default)]
    pub lord: PersonId,
}

/// Name stock of one culture, generated at world creation.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Culture {
    pub male: Vec<String>,
    pub female: Vec<String>,
    /// Indices into `World::house_names`.
    pub houses: Vec<u16>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Travel {
    pub from: SettleId,
    pub to: SettleId,
    pub arrive_day: Day,
}

/// The mage: a place to stand, the names they give, what they know and have done.
/// The player has no `Person` record: events name them as `mage::PLAYER`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Player {
    pub loc: SettleId,
    pub arrived: Day,
    pub travelling: Option<Travel>,
    /// People the player has met (ascending ids).
    pub met: Vec<PersonId>,
    #[serde(default)]
    pub personas: Vec<Persona>,
    /// The persona in use (index into `personas`).
    #[serde(default)]
    pub persona: u8,
    /// How far the player understands magic (see `magic`).
    #[serde(default)]
    pub grasp: Grasp,
    /// Saved compositions: the grimoire, a memoir of what was found and why.
    #[serde(default)]
    pub grimoire: Vec<Saved>,
    /// What workings of knowing have shown (newest last, at most 40).
    #[serde(default)]
    pub insights: Vec<Insight>,
    /// Mana in the caster, and the most they hold at rest.
    #[serde(default)]
    pub mana: i32,
    #[serde(default)]
    pub mana_max: i32,
    /// What the mage believes the laws to be (previews are computed from this).
    #[serde(default)]
    pub theory: LawParams,
    /// Places where the mage has found the land behaving otherwise, with what they believe of it.
    #[serde(default)]
    pub theory_local: Vec<(SettleId, LawParams)>,
    /// The research notebook: dated observations only.
    #[serde(default)]
    pub notebook: Vec<Observation>,
    /// Permissions from powers that hold a law.
    #[serde(default)]
    pub dispensations: Vec<Dispensation>,
    /// Where the player has stayed, oldest first.
    #[serde(default)]
    pub stays: Vec<Stay>,
    /// Time of day as the player lives it: 0 morning, 1 midday, 2 evening, 3 night.
    #[serde(default)]
    pub slot: u8,
    /// The player's deeds (event ids, ascending).
    #[serde(default)]
    pub deeds: Vec<EventId>,
    #[serde(default)]
    pub conv: Option<Conv>,
    /// Scenes played: (scene id, the speaker, where, day).
    #[serde(default)]
    pub played: Vec<(String, PersonId, SettleId, Day)>,
    /// Where the player was born (the elf settlement) and the day (long before the founding).
    #[serde(default)]
    pub born_in: SettleId,
    #[serde(default)]
    pub born: Day,
    /// The house the player was born into, and kin by role (`folk::KIN_ROLES`, person).
    #[serde(default)]
    pub house: u16,
    #[serde(default)]
    pub kin: Vec<(u8, PersonId)>,
    /// Perception of mana (0..=100): the player feels it thread by thread.
    #[serde(default)]
    pub sight: u8,
    /// What courts have made of the traveller.
    #[serde(default)]
    pub pursuits: Vec<Pursuit>,
    /// What the player is doing in a long stay (`dwell::ROLES`), and since when (0: just passing through).
    #[serde(default)]
    pub dwelling: u8,
    #[serde(default)]
    pub dwelling_since: Day,
    /// The day the traveller last left their own people (before play: from `folk::place_kin`).
    #[serde(default)]
    pub left_home: Day,
    /// Word of the traveller on its way from mouth to mouth.
    #[serde(default)]
    pub tellings: Vec<Telling>,
    /// Days the traveller lived and then unravelled: remembered by them (and
    /// by the power that allowed it), by no one else.
    #[serde(default)]
    pub unlived: Vec<Unlived>,
}

/// A stretch of days that happened for the traveller and then did not.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unlived {
    /// The day they went back to, and the day they left behind.
    pub to: Day,
    pub from: Day,
    /// What they remember of it (sentences as they were then).
    pub lines: Vec<String>,
}

impl Player {
    /// Standing in `loc` from `day`, as nobody in particular.
    pub fn at(loc: SettleId, day: Day) -> Player {
        Player { loc, arrived: day, travelling: None, met: Vec::new(), personas: Vec::new(), persona: 0, grasp: Grasp::default(), grimoire: Vec::new(), insights: Vec::new(), mana: 0, mana_max: 0, theory: LawParams::default(), theory_local: Vec::new(), notebook: Vec::new(), dispensations: Vec::new(), stays: Vec::new(), slot: 0, deeds: Vec::new(), conv: None, played: Vec::new(), born_in: SettleId::NONE, born: 0, house: 0, kin: Vec::new(), sight: 0, pursuits: Vec::new(), dwelling: 0, dwelling_since: 0, left_home: 0, tellings: Vec::new(), unlived: Vec::new() }
    }
}

/// A dated item of the queue: fated ends of arcs and the public calendar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Scheduled {
    IllnessEnds(PersonId),
    TakesToBed(PersonId),
    DeclineEnds(PersonId),
    BirthDue(PersonId),
    Wedding(PersonId, PersonId),
    Funeral(PersonId),
    /// This year's bad weather shows itself in a settlement.
    WeatherShows(SettleId),
    WinterBites(SettleId),
    Fire(SettleId),
    /// A carrier from the first settlement reaches the second (kind: 0 merchant's round, 1 errand to market).
    TripOut(SettleId, SettleId, u8),
    /// A carrier comes home (carrier, home, where from).
    TripBack(PersonId, SettleId, SettleId),
    /// Someone of this settlement sets out to see kin elsewhere.
    KinVisit(SettleId),
    /// The visitor reaches the host.
    VisitArrives(PersonId, PersonId),
    /// The fever arrives from beyond the map.
    Outbreak(SettleId),
    EpidemicEnds(SettleId),
    RoadReopens(SettleId),
    /// The two houses of a betrothed pair fall out over the wedding.
    Dispute(PersonId, PersonId),
}
