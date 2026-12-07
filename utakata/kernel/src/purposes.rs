//! Purpose tags for `Rng::keyed(seed, entity, tick, PURPOSE)`.
//!
//! One constant per decision site. **Append-only: never renumber, never reuse.**
//! Changing a number changes every world ever generated.

// --- the weekly life tick -------------------------------------------------
pub const LIFE_ROLL: u32 = 1; // person, day: what (if anything) begins this week
pub const ILL_SEVERITY: u32 = 3; // person, day: how grave a new illness is, how and when it ends
pub const DEATH_CAUSE: u32 = 4; // person, day: which kind of sudden death
pub const BIRTH: u32 = 5; // mother, day: sexes of the newborn
pub const CHILD_NAME: u32 = 6; // child, 0: given name
pub const CHILD_TRAITS: u32 = 7; // child, 0: inherited traits and frailty
pub const COURT: u32 = 8; // seeker, day: where to look, how the match comes about
pub const WEDDING: u32 = 9; // husband, day: where the couple will live
pub const CHEMISTRY: u32 = 10; // pair, 0: stable mutual attraction
pub const WORK_AGE: u32 = 11; // person, 0: age at which work begins
pub const WORK_CHOICE: u32 = 12; // person, day: which trade
pub const RETIRE_AGE: u32 = 13; // person, 0: age of retirement
pub const MIGRATE: u32 = 14; // person, day: where a migrant goes
pub const FAMILY_MOVE: u32 = 15; // head, day: where a family goes
pub const DECLINE: u32 = 16; // person, day: how long the decline of old age lasts
pub const CONCEIVE: u32 = 17; // mother, day: due date, twins, the mother's fate
pub const SKILL_CAP: u32 = 18; // person, 0: personal ceiling of skill
pub const GUARDIAN: u32 = 19; // child, day: which household takes an orphan in
pub const CHOOSY: u32 = 35; // person, 0: how hard to please in courtship

// --- settlements and the region --------------------------------------------
pub const WEATHER_REGION: u32 = 20; // 0, year
pub const WEATHER_LOCAL: u32 = 21; // settlement, year
pub const DISASTER: u32 = 22; // settlement, year: flood, frost, hail, blight and their dates
pub const WINTER: u32 = 26; // 0, year
pub const FIRE: u32 = 27; // settlement, year
pub const IMMIGRATION: u32 = 28; // settlement, day: does anyone arrive this month
pub const IMMIGRANT: u32 = 29; // settlement+trade, day: who they are
pub const VACANCY: u32 = 30; // settlement+trade, day: is a master invited
pub const CLEARING: u32 = 31; // settlement, year: new farmland
pub const HARVEST_NOISE: u32 = 32; // settlement, year
pub const WINTER_LOCAL: u32 = 33; // settlement, year
pub const FIRE_HOUSE: u32 = 34; // settlement, day: which house burns

// --- world generation ---------------------------------------------------------
pub const GEN_MAP: u32 = 40;
pub const GEN_SETTLEMENT: u32 = 41;
pub const GEN_HOUSEHOLD: u32 = 42;
pub const GEN_NAMES: u32 = 44;

// --- presentation (never feeds back into the simulation) -----------------------
pub const EVENT_SLOT: u32 = 59; // event, day: time of day
pub const TEXT_VARIANT: u32 = 60; // event / person: which phrasing
pub const SCENE_PEOPLE: u32 = 61; // settlement, day: who is seen about
pub const SCENE_LINE: u32 = 62; // person, day: which routine line
