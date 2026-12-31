//! Eject Button: once an attack is done with its holder, the holder is used up and
//! switches out, and its player chooses who comes in partway through the turn.
//!
//! It's Champions' `onAfterMoveSecondary`, at priority 2, run by the event runner once
//! the attack is done (`after_move_secondary.rs`), so before a target's Pickpocket or
//! Berserk at 0. It acts only for another Pokémon's attack, other than one that strikes
//! later as Future Sight does, while its holder has HP and someone to bring in, isn't
//! being forced out (Showdown's `forceSwitchFlag`, as by Dragon Tail) and nobody on
//! the field is marked to switch out by anything other than their own move, as by
//! another Eject Button (Showdown's `switchFlag === true`). Its holder is marked to
//! switch out (`self_switch.rs`) before the item is used, so Symbiosis gives nothing
//! to it: `-enditem|p2a: Milotic|Eject Button`.
//!
//! Champions' Eject Button, unlike the main games', leaves the attacker's own mark to
//! switch out, so after U-turn both the attacker and the holder switch out. Showdown
//! also skips a holder in Sky Drop or being called back, which none can be (Sky Drop
//! isn't in Champions, and nobody is being called back as an attack ends), and one with
//! Commander's conditions (`conditions/commanding.rs`), which keeps its item.

use ps_data::{MoveCategory, MoveFlag};

use crate::after_move_secondary::AfterMoveSecondary;
use crate::battle::Battle;
use crate::conditions::commanding;
use crate::effects::Hooks;
use crate::moves::Usable;
use crate::{PokemonId, StepError};

pub(super) const HOOKS: Hooks = Hooks {
    after_move_secondary: Some(AfterMoveSecondary {
        priority: 2,
        run: eject,
    }),
    ..Hooks::NONE
};

fn eject(
    battle: &mut Battle<'_>,
    holder: PokemonId,
    user: PokemonId,
    usable: &Usable,
    _: u32,
) -> Result<(), StepError> {
    if user == holder
        || battle.state.pokemon(holder).hp() == 0
        || usable.category == MoveCategory::Status
        || usable.data.flags.contains(&MoveFlag::Futuremove)
    {
        return Ok(());
    }
    if !battle.can_bring_in(holder.side)
        || battle.forced_out(holder)
        || battle.anyone_marked_without_move()
        || commanding::kept_on_field(battle, holder)
    {
        return Ok(());
    }
    battle.mark_switching_out(holder, None);
    if battle.use_item(holder) {
        battle.use_up_item(holder)?;
    } else {
        battle.unmark_switching_out(holder);
    }
    Ok(())
}
