//! Trace: copies the ability of a foe on the field when its holder comes in.
//!
//! It picks among the foes that haven't fainted and whose ability can be traced, at
//! random even if there's only one, by the roll `t<turn>:<holder>:trace:target`. The
//! copied ability then starts as if its holder had just come in, so Intimidate acts again
//! (`ability_change.rs`). With nobody to copy, it waits: Showdown checks again after each
//! action (`Update`), as long as its holder still has Trace, so it copies a foe that
//! comes in later, or one that gains a traceable ability. Showdown's `seek` is set as it
//! starts ([`CurrentAbilityState::TraceSeeking`]), so a Trace that has just come in as a
//! replacement doesn't act at the check made before replacements' abilities start
//! (`replacements.rs`).
//!
//! Showdown's Trace also stops for the item Ability Shield, and for a foe with no ability
//! at all. Neither is in Champions.

use ps_data::AbilityFlag;

use crate::battle::Battle;
use crate::effects::{Hook, Hooks};
use crate::{
    AbilityId, CurrentAbilityState, Effect, EffectMoment, Moment, Pick, PokemonId, Question,
    RollId, RollValue, StepError,
};

pub(super) const HOOKS: Hooks = Hooks {
    switch_in: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            battle.write_ability_state(holder, CurrentAbilityState::TraceSeeking);
            seek(battle, holder)
        },
    }),
    // Only once it has started: a Pokémon coming in to replace one that fainted is on
    // the field at a check before its ability starts.
    update: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            if battle.state.pokemon(holder).ability_state == CurrentAbilityState::TraceSeeking {
                seek(battle, holder)
            } else {
                Ok(())
            }
        },
    }),
    ..Hooks::NONE
};

fn seek(battle: &mut Battle<'_>, holder: PokemonId) -> Result<(), StepError> {
    let trace = AbilityId::new("trace").expect("an ability");
    let traceable = |id: AbilityId| {
        !battle.patch.abilities[id.as_str()]
            .flags
            .contains(&AbilityFlag::Notrace)
    };
    let foes: Vec<PokemonId> = battle
        .foes(holder)
        .into_iter()
        .filter(|foe| traceable(battle.state.pokemon(*foe).ability()))
        .collect();
    if foes.is_empty() {
        return Ok(());
    }
    let at = |id: PokemonId| battle.state.position(id).expect("it's on the field");
    let name = RollId {
        turn: battle.state.turn(),
        moment: Moment::Effect(EffectMoment {
            user: at(holder),
            effect: Effect::Ability(trace).name(),
            target: None,
            hit: None,
            stage: None,
        }),
        occurrence: 1,
        question: Question::Target,
    };
    let list: Vec<RollValue> = foes
        .iter()
        .map(|foe| RollValue::Pick(Pick::Position(at(*foe))))
        .collect();
    let picked = battle.dice.sample(name, &list)?;
    let target = foes[list
        .iter()
        .position(|value| *value == picked)
        .expect("it's one of them")];
    let ability = battle.state.pokemon(target).ability();
    battle.set_ability(holder, ability, Some(target), Effect::Ability(trace))?;
    Ok(())
}
