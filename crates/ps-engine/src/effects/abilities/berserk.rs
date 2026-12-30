//! Berserk: raises its holder's Special Attack when an attack takes it from above half
//! its HP to half or below.
//!
//! Showdown's `onAfterMoveSecondary`, run by the event runner once the attack is done
//! (`after_move_secondary.rs`), looks at the HP the attack took: all its hits together
//! for a multi-hit move, or the last hit's (the record the holder keeps of the attack,
//! `attacked_by.rs`) for any other, Dragon Darts included. If the holder is now at half
//! or below and was above half before, it says `-ability|p1a: Drampa|Berserk|boost`,
//! then `-boost|p1a: Drampa|spa|1`. It does nothing for the holder's own move, once the
//! holder has fainted, or when the attack took no HP.
//!
//! A berry that heals, such as a Sitrus Berry, waits until then. Champions' `onDamage`,
//! with no priority, notes that the holder was hurt by a move that hits once, which a
//! confused Pokémon hurting itself counts as, and any other damage clears the note. While
//! noted, its `onTryEatItem` stops the holder eating a berry that heals
//! (`held_items.rs`), and `onAfterMoveSecondary` clears the note first, whatever it then
//! does. So the holder eats its berry at the next check for waiting effects, after the
//! boost. The note is kept in the ability's state
//! ([`CurrentAbilityState::BerserkWaiting`]), which starts anew as its holder comes in.

use crate::effects::{Damage, Hooks, TryEatItem};
use crate::hp_loss::{DamageCause, by_move};
use crate::{AbilityId, BoostStat, CurrentAbilityState, Effect};

/// The berries and the like that heal, whose eating Berserk can hold back: Showdown's
/// list in its `onTryEatItem`.
const HEALING: [&str; 9] = [
    "aguavberry",
    "enigmaberry",
    "figyberry",
    "iapapaberry",
    "magoberry",
    "sitrusberry",
    "wikiberry",
    "oranberry",
    "berryjuice",
];

pub(super) const HOOKS: Hooks = Hooks {
    damage: Some(Damage {
        priority: 0,
        run: |battle, holder, amount, cause, _| {
            let multihit = cause == DamageCause::Attack
                && battle.active_move.is_some_and(|active| active.multihit);
            let to = if by_move(cause) && !multihit {
                CurrentAbilityState::BerserkWaiting
            } else {
                CurrentAbilityState::None
            };
            battle.write_ability_state(holder, to);
            Ok(Some(amount))
        },
    }),
    try_eat_item: Some(TryEatItem {
        priority: 0,
        run: |battle, holder, _, item| {
            let Some(holder) = holder.pokemon() else {
                return Ok(true);
            };
            let waiting =
                battle.state.pokemon(holder).ability_state == CurrentAbilityState::BerserkWaiting;
            Ok(!(waiting && HEALING.contains(&item.as_str())))
        },
    }),
    after_move_secondary: Some(crate::after_move_secondary::AfterMoveSecondary {
        priority: 0,
        run: |battle, holder, user, usable, total_damage| {
            battle.write_ability_state(holder, CurrentAbilityState::None);
            let pokemon = battle.state.pokemon(holder);
            if user == holder || pokemon.hp() == 0 || total_damage == 0 {
                return Ok(());
            }
            let Some(last) = pokemon.attacked_by().last() else {
                return Ok(());
            };
            let multihit = (usable.multihit.is_some() || usable.parental_bond)
                && !crate::smart_target::is(usable.data);
            let damage = if multihit { total_damage } else { last.damage };
            let (hp, max) = (u64::from(pokemon.hp()), u64::from(pokemon.stats().hp));
            if hp * 2 <= max && (hp + u64::from(damage)) * 2 > max {
                let berserk = Effect::Ability(AbilityId::new("berserk").expect("an ability"));
                battle.boost(holder, &[(BoostStat::Spa, 1)], Some(holder), berserk, false)?;
            }
            Ok(())
        },
    }),
    ..Hooks::NONE
};
