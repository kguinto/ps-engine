//! Screen Cleaner: when its holder comes in, the screens on both sides break.
//!
//! Showdown's `onStart` goes through Reflect, Light Screen and Aurora Veil in that order
//! (`moves/brickbreak.rs`), and for each, its holder's side then the foes'. Before the
//! first it finds, it says `-activate|p1a: Mr. Mime|ability: Screen Cleaner`, once; then
//! each ends as it does when it runs out, `-sideend|p2: Blue|Reflect`. With no screen on
//! either side, it says nothing.

use crate::conditions::At;
use crate::effects::{Hook, Hooks};
use crate::moves::brickbreak::SCREENS;
use crate::{AbilityId, Arg, Effect};

pub(super) const HOOKS: Hooks = Hooks {
    switch_in: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            let mut activated = false;
            for id in SCREENS {
                for side in [holder.side, holder.side.foe()] {
                    let at = At::Side(side, id);
                    if !battle.state.side(side).conditions().contains(id) {
                        continue;
                    }
                    if !activated {
                        let ability = AbilityId::new("screencleaner").expect("an ability");
                        battle.add_activate(holder, Arg::Effect(Effect::Ability(ability)));
                        activated = true;
                    }
                    battle.end_condition(at);
                }
            }
            Ok(())
        },
    }),
    ..Hooks::NONE
};
