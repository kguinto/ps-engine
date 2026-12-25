//! Dragon's Maw: strengthens its holder's Dragon moves by half, through its attacking stat.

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
    run: |_, _, hit| Ok((hit.kind() == Some(TypeName::Dragon)).then_some(Modifier::ONE_AND_A_HALF)),
};
