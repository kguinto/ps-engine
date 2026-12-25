//! Life Orb: makes its holder's attacks do 30% more damage (×5324/4096, among the final
//! modifiers in `damage.rs`), and takes a tenth of its HP once an attack is done, however
//! many targets and hits it had.
//!
//! Showdown hurts the holder only if the attack reached a target other than itself, not
//! for a move whose side effects Sheer Force took away (`attack.rs`), and not if it's
//! being forced out, as by a foe's Red Card (`effects/items/redcard.rs`).

use ps_data::MoveCategory;

use crate::after_move_secondary_self::{AfterMoveSecondarySelf, Used};
use crate::arithmetic::Modifier;
use crate::arithmetic::hp_share;
use crate::battle::Battle;
use crate::effects::{Hooks, ModifyDamage};
use crate::{Effect, ItemId, PokemonId, StepError};

pub(super) const HOOKS: Hooks = Hooks {
    modify_damage: Some(ModifyDamage {
        priority: 0,
        run: |_, _, _, _| Ok(Some(Modifier::of(5324))),
    }),
    after_move_secondary_self: Some(AfterMoveSecondarySelf {
        priority: 0,
        run: hurt,
    }),
    ..Hooks::NONE
};

/// Takes a tenth of its holder's maximum HP, rounded down, and at least 1.
fn hurt(battle: &mut Battle<'_>, holder: PokemonId, used: &Used<'_>) -> Result<(), StepError> {
    if used.target == holder
        || used.usable.category == MoveCategory::Status
        || battle.forced_out(holder)
    {
        return Ok(());
    }
    let max = u32::from(battle.state.pokemon(holder).stats().hp);
    let item = Effect::Item(ItemId::new("lifeorb").expect("an item"));
    battle.damage(holder, hp_share(max, 1, 10), Some((item, holder)))?;
    Ok(())
}
