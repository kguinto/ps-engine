//! Pickpocket: once a move that makes contact is done with its holder, a holder with no
//! item takes the item of the move's user (`item_transfer.rs`), and says so:
//! `-enditem|p1a: Snorlax|Life Orb|[silent]|[from] ability: Pickpocket|[of] p1a: Snorlax`,
//! then `-item|p2a: Weavile|Life Orb|[from] ability: Pickpocket|[of] p1a: Snorlax`.
//!
//! It's Showdown's `onAfterMoveSecondary` (`after_move_secondary.rs`), so it acts only
//! for an attack whose side effects weren't taken away. It takes nothing from itself, and
//! nothing while its holder is marked to leave the field after the move: forced out, as
//! by Dragon Tail (Showdown's `forceSwitchFlag`), or switching out (`switchFlag`). The
//! user's effects can keep the item, as Sticky Hold does. If the holder can't be given
//! it, the user gets it back. Showdown also takes nothing from a user marked to switch
//! out by Emergency Exit, which a battle can't reach yet: Emergency Exit during a move
//! stops it (`emergency_exit.rs`). Being marked by a move such as U-turn doesn't stop it.

use crate::after_move_secondary::AfterMoveSecondary;
use crate::battle::Battle;
use crate::effects::Hooks;
use crate::item_transfer::Taken;
use crate::moves::Usable;
use crate::{AbilityId, Arg, Effect, LineKind, PokemonId, StepError, Tag};

pub(super) const HOOKS: Hooks = Hooks {
    after_move_secondary: Some(AfterMoveSecondary {
        priority: 0,
        run: steal,
    }),
    ..Hooks::NONE
};

fn steal(
    battle: &mut Battle<'_>,
    holder: PokemonId,
    user: PokemonId,
    usable: &Usable,
) -> Result<(), StepError> {
    if user == holder || !usable.contact {
        return Ok(());
    }
    let switching = battle
        .switching_out
        .is_some_and(|(pokemon, _)| pokemon == holder);
    if battle.state.pokemon(holder).item().is_some() || switching || battle.forced_out(holder) {
        return Ok(());
    }
    let Taken::Took(item) = battle.take_item(user, holder)? else {
        return Ok(());
    };
    if !battle.set_item(holder, item)? {
        battle.put_item_back(user, item);
        return Ok(());
    }
    let pickpocket = Effect::Ability(AbilityId::new("pickpocket").expect("an ability"));
    let args = vec![
        battle.pokemon_arg(user),
        Arg::Effect(Effect::Item(item)),
        Arg::Tag(Tag::Silent, None),
        Arg::from_effect(pickpocket),
        Arg::of(battle.pokemon_arg(user)),
    ];
    battle.add(LineKind::EndItem, args);
    let args = vec![
        battle.pokemon_arg(holder),
        Arg::Effect(Effect::Item(item)),
        Arg::from_effect(pickpocket),
        Arg::of(battle.pokemon_arg(user)),
    ];
    battle.add(LineKind::Item, args);
    Ok(())
}
