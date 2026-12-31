//! Whether a move can affect each target it reaches, before its accuracy is rolled:
//! Showdown's `hitStepTypeImmunity`, `hitStepTryImmunity` and the start of
//! `hitStepAccuracy`, which `hit_steps.rs` runs in order, each over every target.
//!
//! The target's types can make it immune, unless the move ignores them, as status moves
//! do and as Scrappy makes its holder's Normal and Fighting moves do (its `onModifyMove`,
//! `modify_move.rs`); then a Grass type is immune to a powder move such as Spore, then
//! the move's own check can make it immune, as Mean Look's for a Ghost type, then a
//! Dark-type foe is immune to a move made faster by Prankster; then an Ice type to Sheer
//! Cold. Each says so with `-immune`.
//!
//! Only the move's own check is an event, Showdown's `TryImmunity`, which it asks with
//! `singleEvent`: the move's handler runs alone, from its hook table (`moves::events`),
//! with nothing to sort it with ([`Battle::run_single_event`]). The rest Showdown checks
//! directly, and so does the engine: being on the ground (`grounded.rs`), Levitate's or
//! Eelevate's message, and the powder, Prankster and Sheer Cold checks. Showdown's
//! `runImmunity` also runs a `NegateImmunity` event, whose only handlers in Champions,
//! Foresight's and Miracle Eye's, aren't ported, so a battle with either stops before
//! it's asked.

use ps_data::{MoveCategory, MoveFlag, Ohko};

use crate::battle::Battle;
use crate::grounded::Grounded;
use crate::moves::{self, Usable};
use crate::trace::Bearer;
use crate::type_chart;
use crate::{AbilityId, Arg, Effect, Handler, LineKind, PokemonId, StepError, Tag, TypeName};

/// A move's own check that it can affect a target: Showdown's `onTryImmunity`, called
/// with the target and the move's user. It says whether the move can.
pub(crate) type TryImmunity = fn(&mut Battle<'_>, PokemonId, PokemonId) -> Result<bool, StepError>;

/// Whether the target's types let the move affect it, as Showdown's `runImmunity`, and
/// says so if not and `say` is on (Dragon Darts keeps quiet, `smart_target.rs`). Status
/// moves ignore types unless their data says otherwise, and so do moves Scrappy changed
/// (`moves::IgnoredImmunity`). A Ground move affects only Pokémon on the ground.
pub(crate) fn immunity(
    battle: &mut Battle<'_>,
    usable: &Usable,
    target: PokemonId,
    say: bool,
) -> bool {
    let Some(floating) = why_immune(battle, usable, target) else {
        return true;
    };
    if say {
        let mut args = vec![battle.pokemon_arg(target)];
        if let Immune::Floating(ability) = floating {
            args.push(Arg::from_effect(Effect::Ability(ability)));
        }
        battle.add(LineKind::Immune, args);
    }
    false
}

/// Whether the target's types let the move affect it, as Showdown's `runImmunity` with
/// no message, which Disguise asks before it takes a hit (`effects/abilities/disguise.rs`).
pub(crate) fn affects(battle: &Battle<'_>, usable: &Usable, target: PokemonId) -> bool {
    why_immune(battle, usable, target).is_none()
}

/// Why a move can't affect a target.
#[derive(Clone, Copy)]
enum Immune {
    /// Its types, or something other than an ability keeping it off the ground.
    Plain,
    /// Levitate or Eelevate keeps it off the ground, which the message names.
    Floating(AbilityId),
}

/// `None` if the target's types let the move affect it, or else why not.
fn why_immune(battle: &Battle<'_>, usable: &Usable, target: PokemonId) -> Option<Immune> {
    // Showdown lets a typeless move, as Struggle, through any type.
    let kind = usable.kind?;
    if usable.ignores_immunity(kind) {
        return None;
    }
    if kind == TypeName::Ground {
        match battle.grounded(target) {
            Grounded::Yes => None,
            Grounded::Flying | Grounded::MagnetRise | Grounded::AirBalloon => Some(Immune::Plain),
            Grounded::Ability(ability) => Some(Immune::Floating(ability)),
        }
    } else {
        let types = battle.state.pokemon(target).types();
        type_chart::immune(battle.patch, kind, &types).then_some(Immune::Plain)
    }
}

/// Whether a powder move can affect its target, and says so if not, as the start of
/// Showdown's `hitStepTryImmunity`: a Grass type is immune. Overcoat stops it at anyone
/// else earlier, in `TryHit` (`effects/abilities/overcoat.rs`).
pub(crate) fn powder_affects(
    battle: &mut Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    target: PokemonId,
) -> bool {
    if !usable.data.flags.contains(&MoveFlag::Powder)
        || target == user
        || !battle
            .state
            .pokemon(target)
            .types()
            .contains(&TypeName::Grass)
    {
        return true;
    }
    battle.add_immune(target);
    false
}

/// Whether a move's own check lets it affect its target, and says so if not, as
/// Showdown's `TryImmunity` event in `hitStepTryImmunity`: Mean Look's, which a Ghost
/// type is immune to.
///
/// # Errors
///
/// If the check returns one.
pub(crate) fn own_check_affects(
    battle: &mut Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    target: PokemonId,
) -> Result<bool, StepError> {
    let Some(check) = moves::events(usable.id).try_immunity else {
        return Ok(true);
    };
    let effect = Effect::Move(usable.id);
    let holder = Bearer::Pokemon(target);
    if battle.run_single_event(effect, holder, Handler::TryImmunity, |battle| {
        check(battle, target, user)
    })? {
        return Ok(true);
    }
    battle.add_immune(target);
    Ok(false)
}

/// Whether a move made faster by Prankster can affect its target, and says so if not:
/// a Dark-type foe is immune, as the rest of Showdown's `hitStepTryImmunity`. Prankster
/// boosts a status move, or a move another decides it boosts, as one called by a boosted
/// Copycat ([`Usable::prankster_boosted`]); its user still has to have Prankster.
pub(crate) fn prankster_affects(
    battle: &mut Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    target: PokemonId,
) -> bool {
    let boosted = usable
        .prankster_boosted
        .unwrap_or(usable.category == MoveCategory::Status)
        && battle.ability_works(user, "prankster");
    let types = battle.state.pokemon(target).types();
    if !boosted || user.side == target.side || !type_chart::immune_to_prankster(&types) {
        return true;
    }
    let immune_anyway = usable
        .data
        .status
        .is_some_and(|status| type_chart::immune_to_status(status, &types));
    // Showdown gives the hint for a disguised target whatever its types, which would
    // tell the player more than the Pokémon it looks like does.
    if !immune_anyway || battle.disguise(target).is_some() {
        let hint = "Since gen 7, Dark is immune to Prankster moves.";
        battle.add(LineKind::Hint, vec![Arg::Text(hint.into())]);
    }
    battle.add_immune(target);
    false
}

/// Whether a one-hit knockout move can affect its target, and says so if not, as the
/// start of Showdown's `hitStepAccuracy`: Sheer Cold doesn't affect Ice types. Showdown
/// also makes a target of a higher level immune, which can't happen at Champions' level
/// 50.
pub(crate) fn ohko_affects(battle: &mut Battle<'_>, usable: &Usable, target: PokemonId) -> bool {
    if usable.data.ohko != Some(Ohko::Ice)
        || !battle
            .state
            .pokemon(target)
            .types()
            .contains(&TypeName::Ice)
    {
        return true;
    }
    let args = vec![battle.pokemon_arg(target), Arg::Tag(Tag::Ohko, None)];
    battle.add(LineKind::Immune, args);
    false
}
