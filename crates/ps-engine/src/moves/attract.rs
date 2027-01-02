//! Attract, and the infatuation it starts (Showdown's `attract` condition), which Cute
//! Charm starts too (`effects/abilities/cutecharm.rs`).
//!
//! The move affects only a target of the other gender: a target of the same gender, or
//! with none, is immune, `-immune|p2a: Snorlax` (its `onTryImmunity`, run by the event
//! runner, `hit_immunity.rs`). Oblivious stops it before that
//! (`effects/abilities/oblivious.rs`).
//!
//! Infatuation starts as Showdown's `addVolatile` does ([`try_start`]): not on a Pokémon
//! that's infatuated already, which makes the move fail; not on one an effect makes
//! immune (the `Immunity` event, `status_immunity.rs`, where Oblivious answers), silently;
//! and not if an effect such as Aroma Veil keeps it off (`status_guards.rs`). Then its
//! state is numbered, and its `onStart` checks the genders again: if they don't match,
//! it doesn't start, and nothing is said, as with Cute Charm. Otherwise it says
//! `-start|p2a: Snorlax|Attract`, or for Cute Charm `-start|p1a: Garchomp|Attract|[from]
//! ability: Cute Charm|[of] p2a: Clefable`. Its state keeps who infatuated its holder.
//!
//! While it's there:
//!
//! - as its holder goes to use a move, it says `-activate|p2a: Snorlax|move:
//!   Attract|[of] p1a: Lopunny`, and half the time its holder can't move, `cant|p2a:
//!   Snorlax|Attract` (`onBeforeMove`, priority 2, after confusion and before paralysis,
//!   `move_checks.rs`). The roll is named after its holder's position:
//!   `t3:p2a:attract:stopped`;
//! - once whoever infatuated its holder has left the field or fainted, it ends at the
//!   next check for waiting effects (`onUpdate`).
//!
//! It ends saying `-end|p2a: Snorlax|Attract|[silent]`. Baton Pass doesn't pass it on
//! (`noCopy`). Mental Herb and Oblivious cure it, each with a line of its own after that
//! one. Destiny Knot, whose `onAttract` Showdown asks as it starts, isn't in Champions.
//!
//! It also holds the state struct [`Attract`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use crate::moves::HitOutcome;
use serde::{Deserialize, Serialize};

use super::MoveHooks;
use crate::Visibility;
use crate::battle::Battle;
use crate::conditions::{At, ConditionHooks, Volatile};
use crate::effects::{Hook, Hooks};
use crate::move_checks::BeforeMove;
use crate::set_status::Outcome;
use crate::status_immunity::{self, ImmunityTo};
use crate::trace::Bearer;
use crate::{
    Arg, Effect, EffectMoment, Gender, LineKind, Moment, MoveId, PokemonId, Position, Question,
    RollId, StepError, Tag,
};

/// Its id, as the move's and the condition's.
const ID: &str = "attract";

fn effect() -> Effect {
    Effect::Move(MoveId::new(ID).expect("Attract is a move"))
}

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, target| {
        Ok(match try_start(battle, target, user, effect())? {
            Outcome::Started => HitOutcome::Did,
            Outcome::Stopped => HitOutcome::Quiet,
            Outcome::Failed => HitOutcome::Failed,
        })
    },
};

/// What the move does at the moments the event runner runs: its `onTryImmunity`, which
/// lets it affect only a target of the other gender.
pub(super) const MOVE_EVENTS: Hooks = Hooks {
    try_immunity: Some(|battle, target, user| Ok(compatible(battle, target, user))),
    ..Hooks::NONE
};

/// What the condition does at the moments the event runner runs: it may stop its holder
/// moving (`onBeforeMove`, priority 2), and ends once whoever started it has left the
/// field (`onUpdate`).
pub(crate) const EVENTS: Hooks = Hooks {
    before_move: Some(BeforeMove {
        priority: 2,
        run: |battle, _, user, _| Ok(!stops_move(battle, user)?),
    }),
    update: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            let source = battle
                .state
                .pokemon(holder)
                .volatiles()
                .get::<Attract>()
                .map(|attract| attract.source);
            // Showdown's `isActive`, which a Pokémon loses as it faints.
            let gone = |source| battle.state.position(source).is_none() || battle.fainted(source);
            if source.is_some_and(gone) {
                battle.end_condition(At::Volatile(holder, ID));
            }
            Ok(())
        },
    }),
    ..Hooks::NONE
};

/// What the condition does beyond stopping moves: it says so, silently, when it ends.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: false,
    residual: None,
    end: Some(|battle, bearer, _| {
        if let Bearer::Pokemon(holder) = bearer {
            let args = vec![
                battle.pokemon_arg(holder),
                Arg::BareEffect(effect()),
                Arg::Tag(Tag::Silent, None),
            ];
            battle.add(LineKind::VolatileEnd, args);
        }
    }),
    no_copy: true,
    visibility: Visibility::Log,
};

/// Whether two Pokémon are of the other gender to each other, as Attract and its
/// condition ask.
fn compatible(battle: &Battle<'_>, pokemon: PokemonId, source: PokemonId) -> bool {
    let gender = |id| battle.state.pokemon(id).gender();
    matches!(
        (gender(pokemon), gender(source)),
        (Gender::M, Gender::F) | (Gender::F, Gender::M)
    )
}

/// Infatuates a Pokémon, as Showdown's `addVolatile('attract')`, and says how it went.
/// `source` infatuated it, by `by`: the move, or Cute Charm.
///
/// # Errors
///
/// If an effect that would stop it returns one, or a tie between them can't be settled.
pub(crate) fn try_start(
    battle: &mut Battle<'_>,
    target: PokemonId,
    source: PokemonId,
    by: Effect,
) -> Result<Outcome, StepError> {
    let pokemon = battle.state.pokemon(target);
    if pokemon.hp() == 0 || pokemon.volatiles().contains(ID) {
        return Ok(Outcome::Failed);
    }
    // Showdown's `runStatusImmunity('attract')`, which says nothing unless the effect is a
    // move that gives a status.
    if status_immunity::made_immune(battle, target, ImmunityTo::Attract)? {
        return Ok(Outcome::Failed);
    }
    if let Some(refusal) = battle.volatile_refused(target, ID, source, by)? {
        return Ok(refusal.into());
    }
    // Its state is made, and numbered, before its `onStart` finds the genders don't
    // match, which takes it away again.
    if !compatible(battle, target, source) {
        let on_field = battle.state.position(target).is_some();
        battle.take_start_order(on_field);
        return Ok(Outcome::Failed);
    }
    battle.start_volatile(target, Volatile::Attract(Attract { source }), None);
    let mut args = vec![battle.pokemon_arg(target), Arg::BareEffect(effect())];
    if let Effect::Ability(_) = by {
        args.push(Arg::from_effect(by));
        args.push(Arg::of(battle.pokemon_arg(source)));
    }
    battle.add(LineKind::VolatileStart, args);
    Ok(Outcome::Started)
}

/// Whether infatuation stops its holder's move, saying so, as Showdown's `onBeforeMove`
/// for it.
///
/// # Errors
///
/// If the roll can't be made.
fn stops_move(battle: &mut Battle<'_>, user: PokemonId) -> Result<bool, StepError> {
    let Some(&Attract { source }) = battle.state.pokemon(user).volatiles().get::<Attract>() else {
        return Ok(false);
    };
    let position = battle
        .state
        .position(user)
        .expect("only a Pokémon on the field moves");
    let args = vec![
        battle.pokemon_arg(user),
        Arg::Effect(effect()),
        Arg::of(battle.pokemon_arg(source)),
    ];
    battle.add(LineKind::Activate, args);
    let name = roll(battle, position);
    if !battle.dice.chance(name, 1, 2)? {
        return Ok(false);
    }
    battle.add_cant(user, Arg::BareEffect(effect()));
    Ok(true)
}

/// The name of its roll to stop its holder's move, counted for each time in the turn.
/// It's counted on its own, not as a use of the move Attract, which shares its name: the
/// harness names an Attract its holder goes on to use, as through Copycat, as the first
/// use, `t3:p1a:attract:target`.
fn roll(battle: &mut Battle<'_>, position: Position) -> RollId {
    let moment = Moment::Effect(EffectMoment {
        user: position,
        effect: effect().name(),
        target: None,
        hit: None,
        stage: None,
    });
    battle.count_at(moment, Question::Stopped)
}

/// Infatuation's state: who started it, Showdown's `effectState.source`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Attract {
    /// The Pokémon its holder is infatuated with.
    pub source: PokemonId,
}
