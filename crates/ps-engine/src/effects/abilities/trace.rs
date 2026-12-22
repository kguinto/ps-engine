//! Trace: copies the ability of a foe on the field when its holder comes in.
//!
//! It picks among the foes that haven't fainted and whose ability can be traced, at
//! random even if there's only one, by the roll `t<turn>:<holder>:trace:target`. The
//! copied ability then starts as if its holder had just come in, so Intimidate acts again
//! (`changes.rs`). With nobody to copy, it waits: Showdown checks again after each action
//! (`Update`), as long as its holder still has Trace. In a battle the engine can play,
//! a foe's ability can change only by Trace, so only another Trace can give it something
//! to copy.
//!
//! Showdown's Trace also stops for the item Ability Shield, and for a foe with no ability
//! at all. Neither is in Champions.

use ps_data::AbilityFlag;

use crate::battle::Battle;
use crate::effects::{Hook, Hooks};
use crate::{
    AbilityId, Effect, EffectMoment, Moment, Pick, PokemonId, Question, RollId, StepError,
};

const SEEK: Hook = Hook {
    priority: 0,
    run: seek,
};

pub(super) const HOOKS: Hooks = Hooks {
    switch_in: Some(SEEK),
    update: Some(SEEK),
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
    let options: Vec<Pick> = foes.iter().map(|foe| Pick::Position(at(*foe))).collect();
    let picked = battle.dice.pick(name, &options)?;
    let target = foes[options
        .iter()
        .position(|option| *option == picked)
        .expect("it's one of them")];
    let ability = battle.state.pokemon(target).ability();
    battle.set_ability(holder, ability, target, Effect::Ability(trace))
}
