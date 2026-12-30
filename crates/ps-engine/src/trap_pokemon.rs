//! The `TrapPokemon` and `MaybeTrapPokemon` events: whether a Pokémon can switch out this
//! turn, and whether its player is told it might not, worked out as the turn starts, as
//! Showdown's `runEvent('TrapPokemon')` and `runEvent('MaybeTrapPokemon')` in `endTurn`.
//!
//! Ingrain traps its holder openly (`moves/ingrain.rs`), and so do a move such as Mean
//! Look (`conditions/trapped.rs`), No Retreat's condition before 2026.9.9
//! (`moves/noretreat.rs`), and partial trapping while the move's user is on the
//! field (`conditions/partiallytrapped.rs`): Showdown's `onTrapPokemon`. A foe's Shadow
//! Tag traps every Pokémon on the field next to it, which in doubles is every foe,
//! unless that Pokémon has Shadow Tag too (`effects/abilities/shadowtag.rs`):
//! `onFoeTrapPokemon`. It traps out of sight: the last Pokémon on its side's field is
//! only told it might be trapped (`onFoeMaybeTrapPokemon`), until its player tries to
//! switch (`options.rs`, `reveal.rs`). Being trapped openly wins over Shadow Tag's
//! hidden trap, whichever comes first, as Showdown's `tryTrap` does, and a Ghost type
//! can't be trapped at all: Showdown skips `MaybeTrapPokemon` for one, and `tryTrap`
//! leaves it free. A Shed Shell sets its holder free in both events, at priority -10,
//! after everything else has trapped it (`effects/items/shedshell.rs`). Fairy Lock traps
//! every Pokémon openly from the field (`moves/fairylock.rs`). After both events, each
//! foe's species' trapping abilities may still warn the player (`trap_warning.rs`).
//!
//! The event runner (`event_runner.rs`) collects the handlers as Showdown's
//! `findEventHandlers` does: the Pokémon's own (its status, conditions, ability, item
//! and slot's conditions), each foe's `onFoe…` handler, its side's and the field's. A
//! foe that has fainted isn't asked, as Showdown's `foes()` leaves it out, and a fainted
//! Pokémon isn't on the field to Showdown, so only the field's handlers answer for it.
//! Only Shed Shell's handlers have a priority, so a Pokémon's conditions, such as Mean
//! Look's and Whirlpool's, always tie, and so do two foes' Shadow Tags at the same
//! speed. Showdown shuffles them, which uses a random number, so each event's tie is
//! settled by the roll named after the Pokémon's position, counted each time it comes
//! up in the turn, tie or not: `t3:trap-pokemon-p1a:effect-order` and
//! `t3:maybe-trap-pokemon-p1a:effect-order`. The order changes nothing else.
//!
//! The start of the turn (`options/restrictions.rs`) writes the result to the Pokémon.

use std::ops::ControlFlow;

use crate::battle::Battle;
use crate::effects::{Hooks, Trap, TrapPokemon};
use crate::event_runner::{self, Found};
use crate::moves::noretreat;
use crate::pokemon::Trapping;
use crate::{Effect, Handler, Moment, MoveId, PokemonId, Question, StepError, TypeName};

/// Whether a Pokémon is trapped this turn, and whether its player is told it might be
/// (Showdown's `trapped` and `maybeTrapped`), as the events' handlers leave them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Traps {
    pub trapped: Trapping,
    pub maybe_trapped: bool,
}

impl Traps {
    /// Traps the Pokémon, openly or out of sight, unless it's a Ghost type: Showdown's
    /// `tryTrap`. Out of sight changes nothing if it's trapped already.
    pub(crate) fn try_trap(&mut self, battle: &Battle<'_>, pokemon: PokemonId, hidden: bool) {
        if !can_be_trapped(battle, pokemon) {
            return;
        }
        if hidden && self.trapped != Trapping::No {
            return;
        }
        self.trapped = if hidden {
            Trapping::Hidden
        } else {
            Trapping::Openly
        };
    }
}

/// Showdown's `runTrappingImmunity`: a Ghost type can't be trapped.
pub(crate) fn can_be_trapped(battle: &Battle<'_>, pokemon: PokemonId) -> bool {
    !battle
        .state
        .pokemon(pokemon)
        .types()
        .contains(&TypeName::Ghost)
}

/// Runs both events for a Pokémon on the field, giving what their handlers left.
///
/// # Errors
///
/// If a tie's roll can't be made.
pub(crate) fn run(battle: &mut Battle<'_>, pokemon: PokemonId) -> Result<Traps, StepError> {
    let position = battle
        .state
        .position(pokemon)
        .expect("only a Pokémon on the field is worked out");
    let mut traps = Traps::default();
    let found = handlers(
        battle,
        pokemon,
        (Handler::TrapPokemon, |hooks| hooks.trap_pokemon),
        (Handler::FoeTrapPokemon, |hooks| hooks.foe_trap_pokemon),
    );
    let name = battle.count_at(Moment::TrapPokemon(position), Question::EffectOrder);
    run_handlers(battle, pokemon, &mut traps, name, found)?;
    // Showdown runs this unless the Pokémon's type is known and it's a Ghost type. Reflect
    // Type can make a type unknown (`pokemon_types.rs`); so can transforming into a foe
    // (`transform.rs`).
    if battle.state.pokemon(pokemon).type_change().unknown || can_be_trapped(battle, pokemon) {
        let found = handlers(
            battle,
            pokemon,
            (Handler::MaybeTrapPokemon, |hooks| hooks.maybe_trap_pokemon),
            (Handler::FoeMaybeTrapPokemon, |hooks| {
                hooks.foe_maybe_trap_pokemon
            }),
        );
        let name = battle.count_at(Moment::MaybeTrapPokemon(position), Question::EffectOrder);
        run_handlers(battle, pokemon, &mut traps, name, found)?;
    }
    crate::trap_warning::warn(battle, pokemon, &mut traps)?;
    Ok(traps)
}

type OwnPick = fn(&Hooks) -> Option<Trap>;
type FoePick = fn(&Hooks) -> Option<TrapPokemon>;

/// The handlers of one of the events, as `findEventHandlers` finds them: `own` picks
/// the Pokémon's, its side's and the field's hook, with its priority, and `foe` each
/// foe's, which has none.
fn handlers(
    battle: &Battle<'_>,
    pokemon: PokemonId,
    own: (Handler, OwnPick),
    foe: (Handler, FoePick),
) -> Vec<Found<TrapPokemon>> {
    let (own_handler, own_pick) = own;
    let (foe_handler, foe_pick) = foe;
    let hook = |hooks: &Hooks| own_pick(hooks).map(|trap| (trap.priority, trap.run));
    let mut found = Vec::new();
    let holders = battle.event_holders(pokemon, None);
    if holders.own {
        found = event_runner::on_pokemon(battle, pokemon, own_handler, hook);
        for &holder in &holders.foes {
            found.extend(event_runner::on_pokemon(
                battle,
                holder,
                foe_handler,
                |hooks| foe_pick(hooks).map(|run| (0, run)),
            ));
        }
        found.extend(event_runner::on_side(
            &battle.state,
            pokemon.side,
            own_handler,
            hook,
        ));
    }
    found.extend(event_runner::on_field(&battle.state, own_handler, hook));
    // No Retreat's condition has an `onTrapPokemon` only before 2026.9.9.
    if !noretreat::traps_itself(battle) {
        let condition = Effect::Move(MoveId::new("noretreat").expect("No Retreat is a move"));
        found.retain(|handler| handler.effect != condition);
    }
    found
}

fn run_handlers(
    battle: &mut Battle<'_>,
    pokemon: PokemonId,
    traps: &mut Traps,
    name: crate::RollId,
    found: Vec<Found<TrapPokemon>>,
) -> Result<(), StepError> {
    battle.run_event(name, found, |battle, handler| {
        (handler.hook)(battle, handler.holder, pokemon, traps);
        Ok(ControlFlow::Continue(()))
    })
}
