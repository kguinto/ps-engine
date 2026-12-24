//! The power of an attack, after the effects that change it: Showdown's `BasePower`
//! event.
//!
//! Every effect that answers is gathered, the user's abilities and items, anyone's
//! (Fairy Aura), a gem's condition, Helping Hand, Charge and the terrain, and they go by
//! priority, then their holders' recorded speed. Each multiplier is chained in turn, and
//! a hook is given the chain so far, which Technician reads, as Showdown's
//! `this.event.modifier`. The result is applied once. The power before it is at least
//! 1, but the result can round down to 0, as a power of 1 halved does: the attack then
//! does no damage, as Showdown's `getDamage` returns 0 there.
//! `damage.rs` uses it, and the trace shows it as the `base-power` step.

use super::Hit;
use super::steps::{Steps, changed};
use crate::battle::Battle;
use crate::conditions::{Charge, Gem, HelpingHand};
use crate::effects;
use crate::grounded::Grounded;
use crate::modifier::Modifier;
use crate::{ConditionId, Effect, MoveId, PokemonId, TypeName};

/// The move's power, after effects that change it, as Showdown's `BasePower` event:
/// each effect's multiplier is chained in order of priority, and the result applied
/// once. Technician (priority 30), then Sand Force and Sheer Force (21), Fairy Aura on
/// anyone (20), the user's item, such as Charcoal (15), a gem's condition (14), Helping
/// Hand (10), Charge (9), then the terrain (6).
pub(super) fn base_power(battle: &Battle<'_>, hit: &Hit<'_>, steps: &mut Steps) -> u32 {
    let mut changes = Vec::new();
    for (holder, any) in std::iter::once((hit.user, false)).chain(
        battle
            .state
            .active()
            .into_iter()
            .filter(|(_, id)| !battle.fainted(*id))
            .map(|(_, id)| (id, true)),
    ) {
        for (effect, hooks) in effects::of(battle, holder) {
            let hook = if any {
                hooks.any_base_power
            } else {
                hooks.base_power
            };
            if let Some(hook) = hook {
                let speed = battle.state.pokemon(holder).recorded_speed();
                changes.push(PowerChange {
                    priority: hook.priority,
                    speed,
                    effect,
                    by: By::Hook(holder, hook.run),
                });
            }
        }
    }
    let user = battle.state.pokemon(hit.user);
    if user.volatiles().get::<Gem>().is_some() {
        changes.push(PowerChange {
            priority: 14,
            speed: user.recorded_speed(),
            effect: Effect::Condition(ConditionId::new("gem").expect("a condition")),
            by: By::Fixed(Modifier::TERRAIN),
        });
    }
    // Showdown multiplies by 1.5 again if Helping Hand is used on the same Pokémon twice
    // in a turn, which takes Instruct or Dancer; neither is ported.
    if user.volatiles().get::<HelpingHand>().is_some() {
        changes.push(PowerChange {
            priority: 10,
            speed: user.recorded_speed(),
            effect: Effect::Move(MoveId::new("helpinghand").expect("a move")),
            by: By::Fixed(Modifier::ONE_AND_A_HALF),
        });
    }
    if user.volatiles().get::<Charge>().is_some() && hit.kind() == Some(TypeName::Electric) {
        changes.push(PowerChange {
            priority: 9,
            speed: user.recorded_speed(),
            effect: Effect::Move(MoveId::new("charge").expect("a move")),
            by: By::Fixed(Modifier::DOUBLE),
        });
    }
    if let Some((terrain, modifier)) = terrain_power(battle, hit) {
        changes.push(PowerChange {
            priority: 6,
            speed: 0,
            effect: Effect::Move(terrain),
            by: By::Fixed(modifier),
        });
    }
    // Stable, so effects of the same priority and speed stay in the order gathered.
    changes.sort_by_key(|change| (-change.priority, -change.speed));
    let mut modifier = Modifier::ONE;
    let mut effects = Vec::new();
    for change in changes {
        // Only the first of two Fairy Auras boosts the move.
        if effects.contains(&change.effect) {
            continue;
        }
        let by = match change.by {
            By::Fixed(by) => Some(by),
            By::Hook(holder, run) => run(battle, holder, hit, modifier),
        };
        if let Some(by) = by {
            modifier = modifier.chain(by);
            effects.push(change.effect);
        }
    }
    // A move's own code can work out its power, as Triple Axel's grows with each hit.
    // Showdown makes it at least 1 before the event (`clampIntRange`), but not after:
    // a result of 0 means no damage.
    let base = hit
        .usable
        .attack
        .and_then(|hooks| hooks.power)
        .map_or(hit.usable.data.base_power, |power| power(battle, hit))
        .max(1);
    let power = modifier.apply(base);
    steps.push(changed("base-power", base, power, modifier, effects));
    power
}

/// An effect that changes a move's power.
struct PowerChange {
    priority: i8,
    /// Its holder's recorded speed, which orders effects of the same priority.
    speed: i32,
    effect: Effect,
    by: By,
}

/// How an effect changes a move's power.
enum By {
    /// An ability's or item's hook, with its holder.
    Hook(PokemonId, BasePowerRun),
    /// Always by this much.
    Fixed(Modifier),
}

type BasePowerRun = fn(&Battle<'_>, PokemonId, &Hit<'_>, Modifier) -> Option<Modifier>;

/// The terrain's change to a move's power, if it makes one: Electric, Grassy and Psychic
/// Terrain strengthen moves of their type by a user on the ground, Grassy Terrain weakens
/// Earthquake and Bulldoze on a target on the ground, and Misty Terrain halves Dragon
/// moves on a target on the ground, unless the Pokémon is in the middle of a two-turn move.
fn terrain_power(battle: &Battle<'_>, hit: &Hit<'_>) -> Option<(MoveId, Modifier)> {
    let terrain = battle.state.field().terrain()?.condition().move_id();
    // Showdown leaves out a Pokémon in the middle of a two-turn move such as Bounce.
    let on_ground = |id| {
        battle.grounded(id) == Grounded::Yes
            && !crate::two_turn::semi_invulnerable(battle.state.pokemon(id))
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
        Some((terrain, Modifier::HALF))
    } else if boosted.is_some() && boosted == hit.kind() && on_ground(hit.user) {
        Some((terrain, Modifier::TERRAIN))
    } else {
        None
    }
}
