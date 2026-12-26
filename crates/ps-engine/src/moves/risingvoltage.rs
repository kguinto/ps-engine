//! Rising Voltage: twice as strong on Electric Terrain against a target on the ground.
//!
//! Its `basePowerCallback` doubles its power, with a hint against anyone but an ally:
//! `-hint|Rising Voltage's BP doubled on grounded target.` Showdown doesn't ask whether
//! the target is in the middle of a two-turn move, nor whether its user is on the
//! ground.

use super::AttackHooks;
use crate::conditions::Terrain;
use crate::grounded::Grounded;
use crate::{Arg, LineKind};

/// Its power against a target.
pub(super) const HOOKS: AttackHooks = AttackHooks {
    power: Some(|battle, hit| {
        let base = hit.usable.data.base_power;
        let electric = battle.state.field().terrain_is(Terrain::ElectricTerrain);
        if !electric || battle.grounded(hit.target) != Grounded::Yes {
            return Ok(base);
        }
        if hit.user.side != hit.target.side {
            let hint = format!("{}'s BP doubled on grounded target.", hit.usable.data.name);
            battle.add(LineKind::Hint, vec![Arg::Text(hint.into())]);
        }
        Ok(base * 2)
    }),
    ..AttackHooks::NONE
};
