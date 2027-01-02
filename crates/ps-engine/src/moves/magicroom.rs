//! Magic Room: for 5 turns, this one included, every Pokémon's item does nothing.
//!
//! It's a condition on the whole field, which says so as it starts, naming its user
//! (`-fieldstart|move: Magic Room|[of] p1a: Alakazam`), and keeps that Pokémon to name
//! again when it ends (`-fieldend|move: Magic Room|[of] p1a: Alakazam`), even if it has
//! left the field since. Using it again while it's there ends it instead, as its
//! `onFieldRestart`, and the move still succeeds. It counts down in step 27 of the end of
//! the turn, with its sub-order 6.
//!
//! While it's there, every Pokémon ignores its item, as Showdown's `ignoringItem` asks
//! for it (`ignored_items.rs`): an item's handlers run in no event but `Start` and
//! `TakeItem`, and checks such as Fling's for something to throw fail. Items that are
//! read rather than used, as by Knock Off or Mega Evolution, work as usual.
//!
//! As it starts, Showdown also runs the `onEnd` of the item of each Pokémon on the field
//! that hasn't fainted, ignored or not. In Champions only Mirror Herb has one, which
//! forgets the raises it was about to copy (`copied_boosts.rs`). Persistent, which makes
//! it last longer, isn't in Champions.

use super::MoveHooks;
use crate::Visibility;
use crate::battle::Battle;
use crate::conditions::{At, ConditionHooks, ConditionKind, EffectState, MagicRoom, PseudoWeather};
use crate::copied_boosts::ItemState;
use crate::moves::HitOutcome;
use crate::trace::Bearer;
use crate::{Arg, Effect, LineKind};

/// How many turns it lasts.
const TURNS: u8 = 5;

/// Showdown's id for it.
const ID: &str = "magicroom";

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| {
        if let Some(&PseudoWeather::MagicRoom(room)) = state(battle) {
            battle.remove_condition(At::PseudoWeather(PseudoWeather::MagicRoom(room)));
            say_ended(battle, room);
            return Ok(HitOutcome::Did);
        }
        let condition = PseudoWeather::MagicRoom(MagicRoom { source: user });
        battle.start_pseudo_weather(condition, Some(TURNS));
        let args = vec![
            Arg::Effect(condition.effect()),
            Arg::of(battle.pokemon_arg(user)),
        ];
        battle.add(LineKind::FieldStart, args);
        end_items(battle);
        Ok(HitOutcome::Did)
    },
};

/// Runs the items' `onEnd` as it starts: Mirror Herb forgets what it noted.
fn end_items(battle: &mut Battle<'_>) {
    for (_, holder) in battle.state.active() {
        let pokemon = battle.state.pokemon(holder);
        if pokemon.hp() > 0
            && pokemon
                .item()
                .is_some_and(|item| item.as_str() == "mirrorherb")
        {
            battle.update_item_state(holder, |state| *state = ItemState::NONE);
        }
    }
}

/// What the condition does beyond making items do nothing.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: Some(crate::conditions::counts_down(27, 6)),
    end: Some(end),
    no_copy: false,
    visibility: Visibility::Log,
};

/// Its `onFieldEnd`, which runs while it's still there (`conditions/lifecycle.rs`).
fn end(battle: &mut Battle<'_>, _: Bearer, _: Effect) {
    if let Some(&PseudoWeather::MagicRoom(room)) = state(battle) {
        say_ended(battle, room);
    }
}

fn say_ended(battle: &mut Battle<'_>, room: MagicRoom) {
    let args = vec![
        Arg::Effect(PseudoWeather::MagicRoom(room).effect()),
        Arg::of(battle.pokemon_arg(room.source)),
    ];
    battle.add(LineKind::FieldEnd, args);
}

fn state<'a>(battle: &'a Battle<'_>) -> Option<&'a PseudoWeather> {
    battle
        .state
        .field()
        .pseudo_weather()
        .find(ID)
        .map(EffectState::condition)
}

/// Whether Magic Room is there.
pub(crate) fn on(battle: &Battle<'_>) -> bool {
    battle.state.field().pseudo_weather().contains(ID)
}
