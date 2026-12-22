//! The working battle during one step: the state being changed, with the log written so
//! far, the step's random results, and the count of each moment that can have a speed
//! tie.
//!
//! A step changes its own copy of the state, so the caller's is never touched. Once the
//! step is done, [`Battle::finish`] hands back the new state with everything else the
//! step produced.
//!
//! Moments are counted whenever they come up, tied or not, so that a tie early in a turn
//! doesn't change the names of later ones (see `rolls.rs`). Showdown counts them in the
//! same places: each time it sorts the Pokémon on the field to run an event on each.

use std::collections::BTreeMap;

use ps_data::Patch;

use crate::dice::Dice;
use crate::{
    Arg, BattleState, Line, LineKind, LogEntry, Moment, PokemonId, PokemonRef, Question, RollId,
    Rolls, StepOutput, patch_data,
};

/// A battle partway through a step.
pub(crate) struct Battle<'a> {
    pub state: BattleState,
    pub patch: &'static Patch,
    pub dice: Dice<'a>,
    log: Vec<LogEntry>,
    /// The moment rolls are named after.
    pub moment: Moment,
    counts: BTreeMap<(u16, Moment, Question), u8>,
}

impl<'a> Battle<'a> {
    pub(crate) fn new(state: &BattleState, rolls: Rolls<'a>) -> Self {
        Self {
            patch: patch_data::patch(state.patch()),
            state: state.clone(),
            dice: Dice::new(rolls),
            log: Vec::new(),
            moment: Moment::Start,
            counts: BTreeMap::new(),
        }
    }

    /// Writes a line that everyone sees the same.
    pub(crate) fn add(&mut self, kind: LineKind, args: Vec<Arg>) {
        self.log.push(LogEntry::Line(Line { kind, args }));
    }

    /// Writes a line with a Pokémon's HP in it, which its own player sees exactly and
    /// everyone else as a share.
    pub(crate) fn add_with_hp(&mut self, pokemon: PokemonId, kind: LineKind, args: Vec<Arg>) {
        let line = Line { kind, args };
        self.log.push(LogEntry::Split {
            side: pokemon.side,
            secret: line.clone(),
            public: Some(line),
        });
    }

    /// A Pokémon as it is now, for the log.
    pub(crate) fn pokemon_ref(&self, id: PokemonId) -> PokemonRef {
        PokemonRef {
            id,
            looks_like: id,
            species: self.state.pokemon(id).species(),
            position: self.state.position(id),
        }
    }

    /// Counts the current moment for a question, and names a roll for it.
    pub(crate) fn count_moment(&mut self, question: Question) -> RollId {
        let turn = self.state.turn();
        let count = self
            .counts
            .entry((turn, self.moment, question))
            .or_insert(0);
        *count += 1;
        RollId {
            turn,
            moment: self.moment,
            occurrence: *count,
            question,
        }
    }

    /// The new state, and everything else the step produced.
    pub(crate) fn finish(self) -> StepOutput {
        let thrown = self.dice.finish();
        StepOutput {
            state: self.state,
            log: self.log,
            rolls: thrown.records,
            consumed: thrown.consumed,
            unused: thrown.unused,
        }
    }
}
