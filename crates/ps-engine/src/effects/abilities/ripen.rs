//! Ripen: doubles what its holder's berries do.
//!
//! As its holder is about to eat a berry it says so, with `-activate` (Showdown's
//! `onTryEatItem` at priority -1, after a foe's Unnerve and the berry's own, which can
//! stop it first: `held_items.rs`). A berry's healing is doubled (`onTryHeal`,
//! `try_heal.rs`), and it says so as Leftovers heals its holder, even at full HP. A berry
//! that halves a hit, such as Occa Berry, notes that it was eaten (`onEatItem`,
//! [`CurrentAbilityState::RipenHalvingHit`]), and Ripen halves the same hit again as one
//! of the final modifiers, after the berry's own (`onSourceModifyDamage` at priority -1),
//! which clears the note.
//!
//! Showdown has it say so for Berry Juice too, and double a berry's change to stats
//! (`onChangeBoost`); neither Berry Juice nor any berry that changes stats is ported.

use crate::arithmetic::Modifier;
use crate::changes::HealedBy;
use crate::effects::{self, Hooks, ModifyDamage, TryEatItem, TryHeal};
use crate::try_heal::HealChange;
use crate::{AbilityId, Arg, CurrentAbilityState, Effect};

pub(super) const HOOKS: Hooks = Hooks {
    source_modify_damage: Some(ModifyDamage {
        priority: -1,
        run: |battle, holder, _, _| {
            let Some(holder) = holder.pokemon() else {
                return Ok(None);
            };
            if battle.state.pokemon(holder).ability_state != CurrentAbilityState::RipenHalvingHit {
                return Ok(None);
            }
            battle.write_ability_state(holder, CurrentAbilityState::None);
            Ok(Some(Modifier::HALF))
        },
    }),
    try_eat_item: Some(TryEatItem {
        priority: -1,
        run: |battle, _, eater, _| {
            battle.add_activate(eater, Arg::Effect(ripen()));
            Ok(true)
        },
    }),
    eat_item: Some(|battle, holder, berry, _| {
        let to = if effects::halves_a_hit(berry) {
            CurrentAbilityState::RipenHalvingHit
        } else {
            CurrentAbilityState::None
        };
        battle.write_ability_state(holder, to);
        Ok(())
    }),
    try_heal: Some(TryHeal {
        priority: 0,
        run: |battle, holder, healing| {
            let HealedBy::Effect(effect) = healing.by else {
                return Ok(None);
            };
            if matches!(effect, Effect::Item(item) if item.as_str() == "leftovers") {
                battle.add_activate(holder, Arg::Effect(ripen()));
            }
            let berry = matches!(effect, Effect::Item(item)
                if battle.patch.items[item.as_str()].is_berry == Some(true));
            Ok(berry.then_some(HealChange::Chain(Modifier::DOUBLE)))
        },
    }),
    ..Hooks::NONE
};

fn ripen() -> Effect {
    Effect::Ability(AbilityId::new("ripen").expect("an ability"))
}
