//! Final Gambit: its user faints, and does as much damage as it had HP.
//!
//! Its `damageCallback` makes its user faint as its damage is worked out, straight to 0
//! HP, as Showdown's `faint` does, with the faint told later, so it does so only once
//! the move has got past its target's immunity and accuracy. Nothing is rolled for its
//! damage, and nothing changes it (`damage.rs`). Its data's `selfdestruct: "ifHit"`
//! would make its user faint again after the hit, which does nothing once it has.

use super::AttackHooks;

pub(super) const HOOKS: AttackHooks = AttackHooks {
    damage: Some(|battle, user, _| {
        let hp = battle.state.pokemon(user).hp();
        if hp > 0 && !battle.queued_to_faint(user) {
            battle.set_hp(user, 0);
            battle.queue_faint(user, None, false);
        }
        u32::from(hp)
    }),
    ..AttackHooks::NONE
};
