//! Clearing entry hazards off a side, as Rapid Spin, Mortal Spin, Defog and Tidy Up do.
//!
//! Each move goes through the same list, in Showdown's order: Spikes, Toxic Spikes,
//! Stealth Rock, then Sticky Web. Showdown's list also has G-Max Steelsurge, which isn't
//! in Champions. Each hazard that was there ends without an end handler (none has one)
//! and gets a `-sideend` line with its bare name, as Showdown's
//! `this.dex.conditions.get(id).name`. The spinning moves and Defog name themselves
//! after it, `[from] move: Defog|[of] p1a: Corviknight`; Tidy Up names nothing.

use crate::battle::Battle;
use crate::conditions::At;
use crate::{Arg, Effect, LineKind, MoveId, PokemonId, SideId};

/// The entry hazards, by Showdown's id, in the order they're cleared.
pub(crate) const HAZARDS: [&str; 4] = ["spikes", "toxicspikes", "stealthrock", "stickyweb"];

/// Clears the hazards off a side, each with its line, which names `cause`, a move and
/// its user, if given. Says whether there were any.
pub(crate) fn clear(
    battle: &mut Battle<'_>,
    side: SideId,
    cause: Option<(MoveId, PokemonId)>,
) -> bool {
    let mut any = false;
    for id in HAZARDS {
        if clear_one(battle, side, id, cause) {
            any = true;
        }
    }
    any
}

/// Clears one hazard off a side, with its line naming `cause`, if given. Says whether it
/// was there.
pub(crate) fn clear_one(
    battle: &mut Battle<'_>,
    side: SideId,
    id: &'static str,
    cause: Option<(MoveId, PokemonId)>,
) -> bool {
    if !battle.end_condition(At::Side(side, id)) {
        return false;
    }
    let hazard = Effect::Move(MoveId::new(id).expect("a move"));
    let mut args = vec![Arg::Side(side), Arg::BareEffect(hazard)];
    if let Some((by, user)) = cause {
        args.push(Arg::from_effect(Effect::Move(by)));
        args.push(Arg::of(battle.pokemon_arg(user)));
    }
    battle.add(LineKind::SideEnd, args);
    true
}
