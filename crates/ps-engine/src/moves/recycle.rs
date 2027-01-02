//! Recycle: its user gets back the last item it used up or ate (`item_history.rs`).
//!
//! It fails, `-fail|p1a: Snorlax` and `[still]`, if its user holds an item or has no
//! last item: one taken, given away or popped never was its last item. Otherwise its
//! user forgets the last item, says `-item|p1a: Snorlax|Sitrus Berry|[from] move:
//! Recycle`, then holds it again, the item starting as it would as its holder came in
//! (`item_transfer.rs`), so a berry it can eat then is eaten as Showdown next checks.

use super::MoveHooks;
use crate::moves::HitOutcome;
use crate::{Arg, Effect, LineKind, MoveId};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| {
        let pokemon = battle.state.pokemon(user);
        let (None, Some(item)) = (pokemon.item(), pokemon.last_item()) else {
            return Ok(HitOutcome::Failed);
        };
        battle.update_item_history(user, |history| history.last = None);
        let args = vec![
            battle.pokemon_arg(user),
            Arg::Effect(Effect::Item(item)),
            Arg::from_effect(Effect::Move(MoveId::new("recycle").expect("a move"))),
        ];
        battle.add(LineKind::Item, args);
        battle.set_item(user, item)?;
        Ok(HitOutcome::Did)
    },
};
