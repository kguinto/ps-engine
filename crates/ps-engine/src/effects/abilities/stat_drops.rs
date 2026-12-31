//! Not an ability: what the abilities that keep stat drops out or react to them share,
//! such as Clear Body, which keeps every drop someone else causes out, Inner Focus, which
//! keeps Intimidate's out, and Defiant, which raises a stat after a foe's drop. Each is a
//! handler of Showdown's boost events (`stat_changes.rs`). The `-fail` line they write
//! names the stat as the patch's Showdown does (`stat_arg`).

use crate::battle::Battle;
use crate::stat_changes::Attempt;
use crate::{AbilityId, Arg, BoostStat, Effect, LineKind, PatchId, PokemonId, StepError};

/// Inner Focus, Oblivious, Own Tempo and Scrappy keep Intimidate from lowering their
/// holder's Attack, and say so with `-fail`, whoever caused it: Showdown's
/// `onTryBoost` for them, which only looks at a change to Attack that isn't 0.
pub(super) fn blocks_intimidate(
    battle: &mut Battle<'_>,
    holder: PokemonId,
    attempt: &mut Attempt,
    id: &str,
) {
    let intimidate = Effect::Ability(AbilityId::new("intimidate").expect("an ability"));
    let atk = |&(stat, change): &(BoostStat, i8)| stat == BoostStat::Atk && change != 0;
    if attempt.effect != intimidate || !attempt.changes.iter().any(atk) {
        return;
    }
    attempt.changes.retain(|&(stat, _)| stat != BoostStat::Atk);
    let ability = Effect::Ability(AbilityId::new(id).expect("an ability"));
    let of = battle.pokemon_arg(holder);
    let args = vec![
        battle.pokemon_arg(holder),
        Arg::Text("unboost".into()),
        stat_arg(battle, BoostStat::Atk),
        Arg::from_effect(ability),
        Arg::of(of),
    ];
    battle.add(LineKind::Fail, args);
}

/// The `onTryBoost` of Clear Body and the abilities like it: it takes drops out of a
/// change that someone other than its holder causes, every drop, or for `stat` only
/// that stat's, and says so, with `-fail`, naming the stat if it keeps out only one,
/// unless the change comes from a move with side effects, or from Octolock's condition
/// at the end of the turn (`moves/octolock.rs`). A change its holder causes itself, such
/// as Close Combat's, goes ahead. A stat already as low as it goes asks to drop by 0,
/// which isn't a drop.
pub(super) fn keep_out_drops(
    battle: &mut Battle<'_>,
    holder: PokemonId,
    attempt: &mut Attempt,
    stat: Option<BoostStat>,
    id: &str,
) {
    if attempt.source == Some(holder) {
        return;
    }
    let before = attempt.changes.len();
    attempt
        .changes
        .retain(|&(which, change)| change >= 0 || stat.is_some_and(|stat| stat != which));
    let octolock = Effect::Move(crate::MoveId::new("octolock").expect("a move"));
    if attempt.changes.len() == before
        || attempt.by_move_with_side_effects(battle)
        || attempt.effect == octolock
    {
        return;
    }
    let ability = Effect::Ability(AbilityId::new(id).expect("an ability"));
    let mut args = vec![battle.pokemon_arg(holder), Arg::Text("unboost".into())];
    args.extend(stat.map(|stat| stat_arg(battle, stat)));
    let of = battle.pokemon_arg(holder);
    args.extend([Arg::from_effect(ability), Arg::of(of)]);
    battle.add(LineKind::Fail, args);
}

/// The first patch whose Showdown names the stat in these `-fail` lines by its id, such
/// as `atk`. The Showdown each earlier patch is checked against writes `Attack` and
/// `Defense` there, the only two stats it names by more than their id.
const STAT_IDS_FROM: PatchId = PatchId {
    year: 2026,
    month: 6,
    day: 17,
};

/// How a `-fail` line for a kept-out drop names `stat`.
fn stat_arg(battle: &Battle<'_>, stat: BoostStat) -> Arg {
    if battle.state.patch() < STAT_IDS_FROM {
        match stat {
            BoostStat::Atk => return Arg::Text("Attack".into()),
            BoostStat::Def => return Arg::Text("Defense".into()),
            _ => {}
        }
    }
    Arg::Stat(stat)
}

/// Defiant's and Competitive's `onAfterEachBoost`: once a foe has lowered one of the
/// holder's stats, its holder raises `stat` by two stages itself, showing `ability`.
/// A change with no cause, or caused by the holder or an ally, as Showdown's `isAlly`,
/// doesn't count.
pub(super) fn raise_after_drop(
    battle: &mut Battle<'_>,
    holder: PokemonId,
    attempt: &Attempt,
    (_, change): (BoostStat, i8),
    stat: BoostStat,
    ability: Effect,
) -> Result<(), StepError> {
    let by_foe = attempt
        .source
        .is_some_and(|source| source.side != holder.side);
    if by_foe && change < 0 {
        battle.boost_by_own_ability(holder, &[(stat, 2)], ability)?;
    }
    Ok(())
}
