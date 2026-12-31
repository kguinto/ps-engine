//! Zero to Hero: Palafin switching out in its Zero forme becomes Palafin-Hero for the rest
//! of the battle, and says so the next time it comes in.
//!
//! Showdown's `onSwitchOut`, run by the event runner as its holder is about to leave the
//! field with HP left (`switch_out.rs`): a switch its player chose, one partway through
//! the turn, as after U-turn or an Eject Button, or one dragged out, as by Roar or a Red
//! Card, but not a faint. A Palafin not yet in its Hero forme changes into it, as a forme
//! that lasts the rest of the battle (`forme_change.rs`), caused by the ability:
//! `detailschange|p1a: Palafin|Palafin-Hero, L50, M` and nothing else, as Showdown says
//! `-formechange` only for a forme that lasts while on the field. Its details, in the
//! request and on its next switch line, show the Hero forme from then on. The forme's
//! ability is Zero to Hero again, which ends and starts anew, saying nothing.
//!
//! Showdown's `onSwitchIn`, run as its holder comes in (`switch_in.rs`): a Palafin in its
//! Hero forme that hasn't yet said so says `-activate|p1a: Palafin|ability: Zero to Hero`,
//! once in the battle (Showdown's `heroMessageDisplayed`, kept on the Pokémon through
//! switching out). It has no `onStart`, so the ability given anew by the change of forme
//! says nothing then.
//!
//! The ability can't be suppressed, copied or swapped (`cantsuppress` and the rest), so
//! Gastro Acid fails on it. A Pokémon that has transformed into Palafin, as by Imposter,
//! copies the ability but has it suppressed (`notransform`, `suppressed_abilities.rs`), and
//! a Palafin that has transformed has another's ability, so neither changes. Showdown's
//! check that the holder is a Palafin can then never fail, and is left out.

use crate::battle::Battle;
use crate::effects::{Hook, Hooks};
use crate::{AbilityId, Arg, Effect, FormeLasts, PokemonId, SpeciesId, forme_change};

/// Palafin's Hero forme, as Showdown's `species.forme === 'Hero'` asks.
const HERO: &str = "palafinhero";

fn zero_to_hero() -> Effect {
    Effect::Ability(AbilityId::new("zerotohero").expect("an ability"))
}

/// Whether a Pokémon is in Palafin's Hero forme.
fn is_hero(battle: &Battle<'_>, holder: PokemonId) -> bool {
    battle.state.pokemon(holder).species().as_str() == HERO
}

pub(super) const HOOKS: Hooks = Hooks {
    switch_out: Some(|battle, holder| {
        if is_hero(battle, holder) {
            return Ok(());
        }
        let hero = SpeciesId::new(HERO).expect("Palafin's Hero forme exists");
        forme_change::change_forme(
            battle,
            holder,
            hero,
            Some(zero_to_hero()),
            FormeLasts::RestOfBattle,
        )
    }),
    switch_in: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            let shown = battle
                .state
                .pokemon(holder)
                .per_battle_ability_state()
                .zero_to_hero_shown;
            if shown || !is_hero(battle, holder) {
                return Ok(());
            }
            battle.add_activate(holder, Arg::Effect(zero_to_hero()));
            battle.update_per_battle_ability_state(holder, |state| {
                state.zero_to_hero_shown = true;
            });
            Ok(())
        },
    }),
    // Showdown has no `onStart`, so being given the ability, as by the change of forme,
    // says nothing, unlike coming in.
    start: Some(Hook {
        priority: 0,
        run: |_, _| Ok(()),
    }),
    ..Hooks::NONE
};
