//! Magic Guard: its holder loses HP only to moves.
//!
//! Showdown's `onDamage` stops any damage whose effect isn't a move, with no line, as
//! [`by_move`] tells: the weather, a status, recoil, Life Orb, Rocky Helmet, entry hazards
//! and the rest, all of which take HP through the `Damage` event (`hp_loss.rs`). When
//! another Pokémon's ability would have done the damage, as Rough Skin's or Liquid Ooze's,
//! it says so for that Pokémon: `-activate|p2a: Garchomp|ability: Rough Skin`. A
//! confused Pokémon hurting itself is a move's damage, so it goes through. HP a move takes
//! as its own cost, such as Belly Drum's, Substitute's or Struggle's, doesn't go through
//! the event, so Magic Guard doesn't stop it, as in Showdown.

use crate::effects::{Damage, Hooks};
use crate::hp_loss::{DamageCause, by_move};
use crate::{Arg, Effect};

pub(super) const HOOKS: Hooks = Hooks {
    damage: Some(Damage {
        priority: 0,
        run: |battle, _, amount, cause, source| {
            if by_move(cause) {
                return Ok(Some(amount));
            }
            if let (DamageCause::Effect(ability @ Effect::Ability(_)), Some(source)) =
                (cause, source)
            {
                battle.add_activate(source, Arg::Effect(ability));
            }
            Ok(None)
        },
    }),
    ..Hooks::NONE
};
