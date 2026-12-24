//! The final modifiers to damage: Showdown's `ModifyDamage` event, the last step of
//! `damage.rs` before damage of 0 becomes 1.
//!
//! The handlers are gathered from the attacker (its `onModifyDamage`, such as Life Orb's,
//! and Metronome's condition), the target (`onSourceModifyDamage`, such as Solid Rock's or
//! a berry that halves a hit, which is eaten as it's asked) and anyone on the field
//! (`onAnyModifyDamage`, such as Friend Guard's). They go in the order
//! `effects::sort_gathered` gives: priority, then their holders' recorded speed, then
//! their kinds, so Metronome's condition comes before its holder's ability and item.
//! That stops the battle at a tie among three or more, as Life Orb, Solid Rock and Friend
//! Guard on equally fast holders would make. A screen on the target's side comes last
//! (`screens.rs`): Showdown sorts it with a Speed of 0. Each multiplier is chained, and
//! `damage.rs` applies the result once.

use super::{Hit, screens};
use crate::arithmetic::Modifier;
use crate::battle::Battle;
use crate::conditions::metronome;
use crate::effects;
use crate::{Effect, PokemonId, StepError};

/// What the final modifiers make together, and the effects that changed the damage.
/// `effectiveness` is the hit's type effectiveness in steps.
pub(super) fn final_modifier(
    battle: &mut Battle<'_>,
    hit: &Hit<'_>,
    effectiveness: i8,
    crit: bool,
) -> Result<(Modifier, Vec<Effect>), StepError> {
    let holders: Vec<PokemonId> = battle
        .state
        .active()
        .into_iter()
        .map(|(_, id)| id)
        .filter(|&id| !battle.fainted(id))
        .collect();
    let mut gathered = effects::gather(battle, &holders, |holder, hooks| {
        let own = if holder == hit.user {
            hooks.modify_damage
        } else if holder == hit.target {
            hooks.source_modify_damage
        } else {
            None
        };
        own.or(hooks.any_modify_damage)
            .map(|hook| (hook.priority, hook.run))
    });
    gathered.extend(metronome::damage_handler(battle, hit.user));
    let gathered = effects::sort_gathered(battle, gathered, "effects that change damage")?;
    let mut modifier = Modifier::ONE;
    let mut changed = Vec::new();
    for handler in gathered {
        // A condition stays until it's taken away; an ability or item can be lost first.
        let lost =
            handler.sub_order >= 7 && !effects::still_has(battle, handler.holder, handler.effect);
        if lost {
            continue;
        }
        if let Some(change) = (handler.hook)(battle, handler.holder, hit, effectiveness) {
            modifier = modifier.chain(change);
            changed.push(handler.effect);
        }
    }
    if let Some((change, screen)) = screens::screen(battle, hit, crit)? {
        modifier = modifier.chain(change);
        changed.push(screen);
    }
    Ok((modifier, changed))
}
