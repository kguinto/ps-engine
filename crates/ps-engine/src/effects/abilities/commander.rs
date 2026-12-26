//! Commander: a Tatsugiri beside a partner Dondozo goes inside its mouth.
//!
//! Showdown checks whenever anyone comes onto the field (`onAnySwitchIn`, priority -2,
//! so after most effects of coming in, `switch_in.rs`), as the ability is given to its
//! holder on the field (`onStart`), and after each action (`Update`). Each runs the same
//! check, which does nothing outside doubles, and nothing while a Pokémon that has come
//! in waits for the effects of its coming in (Showdown's `runSwitch` next in the queue),
//! nor while the holder or its partner is marked to switch out. The holder has to be a
//! Tatsugiri and its partner on the field a Dondozo, by base species, so a Pokémon
//! transformed into either doesn't count, and a transformed one still does.
//!
//! If they are, and the Dondozo has no Tatsugiri inside already, the holder's actions
//! this turn are canceled, `-activate|p1b: Tatsugiri|ability: Commander|[of] p1a: Dondozo`
//! is written, and the two conditions start (`conditions/commanding.rs`), which raises
//! the Dondozo's stats. If the holder is inside already and has no partner Dondozo with
//! HP left, as once the Dondozo has fainted, it comes out, with no line.
//!
//! The ability can't be copied, swapped or given away, and Neutralizing Gas isn't in
//! Champions, so only its own holder ever has it.

use crate::GameType;
use crate::battle::Battle;
use crate::conditions::At;
use crate::conditions::commanding::{self, COMMANDED_ID, COMMANDING_ID};
use crate::effects::{Hook, Hooks};
use crate::{AbilityId, Arg, Effect, LineKind, PokemonId, StepError};

const CHECK: Hook = Hook {
    priority: 0,
    run: check,
};

pub(super) const HOOKS: Hooks = Hooks {
    any_switch_in: Some(Hook {
        priority: -2,
        run: check,
    }),
    start: Some(CHECK),
    update: Some(CHECK),
    ..Hooks::NONE
};

/// Showdown's `onUpdate` for the ability, which its other handlers call too.
fn check(battle: &mut Battle<'_>, holder: PokemonId) -> Result<(), StepError> {
    if battle.state.game_type() != GameType::Doubles || battle.awaiting_switch_in {
        return Ok(());
    }
    let ally = battle
        .state
        .active()
        .into_iter()
        .map(|(_, id)| id)
        .find(|&id| id.side == holder.side && id != holder && battle.state.pokemon(id).hp() > 0);
    let switching = |id: PokemonId| battle.switching_out.iter().any(|(out, _)| *out == id);
    if switching(holder) || ally.is_some_and(switching) {
        return Ok(());
    }
    let commanding = commanding::is_commanding(battle, holder);
    let ally = ally.filter(|&ally| {
        base_species(battle, holder) == "Tatsugiri" && base_species(battle, ally) == "Dondozo"
    });
    let Some(ally) = ally else {
        if commanding {
            battle.remove_condition(At::Volatile(holder, COMMANDING_ID));
        }
        return Ok(());
    };
    // Showdown's `else` branch removes it only if the partner has fainted, which a
    // partner with HP left never has.
    if commanding
        || battle
            .state
            .pokemon(ally)
            .volatiles()
            .contains(COMMANDED_ID)
    {
        return Ok(());
    }
    // Showdown's `queue.cancelAction`: the turn drops the moves of whoever isn't pending
    // (`turn.rs`).
    battle.pending.retain(|id| *id != holder);
    let commander = AbilityId::new("commander").expect("an ability");
    let args = vec![
        battle.pokemon_arg(holder),
        Arg::Effect(Effect::Ability(commander)),
        Arg::of(battle.pokemon_arg(ally)),
    ];
    battle.add(LineKind::Activate, args);
    commanding::start(battle, holder, ally)
}

/// The base species of a Pokémon's base forme, as Showdown's
/// `pokemon.baseSpecies.baseSpecies`.
fn base_species(battle: &Battle<'_>, pokemon: PokemonId) -> &'static str {
    let id = battle.state.pokemon(pokemon).base_species();
    let species = &battle.patch.pokedex[id.data_id()];
    species.base_species.as_deref().unwrap_or(&species.name)
}
