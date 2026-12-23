//! Damp: while its holder is on the field, nobody can use a move that blows its user up:
//! Explosion, Self-Destruct, Misty Explosion or Mind Blown. Its holder's own included.
//!
//! The check is Showdown's `onAnyTryMove`, at priority 0, so it comes before Metronome's
//! count at -2 (`move_result.rs`), which a stopped move never reaches. A stopped move is
//! marked `[still]`, which hides its target, and Damp says so with a `cant` line naming
//! the move and its user. It comes after PP is taken and before the user would faint,
//! so the move isn't used at all. The move's `TryMove` is the first one with a handler
//! that can stop it, so the first Damp to act stops the move: the fastest holder's.
//! Showdown settles a speed tie between two holders at random, which isn't ported.
//!
//! Damp is breakable, so a move whose user has Mold Breaker ignores it
//! (`broken_abilities.rs`), and Explosion goes off.
//!
//! Damp's `onAnyDamage`, which stops the damage Aftermath does, isn't needed: Aftermath
//! isn't ported, so a battle with it stops before it could act. Porting Aftermath means
//! asking Damp there.

use std::borrow::Cow;

use crate::battle::Battle;
use crate::effects::Hooks;
use crate::trace::Holding;
use crate::{AbilityId, Arg, Effect, Handler, LineKind, MoveId, PokemonId, StepError, Tag};

/// Nothing goes through its hooks: the check is made in place, as a move is used.
pub(super) const HOOKS: Hooks = Hooks::NONE;

/// The moves it stops, by Showdown's list.
const BLOWS_UP: [&str; 4] = ["explosion", "mindblown", "mistyexplosion", "selfdestruct"];

/// Stops `user`'s move if it blows its user up and anyone on the field has Damp, saying
/// so. Says whether it stopped it.
///
/// # Errors
///
/// If two Pokémon with Damp are tied for Speed, which Showdown settles at random.
pub(crate) fn stops(
    battle: &mut Battle<'_>,
    user: PokemonId,
    id: MoveId,
) -> Result<bool, StepError> {
    if !BLOWS_UP.contains(&id.as_str()) {
        return Ok(false);
    }
    let mut holders: Vec<(i32, PokemonId)> = battle
        .state
        .active()
        .into_iter()
        .map(|(_, holder)| holder)
        .filter(|&holder| !battle.fainted(holder) && battle.has_ability(holder, "damp"))
        .map(|holder| (battle.state.pokemon(holder).recorded_speed(), holder))
        .collect();
    holders.sort_by_key(|&(speed, _)| -speed);
    let Some(&(speed, holder)) = holders.first() else {
        return Ok(false);
    };
    if holders.get(1).is_some_and(|&(other, _)| other == speed) {
        return Err(StepError::Unported(Cow::Borrowed(
            "a Speed tie between two Pokémon with Damp",
        )));
    }
    let damp = Effect::Ability(AbilityId::new("damp").expect("an ability"));
    battle.trace_handler(damp, Holding::Pokemon(holder), Handler::AnyTryMove);
    battle.attr_last_move(Tag::Still, None);
    let of = Arg::Pokemon(battle.pokemon_ref(user));
    let args = vec![
        Arg::Pokemon(battle.pokemon_ref(holder)),
        Arg::Effect(damp),
        Arg::Effect(Effect::Move(id)),
        Arg::Tag(Tag::Of, Some(Box::new(of))),
    ];
    battle.add(LineKind::Cant, args);
    Ok(true)
}
