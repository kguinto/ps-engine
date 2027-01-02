//! The Rust side of checking the engine against Pokémon Showdown.
//!
//! A [`Scenario`](recording::Scenario) is a battle to play. The harness plays it on
//! Showdown and writes a [`Recording`](recording::Recording) of what happened.
//! [`check::check`] plays the same scenario on the engine, giving it the recorded
//! random results, and finds the first thing that differs: the rolls, then the
//! log and requests, then the state. Its answer is a [`verdict`].
//!
//! [`view`] lays one battle out step by step, for finding out why the two part
//! ways. It uses a [`trace`] of the recording that the harness makes on Showdown, and
//! sets the engine's own trace of each step beside it ([`engine_events`]).
//! [`site`] makes the website of views that CI publishes, at
//! <https://ps-engine-parity.pages.dev>.
//!
//! [`fingerprint`] hashes everything the engine gives back for each battle, so that runs
//! in other processes, on other machines or as WebAssembly can be compared.
//!
//! [`explore_battles`] checks new random battles, setting aside any that can't be
//! checked, and [`explore_report`] groups the rest by their [`first_difference`], so that
//! one bug found in many of them is reported once. [`nightly_issue`] turns a night's report
//! into an issue on GitHub, or a comment on one already open.
//!
//! [`exercised`] reads which effects the recorded battles use on Showdown, whatever the
//! engine does, and [`verified`] which of that the scenarios the engine matches run. [`pages`] are the web pages around the battles' own.
//!
//! This crate also reads and writes the text formats that this needs, so the
//! engine itself never has to: [`choice`] reads Showdown's choices, and [`showdown`]
//! writes the engine's log, requests and state in Showdown's form.

pub mod battle_files;
pub mod blockers;
pub mod change_words;
pub mod check;
pub mod choice;
mod choice_agreement;
pub mod ci_reports;
pub mod compare;
pub mod coverage;
pub mod disk;
pub mod engine_events;
pub mod exercised;
pub mod explore_battles;
pub mod explore_report;
pub mod fingerprint;
pub mod first_difference;
pub mod frame;
pub mod gate;
pub mod job_summary;
pub mod nightly_issue;
pub mod pages;
pub mod ported_counts;
pub mod recording;
pub mod refusals;
pub mod report;
pub mod scenario_kinds;
pub mod showdown;
mod shown_steps;
pub mod site;
pub mod starting_pokemon;
pub mod threads;
pub mod trace;
pub mod verdict;
pub mod verified;
pub mod view;
pub mod wording;
