//! Anticipation: as its holder comes in, it shudders if a foe on the field has an attack
//! that would be super effective against it, or one that knocks out in one hit:
//! `-ability|p1a: Toxicroak|Anticipation`, once at most. It's Showdown's `onStart`, run
//! with the other abilities that act then.
//!
//! It reads only the type chart, against the holder's types as they are, as Showdown's
//! `getImmunity` and `getEffectiveness` do, so nothing that changes a move's type or its
//! effectiveness in battle counts, and a type the holder is immune to never warns.
//! Status moves never count, even one that knocks out in one hit. Hidden Power, whose
//! type Showdown works out for the user, isn't in Champions.

use ps_data::MoveCategory;

use crate::effects::{Hook, Hooks};
use crate::type_chart;
use crate::{AbilityId, Arg, Effect, LineKind};

pub(super) const HOOKS: Hooks = Hooks {
    switch_in: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            let types = battle.state.pokemon(holder).types();
            let warns = battle.foes(holder).into_iter().any(|foe| {
                battle.state.pokemon(foe).moves().iter().any(|slot| {
                    let data = battle.patch.moves[slot.id.as_str()];
                    data.category != MoveCategory::Status
                        && (data.ohko.is_some()
                            || !type_chart::immune(battle.patch, data.r#type, &types)
                                && type_chart::effectiveness(battle.patch, data.r#type, &types) > 0)
                })
            });
            if warns {
                let anticipation =
                    Effect::Ability(AbilityId::new("anticipation").expect("an ability"));
                let args = vec![battle.pokemon_arg(holder), Arg::Effect(anticipation)];
                battle.add(LineKind::Ability, args);
            }
            Ok(())
        },
    }),
    ..Hooks::NONE
};
