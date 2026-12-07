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

// --- M1b: minds, carriers, lore, the fever (append-only) -------------------------
pub const SOCIAL: u32 = 70; // person, day: does a small act between people happen, and which
pub const HELPER: u32 = 71; // the helped, day: who comes to help
pub const WITNESS: u32 = 72; // event index, day: who happened to see it
pub const MASTER_BOND: u32 = 73; // apprentice, 0: how master and apprentice got on
pub const INLAW: u32 = 74; // the one marrying in, day: how the in-laws take to them
pub const DISPUTE: u32 = 75; // groom, day: do the houses fall out before the wedding
pub const HEIR: u32 = 76; // household, day: tie-break in naming an heir
pub const TRIPS: u32 = 77; // route / settlement, year: the year's rounds and errands
pub const CARRIER: u32 = 78; // settlement pair, day: who makes the trip
pub const LORE_MUTATE: u32 = 79; // event x settlement, year / day: does the story change, and how
pub const EPIDEMIC: u32 = 80; // 0, year: does the fever come, where and when
pub const CONTAGION: u32 = 81; // settlement pair, day: does a carrier bring the fever
pub const ROAD: u32 = 82; // settlement, day: does a place shut its roads
pub const DEARTH: u32 = 83; // 0, year: does a bad year drag on into the next
pub const BYNAME: u32 = 84; // person, 0: which by-name
pub const KIN_VISIT: u32 = 85; // settlement, day: who goes visiting
pub const HEALER: u32 = 86; // patient, day: which healer tends

// the mage
pub const MAGE_NAME: u32 = 90; // 0, 0: the default name the traveller gives
pub const DEED_WITNESS: u32 = 91; // spell x target, day: who saw the working
pub const ATTRIBUTION: u32 = 92; // deed event, day: whom the place credits
pub const RECOGNIZE: u32 = 93; // person, day: does an old acquaintance know the unchanged face
pub const TALK: u32 = 94; // speaker x line, day: which wording, which scene among equals
pub const FEAST: u32 = 95; // settlement, year
pub const LAND_MANA: u32 = 96; // settlement, 0: the land's own level of mana
pub const ANOMALY: u32 = 97; // 0, 0: the one place where the laws are otherwise
pub const SPILL: u32 = 98; // composition, day: where a working that slipped lands
pub const STUDY: u32 = 99; // topic, day: a day of study, an experiment and its mishap
pub const MATTER: u32 = 100; // substance, step: names, smiths, merchants
pub const HARM_PICK: u32 = 101; // person, day: who a working on many falls on
pub const PROPOSAL: u32 = 102; // deed, year: who proposes a remembrance day, who resists

// the world with magic in it
pub const EASE: u32 = 110; // patient, day: does an eased crisis turn
pub const TALENT: u32 = 111; // person, 0: inborn talent and perception
pub const NPC_WORK: u32 = 112; // caster, day: an ordinary mage's working (witnesses, spill)
pub const TEACH: u32 = 113; // master x pupil, year: what is taught
pub const STEAL: u32 = 114; // watcher, day: does a mage learn a working by watching
pub const NOTICE: u32 = 115; // peer, deed: what a peer makes of the traveller's working
pub const PURSUIT: u32 = 116; // realm, day: what a court does about the traveller
pub const PRAYER: u32 = 117; // power x who, day: is a prayer answered
pub const POWER: u32 = 118; // settlement, 0: the power behind a shrine
pub const ELF: u32 = 119; // person / house, 0: the elves' settlement, the player's kin
pub const DWELL: u32 = 120; // day: what a long stay brings
pub const PAST: u32 = 121; // 0, 0: where the traveller passed through before play
pub const COURT_DRAW: u32 = 122; // realm, year: a court's yearly draw on dense land

// the world premises, second pass
pub const COURT_MOVE: u32 = 123; // realm, day: what a court decides about the traveller
pub const CONFIDE: u32 = 124; // peer, day: whom someone tells of what they read
pub const AGENT: u32 = 125; // instigator, day: whom a plot reaches for, and how it goes
pub const CRAFT_WORK: u32 = 126; // settlement x working, day: the small workings of a place's year
pub const ELF_DAY: u32 = 127; // elf, day: the elves' own life
pub const ELF_WORK: u32 = 128; // elf, 0: an elf's long work
pub const MISLAID: u32 = 129; // household, day: something cannot be found
pub const LAND_CLAIM: u32 = 130; // settlement, year: who reaches for dense land
pub const HAIL_SLOT: u32 = 131; // settlement, day: the part of the day a hailstorm fell in
pub const POWER_AGE: u32 = 132; // power: how old a power is, and whom it answers to
pub const COURT_TEXT: u32 = 133; // court x event: which wording of a court scene
pub const MEMORY_PRICE: u32 = 134; // dispensation x day: which remembered thing a power takes
