//! UTAKATA world kernel.
//!
//! A deterministic, engine-independent simulation of a living world. The kernel
//! is the single source of truth about what exists and what has happened;
//! hosts (the browser Observatory, tests, later a game engine and a language
//! model that *voices* people) only read from it and submit validated actions.

pub mod api;
pub mod num;
pub mod rng;
pub mod time;

mod abi;
