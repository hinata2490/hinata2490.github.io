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
}

impl EventKind {
    pub const ALL: [EventKind; 38] = [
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
    ];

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
    /// Stays empty in M1a; M1b fills and uses it.
    pub witnesses: Vec<PersonId>,
}

/// Compact on-disk form: one JSON array per event.
type EventRow = (
    EventId,
    Day,
    EventKind,
    u8,
    u8,
    Reason,
    SettleId,
    PersonId,
    PersonId,
    PersonId,
    i32,
    i32,
    EventId,
    EventId,
    Vec<PersonId>,
);

impl From<Event> for EventRow {
    fn from(e: Event) -> EventRow {
        (e.id, e.day, e.kind, e.sig, e.slot, e.reason, e.place, e.actor, e.patient, e.third, e.a, e.b, e.causes[0], e.causes[1], e.witnesses)
    }
}

impl From<EventRow> for Event {
    fn from(r: EventRow) -> Event {
        Event {
            id: r.0,
            day: r.1,
            kind: r.2,
            sig: r.3,
            slot: r.4,
            reason: r.5,
            place: r.6,
            actor: r.7,
            patient: r.8,
            third: r.9,
            a: r.10,
            b: r.11,
            causes: [r.12, r.13],
            witnesses: r.14,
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
        let events = std::mem::take(&mut self.events);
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
