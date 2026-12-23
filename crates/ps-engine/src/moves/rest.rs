//! Rest: its user falls asleep for exactly two turns, and is healed to full HP.
//!
//! It fails if its user is asleep already. At full HP it says
//! `-fail|p1a: Snorlax|heal`, and with Insomnia it names the ability; neither is marked
//! `[still]`, as Showdown's `onTry` returns `null` for them. Vital Spirit and Comatose,
//! which Showdown also checks for, aren't in Champions.
//!
//! Otherwise it puts its user to sleep with Showdown's `setStatus`, which replaces any
//! other status, and says `-status|p1a: Snorlax|slp|[from] move: Rest`. Sleep's own roll
//! for how long it lasts is made, then Rest sets it to 3 tries, so its user sleeps
//! through two turns' moves and wakes to move on the third (`conditions/sleep.rs`). Then
//! it heals, `-heal|p1a: Snorlax|235/235 slp|[silent]`. If something stops the sleep,
//! such as Sweet Veil, nothing else happens.

use super::MoveHooks;
use crate::conditions::sleep;
use crate::set_status::Outcome;
use crate::status_guards::Refusal;
use crate::{AbilityId, Arg, Effect, LineKind, MoveId, StatusId, Tag};

/// How many times a Pokémon that rested tries to move before it wakes.
const TIME: u8 = 3;

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: Some(|battle, user| {
        let pokemon = battle.state.pokemon(user);
        if pokemon.status() == Some(StatusId::Slp) {
            return Some(Refusal::Loud);
        }
        let full = pokemon.hp() >= pokemon.stats().hp;
        let insomnia = AbilityId::new("insomnia").expect("an ability");
        let sleepless = pokemon.ability() == insomnia;
        let me = Arg::Pokemon(battle.pokemon_ref(user));
        if full {
            battle.add(LineKind::Fail, vec![me, Arg::Text("heal".into())]);
            return Some(Refusal::Quiet);
        }
        if sleepless {
            let from = Arg::Effect(Effect::Ability(insomnia));
            let args = vec![
                me.clone(),
                Arg::Tag(Tag::From, Some(Box::new(from))),
                Arg::Tag(Tag::Of, Some(Box::new(me))),
            ];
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
            Outcome::Failed => return Ok(false),
            // Nothing more is said.
            Outcome::Stopped => return Ok(true),
        }
        sleep::set_time(battle, target, TIME);
        let max = battle.state.pokemon(target).stats().hp;
        battle.set_hp(target, max);
        let args = vec![
            Arg::Pokemon(battle.pokemon_ref(target)),
            Arg::Hp(battle.hp_info(target)),
            Arg::Tag(Tag::Silent, None),
        ];
        battle.add_with_hp(target, LineKind::Heal, args);
        Ok(true)
    },
};
