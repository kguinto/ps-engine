//! Intimidate: lowers the Attack of each foe on the field when its holder comes in.
//!
//! The ability is shown once, before the first foe's drop, and only if there's a foe. A
//! foe behind a substitute is immune, but nothing can have one at the start of a battle.

use crate::effects::{Hook, Hooks};
use crate::{AbilityId, Arg, BoostStat, Effect, LineKind};

pub(super) const HOOKS: Hooks = Hooks {
    switch_in: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            let intimidate = Effect::Ability(AbilityId::new("intimidate").expect("an ability"));
            let foes = battle.foes(holder);
            if !foes.is_empty() {
                let shown = vec![
                    Arg::Pokemon(battle.pokemon_ref(holder)),
                    Arg::Effect(intimidate),
                    Arg::Text("boost".into()),
                ];
                battle.add(LineKind::Ability, shown);
            }
            for foe in foes {
                battle.boost(foe, &[(BoostStat::Atk, -1)], Some(holder), intimidate, true)?;
            }
            Ok(())
        },
    }),
    ..Hooks::NONE
};
