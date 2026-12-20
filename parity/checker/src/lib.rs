//! The Rust side of checking the engine against Pokémon Showdown.
//!
//! The harness records battles on Showdown; this crate will read those recordings,
//! replay them on the engine, and report where the two differ. So far it holds
//! [`arithmetic`]: how Showdown turns a random number into a result, which the
//! engine has to match exactly.

pub mod arithmetic;
