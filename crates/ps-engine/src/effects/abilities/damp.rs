//! Damp: while its holder is on the field, nobody can use a move that blows its user up:
//! Explosion, Self-Destruct, Misty Explosion or Mind Blown. Its holder's own included.
//!
//! The check is Showdown's `onAnyTryMove`, at priority 0, its hook table's entry for the
//! `TryMove` event (`try_move.rs`), so it comes before Metronome's count at -2, which a
//! stopped move never reaches. A stopped move is
//! marked `[still]`, which hides its target, and Damp says so with a `cant` line naming
//! the move and its user. It comes after PP is taken and before the user would faint,
//! so the move isn't used at all. The move's `TryMove` is the first one with a handler
//! that can stop it, so the first Damp to act stops the move: the fastest holder's.
//! Showdown shuffles holders tied for Speed, and the first of them stops the move and
//! is named in the `cant` line. The event runner settles that with the roll
//! `t3:p1a:explosion:try-move:effect-order`, named after the move's use. Nothing else
//! ported handles `TryMove` at Damp's priority, so only holders can tie there. Armor Tail, Dazzling and Queenly
//! Majesty would, but they stop only moves with raised priority, which none of these
//! moves can have, so their place among holders changes nothing.
//!
//! Damp is breakable, so a move whose user has Mold Breaker ignores it
//! (`broken_abilities.rs`), and Explosion goes off.
//!
//! While its holder is on the field, it also stops the damage Aftermath does to anyone
//! (Showdown's `onAnyDamage`, at priority 0, through the event runner in `hp_loss.rs`),
//! with no line.

use crate::effects::{Damage, Hooks};
use crate::hp_loss::DamageCause;
use crate::trace::Bearer;
use crate::try_move::TryMove;
use crate::{AbilityId, Arg, Effect, LineKind, Tag};

/// What it does: it stops a move that blows its user up, whoever uses it, and
/// Aftermath's damage.
pub(super) const HOOKS: Hooks = Hooks {
    any_try_move: Some(TryMove {
        priority: 0,
        run: |battle, holder, user, usable| {
            let Bearer::Pokemon(holder) = holder else {
                return Ok(true);
            };
            if !BLOWS_UP.contains(&usable.id.as_str()) {
                return Ok(true);
            }
            battle.attr_last_move(Tag::Still, None)?;
            let damp = Effect::Ability(AbilityId::new("damp").expect("an ability"));
            let of = battle.pokemon_arg(user);
            let args = vec![
                battle.pokemon_arg(holder),
                Arg::Effect(damp),
                Arg::Effect(Effect::Move(usable.id)),
                Arg::of(of),
            ];
            battle.add(LineKind::Cant, args);
            Ok(false)
        },
    }),
    any_damage: Some(Damage {
        priority: 0,
        run: |_, _, amount, cause, _| {
            let aftermath = Effect::Ability(AbilityId::new("aftermath").expect("an ability"));
            Ok((cause != DamageCause::Effect(aftermath)).then_some(amount))
        },
    }),
    ..Hooks::NONE
};

/// The moves it stops, by Showdown's list.
const BLOWS_UP: [&str; 4] = ["explosion", "mindblown", "mistyexplosion", "selfdestruct"];
