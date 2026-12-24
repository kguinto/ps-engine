//! What the four terrains do at the end of the turn, and when they end.
//!
//! Each counts down in step 27 of the end of the turn, after Trick Room (its sub-order
//! is 7, Trick Room's 1), and ends when it runs out: `-fieldend`, then Showdown runs
//! `TerrainChange` on everyone on the field, which nothing ported reacts to but which is
//! a moment for rolls. What they do to moves and statuses is where those are worked out
//! (`hit_steps.rs`, `changes.rs`), except for their change to power, here.
//!
//! Grassy Terrain heals everyone on the ground at the end of the turn, earlier, in step 5
//! with sub-order 2, by their recorded speed (`end_of_turn.rs`): a sixteenth of their
//! maximum HP, rounded down and at least 1, saying `-heal|…|[from] Grassy Terrain`, and
//! nothing for one at full HP. It leaves out a Pokémon in the middle of a two-turn move
//! such as Bounce (`two_turn.rs`), as the terrains do for their changes to power and
//! statuses.

use super::field::counts_down;
use super::{ConditionHooks, ConditionKind, Terrain};
use crate::Visibility;
use crate::arithmetic::Modifier;
use crate::arithmetic::hp_share;
use crate::battle::Battle;
use crate::damage::Hit;
use crate::effects::{BasePower, Hooks, Residual};
use crate::grounded::Grounded;
use crate::trace::Bearer;
use crate::two_turn;
use crate::{Arg, Effect, LineKind, MoveId, PokemonId, Question, TypeName};

/// What every terrain does to attacks: changes their power, at priority 6, as
/// Showdown's `onBasePower`.
pub(crate) const EVENTS: Hooks = Hooks {
    base_power: Some(BasePower {
        priority: 6,
        run: |battle, _, hit, _| Ok(power(battle, hit)),
    }),
    ..Hooks::NONE
};

/// The terrain's change to a move's power, if it makes one: Electric, Grassy and Psychic
/// Terrain strengthen moves of their type by a user on the ground, Grassy Terrain weakens
/// Earthquake and Bulldoze on a target on the ground, and Misty Terrain halves Dragon
/// moves on a target on the ground, unless the Pokémon is in the middle of a two-turn move.
fn power(battle: &Battle<'_>, hit: &Hit<'_>) -> Option<Modifier> {
    let terrain = battle.state.field().terrain()?.condition().move_id();
    // Showdown leaves out a Pokémon in the middle of a two-turn move such as Bounce.
    let on_ground = |id| {
        battle.grounded(id) == Grounded::Yes
            && !two_turn::semi_invulnerable(battle.state.pokemon(id))
    };
    let is = |id: &str| terrain == MoveId::new(id).expect("a terrain");
    let boosted = if is("electricterrain") {
        Some(TypeName::Electric)
    } else if is("grassyterrain") {
        Some(TypeName::Grass)
    } else if is("psychicterrain") {
        Some(TypeName::Psychic)
    } else {
        None
    };
    let weakened = ["earthquake", "bulldoze"]
        .iter()
        .any(|id| hit.usable.id == MoveId::new(id).expect("a move"));
    if (is("grassyterrain") && weakened
        || is("mistyterrain") && hit.kind() == Some(TypeName::Dragon))
        && on_ground(hit.target)
    {
        Some(Modifier::HALF)
    } else if boosted.is_some() && boosted == hit.kind() && on_ground(hit.user) {
        Some(Modifier::TERRAIN)
    } else {
        None
    }
}

/// What every terrain does.
pub(super) const HOOKS: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: Some(counts_down(27, 7)),
    end: Some(end),
    no_copy: false,
    visibility: Visibility::Log,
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
    // A terrain heals as itself, not as its move.
    let from = Arg::BareEffect(Terrain::GrassyTerrain.effect());
    let args = vec![
        battle.pokemon_arg(pokemon),
        Arg::Hp(battle.hp_info(pokemon)),
        Arg::from_arg(from),
    ];
    battle.add_with_hp(pokemon, LineKind::Heal, args);
}

/// The terrain has run out.
fn end(battle: &mut Battle<'_>, _: Bearer, effect: Effect) {
    // Misty Terrain ends without its kind, though the other terrains don't.
    let named = if effect == Terrain::MistyTerrain.effect() {
        Arg::BareEffect(effect)
    } else {
        Arg::Effect(effect)
    };
    battle.add(LineKind::FieldEnd, vec![named]);
    // Showdown runs `TerrainChange` on everyone on the field. Nothing ported reacts.
    let name = battle.count_moment(Question::TerrainOrder);
    battle.trace_field_ties(name);
}
