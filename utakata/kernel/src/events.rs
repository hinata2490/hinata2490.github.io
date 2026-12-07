//! The event log: the spine of the world. Everything that happens is appended
//! as a typed [`Event`] through `World::commit`; chronicle, biography and (later)
//! beliefs, rumours and legends are all derived from it.
//!
//! Field use per kind (`-` = unused / `NONE`):
//!
//! | kind                   | actor      | patient      | third        | a                 | b                  |
//! |------------------------|------------|--------------|--------------|-------------------|--------------------|
//! | Founder                | person     | -            | -            | occupation code   | trade code         |
//! | SettlementFounded      | -          | -            | -            | -                 | -                  |
//! | Conceived              | mother     | father       | -            | due day           | -                  |
//! | Born                   | child      | mother       | father       | 0 / 1 / 2 (twin)  | other twin id / -1 |
//! | Died                   | person     | -            | -            | DeathCause code   | age in years       |
//! | Funeral                | deceased   | chief mourner| -            | -                 | -                  |
//! | FellIll                | person     | -            | -            | severity 1..3     | -                  |
//! | Recovered              | person     | -            | -            | 1 = left frail    | days ill           |
//! | BeganToFail            | person     | -            | -            | age               | -                  |
//! | TookToBed              | person     | -            | -            | age               | -                  |
//! | CameOfAge              | person     | -            | -            | -                 | -                  |
//! | TookUpWork             | person     | -            | master       | trade code        | 1 = as apprentice  |
//! | FinishedApprenticeship | person     | -            | -            | trade code        | -                  |
//! | Retired                | person     | -            | successor    | former trade code | -                  |
//! | Betrothed              | man        | woman        | -            | wedding day       | -                  |
//! | Married                | husband    | wife         | -            | residence code *  | settlement id      |
//! | WeddingCalledOff       | survivor   | the dead     | -            | -                 | -                  |
//! | Widowed                | survivor   | deceased     | -            | -                 | -                  |
//! | HouseholdFounded       | head       | spouse       | former head  | household id      | -                  |
//! | HouseholdDissolved     | last head  | -            | -            | household id      | house name id      |
//! | Inherited              | heir       | predecessor  | -            | wealth            | plots              |
//! | TakenIn                | child      | guardian     | -            | from settlement   | to settlement      |
//! | Moved                  | person     | -            | whom they follow / join | from   | to                 |
//! | Arrived                | person     | -            | family head  | occupation code   | trade code         |
//! | Left                   | person     | -            | family head  | -                 | -                  |
//! | Harvest                | -          | -            | -            | quality permille  | food (person-weeks)|
//! | ShortageBegan          | -          | -            | -            | weeks of food left| -                  |
//! | ShortageEnded          | -          | -            | -            | days it lasted    | -                  |
//! | Relief                 | -          | -            | -            | from settlement   | food (person-weeks)|
//! | HardWinter .. Hail     | -          | -            | -            | -                 | -                  |
//! | Fire                   | head       | -            | -            | wealth lost       | household id       |
//! | Cleared                | -          | -            | -            | plots added       | -                  |
//! | Visited                | visitor    | visited      | -            | 0 sick, 1 old, 2 bereaved, 3 newborn, 4 a call | - |
//! | Gift                   | giver      | receiver     | -            | what (trade code of the giver) | -     |
//! | LentHand               | helper     | helped       | -            | 0 harvest, 1 repairs, 2 firewood, 3 under one roof | - |
//! | Quarrel                | one        | the other    | -            | topic 0..=8 **    | 1 = it made them enemies |
//! | Reconciled             | one        | the other    | mediator     | days estranged    | -                  |
//! | Inseparable            | child      | child        | -            | -                 | -                  |
//! | Taught                 | elder      | child        | -            | trade code        | -                  |
//! | Helped                 | helper     | helped       | -            | 0 fire, 1 illness, 2 shortage, 3 the fever | coin given |
//! | SuitRefused            | suitor     | the sought   | who refused  | -                 | -                  |
//! | MerchantCame           | merchant   | -            | -            | from settlement   | -                  |
//! | KinVisit               | visitor    | host         | -            | from settlement   | days stayed        |
//! | WordCame               | hearer     | whom it is about | carrier  | days after the fact | from settlement  |
//! | EpidemicBegan          | carrier / -| -            | -            | from settlement / -1 | virulence 1..3  |
//! | EpidemicEnded          | -          | -            | -            | deaths            | days it lasted     |
//! | RoadClosed             | -          | -            | -            | where the fever was heard of | -       |
//! | RoadReopened           | -          | -            | -            | 1 = the fever never came in | days shut |
//! | Famine                 | -          | -            | -            | days of shortage so far | -            |
//! | Deed                   | PLAYER     | the one it was for / - | -  | `mage::deed_a` packing | `mage::deed_b` packing ***|
//! | Recognized             | recogniser | PLAYER       | -            | years since last seen | persona then   |
//! | Remembrance            | proposer / - | -          | who resisted / - | 0 kept, 1 founded, 3 turned down, 4 lapsed | years since the deed |
//! | Promised               | PLAYER     | the one promised | -        | -                 | persona            |
//! | SpellTaught            | the keeper of a folk working | PLAYER | - | `magic::FOLK` index | persona       |
//! | Suspected              | suspicious | PLAYER       | -            | 0 witchcraft, 1 a lie, 2 did nothing | deed or trouble event id / -1 |
//! | Confided               | PLAYER     | the one told | -            | persona           | -                  |
//! | Credit                 | claimant   | -            | -            | deed event id     | 1 took it, 0 gave it to the traveller |
//! | Sojourn                | PLAYER     | -            | -            | persona           | from settlement / -1 |
//! | Attempt                | PLAYER     | aimed at     | -            | packed composition | outcome class (`magic::Outcome`) |
//! | Experiment             | PLAYER     | touched      | -            | study topic       | what happened (`magic::MISHAPS`) |
//! | Matter                 | handler    | holder / giver / the dead | - | substance         | step (`magic::MatterStep`) |
//! | Pact                   | PLAYER     | -            | -            | dispensation      | state (0 offered 1 held 2 spent 3 broken) |
//! | Working                | caster     | aimed at / - | spilled on   | packed composition \| working index << 23 | outcome class \| land drawn (units) << 3 |
//! | Learned                | learner    | teacher / the one watched (PLAYER) | - | working index | 0 taught, 1 watched, 2 from the traveller's hand |
//! | Lost                   | the last who knew it | -  | -            | working index     | -                  |
//! | Pupil                  | master (PLAYER possible) | pupil | -      | role taught for   | -                  |
//! | LandThin               | -          | -            | -            | fill permille     | 0 thinned, 1 came back |
//! | SpringHurt             | -          | -            | -            | spring permille after | how (2 drawn dry) |
//! | Noticed                | peer       | PLAYER       | -            | 1 uncommonly sparing, 2 beyond any mage they know | deed event id |
//! | Court                  | court mage / envoy | PLAYER | spouse offered / the one sent | stage (`gift::PURSUIT`) | realm |
//! | Prayer                 | who prays (PLAYER possible) | prayed for / - | - | power index | 1 answered, 0 not |
//! | Festival               | keeper     | -            | -            | power index       | mana given (units) |
//! | Offer                  | -          | PLAYER       | -            | power index       | dispensation index |
//! | Dwelt                  | PLAYER     | -            | -            | role (`dwell::ROLES`) | days |
//!
//! \*\*\* Deed `a`: packed composition (23 bits) | weight << 23.
//! Deed `b`: persona << 16 | lives changed (11 bits) << 5 | perceived (0..3) << 3 | harm << 2 | death averted << 1 | seen done.
//!
//! \*\* Quarrel topics: 0 water, 1 a field boundary, 2 a debt, 3 straying animals,
//! 4 gossip, 5 trade, 6 the running of a shared house, 7 an inheritance, 8 the terms of a wedding.
//!
//! M1b also fills: `Recovered.third` (the healer who tended), `FinishedApprenticeship.third`
//! (the master) and `.b` (1 = they parted on bad terms), `Inherited.third` (the elder
//! child passed over, reason `Favour`), `TakenIn.third` (the dead parent whose friend
//! the guardian was, reason `Friendship`; or the child whose house an old parent
//! avoided), `Moved`/`Left` with reason `Feud` (`third` = whom they could not live
//! beside), `WeddingCalledOff` with reason `Feud` (actor = whose house broke it off,
//! patient = the other, third = the head who broke it).
//!
//! \* Married residence code: 0 = new household, 1 = wife joined the husband's
//! house, 2 = husband joined the wife's house.
//!
//! `place` is the settlement where it happened (for `Moved`: the destination;
//! the event is also indexed under the origin `a`).

use crate::ids::*;
use crate::time::Day;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum EventKind {
    Founder,
    SettlementFounded,
    Conceived,
    Born,
    Died,
    Funeral,
    FellIll,
    Recovered,
    BeganToFail,
    TookToBed,
    CameOfAge,
    TookUpWork,
    FinishedApprenticeship,
    Retired,
    Betrothed,
    Married,
    WeddingCalledOff,
    Widowed,
    HouseholdFounded,
    HouseholdDissolved,
    Inherited,
    TakenIn,
    Moved,
    Arrived,
    Left,
    Harvest,
    ShortageBegan,
    ShortageEnded,
    Relief,
    HardWinter,
    Drought,
    LongRain,
    Flood,
    Blight,
    Frost,
    Hail,
    Fire,
    Cleared,
    Visited,
    Gift,
    LentHand,
    Quarrel,
    Reconciled,
    Inseparable,
    Taught,
    Helped,
    SuitRefused,
    MerchantCame,
    KinVisit,
    WordCame,
    EpidemicBegan,
    EpidemicEnded,
    RoadClosed,
    RoadReopened,
    Famine,
    // ----- the mage (actor or patient `mage::PLAYER`) -----
    Deed,
    Recognized,
    Remembrance,
    Promised,
    SpellTaught,
    Suspected,
    Confided,
    Credit,
    Sojourn,
    Attempt,
    Experiment,
    Matter,
    Pact,
    // ----- the world with magic in it -----
    Working,
    Learned,
    Lost,
    Pupil,
    LandThin,
    SpringHurt,
    Noticed,
    Court,
    Prayer,
    Festival,
    Offer,
    Dwelt,
    // ----- what courts, peers and the elves do (world premises, second pass) -----
    /// A move in what people make of the traveller: word passed on, a ruler's
    /// decision, a watcher set, a plot laid, the traveller's answer (`court::MOVES` in `a`).
    Intrigue,
    /// The elves' own life: long works, memories told, the old power kept company, word of short-lived friends (`elves::KINDS` in `a`).
    Elven,
    /// Something a household cannot find (a tool, a ring, a ewe): `a` what, `b` 1 once found.
    Mislaid,
    /// A household whose house burned has a roof again (actor = head, b = household).
    Rebuilt,
    /// The traveller unravelled the days back to an earlier one, by an old
    /// power's leave (actor = the traveller, a = the day left behind, b = the
    /// power). Logged in the course that goes on; no one else knows of it.
    Unravelled,
}

impl EventKind {
    pub const ALL: [EventKind; 85] = [
        EventKind::Founder,
        EventKind::SettlementFounded,
        EventKind::Conceived,
        EventKind::Born,
        EventKind::Died,
        EventKind::Funeral,
        EventKind::FellIll,
        EventKind::Recovered,
        EventKind::BeganToFail,
        EventKind::TookToBed,
        EventKind::CameOfAge,
        EventKind::TookUpWork,
        EventKind::FinishedApprenticeship,
        EventKind::Retired,
        EventKind::Betrothed,
        EventKind::Married,
        EventKind::WeddingCalledOff,
        EventKind::Widowed,
        EventKind::HouseholdFounded,
        EventKind::HouseholdDissolved,
        EventKind::Inherited,
        EventKind::TakenIn,
        EventKind::Moved,
        EventKind::Arrived,
        EventKind::Left,
        EventKind::Harvest,
        EventKind::ShortageBegan,
        EventKind::ShortageEnded,
        EventKind::Relief,
        EventKind::HardWinter,
        EventKind::Drought,
        EventKind::LongRain,
        EventKind::Flood,
        EventKind::Blight,
        EventKind::Frost,
        EventKind::Hail,
        EventKind::Fire,
        EventKind::Cleared,
        EventKind::Visited,
        EventKind::Gift,
        EventKind::LentHand,
        EventKind::Quarrel,
        EventKind::Reconciled,
        EventKind::Inseparable,
        EventKind::Taught,
        EventKind::Helped,
        EventKind::SuitRefused,
        EventKind::MerchantCame,
        EventKind::KinVisit,
        EventKind::WordCame,
        EventKind::EpidemicBegan,
        EventKind::EpidemicEnded,
        EventKind::RoadClosed,
        EventKind::RoadReopened,
        EventKind::Famine,
        EventKind::Deed,
        EventKind::Recognized,
        EventKind::Remembrance,
        EventKind::Promised,
        EventKind::SpellTaught,
        EventKind::Suspected,
        EventKind::Confided,
        EventKind::Credit,
        EventKind::Sojourn,
        EventKind::Attempt,
        EventKind::Experiment,
        EventKind::Matter,
        EventKind::Pact,
        EventKind::Working,
        EventKind::Learned,
        EventKind::Lost,
        EventKind::Pupil,
        EventKind::LandThin,
        EventKind::SpringHurt,
        EventKind::Noticed,
        EventKind::Court,
        EventKind::Prayer,
        EventKind::Festival,
        EventKind::Offer,
        EventKind::Dwelt,
        EventKind::Intrigue,
        EventKind::Elven,
        EventKind::Mislaid,
        EventKind::Rebuilt,
        EventKind::Unravelled,
    ];

    /// The kinds the travelling mage brought (they need the player to act).
    pub const MAGE: [EventKind; 13] = [
        EventKind::Deed,
        EventKind::Recognized,
        EventKind::Remembrance,
        EventKind::Promised,
        EventKind::SpellTaught,
        EventKind::Suspected,
        EventKind::Confided,
        EventKind::Credit,
        EventKind::Sojourn,
        EventKind::Attempt,
        EventKind::Experiment,
        EventKind::Matter,
        EventKind::Pact,
    ];

    /// The kinds M1b added (ties, carriers, the fever, famine).
    pub const NEW_IN_M1B: [EventKind; 17] = [
        EventKind::Visited,
        EventKind::Gift,
        EventKind::LentHand,
        EventKind::Quarrel,
        EventKind::Reconciled,
        EventKind::Inseparable,
        EventKind::Taught,
        EventKind::Helped,
        EventKind::SuitRefused,
        EventKind::MerchantCame,
        EventKind::KinVisit,
        EventKind::WordCame,
        EventKind::EpidemicBegan,
        EventKind::EpidemicEnded,
        EventKind::RoadClosed,
        EventKind::RoadReopened,
        EventKind::Famine,
    ];

    #[inline]
    pub fn code(self) -> u8 {
        self as u8
    }

    /// Weather and harvest kinds: everyone in the region lives through their own.
    pub fn is_weather(self) -> bool {
        use EventKind::*;
        matches!(self, HardWinter | Drought | LongRain | Flood | Blight | Frost | Hail | Harvest)
    }
}

/// The category of cause. Text must say it where one exists.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Reason {
    None,
    OldAge,
    Illness,
    Hunger,
    Cold,
    Accident,
    Childbirth,
    Love,
    Arranged,
    Marriage,
    Crowding,
    Shortage,
    Work,
    Kin,
    Inheritance,
    Custom,
    Chance,
    Weather,
    Death,
    Relief,
    /// Because of a friendship (M1b).
    Friendship,
    /// Because of bad blood between people or houses.
    Feud,
    /// The travelling fever.
    Plague,
    /// By the regard in which one person held another.
    Favour,
    /// The travelling mage's working.
    Magic,
}

impl Reason {
    pub const ALL: [Reason; 25] = [
        Reason::None,
        Reason::OldAge,
        Reason::Illness,
        Reason::Hunger,
        Reason::Cold,
        Reason::Accident,
        Reason::Childbirth,
        Reason::Love,
        Reason::Arranged,
        Reason::Marriage,
        Reason::Crowding,
        Reason::Shortage,
        Reason::Work,
        Reason::Kin,
        Reason::Inheritance,
        Reason::Custom,
        Reason::Chance,
        Reason::Weather,
        Reason::Death,
        Reason::Relief,
        Reason::Friendship,
        Reason::Feud,
        Reason::Plague,
        Reason::Favour,
        Reason::Magic,
    ];
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(from = "EventRow", into = "EventRow")]
pub struct Event {
    pub id: EventId,
    pub day: Day,
    pub kind: EventKind,
    /// 0 trivial .. 5 epochal.
    pub sig: u8,
    /// 0 morning, 1 midday, 2 evening, 3 night.
    pub slot: u8,
    pub reason: Reason,
    pub place: SettleId,
    pub actor: PersonId,
    pub patient: PersonId,
    pub third: PersonId,
    pub a: i32,
    pub b: i32,
    /// Earlier events that caused this one (`NONE` if none).
    pub causes: [EventId; 2],
    /// Who saw it besides those taking part (at most `mind::MAX_WITNESSES`;
    /// filled by `World::commit` for the kinds that happen in the open).
    pub witnesses: Vec<PersonId>,
}

/// Compact on-disk form: one JSON array per event. The id is not written (it
/// is the position in the log; `EventLog::rebuild_indexes` restores it), kind
/// and reason are written as their codes.
type EventRow = (Day, u8, u8, u8, u8, SettleId, PersonId, PersonId, PersonId, i32, i32, EventId, EventId, Vec<PersonId>);

impl From<Event> for EventRow {
    fn from(e: Event) -> EventRow {
        (e.day, e.kind as u8, e.sig, e.slot, e.reason as u8, e.place, e.actor, e.patient, e.third, e.a, e.b, e.causes[0], e.causes[1], e.witnesses)
    }
}

impl From<EventRow> for Event {
    fn from(r: EventRow) -> Event {
        Event {
            id: EventId::NONE,
            day: r.0,
            kind: EventKind::ALL[(r.1 as usize).min(EventKind::ALL.len() - 1)],
            sig: r.2,
            slot: r.3,
            reason: Reason::ALL[(r.4 as usize).min(Reason::ALL.len() - 1)],
            place: r.5,
            actor: r.6,
            patient: r.7,
            third: r.8,
            a: r.9,
            b: r.10,
            causes: [r.11, r.12],
            witnesses: r.13,
        }
    }
}

/// Slot value meaning "let `commit` choose a plausible time of day".
pub const SLOT_AUTO: u8 = 255;

impl Event {
    /// A blank event; `World::ev` fills in the day. Chain the setters below.
    pub fn new(kind: EventKind, day: Day, place: SettleId) -> Event {
        Event {
            id: EventId::NONE,
            day,
            kind,
            sig: 1,
            slot: SLOT_AUTO,
            reason: Reason::None,
            place,
            actor: PersonId::NONE,
            patient: PersonId::NONE,
            third: PersonId::NONE,
            a: 0,
            b: 0,
            causes: [EventId::NONE; 2],
            witnesses: Vec::new(),
        }
    }
    pub fn actor(mut self, p: PersonId) -> Event {
        self.actor = p;
        self
    }
    pub fn patient(mut self, p: PersonId) -> Event {
        self.patient = p;
        self
    }
    pub fn third(mut self, p: PersonId) -> Event {
        self.third = p;
        self
    }
    pub fn sig(mut self, s: u8) -> Event {
        self.sig = s;
        self
    }
    pub fn reason(mut self, r: Reason) -> Event {
        self.reason = r;
        self
    }
    pub fn a(mut self, v: i32) -> Event {
        self.a = v;
        self
    }
    pub fn b(mut self, v: i32) -> Event {
        self.b = v;
        self
    }
    /// Add a cause (ignored when `NONE` or when both slots are taken).
    pub fn cause(mut self, c: EventId) -> Event {
        if c.is_some() && self.causes[0] != c && self.causes[1] != c {
            if self.causes[0].is_none() {
                self.causes[0] = c;
            } else if self.causes[1].is_none() {
                self.causes[1] = c;
            }
        }
        self
    }
    pub fn people(&self) -> impl Iterator<Item = PersonId> + '_ {
        [self.actor, self.patient, self.third].into_iter().filter(|p| p.is_some())
    }
}

/// Append-only log with query indexes (rebuilt after loading; they never
/// influence the simulation).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct EventLog {
    pub events: Vec<Event>,
    /// Event ids per settlement, ascending.
    #[serde(skip)]
    pub by_place: Vec<Vec<EventId>>,
    /// Ids of events with significance >= 2, ascending.
    #[serde(skip)]
    pub notable: Vec<EventId>,
}

impl EventLog {
    pub fn get(&self, id: EventId) -> Option<&Event> {
        if id.is_none() {
            None
        } else {
            self.events.get(id.ix())
        }
    }

    pub fn len(&self) -> usize {
        self.events.len()
    }

    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    fn index(&mut self, ev: &Event) {
        let mut places = [ev.place, SettleId::NONE];
        if ev.kind == EventKind::Moved && ev.a >= 0 && ev.a != ev.place.0 as i32 {
            places[1] = SettleId(ev.a as u16);
        }
        for p in places {
            if p.is_some() {
                if self.by_place.len() <= p.ix() {
                    self.by_place.resize(p.ix() + 1, Vec::new());
                }
                self.by_place[p.ix()].push(ev.id);
            }
        }
        if ev.sig >= 2 {
            self.notable.push(ev.id);
        }
    }

    /// Append (the id must already be assigned by `World::commit`).
    pub fn push(&mut self, ev: Event) {
        self.index(&ev);
        self.events.push(ev);
    }

    pub fn rebuild_indexes(&mut self, settlements: usize) {
        self.by_place = vec![Vec::new(); settlements];
        self.notable.clear();
        let mut events = std::mem::take(&mut self.events);
        for (i, ev) in events.iter_mut().enumerate() {
            ev.id = EventId::from_ix(i);
        }
        for ev in &events {
            self.index(ev);
        }
        self.events = events;
    }

    /// Events of one settlement (ascending ids).
    pub fn at(&self, place: SettleId) -> &[EventId] {
        self.by_place.get(place.ix()).map(|v| v.as_slice()).unwrap_or(&[])
    }
}
