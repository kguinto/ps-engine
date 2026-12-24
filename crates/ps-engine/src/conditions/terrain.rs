//! What the four terrains do at the end of the turn, and when they end.
//!
//! Each counts down in step 27 of the end of the turn, after Trick Room (its sub-order
//! is 7, Trick Room's 1), and ends when it runs out: `-fieldend`, then Showdown runs
//! `TerrainChange` on everyone on the field, which nothing ported reacts to but which is
//! a moment for rolls. What they do to moves and statuses is where those are worked out
//! (`damage/base_power.rs`, `hit_steps.rs`, `changes.rs`).
//!
//! Grassy Terrain heals everyone on the ground at the end of the turn, earlier, in step 5
//! with sub-order 2, by their recorded speed (`end_of_turn.rs`): a sixteenth of their
//! maximum HP, rounded down and at least 1, saying `-heal|…|[from] Grassy Terrain`, and
//! nothing for one at full HP. It leaves out a Pokémon in the middle of a two-turn move
//! such as Bounce (`two_turn.rs`), as the terrains do for their changes to power and
//! statuses.

use super::field::counts_down;
use super::{ConditionHooks, ConditionKind, Terrain};
use crate::arithmetic::hp_share;
use crate::battle::Battle;
use crate::effects::Residual;
use crate::grounded::Grounded;
use crate::trace::Bearer;
use crate::two_turn;
use crate::{Arg, Effect, LineKind, PokemonId, Question, Tag};

/// What every terrain does.
pub(super) const HOOKS: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: Some(counts_down(27, 7)),
    end: Some(end),
    no_copy: false,
    drag_out: None,
};

/// What the terrain does to each Pokémon at the end of the turn, if anything: Grassy
/// Terrain's healing, with its effect.
pub(crate) fn on_pokemon(battle: &Battle<'_>) -> Option<(Effect, Residual)> {
    battle
        .state
        .field
        .terrain_is(Terrain::GrassyTerrain)
        .then(|| {
            let residual = Residual {
                order: 5,
                sub_order: 2,
                run: |battle, pokemon| {
                    grassy_healing(battle, pokemon);
                    Ok(())
                },
            };
            (Terrain::GrassyTerrain.effect(), residual)
        })
}

/// Grassy Terrain heals a Pokémon on the ground by a sixteenth of its maximum HP.
fn grassy_healing(battle: &mut Battle<'_>, pokemon: PokemonId) {
    let state = battle.state.pokemon(pokemon);
    if battle.grounded(pokemon) != Grounded::Yes || two_turn::semi_invulnerable(state) {
        return;
    }
    let (hp, max) = (state.hp(), state.stats().hp);
    if hp == 0 || hp >= max {
        return;
    }
    let healed = (u32::from(hp) + hp_share(max, 1, 16)).min(u32::from(max));
    battle.set_hp(
        pokemon,
        u16::try_from(healed).expect("it's at most the maximum"),
    );
    let from = Arg::Effect(Terrain::GrassyTerrain.effect());
    let args = vec![
        Arg::Pokemon(battle.pokemon_ref(pokemon)),
        Arg::Hp(battle.hp_info(pokemon)),
        Arg::Tag(Tag::From, Some(Box::new(from))),
    ];
    battle.add_with_hp(pokemon, LineKind::Heal, args);
}

/// The terrain has run out.
fn end(battle: &mut Battle<'_>, _: Bearer, effect: Effect) {
    battle.add(LineKind::FieldEnd, vec![Arg::Effect(effect)]);
    // Showdown runs `TerrainChange` on everyone on the field. Nothing ported reacts.
    let name = battle.count_moment(Question::TerrainOrder);
    battle.trace_field_ties(name);
}
