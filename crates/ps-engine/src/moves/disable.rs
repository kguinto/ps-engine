//! Disable: its target can't use the move it used last for a few turns.
//!
//! It fails if its target hasn't used a move since it came in, or last used Struggle
//! (Showdown's `onTryHit`), and if the target has it already. Effects that keep
//! conditions off, such as Aroma Veil, are asked next (`status_guards.rs`). The condition
//! is then started, and numbered, but fails at once if the move has no PP left, as
//! Showdown's `onStart` does; otherwise it says `-start|p1a: Dragapult|Disable|Body
//! Slam` and keeps the move (Showdown's `effectState.move`). It lasts 5 turns, counting
//! the one it starts in, or 4 if its target's move this turn is still to come. It
//! counts down at the end of the turn, in step 17 (`end_of_turn.rs`), and says
//! `-end|p1a: Dragapult|Disable` when it runs out. Baton Pass leaves it behind
//! (Showdown's `noCopy`).
//!
//! While it's there:
//!
//! - as each turn starts, the move is disabled: Showdown's `onDisableMove`, in the
//!   `DisableMove` event (`disable_move.rs`); with nothing left, its holder Struggles
//!   (`moves/struggle.rs`);
//! - the move, chosen before Disable started, is stopped as its holder goes to use it,
//!   `cant|p1a: Dragapult|Disable|Body Slam`, taking no PP: Showdown's `onBeforeMove`,
//!   at priority 7 (`move_checks.rs`). From 2026.6.17, Champions' own lets a move that
//!   can't be used twice in a row through, as Gigaton Hammer used through Instruct.
//!
//! Cursed Body starts it too ([`start`]).
//!
//! It also holds the state struct [`Disable`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use super::{MoveHooks, OwnTryHit};
use crate::Visibility;
use crate::battle::Battle;
use crate::conditions::{At, ConditionHooks, ConditionResidual, Volatile};
use crate::effects::Hooks;
use crate::moves::HitOutcome;
use crate::trace::Bearer;
use crate::{Arg, Effect, LineKind, MoveId, PatchId, PokemonId, StepError};
use ps_data::MoveFlag;
use serde::{Deserialize, Serialize};

/// The first patch whose Showdown has Champions' own `onBeforeMove` for Disable, which
/// doesn't stop a move that can't be used twice in a row.
const CANT_USE_TWICE_PASSES_FROM: PatchId = PatchId {
    year: 2026,
    month: 6,
    day: 17,
};

fn id() -> MoveId {
    MoveId::new("disable").expect("Disable is a move")
}

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: Some(OwnTryHit::Check(|battle, _, target| {
        battle
            .state
            .pokemon(target)
            .last_move()
            .is_some_and(|last| !super::struggle::is(last))
    })),
    hit: |battle, user, target| start(battle, target, user, Effect::Move(id())),
};

/// Starts the condition on `target`, from `source`'s `effect`: the move, or Cursed Body
/// (`effects/abilities/cursedbody.rs`), whose line names the ability and its holder:
/// `-start|p2a: Garchomp|Disable|Earthquake|[from] ability: Cursed Body|[of] p1a:
/// Gengar`. Gives what it did, as Showdown's `addVolatile`: an effect that refused it,
/// as Aroma Veil does, has said so, and Showdown's `null` is a quiet failure.
///
/// Showdown takes a turn off its 5 if its holder's move this turn is still to come, or if
/// its holder is using one now, as when Cursed Body starts it.
///
/// # Errors
///
/// If an effect that may refuse it returns one, or a roll for their order can't be made.
pub(crate) fn start(
    battle: &mut Battle<'_>,
    target: PokemonId,
    source: PokemonId,
    effect: Effect,
) -> Result<HitOutcome, StepError> {
    let pokemon = battle.state.pokemon(target);
    // Showdown's `addVolatile` fails on a Pokémon that has it already.
    if pokemon.hp() == 0 || disabled(battle, target).is_some() {
        return Ok(HitOutcome::Failed);
    }
    let Some(last) = pokemon.last_move() else {
        return Ok(HitOutcome::Failed);
    };
    if let Some(refusal) = battle.volatile_refused(target, "disable", source, effect)? {
        return Ok(refusal.into());
    }
    let from_ability = matches!(effect, Effect::Ability(_));
    let turns = if battle.will_move(target) || from_ability {
        4
    } else {
        5
    };
    let condition = Volatile::Disable(Disable { move_id: last });
    battle.start_volatile(target, condition, Some(turns));
    let out_of_pp = battle
        .state
        .pokemon(target)
        .moves()
        .iter()
        .any(|slot| slot.id == last && slot.pp == 0);
    if out_of_pp {
        battle.remove_condition(At::Volatile(target, "disable"));
        return Ok(HitOutcome::Failed);
    }
    let mut args = vec![
        battle.pokemon_arg(target),
        Arg::MoveCondition(id()),
        Arg::Effect(Effect::Move(last)),
    ];
    if from_ability {
        args.push(Arg::from_effect(effect));
        args.push(Arg::of(battle.pokemon_arg(source)));
    }
    battle.add(LineKind::VolatileStart, args);
    Ok(HitOutcome::Did)
}

/// What the condition does at the moments the event runner runs: it disables its move
/// as the turn starts, and stops it as its holder goes to use it anyway (`onBeforeMove`,
/// priority 7).
pub(crate) const EVENTS: Hooks = Hooks {
    before_move: Some(crate::move_checks::BeforeMove {
        priority: 7,
        run: |battle, _, user, id| Ok(!stops_move(battle, user, id)),
    }),
    disable_move: Some(|battle, _, pokemon, disabled| {
        if let Some(id) = self::disabled(battle, pokemon) {
            disabled.disable(id);
        }
        Ok(())
    }),
    ..Hooks::NONE
};

/// What the condition does beyond disabling and stopping its move: it counts down at
/// the end of the turn, and says so when it ends.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: Some(ConditionResidual {
        order: Some(17),
        sub_order: 2,
        run: None,
        unported: None,
    }),
    end: Some(end),
    no_copy: true,
    visibility: Visibility::Log,
};

fn end(battle: &mut Battle<'_>, bearer: Bearer, _: Effect) {
    if let Bearer::Pokemon(holder) = bearer {
        let args = vec![battle.pokemon_arg(holder), Arg::MoveCondition(id())];
        battle.add(LineKind::VolatileEnd, args);
    }
}

/// The move a Pokémon's Disable keeps it from using, if it has one.
fn disabled(battle: &Battle<'_>, pokemon: PokemonId) -> Option<MoveId> {
    battle
        .state
        .pokemon(pokemon)
        .volatiles()
        .get::<Disable>()
        .map(|disable| disable.move_id)
}

/// Whether a Pokémon's Disable stops one of its moves.
fn disables(battle: &Battle<'_>, pokemon: PokemonId, chosen: MoveId) -> bool {
    disabled(battle, pokemon) == Some(chosen)
}

/// Stops the disabled move as its holder goes to use it, and says so.
fn stops_move(battle: &mut Battle<'_>, user: PokemonId, chosen: MoveId) -> bool {
    if !disables(battle, user, chosen) {
        return false;
    }
    // Champions' own `onBeforeMove` lets a move that can't be used twice in a row through.
    if battle.state.patch() >= CANT_USE_TWICE_PASSES_FROM
        && battle.patch.moves[chosen.as_str()]
            .flags
            .contains(&MoveFlag::Cantusetwice)
    {
        return false;
    }
    let args = vec![
        battle.pokemon_arg(user),
        Arg::MoveCondition(id()),
        Arg::Effect(Effect::Move(chosen)),
    ];
    battle.add(LineKind::Cant, args);
    true
}

/// Disable's state: the move it stops its holder using, which Showdown keeps as
/// `effectState.move`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Disable {
    /// The move.
    #[serde(rename = "move")]
    pub move_id: MoveId,
}
