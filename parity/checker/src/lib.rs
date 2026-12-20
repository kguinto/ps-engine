//! The Rust side of checking the engine against Pokémon Showdown.
//!
//! A [`Scenario`](recording::Scenario) is a battle to play. The harness plays it on
//! Showdown and writes a [`Recording`](recording::Recording) of what happened.
//! [`check::check`] plays the same scenario on the engine, giving it the recorded
//! random results, and finds the first thing that differs: the rolls, then the
//! log and requests, then the state. [`arithmetic`] is how Showdown turns a random
//! number into a result, which the engine has to match exactly.
//!
//! This crate also reads and writes the text formats that this needs, so the
//! engine itself never has to.

pub mod arithmetic;
pub mod check;
pub mod choice;
pub mod compare;
pub mod recording;
pub mod report;
