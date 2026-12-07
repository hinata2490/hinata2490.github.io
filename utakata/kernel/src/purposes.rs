//! Purpose tags for `Rng::keyed(seed, entity, tick, PURPOSE)`.
//!
//! One constant per decision site. **Append-only: never renumber, never reuse.**
//! Changing a number changes every world ever generated.

// --- the weekly life tick -------------------------------------------------
pub const LIFE_ROLL: u32 = 1; // person, day: what (if anything) happens this week
pub const ILL_WEEK: u32 = 2; // person, day: an illness ends in recovery, death, or goes on
pub const ILL_SEVERITY: u32 = 3; // person, day: how grave a new illness is
pub const DEATH_CAUSE: u32 = 4; // person, day: which kind of sudden death
pub const BIRTH: u32 = 5; // mother, day: twins, sexes, the mother's survival
pub const CHILD_NAME: u32 = 6; // child, 0: given name
pub const CHILD_TRAITS: u32 = 7; // child, 0: inherited traits and frailty
pub const COURT: u32 = 8; // seeker, day: where to look and whom to meet
pub const WEDDING: u32 = 9; // husband, day: where the couple will live
pub const CHEMISTRY: u32 = 10; // pair, 0: stable mutual attraction
pub const WORK_AGE: u32 = 11; // person, 0: age at which work begins
pub const WORK_CHOICE: u32 = 12; // person, day: which trade
pub const RETIRE_AGE: u32 = 13; // person, 0: age of retirement
pub const MIGRATE: u32 = 14; // person, day: where a migrant goes
pub const FAMILY_MOVE: u32 = 15; // head, day: where a hungry family goes
pub const RECOVERY: u32 = 16; // person, day: whether an illness leaves them frail

// --- settlements and the region --------------------------------------------
pub const WEATHER_REGION: u32 = 20; // 0, year
pub const WEATHER_LOCAL: u32 = 21; // settlement, year
pub const FROST: u32 = 22; // settlement, year
pub const HAIL: u32 = 23; // settlement, year
pub const BLIGHT: u32 = 24; // settlement, year
pub const FLOOD: u32 = 25; // settlement, year
pub const WINTER: u32 = 26; // 0, year
pub const FIRE: u32 = 27; // household, day
pub const IMMIGRATION: u32 = 28; // settlement, day: does anyone arrive this month
pub const IMMIGRANT: u32 = 29; // settlement, day: who they are
pub const VACANCY: u32 = 30; // settlement, day: how an empty trade is filled
pub const CLEARING: u32 = 31; // settlement, year: new farmland
pub const HARVEST_NOISE: u32 = 32; // settlement, year

// --- world generation ---------------------------------------------------------
pub const GEN_MAP: u32 = 40;
pub const GEN_SETTLEMENT: u32 = 41;
pub const GEN_HOUSEHOLD: u32 = 42;
pub const GEN_TRADES: u32 = 43;

// --- text (never feeds back into the simulation) -----------------------------------
pub const TEXT_VARIANT: u32 = 60;
