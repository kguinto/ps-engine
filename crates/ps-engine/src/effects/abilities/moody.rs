//! Moody: at the end of each turn, raises one of its holder's stats by two stages at
//! random and lowers another by one.
//!
//! Showdown's `onResidual`, at order 28 and sub-order 2, picks the stat to raise from
//! Attack, Defense, Special Attack, Special Defense and Speed, those below +6, each as
//! likely, then the stat to lower from those above -6 other than the one raised. Either
//! pick is skipped when nothing can be picked. The picks are rolls named after the
//! holder, `t3:p1a:moody:raises` and `t3:p1a:moody:lowers`, listing every stat that could
//! be picked, and the default is the first. Its holder causes the change itself, raise
//! first: `-ability|p1a: Glalie|Moody|boost`, then a line for each stat.

use crate::battle::Battle;
use crate::effects::{Hooks, Residual};
use crate::{
    AbilityId, BoostStat, Effect, EffectMoment, Moment, Pick, PokemonId, Question, RollId,
    RollValue, StepError,
};

pub(super) const HOOKS: Hooks = Hooks {
    residual: Some(Residual {
        order: 28,
        sub_order: 2,
        run,
    }),
    ..Hooks::NONE
};

/// The stats it can pick, in Showdown's order.
const STATS: [BoostStat; 5] = [
    BoostStat::Atk,
    BoostStat::Def,
    BoostStat::Spa,
    BoostStat::Spd,
    BoostStat::Spe,
];

fn run(battle: &mut Battle<'_>, holder: PokemonId) -> Result<(), StepError> {
    let Some(position) = battle.state.position(holder) else {
        return Ok(());
    };
    let ability = Effect::Ability(AbilityId::new("moody").expect("an ability"));
    let occurrence = battle.count_use(position, ability.name());
    let name = |battle: &Battle<'_>, question| RollId {
        turn: battle.state.turn(),
        moment: Moment::Effect(EffectMoment {
            user: position,
            effect: ability.name(),
            target: None,
            hit: None,
            stage: None,
        }),
        occurrence,
        question,
    };
    let boosts = *battle.state.pokemon(holder).boosts();
    let can_raise: Vec<BoostStat> = STATS
        .into_iter()
        .filter(|&stat| boosts.get(stat) < 6)
        .collect();
    let raised = pick(battle, name(battle, Question::Raises), &can_raise)?;
    let can_lower: Vec<BoostStat> = STATS
        .into_iter()
        .filter(|&stat| boosts.get(stat) > -6 && Some(stat) != raised)
        .collect();
    let lowered = pick(battle, name(battle, Question::Lowers), &can_lower)?;
    let changes: Vec<(BoostStat, i8)> = raised
        .map(|stat| (stat, 2))
        .into_iter()
        .chain(lowered.map(|stat| (stat, -1)))
        .collect();
    battle.boost(holder, &changes, Some(holder), ability, false)?;
    Ok(())
}

/// One of `stats`, each as likely, by the roll `name`, or `None` with no roll if there
/// are none: Showdown's `sample`.
fn pick(
    battle: &mut Battle<'_>,
    name: RollId,
    stats: &[BoostStat],
) -> Result<Option<BoostStat>, StepError> {
    if stats.is_empty() {
        return Ok(None);
    }
    let list: Vec<RollValue> = stats
        .iter()
        .map(|&stat| RollValue::Pick(Pick::Stat(stat)))
        .collect();
    let RollValue::Pick(Pick::Stat(stat)) = battle.dice.sample(name, &list)? else {
        unreachable!("only stats are listed");
    };
    Ok(Some(stat))
}
