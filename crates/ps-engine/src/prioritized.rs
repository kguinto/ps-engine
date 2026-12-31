//! A move action moved to the front of the turn's queue by another move: Showdown's
//! `prioritizeAction`. Round moves up the next Pokémon to use Round, After You its
//! target's move (`queued_move.rs`), and Instruct adds an action for its target to use
//! its last move again.
//!
//! While a move is being used, the battle holds the move actions still to come in the
//! order the queue was last sorted ([`Battle::queue`], set by `turn.rs`). A move that
//! moves one up, or adds one, marks it ([`MovedUp`]) and puts it first. Once the move's
//! action is over, `turn.rs` goes on with that queue, and the next sort puts a marked
//! action ahead of every other move, as Showdown gives it the `order` of 3, ahead of the
//! moves' 200. The rest are sorted as usual.
//!
//! An action Round moved up comes from Round, Showdown's `sourceEffect` for it: its `move`
//! line ends `[from] move: Round`, Round's power reads it (`moves/round.rs`), and it
//! inherits Round's `ignoreAbility`, so it ignores abilities if the Pokémon that moved it
//! up has Mold Breaker (`use_move.rs`). After You's and Instruct's come from nothing, so
//! they're used as if chosen: After You's loses any `[from]` Round had given it. The
//! mark is part of the saved queue when a turn stops partway, as for Emergency Exit
//! (`state.rs`).

use serde::{Deserialize, Serialize};

use crate::battle::Battle;
use crate::use_move::{Chosen, MoveAction};
use crate::{MoveId, PokemonId};

/// How an action was moved up: by the move it comes from, as its active move was then.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct MovedUp {
    /// The move it comes from, or `None` for one that comes from nothing, as Instruct's.
    #[serde(default)]
    pub by: Option<MoveId>,
    /// Whether it ignored others' breakable abilities: Showdown's `ignoreAbility`, which
    /// the moved-up move inherits.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ignores_abilities: bool,
}

impl Battle<'_> {
    /// Moves the first action still to come that uses `id` to the front of the queue,
    /// marked as moved up by the move being used, `by`. Gives whether there was one.
    pub(crate) fn move_up_first_using(&mut self, id: MoveId, by: MoveId) -> bool {
        let Some(place) = self
            .queue
            .iter()
            .position(|(action, _)| action.id == Chosen::Move(id))
        else {
            return false;
        };
        let mut action = self.queue.remove(place);
        let ignores_abilities = self
            .active_move
            .is_some_and(|active| active.ignores_abilities);
        action.0.moved_up = Some(MovedUp {
            by: Some(by),
            ignores_abilities,
        });
        // Showdown's order of 3 replaces Quash's 201 (`quashed.rs`).
        action.0.quashed = false;
        self.queue.insert(0, action);
        true
    }

    /// Moves a Pokémon's first move action still to come to the front of the queue, from
    /// nothing, as After You does. Gives whether it had one.
    pub(crate) fn move_up_action_of(&mut self, pokemon: PokemonId) -> bool {
        let Some(place) = self.queued_move(pokemon) else {
            return false;
        };
        let (mut action, fraction) = self.queue.remove(place);
        action.moved_up = Some(MovedUp {
            by: None,
            ignores_abilities: false,
        });
        action.quashed = false;
        self.queue.insert(0, (action, fraction));
        true
    }

    /// Adds an action to the front of the queue, from nothing, with the fraction of
    /// priority it was given: Instruct's. Its user has a move still to come for it.
    pub(crate) fn move_up_new(&mut self, mut action: MoveAction, fraction: i8) {
        // A move aimed at random keeps its target only while the Pokémon noted is still
        // there, and takes no note as keeping whoever is (`targets::kept_target`), so a
        // new action has to note who's at its target now, as `turn.rs` does for chosen
        // ones.
        debug_assert_eq!(
            action.original_target,
            action.target.and_then(|at| self.state.at(at)),
            "a new move action notes who's at its target",
        );
        action.moved_up = Some(MovedUp {
            by: None,
            ignores_abilities: false,
        });
        self.pending.push(action.user);
        self.queue.insert(0, (action, fraction));
    }

    /// Makes the move being used ignore others' breakable abilities if the move that
    /// moved its action up did, as Showdown copies `ignoreAbility` from the source.
    pub(crate) fn inherit_ignored_abilities(&mut self, ignores: bool) {
        if let Some(active) = &mut self.active_move {
            active.ignores_abilities |= ignores;
        }
    }
}
