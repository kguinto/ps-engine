//! Pain Split: its user and its target share their HP out evenly.
//!
//! Each is set to the average of the two, rounded down and at least 1, but no more than
//! its own maximum, as Showdown's `sethp` does. `-sethp` says so for the target,
//! silently, then for the user.

use super::MoveHooks;
use crate::battle::Battle;
use crate::moves::HitOutcome;
use crate::{Arg, Effect, LineKind, MoveId, PokemonId, Tag};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, target| {
        let hp = |battle: &Battle<'_>, pokemon| u32::from(battle.state.pokemon(pokemon).hp());
        let average = u32::midpoint(hp(battle, target), hp(battle, user)).max(1);
        set_hp(battle, target, average, true);
        set_hp(battle, user, average, false);
        Ok(HitOutcome::Did)
    },
};

/// Sets a Pokémon's HP as Showdown's `sethp`, unless it has none, and says so.
fn set_hp(battle: &mut Battle<'_>, pokemon: PokemonId, to: u32, silent: bool) {
    let now = battle.state.pokemon(pokemon);
    if now.hp() > 0 {
        let to = to.min(u32::from(now.stats().hp));
        battle.set_hp(pokemon, u16::try_from(to).expect("at most the maximum HP"));
    }
    let from = Effect::Move(MoveId::new("painsplit").expect("Pain Split is a move"));
    let mut args = vec![
        battle.pokemon_arg(pokemon),
        Arg::Hp(battle.hp_info(pokemon)),
        Arg::Tag(Tag::From, Some(Box::new(Arg::Effect(from)))),
    ];
    if silent {
        args.push(Arg::Tag(Tag::Silent, None));
    }
    battle.add_with_hp(pokemon, LineKind::SetHp, args);
}
