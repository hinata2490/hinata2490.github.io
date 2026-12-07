//! UTAKATA world kernel.
//!
//! A deterministic, engine-independent simulation of a living world. The kernel
//! is the single source of truth about what exists and what has happened;
//! hosts (the browser Observatory, tests, later a game engine and a language
//! model that *voices* people) only read from it and submit validated actions.

pub mod api;
pub mod court;
pub mod elves;
pub mod presence;
pub mod dwell;
pub mod economy;
pub mod folk;
pub mod gift;
pub mod events;
pub mod households;
pub mod ids;
pub mod life;
pub mod lore;
pub mod mage;
pub mod mana;
pub mod magic;
pub mod talk;
pub mod metrics;
pub mod mind;
pub mod model;
pub mod names;
pub mod narrate;
pub mod powers;
pub mod num;
pub mod purposes;
pub mod rng;
pub mod scene;
pub mod time;
pub mod world;
pub mod worldgen;

mod abi;
