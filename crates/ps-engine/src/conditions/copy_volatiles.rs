//! Baton Pass and Shed Tail passing conditions on to the Pokémon that comes in, as
//! Showdown's `copyVolatileFrom`.
//!
//! Each copy keeps its state and the turns it has left, but has no number
//! ([`StartOrder::NONE`]), as Showdown copies them before the Pokémon counts as on the
//! field. A condition says whether it can be passed on (`ConditionHooks::no_copy`). Each
//! copy is recorded in the step's trace as copied. Called from `send_out.rs`.

use ps_data::SelfSwitch;

use super::lifecycle::At;
use super::{ConditionKind, EffectState, StartOrder, Volatile, Writer};
use crate::battle::Battle;
use crate::moves::gastroacid;
use crate::trace::{Bearer, ConditionChange};
use crate::{Effect, Handler, MoveId, PokemonId};

impl Battle<'_> {
    /// Passes on what a Pokémon leaving the field by Baton Pass or Shed Tail gives the one
    /// coming in, as Showdown's `copyVolatileFrom`: Baton Pass's stat stages and every
    /// condition on it that can be passed on, or Shed Tail's substitute alone. The copies
    /// go in the order the originals started, and aren't numbered. Showdown then runs
    /// each copy's `Copy` handler, which of the conditions in Champions only Gastro Acid
    /// has (`moves/gastroacid.rs`).
    pub(crate) fn copy_volatiles(&mut self, from: PokemonId, to: PokemonId, passed: SelfSwitch) {
        let shed_tail = passed == SelfSwitch::ShedTail;
        if !shed_tail {
            let boosts = *self.state.pokemon(from).boosts();
            for (stat, stage) in boosts.changed() {
                self.set_boost(to, stat, stage);
            }
        }
        let copies: Vec<EffectState<Volatile>> = self
            .state
            .pokemon(from)
            .volatiles()
            .iter()
            .filter(|state| {
                if shed_tail {
                    state.condition.id() == "substitute"
                } else {
                    !state.condition.hooks().no_copy
                }
            })
            .map(|state| EffectState {
                order: StartOrder::NONE,
                ..state.clone()
            })
            .collect();
        let mut gastro_acid = false;
        for copy in copies {
            let id = copy.condition.id();
            gastro_acid |= id == "gastroacid";
            self.state.volatiles_mut(to, Writer::new()).push(copy);
            self.trace_condition(At::Volatile(to, id), ConditionChange::Copied);
        }
        if gastro_acid {
            let effect = Effect::Move(MoveId::new("gastroacid").expect("a move"));
            self.trace_handler(effect, Bearer::Pokemon(to), Handler::Copy);
            gastroacid::copied(self, to);
        }
    }
}
