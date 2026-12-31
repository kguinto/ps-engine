//! Toxic Debris: whenever a physical attack hurts its holder, even one that knocks it
//! out, it lays a layer of Toxic Spikes (`moves/toxicspikes.rs`) on its foes' side,
//! saying `-activate|p2a: Glimmora|ability: Toxic Debris` first, then the spikes' own
//! line.
//!
//! Showdown lays them on the attacker's side, or on the side facing the holder's if an
//! ally hit it, which with two sides is always the holder's foes'. Nothing is said at all
//! when that side has two layers already. The category is the one the move is used
//! with, so Shell Side Arm counts when it's physical. A hit a substitute takes doesn't
//! hurt the holder, so it doesn't count, and the attacker's Sheer Force doesn't stop it.

use ps_data::MoveCategory;

use crate::effects::{DamagingHit, Hooks};
use crate::moves::toxicspikes;
use crate::{AbilityId, Arg, Effect, LineKind};

pub(super) const HOOKS: Hooks = Hooks {
    damaging_hit: Some(DamagingHit {
        order: None,
        run: |battle, holder, hit, _| {
            let side = holder.side.foe();
            if hit.usable.category != MoveCategory::Physical || toxicspikes::full(battle, side) {
                return Ok(());
            }
            let ability = Effect::Ability(AbilityId::new("toxicdebris").expect("an ability"));
            let args = vec![battle.pokemon_arg(holder), Arg::Effect(ability)];
            battle.add(LineKind::Activate, args);
            toxicspikes::lay(battle, side);
            Ok(())
        },
    }),
    ..Hooks::NONE
};
