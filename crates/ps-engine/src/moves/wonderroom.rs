//! Wonder Room: for 5 turns, this one included, every Pokémon's Defense and Special
//! Defense swap.
//!
//! It's a condition on the whole field, which says so as it starts (`-fieldstart|move:
//! Wonder Room|[of] p1a: Snorlax`). Using it again while it's there ends it instead, as
//! its `onFieldRestart`. While it's there, an attack's damage uses the target's other
//! defending stat, though with the stages and effects of the one it would have used, as
//! Showdown's `calculateStat` (`damage/stats.rs`). A move that attacks with a defending
//! stat, as Body Press does with Defense, attacks with the other, and Showdown hints at
//! it: its `onModifyMove`, which the event runner runs from its hook table
//! (`modify_move.rs`). It counts down in step 27 of the end of the turn, with its
//! sub-order 5, and says so when it ends.

use crate::moves::HitOutcome;
use ps_data::StatIdExceptHp;

use super::{MoveHooks, Usable};
use crate::Visibility;
use crate::battle::Battle;
use crate::conditions::{At, ConditionHooks, ConditionKind, PseudoWeather};
use crate::effects::Hooks;
use crate::modify_move::ModifyMove;
use crate::trace::Bearer;
use crate::{Arg, Effect, LineKind, PokemonId, StepError};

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
            return Ok(HitOutcome::Did);
        }
        battle.start_pseudo_weather(condition, Some(TURNS));
        let of = Arg::of(battle.pokemon_arg(user));
        battle.add(LineKind::FieldStart, vec![effect, of]);
        Ok(HitOutcome::Did)
    },
};

/// What the condition does beyond what the damage calculation checks for.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: Some(crate::conditions::counts_down(27, 5)),
    end: Some(end),
    no_copy: false,
    visibility: Visibility::Log,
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

/// What the condition does at the moments the event runner runs: the hint.
pub(crate) const EVENTS: Hooks = Hooks {
    modify_move: Some(ModifyMove {
        priority: 0,
        run: hint,
    }),
    ..Hooks::NONE
};

/// Showdown's hint as Wonder Room changes the stat a move attacks with, as Body Press's:
/// `Body Press uses Def boosts when Wonder Room is active.`
#[allow(clippy::unnecessary_wraps, reason = "every hook has this signature")]
fn hint(
    battle: &mut Battle<'_>,
    _: Bearer,
    _: PokemonId,
    _: Option<PokemonId>,
    usable: &mut Usable,
) -> Result<bool, StepError> {
    let Some(stat) = usable.data.override_offensive_stat else {
        return Ok(true);
    };
    if !matches!(stat, StatIdExceptHp::Def | StatIdExceptHp::Spd) {
        return Ok(true);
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
    Ok(true)
}
