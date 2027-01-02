//! Rest: its user falls asleep for exactly two turns, and is healed to full HP.
//!
//! It fails if its user is asleep already. At full HP it says
//! `-fail|p1a: Snorlax|heal`, and with Insomnia or Vital Spirit it names the ability;
//! neither is marked `[still]`, as Showdown's `onTry` returns `null` for them. Comatose,
//! which Showdown also checks for, isn't in Champions.
//!
//! Otherwise it puts its user to sleep with Showdown's `setStatus`, which replaces any
//! other status, and says `-status|p1a: Snorlax|slp|[from] move: Rest`. Sleep's own roll
//! for how long it lasts is made, then Rest sets it to 3 tries, so its user sleeps
//! through two turns' moves and wakes to move on the third (`conditions/sleep.rs`). Then
//! it heals, `-heal|p1a: Snorlax|235/235 slp|[silent]`. If something stops the sleep,
//! such as Sweet Veil, nothing else happens.

use super::MoveHooks;
use crate::conditions::sleep;
use crate::moves::HitOutcome;
use crate::set_status::Outcome;
use crate::status_guards::Refusal;
use crate::{Arg, Effect, LineKind, MoveId, StatusId, Tag};

/// How many times a Pokémon that rested tries to move before it wakes.
const TIME: u8 = 3;

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: Some(|battle, user| {
        let pokemon = battle.state.pokemon(user);
        if pokemon.status() == Some(StatusId::Slp) {
            return Some(Refusal::Loud);
        }
        let full = pokemon.hp() >= pokemon.stats().hp;
        let ability = pokemon.ability();
        let sleepless = ["insomnia", "vitalspirit"].contains(&ability.as_str());
        let me = battle.pokemon_arg(user);
        if full {
            battle.add(LineKind::Fail, vec![me, Arg::Text("heal".into())]);
            return Some(Refusal::Quiet);
        }
        if sleepless {
            let from = Arg::Effect(Effect::Ability(ability));
            let args = vec![me.clone(), Arg::from_arg(from), Arg::of(me)];
            battle.add(LineKind::Fail, args);
            return Some(Refusal::Quiet);
        }
        None
    }),
    try_hit: None,
    hit: |battle, user, target| {
        let rest = Effect::Move(MoveId::new("rest").expect("a move"));
        match battle.set_status(target, StatusId::Slp, user, rest)? {
            Outcome::Started => {}
            Outcome::Failed => return Ok(HitOutcome::Failed),
            // Showdown's `null`, as from Sweet Veil or Uproar: nothing more is said, but
            // the move failed.
            Outcome::Stopped => return Ok(HitOutcome::Quiet),
        }
        sleep::set_time(battle, target, TIME);
        let max = battle.state.pokemon(target).stats().hp;
        battle.set_hp(target, max);
        let args = vec![
            battle.pokemon_arg(target),
            Arg::Hp(battle.hp_info(target)),
            Arg::Tag(Tag::Silent, None),
        ];
        battle.add_with_hp(target, LineKind::Heal, args);
        Ok(HitOutcome::Did)
    },
};
