//! Iron Ball: halves its holder's Speed, as Showdown's `onModifySpe` (`speed.rs`), and
//! keeps it on the ground, even a Flying type, so Ground moves hit it and terrains
//! affect it (`grounded.rs`).
//!
//! It also makes a Ground move hit a Flying-type holder for neutral damage, whatever its
//! other type, as Showdown's `onEffectiveness` does (`damage/effectiveness.rs`): it sets
//! every one of the holder's types to neutral, not only Flying, so a Corviknight takes a
//! Ground move normally rather than doubled for being a Steel type. It doesn't when
//! Gravity, Ingrain or Smack Down grounds the holder already. Its Fling power is for
//! Fling (`moves/fling.rs`). While its holder ignores its item, as under Klutz or Magic
//! Room, it does none of this (`ignored_items.rs`).

use crate::TypeName;
use crate::arithmetic::Modifier;
use crate::damage::Effectiveness;
use crate::effects::Hooks;
use crate::moves::{gravity, ingrain, smackdown};
use crate::speed::ModifySpe;

pub(super) const HOOKS: Hooks = Hooks {
    modify_spe: Some(ModifySpe {
        priority: 0,
        run: |_, _, speed| speed.chain(Modifier::HALF),
    }),
    effectiveness: Some(Effectiveness {
        priority: 0,
        run: |battle, holder, _, hit, _| {
            (hit.kind() == Some(TypeName::Ground)
                && battle
                    .state
                    .pokemon(holder)
                    .types()
                    .contains(&TypeName::Flying)
                && !gravity::on(battle)
                && !ingrain::has(battle, holder)
                && !smackdown::has(battle, holder))
            .then_some(0)
        },
    }),
    ..Hooks::NONE
};
