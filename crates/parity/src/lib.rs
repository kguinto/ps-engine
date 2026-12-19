//! Compares the engine with recordings of Pokémon Showdown, including reading
//! and writing the text formats this needs.
//!
//! A [`Scenario`](recording::Scenario) is a battle to play. The harness plays it on
//! Showdown and writes a [`Recording`](recording::Recording) of what happened.
//! [`check::check`] plays the same scenario on the engine, giving it the recorded
//! random results, and finds the first thing that differs.

pub mod check;
pub mod choice;
pub mod compare;
pub mod recording;
pub mod report;
pub mod rng;
