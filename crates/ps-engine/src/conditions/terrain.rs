//! What the four terrains do at the end of the turn, and when they end.
//!
//! Each counts down in step 27 of the end of the turn, after Trick Room (its sub-order
//! is 7, Trick Room's 1), and ends when it runs out: `-fieldend`, then Showdown runs
//! `TerrainChange` on everyone on the field (`terrain_change.rs`), as a move that
//! clears the terrain does. What they do to moves is where that's worked out (`changes.rs`),
//! except for their change to power and Psychic Terrain's stopping moves with raised
//! priority, here. Electric and Misty Terrain's
//! keeping statuses and conditions off Pokémon on the ground is here too, run by the
//! event runner (`status_guards.rs`).
//!
//! Grassy Terrain heals everyone on the ground at the end of the turn, earlier, in step 5
//! with sub-order 2, by their recorded speed (`end_of_turn.rs`): a sixteenth of their
//! maximum HP, rounded down and at least 1, saying `-heal|…|[from] Grassy Terrain`, and
//! nothing for one at full HP. It heals as Showdown's `heal`, so effects are asked first
//! (`try_heal.rs`), and Heal Block stops it. It leaves out a Pokémon in the middle of a
//! two-turn move such as Bounce (`semi_invulnerable.rs`), as the terrains do for their
//! changes to power and statuses.

use super::field::counts_down;
use super::{ConditionHooks, ConditionKind, Terrain};
use crate::Visibility;
use crate::arithmetic::Modifier;
use crate::arithmetic::hp_share;
use crate::battle::Battle;
use crate::changes::HealedBy;
use crate::damage::Hit;
use crate::effects::{BasePower, Hooks, Residual};
use crate::grounded::Grounded;
use crate::move_priority;
use crate::semi_invulnerable::semi_invulnerable;
use crate::set_status::plain_move;
use crate::status_guards::{Refusal, Starting};
use crate::trace::Bearer;
use crate::try_hit::TryHit;
use crate::{Arg, Effect, LineKind, MoveId, MoveTarget, PokemonId, StatusId, StepError, TypeName};

/// What every terrain does to attacks: changes their power, at priority 6, as
/// Showdown's `onBasePower`.
const BASE_POWER: BasePower = BasePower {
    priority: 6,
    run: |battle, _, hit, _| Ok(power(battle, hit)),
};

/// What Grassy Terrain does at the moments the event runner runs: changes the power of
/// attacks.
pub(crate) const EVENTS: Hooks = Hooks {
    base_power: Some(BASE_POWER),
    ..Hooks::NONE
};

/// What Psychic Terrain does at the moments the event runner runs: changes the power of
/// attacks, and stops a move with raised priority at a foe on the ground, at priority 4
/// (`onTryHit`, `try_hit.rs`), saying `-activate|p2a: Snorlax|move: Psychic Terrain`.
/// It leaves out a move aimed at its user, a target on the user's side, and one in the
/// middle of a two-turn move such as Bounce. A foe off the ground isn't protected, and
/// Showdown hints at that if the move's own priority is raised, not only as it's used.
pub(crate) const PSYCHIC_EVENTS: Hooks = Hooks {
    base_power: Some(BASE_POWER),
    try_hit: Some(TryHit {
        priority: 4,
        run: |battle, _, at| {
            let data = at.usable.data;
            if move_priority::of_use(battle, at.user, at.usable) <= 0
                || data.target == MoveTarget::Self_
                || semi_invulnerable(battle.state.pokemon(at.target))
                || at.user.side == at.target.side
            {
                return Ok(true);
            }
            if battle.grounded(at.target) != Grounded::Yes {
                if data.priority > 0 {
                    let hint = "Psychic Terrain doesn't affect airborne Pokémon.";
                    battle.add(LineKind::Hint, vec![Arg::Text(hint.into())]);
                }
                return Ok(true);
            }
            battle.add_activate(at.target, Arg::Effect(Terrain::PsychicTerrain.effect()));
            Ok(false)
        },
    }),
    ..Hooks::NONE
};

/// What Electric Terrain does at the moments the event runner runs: changes the power of
/// attacks, and keeps sleep (`onSetStatus`) and Yawn's drowsiness (`onTryAddVolatile`)
/// off Pokémon on the ground (`status_guards.rs`). It refuses sleep loudly, saying
/// `-activate|p2a: Snorlax|move: Electric Terrain` for Yawn or a move with no side
/// effects, and Yawn quietly, always saying so.
pub(crate) const ELECTRIC_EVENTS: Hooks = Hooks {
    base_power: Some(BASE_POWER),
    set_status: Some(|battle, _, attempt| {
        if attempt.what != Starting::Status(StatusId::Slp) || !on_ground(battle, attempt.target) {
            return Ok(None);
        }
        if attempt.by_yawn() || plain_move(battle, attempt.effect) {
            battle.add_activate(
                attempt.target,
                Arg::Effect(Terrain::ElectricTerrain.effect()),
            );
        }
        Ok(Some(Refusal::Loud))
    }),
    try_add_volatile: Some(|battle, _, attempt| {
        if !on_ground(battle, attempt.target) || attempt.what != Starting::Volatile("yawn") {
            return Ok(None);
        }
        battle.add_activate(
            attempt.target,
            Arg::Effect(Terrain::ElectricTerrain.effect()),
        );
        Ok(Some(Refusal::Quiet))
    }),
    ..Hooks::NONE
};

/// What Misty Terrain does at the moments the event runner runs: changes the power of
/// attacks, and keeps every status (`onSetStatus`) and confusion (`onTryAddVolatile`)
/// off Pokémon on the ground (`status_guards.rs`). It refuses a status loudly, saying
/// `-activate|p2a: Snorlax|move: Misty Terrain` for Yawn, a status move or a status
/// Synchronize passes on, and confusion quietly, saying so for a move with no side
/// effects.
pub(crate) const MISTY_EVENTS: Hooks = Hooks {
    base_power: Some(BASE_POWER),
    set_status: Some(|battle, _, attempt| {
        if !on_ground(battle, attempt.target) {
            return Ok(None);
        }
        if attempt.by_yawn() || attempt.named.is_some() {
            battle.add_activate(attempt.target, Arg::Effect(Terrain::MistyTerrain.effect()));
        }
        Ok(Some(Refusal::Loud))
    }),
    try_add_volatile: Some(|battle, _, attempt| {
        if !on_ground(battle, attempt.target) || attempt.what != Starting::Volatile("confusion") {
            return Ok(None);
        }
        if plain_move(battle, attempt.effect) {
            battle.add_activate(attempt.target, Arg::Effect(Terrain::MistyTerrain.effect()));
        }
        Ok(Some(Refusal::Quiet))
    }),
    ..Hooks::NONE
};

/// Whether a Pokémon is on the ground and not in the middle of a two-turn move such as
/// Bounce, which Showdown leaves out of every terrain's effects.
fn on_ground(battle: &Battle<'_>, id: PokemonId) -> bool {
    battle.grounded(id) == Grounded::Yes && !semi_invulnerable(battle.state.pokemon(id))
}

/// The terrain's change to a move's power, if it makes one: Electric, Grassy and Psychic
/// Terrain strengthen moves of their type by a user on the ground, Grassy Terrain weakens
/// Earthquake and Bulldoze on a target on the ground, and Misty Terrain halves Dragon
/// moves on a target on the ground, unless the Pokémon is in the middle of a two-turn move.
fn power(battle: &Battle<'_>, hit: &Hit<'_>) -> Option<Modifier> {
    let terrain = battle.state.field().terrain()?.condition().move_id();
    let on_ground = |id| on_ground(battle, id);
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
                run: grassy_healing,
            };
            (Terrain::GrassyTerrain.effect(), residual)
        })
}

/// Grassy Terrain heals a Pokémon on the ground by a sixteenth of its maximum HP, as
/// Showdown's `heal`, so effects are asked first and may stop it, as Heal Block does
/// (`try_heal.rs`).
fn grassy_healing(battle: &mut Battle<'_>, pokemon: PokemonId) -> Result<(), StepError> {
    let state = battle.state.pokemon(pokemon);
    if battle.grounded(pokemon) != Grounded::Yes || semi_invulnerable(state) || state.hp() == 0 {
        return Ok(());
    }
    let amount = hp_share(state.stats().hp, 1, 16);
    let by = HealedBy::Effect(Terrain::GrassyTerrain.effect());
    if battle.heal_quietly(pokemon, amount, (by, pokemon))? == 0 {
        return Ok(());
    }
    // A terrain heals as itself, not as its move.
    let from = Arg::BareEffect(Terrain::GrassyTerrain.effect());
    let args = vec![
        battle.pokemon_arg(pokemon),
        Arg::Hp(battle.hp_info(pokemon)),
        Arg::from_arg(from),
    ];
    battle.add_with_hp(pokemon, LineKind::Heal, args);
    Ok(())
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
    // Everyone then reacts to the change, which can fail, so the caller runs it
    // (`terrain_change.rs`).
}
