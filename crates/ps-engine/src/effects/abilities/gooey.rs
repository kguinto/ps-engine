//! Gooey: lowers the Speed of an attacker that makes contact with its holder by one
//! stage.
//!
//! It shows itself first (`-ability|p2a: Goodra|Gooey`), then lowers the attacker's
//! Speed as a side effect, Showdown's `isSecondary`, so the drop doesn't show the
//! ability again, and a Speed already at -6 still says so. The holder caused it, so the
//! attacker's Mirror Armor turns it back on the holder. Protective Pads would stop it,
//! but no item that does is ported.

use ps_data::MoveFlag;

use crate::effects::{DamagingHit, Hooks};
use crate::{AbilityId, Arg, BoostStat, Effect, LineKind};

pub(super) const HOOKS: Hooks = Hooks {
    damaging_hit: Some(DamagingHit {
        order: None,
        run: |battle, holder, hit, _| {
            if !hit.usable.data.flags.contains(&MoveFlag::Contact) {
                return Ok(());
            }
            let ability = Effect::Ability(AbilityId::new("gooey").expect("an ability"));
            let args = vec![battle.pokemon_arg(holder), Arg::Effect(ability)];
            battle.add(LineKind::Ability, args);
            battle.boost(
                hit.user,
                &[(BoostStat::Spe, -1)],
                Some(holder),
                ability,
                true,
            )?;
            Ok(())
        },
    }),
    ..Hooks::NONE
};
