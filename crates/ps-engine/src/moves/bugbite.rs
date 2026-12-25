//! Bug Bite and Pluck, whose code is the same but for the move's name: once the attack
//! has hit, its user takes the target's berry and eats it itself.
//!
//! It's the move's `onHit` (`one_hit.rs`), so not for a target behind a substitute. It
//! does nothing unless the user has HP left and the target holds a berry. A berry that
//! halves the hit, such as Tanga Berry against Bug Bite, is eaten by its holder as the
//! damage is worked out, so there's nothing left to take. Then the berry is taken for
//! the user (`item_transfer.rs`): Sticky Hold keeps it while its holder has HP left, and
//! the target's Unburden starts. It says `-enditem|p2a: Snorlax|Sitrus Berry|[from]
//! stealeat|[move] Bug Bite|[of] p1a: Scizor`, and the user eats it
//! ([`Battle::eat_berry`](crate::battle::Battle::eat_berry)): the berry's own effect on
//! the user, as Sitrus Berry heals it with no `[of]`, then the user's effects that
//! react, as Cheek Pouch heals it, and the user has eaten a berry, for Belch. Showdown
//! doesn't ask whether the berry may be eaten first (`TryEatItem`), so a foe's Unnerve
//! doesn't stop it and Ripen says nothing, though it still doubles a berry's healing. Cud
//! Chew doesn't eat a berry taken this way again. The berry was never the user's to use
//! up, so it isn't the last item of either Pokémon (`item_history.rs`).

use super::AttackHooks;
use crate::battle::Battle;
use crate::effects::Eating;
use crate::item_transfer::Taken;
use crate::{Arg, Effect, LineKind, PokemonId, StepError, Tag};

pub(super) const BUG_BITE: AttackHooks = AttackHooks {
    hit: Some(|battle, user, target| steal_and_eat(battle, user, target, "Bug Bite")),
    ..AttackHooks::NONE
};

pub(super) const PLUCK: AttackHooks = AttackHooks {
    hit: Some(|battle, user, target| steal_and_eat(battle, user, target, "Pluck")),
    ..AttackHooks::NONE
};

fn steal_and_eat(
    battle: &mut Battle<'_>,
    user: PokemonId,
    target: PokemonId,
    name: &'static str,
) -> Result<(), StepError> {
    let Some(item) = battle.state.pokemon(target).item() else {
        return Ok(());
    };
    let berry = battle.patch.items[item.as_str()].is_berry == Some(true);
    if battle.state.pokemon(user).hp() == 0 || !berry {
        return Ok(());
    }
    let Taken::Took(berry) = battle.take_item(target, user)? else {
        return Ok(());
    };
    let args = vec![
        battle.pokemon_arg(target),
        Arg::Effect(Effect::Item(berry)),
        Arg::from_arg(Arg::Text("stealeat".into())),
        Arg::Tag(Tag::Move, Some(Box::new(Arg::Text(name.into())))),
        Arg::of(battle.pokemon_arg(user)),
    ];
    battle.add(LineKind::EndItem, args);
    let eating = Eating {
        source: user,
        stolen: true,
    };
    battle.eat_berry(user, berry, eating)
}
