//! Disguise: the first move to hit Mimikyu does no damage, and Mimikyu takes its busted
//! forme for the rest of the battle, losing an eighth of its HP.
//!
//! Its `onDamage`, at priority 1 (`hp_loss.rs`), stops a move's damage, a confused
//! Pokémon hurting itself included, with `-activate|p1a: Mimikyu|ability: Disguise`, and
//! notes that it's busted in its state. The `-damage` line still follows, with no HP
//! taken. At the next check for effects waiting to act (`Update`), as after the hit, it
//! changes Mimikyu into Mimikyu-Busted with Showdown's `formeChange`, as a forme that lasts
//! the rest of the battle and keeps the ability (`forme_change.rs`), which says only
//! `detailschange`. Then the busted forme takes an eighth of Mimikyu's maximum HP, rounded
//! down, named as the cause: `[from] pokemon: Mimikyu-Busted` (`hp_loss.rs`).
//!
//! Before that, while the disguise is up, a hit on Mimikyu isn't critical
//! (`onCriticalHit`, `damage/crit.rs`) and is neutral against each of its types
//! (`onEffectiveness`, `damage/effectiveness.rs`), so no `-crit`, `-supereffective` or
//! `-resisted` line comes. Neither applies to a hit on its substitute
//! (`moves/substitute.rs`), nor to a move its types would be immune to, nor, for
//! effectiveness, to a status move such as Stealth Rock's damage.
//!
//! Before patch 2026.6.17, Champions' own `onEffectiveness` also keeps a move's later hits
//! neutral once one has met the disguise (`neutral` in its state), so a multi-hit move
//! such as Pin Missile stays neutral after the first hit breaks it, where from 6.17 the
//! busted forme takes the later hits as its types make them. Its first hit, which can't
//! be anything but neutral, wipes the note.
//!
//! Each handler only acts while the holder's species is Mimikyu, or its Totem forme, so
//! one that has the ability another way does nothing. The ability is breakable, so a move
//! from a Pokémon with Mold Breaker ignores it (`broken_abilities.rs`). It can't be
//! suppressed, copied or swapped, which matters only where the moves that would do those
//! check Showdown's flags.

use ps_data::MoveCategory;

use crate::battle::Battle;
use crate::damage::{CriticalHit, Effectiveness, Hit};
use crate::effects::{Damage, Hook, Hooks};
use crate::hit_immunity;
use crate::hp_loss;
use crate::moves::substitute;
use crate::{
    AbilityId, Arg, CurrentAbilityState, Effect, FormeLasts, PatchId, PokemonId, SpeciesId,
    forme_change,
};

/// The first patch whose Showdown takes the base game's `onEffectiveness`, which keeps no
/// note of a hit that met the disguise.
const NO_NEUTRAL_NOTE_FROM: PatchId = PatchId {
    year: 2026,
    month: 6,
    day: 17,
};

pub(super) const HOOKS: Hooks = Hooks {
    damage: Some(Damage {
        priority: 1,
        run: |battle, holder, amount, cause, _| {
            if !hp_loss::by_move(cause) || !disguised(battle, holder) {
                return Ok(Some(amount));
            }
            battle.add_activate(holder, Arg::Effect(disguise()));
            let (_, neutral) = noted(battle, holder);
            write(battle, holder, true, neutral);
            Ok(Some(0))
        },
    }),
    critical_hit: Some(CriticalHit {
        priority: 0,
        run: |battle, holder, hit| !takes_hit(battle, holder, hit),
    }),
    effectiveness: Some(Effectiveness {
        priority: 0,
        run: |battle, holder, _, hit, _| {
            if hit.usable.category == MoveCategory::Status {
                return None;
            }
            let notes = battle.state.patch() < NO_NEUTRAL_NOTE_FROM;
            if notes {
                // Showdown's `move.hit === 1`: a move that hits once is always on its
                // first.
                if hit.moment.hit.is_none_or(|number| number == 1) {
                    let (busted, _) = noted(battle, holder);
                    write(battle, holder, busted, false);
                }
                if noted(battle, holder).1 {
                    return Some(0);
                }
            }
            if !takes_hit(battle, holder, hit) {
                return None;
            }
            if notes {
                let (busted, _) = noted(battle, holder);
                write(battle, holder, busted, true);
            }
            Some(0)
        },
    }),
    update: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            if !noted(battle, holder).0 || !disguised(battle, holder) {
                return Ok(());
            }
            let pokemon = battle.state.pokemon(holder);
            let busted = if pokemon.species().as_str() == "mimikyutotem" {
                "mimikyubustedtotem"
            } else {
                "mimikyubusted"
            };
            let busted = SpeciesId::new(busted).expect("Mimikyu's busted formes exist");
            let source = Some(disguise());
            forme_change::change_forme(battle, holder, busted, source, FormeLasts::RestOfBattle)?;
            let max = u32::from(battle.state.pokemon(holder).stats().hp);
            battle.damage_by_species(holder, max / 8, busted)?;
            Ok(())
        },
    }),
    ..Hooks::NONE
};

/// What the ability has noted, as [`CurrentAbilityState::Disguise`]: whether it's busted,
/// and whether the move in use stays neutral.
fn noted(battle: &Battle<'_>, holder: PokemonId) -> (bool, bool) {
    match battle.state.pokemon(holder).ability_state {
        CurrentAbilityState::Disguise { busted, neutral } => (busted, neutral),
        _ => (false, false),
    }
}

/// Notes whether it's busted and whether the move in use stays neutral, keeping no state
/// when neither is so.
fn write(battle: &mut Battle<'_>, holder: PokemonId, busted: bool, neutral: bool) {
    let to = if busted || neutral {
        CurrentAbilityState::Disguise { busted, neutral }
    } else {
        CurrentAbilityState::None
    };
    battle.write_ability_state(holder, to);
}

/// Whether the holder still wears its disguise: its species is Mimikyu, or its Totem
/// forme, as Showdown checks.
fn disguised(battle: &Battle<'_>, holder: PokemonId) -> bool {
    matches!(
        battle.state.pokemon(holder).species().as_str(),
        "mimikyu" | "mimikyutotem"
    )
}

/// Whether the disguise is what the hit would reach: the holder wears it, the hit isn't on
/// its substitute, and its types don't make it immune to the move.
fn takes_hit(battle: &Battle<'_>, holder: PokemonId, hit: &Hit<'_>) -> bool {
    disguised(battle, holder)
        && !substitute::hits_substitute(battle, hit.usable, hit.user, holder)
        && hit_immunity::affects(battle, hit.usable, holder)
}

fn disguise() -> Effect {
    Effect::Ability(AbilityId::new("disguise").expect("an ability"))
}
