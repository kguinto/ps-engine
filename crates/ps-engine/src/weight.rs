//! A Pokémon's weight in battle, as Showdown's `Pokemon.getWeight` works it out, for the
//! moves whose power depends on it (`moves/lowkick.rs`, `moves/heavyslam.rs`).
//!
//! Showdown keeps weight in hectograms (`weighthg`), as its species' `weightkg` times 10,
//! taken from the forme the Pokémon has now, so a Mega Evolution changes it. Its own
//! weight is then given to the `ModifyWeight` event, run by the event runner
//! (`event_runner.rs`) over the Pokémon's own effects, each from its hook table
//! ([`Hooks::modify_weight`]), in priority order: Heavy Metal doubles it at priority 1,
//! before anything that halves it, as Light Metal does at the default 0, rounding down.
//! Whatever they give, the weight is at least 1.
//!
//! Showdown's `weightkg * 10` is a float sum, but every species in the data comes out a
//! whole number of hectograms (a test checks), so the engine keeps whole numbers.
//! Nothing else in Champions has a `ModifyWeight` handler: Float Stone isn't in the
//! game, and Autotomize, which lowers the weight Showdown keeps, isn't either. Heavy
//! Metal and Light Metal are breakable, so a move that ignores abilities leaves out its
//! target's (`effects::of`), but not its user's. A Pokémon has one ability, and no
//! other effect answers, so no two handlers can tie and the event has no roll name
//! ([`Battle::run_untied_event`]). The handlers write nothing to the log.

use std::ops::ControlFlow;

use crate::battle::Battle;
use crate::effects::Hooks;
use crate::event_runner;
use crate::{Handler, PokemonId, StepError};

/// How an effect changes the weight of the Pokémon it's asked about, and its priority:
/// higher goes first.
#[derive(Clone, Copy)]
pub(crate) struct ModifyWeight {
    /// Showdown's `onModifyWeightPriority`.
    pub priority: i8,
    /// Called with the weight so far, in hectograms, giving the new one.
    pub run: fn(u32) -> u32,
}

/// A Pokémon's weight now, in hectograms, as Showdown's `getWeight`: its forme's, then
/// the `ModifyWeight` event, and at least 1, with each handler that runs in the trace.
///
/// # Errors
///
/// If two handlers tie, which none ported can.
pub(crate) fn weight(battle: &mut Battle<'_>, id: PokemonId) -> Result<u32, StepError> {
    let species = battle.state.pokemon(id).species();
    let mut weight = species_weight(battle.patch.pokedex[species.data_id()].weightkg);
    let hook = |hooks: &Hooks| hooks.modify_weight.map(|hook| (hook.priority, hook.run));
    let found = event_runner::on_pokemon(battle, id, Handler::ModifyWeight, hook);
    battle.run_untied_event(found, |_, handler| {
        weight = (handler.hook)(weight);
        Ok(ControlFlow::Continue(()))
    })?;
    Ok(weight.max(1))
}

/// A species' weight in hectograms, from its weight in kilograms, as Showdown's
/// `weightkg * 10`, which is a whole number for every species in the data.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "weights are small, positive and whole in hectograms, which a test checks"
)]
fn species_weight(kilograms: f64) -> u32 {
    (kilograms * 10.0).round() as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[allow(
        clippy::float_cmp,
        reason = "the point is that the product is exactly whole"
    )]
    fn every_species_weighs_whole_hectograms() {
        for (id, versions) in &ps_data::data().pokedex {
            for version in versions {
                let hectograms = version.data.weightkg * 10.0;
                assert!(
                    (0.0..100_000.0).contains(&hectograms),
                    "{id} weighs {hectograms} hg"
                );
                assert_eq!(
                    f64::from(species_weight(version.data.weightkg)),
                    hectograms,
                    "{id}'s weight isn't a whole number of hectograms, as Showdown has it"
                );
            }
        }
    }
}
