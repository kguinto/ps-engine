//! Wonder Room: for 5 turns, this one included, every Pokémon's Defense and Special
//! Defense swap.
//!
//! It's a condition on the whole field, which says so as it starts
//! (`-fieldstart|move: Wonder Room|[of] p1a: Snorlax`). Using it again while it's there
//! ends it instead, as its `onFieldRestart`. While it's there, an attack's damage uses
//! the target's other defending stat, though with the stages and effects of the one it
//! would have used, as Showdown's `calculateStat` (`damage/stats.rs`). A move that attacks
//! with a defending stat, as Body Press does with Defense, attacks with the other, and
//! Showdown hints at it: its `onModifyMove`. It counts down in step 27 of the end of the
//! turn, with its sub-order 5, and says so when it ends.

use ps_data::StatIdExceptHp;

use super::{MoveHooks, Usable};
use crate::battle::Battle;
use crate::conditions::{At, ConditionHooks, ConditionKind, PseudoWeather};
use crate::trace::Bearer;
use crate::{Arg, Effect, LineKind, Tag};

/// How many turns it lasts.
const TURNS: u8 = 5;

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| {
        let condition = PseudoWeather::WonderRoom;
        let effect = Arg::Effect(condition.effect());
        if battle.state.field().has(condition) {
            battle.remove_condition(At::PseudoWeather(condition));
            battle.add(LineKind::FieldEnd, vec![effect]);
            return Ok(true);
        }
        battle.start_pseudo_weather(condition, Some(TURNS));
        let of = Arg::Tag(
            Tag::Of,
            Some(Box::new(Arg::Pokemon(battle.pokemon_ref(user)))),
        );
        battle.add(LineKind::FieldStart, vec![effect, of]);
        Ok(true)
    },
};

/// What the condition does beyond what the damage calculation checks for.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: Some(crate::conditions::counts_down(27, 5)),
    end: Some(end),
    no_copy: false,
    drag_out: None,
};

fn end(battle: &mut Battle<'_>, _: Bearer, effect: Effect) {
    battle.add(LineKind::FieldEnd, vec![Arg::Effect(effect)]);
}

/// Whether Wonder Room is there.
pub(crate) fn on(battle: &Battle<'_>) -> bool {
    battle.state.field().has(PseudoWeather::WonderRoom)
}

/// The stat whose value is read for `stat` while Wonder Room is there: the other
/// defending stat for a defending one.
pub(crate) const fn swapped(stat: StatIdExceptHp) -> StatIdExceptHp {
    match stat {
        StatIdExceptHp::Def => StatIdExceptHp::Spd,
        StatIdExceptHp::Spd => StatIdExceptHp::Def,
        other => other,
    }
}

/// Showdown's hint as Wonder Room changes the stat a move attacks with, as Body Press's:
/// `Body Press uses Def boosts when Wonder Room is active.`
pub(crate) fn hint(battle: &mut Battle<'_>, usable: &Usable) {
    let Some(stat) = usable.data.override_offensive_stat else {
        return;
    };
    if !on(battle) || !matches!(stat, StatIdExceptHp::Def | StatIdExceptHp::Spd) {
        return;
    }
    let special = if stat == StatIdExceptHp::Spd {
        "Sp. "
    } else {
        ""
    };
    let text = format!(
        "{} uses {special}Def boosts when Wonder Room is active.",
        usable.data.name
    );
    battle.add(LineKind::Hint, vec![Arg::Text(text.into())]);
}
