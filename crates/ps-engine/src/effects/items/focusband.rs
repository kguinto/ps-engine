//! Focus Band: once in ten times, leaves its holder with 1 HP when a move would knock it
//! out, and stays held.
//!
//! Showdown's `onDamage` rolls first, every time its holder is about to lose HP, whatever
//! the damage and whatever causes it, then acts only if the damage would take all the
//! holder's HP and comes from a move: `-activate|p2a: Altaria|item: Focus Band`. It's asked
//! after the other effects that change damage taken (priority -40), as Focus Sash is, so
//! one that stops the damage first, as Magic Guard does for anything but a move, stops it
//! rolling. The roll is named after the holder's position as it's about to lose HP,
//! counted each time in the turn: `t3:hp-loss-p2a:focusband`, then
//! `t3:hp-loss-p2a#2:focusband`.

use crate::battle::Battle;
use crate::effects::{Damage, Hooks};
use crate::hp_loss::{DamageCause, by_move};
use crate::{Arg, Effect, ItemId, Moment, PokemonId, Question, StepError};

pub(super) const HOOKS: Hooks = Hooks {
    damage: Some(Damage {
        priority: -40,
        run: |battle, holder, damage, cause, _| hang_on(battle, holder, damage, cause).map(Some),
    }),
    ..Hooks::NONE
};

fn hang_on(
    battle: &mut Battle<'_>,
    holder: PokemonId,
    damage: u32,
    cause: DamageCause,
) -> Result<u32, StepError> {
    let Some(position) = battle.state.position(holder) else {
        return Ok(damage);
    };
    let name = battle.count_at(Moment::HpLoss(position), Question::FocusBand);
    let hp = u32::from(battle.state.pokemon(holder).hp());
    if !battle.dice.chance(name, 1, 10)? || damage < hp || !by_move(cause) {
        return Ok(damage);
    }
    let item = Effect::Item(ItemId::new("focusband").expect("an item"));
    battle.add_activate(holder, Arg::Effect(item));
    Ok(hp - 1)
}
