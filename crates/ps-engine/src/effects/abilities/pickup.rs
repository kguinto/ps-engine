//! Pickup: at the end of each turn, a holder with no item picks up the last item used
//! this turn by a Pokémon next to it (`item_history.rs`), says so,
//! `-item|p1a: Ursaring|Sitrus Berry|[from] ability: Pickup`, and holds it from then on
//! (`item_transfer.rs`). The Pokémon it came from forgets it was its last item.
//!
//! It's Showdown's `onResidual`, order 28 and sub-order 2 (`end_of_turn.rs`). It picks
//! among every Pokémon on the field with HP left, foe or ally, other than its holder,
//! that used up an item this turn and still has it as its last item: at random even if
//! there's only one, by the roll `t3:p1a:pickup:from`. Champions battles have at most two
//! Pokémon a side on the field, so every other Pokémon is next to it.

use crate::battle::Battle;
use crate::effects::{Hooks, Residual};
use crate::{
    AbilityId, Arg, Effect, EffectMoment, LineKind, Moment, Pick, PokemonId, Question, RollValue,
    StepError,
};

pub(super) const HOOKS: Hooks = Hooks {
    residual: Some(Residual {
        order: 28,
        sub_order: 2,
        run: pick_up,
    }),
    ..Hooks::NONE
};

fn pick_up(battle: &mut Battle<'_>, holder: PokemonId) -> Result<(), StepError> {
    if battle.state.pokemon(holder).item().is_some() {
        return Ok(());
    }
    let from: Vec<(PokemonId, crate::Position)> = battle
        .state
        .active()
        .into_iter()
        .filter(|&(_, id)| {
            let pokemon = battle.state.pokemon(id);
            let history = pokemon.item_history();
            id != holder && pokemon.hp() > 0 && history.last.is_some() && history.used_this_turn
        })
        .map(|(position, id)| (id, position))
        .collect();
    if from.is_empty() {
        return Ok(());
    }
    let pickup = Effect::Ability(AbilityId::new("pickup").expect("an ability"));
    let moment = Moment::Effect(EffectMoment {
        user: battle.state.position(holder).expect("it's on the field"),
        effect: pickup.name(),
        target: None,
        hit: None,
        stage: None,
    });
    let name = battle.count_at(moment, Question::TakesFrom);
    let list: Vec<RollValue> = from
        .iter()
        .map(|&(_, position)| RollValue::Pick(Pick::Position(position)))
        .collect();
    let picked = battle.dice.sample(name, &list)?;
    let (source, _) = from[list
        .iter()
        .position(|value| *value == picked)
        .expect("it's one of them")];
    let item = battle
        .state
        .pokemon(source)
        .last_item()
        .expect("only a Pokémon with a last item is picked");
    battle.update_item_history(source, |history| history.last = None);
    let args = vec![
        battle.pokemon_arg(holder),
        Arg::Effect(Effect::Item(item)),
        Arg::from_effect(pickup),
    ];
    battle.add(LineKind::Item, args);
    battle.set_item(holder, item)?;
    Ok(())
}
