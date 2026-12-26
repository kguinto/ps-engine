//! Soundproof: keeps sound moves, such as Hyper Voice and Perish Song, off its holder,
//! unless it uses them itself, and says its holder is immune to a sound move aimed at its
//! side or team, without stopping it.
//!
//! Keeping a move off is Showdown's `onTryHit`, before type immunity (`try_hit.rs`),
//! which Perish Song asks of each Pokémon too (`moves/perishsong.rs`). The other is its
//! `onAllyTryHitSide` (`try_hit_side.rs`), for the holder's own side as well, so it says
//! `-immune|p1a: Kommo-o|[from] ability: Soundproof` as anyone on its side uses Heal
//! Bell, the holder included, and Heal Bell's own code then says it again for an ally it
//! doesn't cure (`moves/healbell.rs`). Mold Breaker's moves ignore it
//! (`broken_abilities.rs`), unless the holder uses the move itself.

use ps_data::MoveFlag;

use crate::effects::Hooks;
use crate::trace::Bearer;
use crate::try_hit::TryHit;
use crate::try_hit_side::AllyTryHitSide;

const ID: &str = "soundproof";

pub(super) const HOOKS: Hooks = Hooks {
    try_hit: Some(TryHit {
        priority: 0,
        run: |battle, _, at| {
            if at.target == at.user || !at.usable.data.flags.contains(&MoveFlag::Sound) {
                return Ok(true);
            }
            Ok(super::keep_off(battle, at.target, ID))
        },
    }),
    ally_try_hit_side: Some(AllyTryHitSide {
        priority: 0,
        run: |battle, holder, side_move| {
            if let Bearer::Pokemon(holder) = holder
                && side_move.usable.data.flags.contains(&MoveFlag::Sound)
            {
                super::keep_off(battle, holder, ID);
            }
            Ok(true)
        },
    }),
    ..Hooks::NONE
};
