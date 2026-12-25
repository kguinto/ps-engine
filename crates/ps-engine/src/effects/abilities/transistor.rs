//! Transistor: strengthens its holder's Electric moves by 30%, through its attacking stat.

use crate::TypeName;
use crate::arithmetic::Modifier;
use crate::effects::{Hooks, ModifyStat};

pub(super) const HOOKS: Hooks = Hooks {
    modify_atk: Some(BOOST),
    modify_spa: Some(BOOST),
    ..Hooks::NONE
};

const BOOST: ModifyStat = ModifyStat {
    priority: 5,
    run: |_, _, hit| Ok((hit.kind() == Some(TypeName::Electric)).then_some(Modifier::of(5325))),
};
