//! Partial trapping (`partiallytrapped`): a condition on a Pokémon from an attack such as
//! Whirlpool, Wrap or Fire Spin, whose data asks for it (`volatileStatus`), started on
//! each target the attack hits after its damage (`one_hit.rs`).
//!
//! It doesn't start on a Pokémon that has fainted or is partially trapped already, by any
//! move. No effect in Champions keeps it off (`TryAddVolatile`), and no type is immune.
//! It lasts 5 or 6 turns, counting the one it starts in, each as likely, rolled before
//! its line: `t3:p1a:partiallytrapped:turns`, named after its holder's position. Showdown
//! makes it 8 if the move's user holds a Grip Claw, which Champions doesn't have. It says
//! `-activate|p1a: Snorlax|move: Whirlpool|[of] p2b: Milotic` as it starts.
//!
//! While it's there:
//!
//! - as each turn starts, it traps its holder openly while the move's user is on the
//!   field, unless its holder is a Ghost type, which can't be trapped: Showdown's
//!   `onTrapPokemon`, in the `TrapPokemon` event (`trap_pokemon.rs`);
//! - at the end of each turn, in step 13, it counts down, and if it's still there takes
//!   an eighth of its holder's maximum HP, at least 1, or a sixth if the move's user held
//!   a Binding Band as it started: `-damage|p1a: Snorlax|184/235|[from] move:
//!   Whirlpool|[partiallytrapped]`. If the move's user has left the field, fainted, or
//!   only came in this turn, it ends instead, deleted without its end handler:
//!   `-end|p1a: Snorlax|Whirlpool|[partiallytrapped]|[silent]`. Showdown lets G-Max
//!   Centiferno's and G-Max Sandblast's go on, which Champions doesn't have.
//!
//! When it runs out it says `-end|p1a: Snorlax|Whirlpool|[partiallytrapped]`. A
//! substitute ends it silently as it starts (`moves/substitute.rs`). Baton Pass passes it
//! on, as Showdown's has no `noCopy`, still naming the move's user.
//!
//! Showdown asks `hasItem` for the Binding Band, so it does nothing while its holder
//! ignores its item, as under Klutz or Magic Room (`ignored_items.rs`).
//!
//! It also holds the state struct [`PartiallyTrapped`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use super::{At, ConditionHooks, ConditionResidual, Volatile};
use crate::Visibility;
use crate::arithmetic::hp_share;
use crate::battle::Battle;
use crate::effects::{Hooks, Trap};
use crate::trace::Bearer;
use crate::{
    Arg, ConditionId, Effect, EffectMoment, LineKind, Moment, MoveId, PokemonId, Question, RollId,
    RollValue, StepError, Tag,
};
use serde::{Deserialize, Serialize};

/// Its id.
const ID: &str = "partiallytrapped";

/// What the condition does at the end of the turn and as it runs out.
pub(crate) const HOOKS: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: Some(ConditionResidual {
        order: Some(13),
        sub_order: 2,
        run: Some(|battle, bearer| {
            if let Bearer::Pokemon(holder) = bearer {
                hurt(battle, holder)?;
            }
            Ok(())
        }),
        unported: None,
    }),
    end: Some(|battle, bearer, shown_as| {
        if let (Bearer::Pokemon(holder), Effect::Move(by_move)) = (bearer, shown_as) {
            end_line(battle, holder, by_move, false);
        }
    }),
    no_copy: false,
    visibility: Visibility::Log,
};

/// Partially traps `target`, as `source`'s move `by_move` asks after hitting it:
/// Showdown's `addVolatile('partiallytrapped')`.
///
/// # Errors
///
/// If its roll can't be made.
pub(crate) fn start(
    battle: &mut Battle<'_>,
    target: PokemonId,
    source: PokemonId,
    by_move: MoveId,
) -> Result<(), StepError> {
    let pokemon = battle.state.pokemon(target);
    if pokemon.hp() == 0 || pokemon.volatiles().contains(ID) {
        return Ok(());
    }
    let position = battle
        .state
        .position(target)
        .expect("a Pokémon a move hit is on the field");
    let occurrence = battle.count_use(position, effect().name());
    let name = RollId {
        turn: battle.state.turn(),
        moment: Moment::Effect(EffectMoment {
            user: position,
            effect: effect().name(),
            target: None,
            hit: None,
            stage: None,
        }),
        occurrence,
        question: Question::Turns,
    };
    let RollValue::Number(turns) = battle.dice.sample(name, &[5, 6].map(RollValue::Number))? else {
        unreachable!("only numbers are listed");
    };
    let binding_band = battle.has_item(source, "bindingband");
    let state = PartiallyTrapped {
        source,
        by_move,
        divisor: if binding_band { 6 } else { 8 },
    };
    battle.start_volatile(target, Volatile::PartiallyTrapped(state), Some(turns));
    let of = battle.pokemon_arg(source);
    let args = vec![
        battle.pokemon_arg(target),
        Arg::Effect(Effect::Move(by_move)),
        Arg::of(of),
    ];
    battle.add(LineKind::Activate, args);
    Ok(())
}

/// What the condition does at the moments the event runner runs: as each turn starts,
/// it traps its holder openly while the move's user is on the field.
pub(crate) const EVENTS: Hooks = Hooks {
    trap_pokemon: Some(Trap {
        priority: 0,
        run: |battle, _, pokemon, traps| {
            let user_on_field = battle
                .state
                .pokemon(pokemon)
                .volatiles()
                .get::<PartiallyTrapped>()
                .is_some_and(|state| on_field(battle, state.source));
            if user_on_field {
                traps.try_trap(battle, pokemon, false);
            }
        },
    }),
    ..Hooks::NONE
};

/// Ends it on a Pokémon, if it's there, with no end handler and a silent line, as a
/// substitute starting does.
pub(crate) fn end_silently(battle: &mut Battle<'_>, holder: PokemonId) {
    let Some(state) = battle
        .state
        .pokemon(holder)
        .volatiles()
        .get::<PartiallyTrapped>()
        .copied()
    else {
        return;
    };
    battle.remove_condition(At::Volatile(holder, ID));
    end_line(battle, holder, state.by_move, true);
}

/// Showdown's `onResidual`, once it has counted down.
fn hurt(battle: &mut Battle<'_>, holder: PokemonId) -> Result<(), StepError> {
    let Some(state) = battle
        .state
        .pokemon(holder)
        .volatiles()
        .get::<PartiallyTrapped>()
        .copied()
    else {
        return Ok(());
    };
    let source = battle.state.pokemon(state.source);
    if !on_field(battle, state.source) || source.active_turns() == 0 {
        end_silently(battle, holder);
        return Ok(());
    }
    let max = u32::from(battle.state.pokemon(holder).stats().hp);
    let amount = hp_share(max, 1, u32::from(state.divisor));
    battle.damage_by_partial_trap(holder, amount, state.by_move)?;
    Ok(())
}

/// Whether the move's user is on the field and hasn't fainted: Showdown's `isActive`.
fn on_field(battle: &Battle<'_>, source: PokemonId) -> bool {
    battle.state.position(source).is_some() && battle.state.pokemon(source).hp() > 0
}

/// Writes the line that says the condition has ended: `-end|…|[partiallytrapped]`, with
/// `[silent]` when it ended with no handler of its own, as `end_silently` does.
fn end_line(battle: &mut Battle<'_>, holder: PokemonId, by_move: MoveId, silent: bool) {
    let mut args = vec![
        battle.pokemon_arg(holder),
        Arg::MoveCondition(by_move),
        Arg::Tag(Tag::PartiallyTrapped, None),
    ];
    if silent {
        args.push(Arg::Tag(Tag::Silent, None));
    }
    battle.add(LineKind::VolatileEnd, args);
}

/// The condition, as an effect.
pub(crate) fn effect() -> Effect {
    Effect::Condition(ConditionId::new(ID).expect("a condition"))
}

/// Partial trapping's state, which Showdown keeps on its `effectState`: who trapped its
/// holder (`source`), with which move (`sourceEffect`), and what share of its holder's
/// maximum HP it takes at the end of each turn (`boundDivisor`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct PartiallyTrapped {
    /// The Pokémon that used the move.
    pub source: PokemonId,
    /// The move, such as Whirlpool.
    #[serde(rename = "move")]
    pub by_move: MoveId,
    /// It takes 1 over this of its holder's maximum HP: 8, or 6 if the move's user held
    /// a Binding Band.
    pub divisor: u8,
}
