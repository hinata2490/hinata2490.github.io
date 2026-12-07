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
}

impl DeathCause {
    pub const ALL: [DeathCause; 8] = [
        DeathCause::OldAge,
        DeathCause::Illness,
        DeathCause::Childbirth,
        DeathCause::Hunger,
        DeathCause::Cold,
        DeathCause::Drowning,
        DeathCause::Fall,
        DeathCause::Mishap,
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
}

impl Person {
    /// Alive and in the region.
    #[inline]
    pub fn present(&self) -> bool {
        self.died.is_none() && self.left.is_none()
    }
    #[inline]
    pub fn age_on(&self, day: Day) -> i32 {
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

/// The mage's minimal presence: a place to stand.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Player {
    pub loc: SettleId,
    pub arrived: Day,
    pub travelling: Option<Travel>,
    /// People the player has met (filled from M2 on).
    pub met: Vec<PersonId>,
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
}
