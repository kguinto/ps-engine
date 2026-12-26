//! Protean and Libero: each makes its holder the type of the move it's about to use,
//! once each time it comes in.
//!
//! Showdown's `onPrepareHit`, with no priority, run by the event runner as the move gets
//! ready to hit (`prepare_hit.rs`), sets the holder's types to the move's type as it's
//! being used, after `ModifyType` (`set_type.rs`), and says so:
//! `-start|p1a: Kecleon|typechange|Dark|[from] ability: Protean`. It does nothing if the
//! holder's types, listed as Showdown lists them, are that type alone already, nor for
//! Struggle, which is typeless, nor for a move that uses another, as Copycat does, whose
//! called move then changes the type instead. Showdown also leaves out a move that
//! strikes later, which never gets here (`moves/futuresight.rs`), and a move bounced
//! back or Snatched, which aren't ported.
//!
//! Once it has changed the type, it doesn't again until its holder leaves the field and
//! comes back, or gets the ability anew: Showdown marks the ability's state (`protean`,
//! `libero`; [`AbilityState::changed_type`]), which starts anew then.
//!
//! [`AbilityState::changed_type`]: crate::AbilityState::changed_type

use crate::battle::Battle;
use crate::effects::Hooks;
use crate::moves::Usable;
use crate::pokemon_types::PokemonType;
use crate::prepare_hit::PrepareHit;
use crate::{AbilityId, Effect, PokemonId, StepError};

pub(super) const PROTEAN: Hooks = Hooks {
    prepare_hit: Some(PrepareHit {
        priority: 0,
        run: |battle, _, user, usable, _| change_type(battle, user, usable, "protean"),
    }),
    ..Hooks::NONE
};

pub(super) const LIBERO: Hooks = Hooks {
    prepare_hit: Some(PrepareHit {
        priority: 0,
        run: |battle, _, user, usable, _| change_type(battle, user, usable, "libero"),
    }),
    ..Hooks::NONE
};

/// Makes the user the move's type, if the ability hasn't since it came in.
#[allow(clippy::unnecessary_wraps, reason = "every hook has this signature")]
fn change_type(
    battle: &mut Battle<'_>,
    user: PokemonId,
    usable: &Usable,
    ability: &str,
) -> Result<(), StepError> {
    let pokemon = battle.state.pokemon(user);
    if pokemon.ability_state.changed_type || usable.data.calls_move == Some(true) {
        return Ok(());
    }
    let Some(kind) = usable.kind else {
        return Ok(());
    };
    let to = PokemonType::Typed(kind);
    if pokemon.listed_types(true) == [to] {
        return Ok(());
    }
    battle.set_type(user, vec![to]);
    battle.update_ability_state(user, |state| state.changed_type = true);
    let effect = Effect::Ability(AbilityId::new(ability).expect("an ability"));
    battle.say_types(user, Some(effect));
    Ok(())
}
