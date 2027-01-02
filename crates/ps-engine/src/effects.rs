//! What abilities and items do, as far as the engine has them, and which it hasn't
//! ported yet.
//!
//! Each ported ability or item is a constant in a file of its own under `effects/`: a
//! hook table ([`Hooks`]) with an entry for each moment it acts at, named after
//! Showdown's handler (`onStart`, `onModifyAccuracy` and so on) and carrying its
//! priority or order there. Conditions and moves give the same table (`conditions/`,
//! `moves/`). Most moments are run by the event runner (`event_runner.rs`), which
//! collects every effect's entry for the moment and puts them in Showdown's order; each
//! field of [`Hooks`] says where its moment is run. Some effects act only in a
//! calculation, such as Iron Ball on Ground moves, and their files say where it is.
//!
//! An ability or item that Showdown has code for (`effects_with_code.rs`) and that isn't
//! listed here is unported: a battle stops with an error naming it as soon as a Pokémon
//! holding it comes in, rather than going on without it. [`QUIET`] lists those that need
//! nothing of their own: their code in Showdown either can't do anything in the battles
//! the engine can play, or is checked for where it matters instead, as each entry says.
//! Each was checked against Showdown's code. As the engine plays more, they have to be
//! ported or checked again.
//!
//! This file holds the lookups: what a Pokémon's ability and item do, whether a Pokémon
//! still has an effect, and which effects are ported or quiet. The table itself is in
//! `effects/hooks.rs`, the type of each moment's entry in `effects/signatures.rs`, the
//! check for effects waiting to act after each action in `effects/update.rs`, and the
//! table from an id to what it does in `effects/abilities.rs` and `effects/items.rs`.

mod abilities;
mod hooks;
mod items;
mod signatures;
mod update;

pub use abilities::FlashFire;
pub use abilities::Unburden;
pub(crate) use abilities::{FLASH_FIRE_CONDITION, FLASH_FIRE_EVENTS, flash_fire_took};
pub(crate) use abilities::{UNBURDEN_CONDITION, UNBURDEN_EVENTS};
pub(crate) use abilities::{suppresses_secondaries, took_side_effects};
pub(crate) use hooks::Hooks;
pub(crate) use items::{
    halves_a_hit, mental_herb_flung_at, white_herb_flung_at, white_herb_queued_check,
};
pub(crate) use signatures::{
    AddedSecondary, AfterBoost, AfterEachBoost, AfterSubDamage, AfterUseItem, AnyHook, BasePower,
    ChangeBoost, Damage, DamagingHit, DisableMove, Eat, EatItem, Eating, End, HitReaction, Hook,
    LockMove, ModifierResult, ModifyAccuracy, ModifyCritRatio, ModifyDamage, ModifyStat,
    PowerSoFar, Residual, TakeItem, Trap, TrapPokemon, TryBoost, TryEatItem, TryHeal, WeatherHook,
};
pub(crate) use update::update;

use std::borrow::Cow;

use crate::battle::Battle;
use crate::porting::Porting;
use crate::{AbilityId, Effect, Handler, ItemId, PokemonId, StepError};

/// The ported effects of a Pokémon, its ability's first, with each one's hooks. Its
/// ability is left out while a move being used ignores it, as Mold Breaker's does
/// (`broken_abilities.rs`), and its item while it ignores it, as with Klutz
/// (`ignored_items.rs`).
pub(crate) fn of(battle: &Battle<'_>, holder: PokemonId) -> Vec<(Effect, Hooks)> {
    held(
        battle,
        holder,
        battle.ability_ignored(holder),
        battle.ignoring_item(holder),
    )
}

/// A Pokémon's ported effects for one event, as [`of`], but with an item it ignores
/// for the events Showdown still runs its handlers in, through `runEvent` and
/// `singleEvent` alike: `Start` and `TakeItem`, as a Mega Stone still can't be taken from
/// a Klutz holder that could Mega Evolve with it.
pub(crate) fn of_for(
    battle: &Battle<'_>,
    holder: PokemonId,
    handler: Handler,
) -> Vec<(Effect, Hooks)> {
    let exempt = matches!(handler, Handler::Start | Handler::TakeItem);
    let item_ignored = !exempt && battle.ignoring_item(holder);
    held(battle, holder, battle.ability_ignored(holder), item_ignored)
}

/// A Pokémon's ported ability and item, with each one's hooks, even while it ignores
/// them: Showdown's `fieldEvent` finds the handlers of the end of the turn this way, and
/// only asks whether each acts as its turn comes, so one ignored as they're found, as
/// in Magic Room's last turn, still acts once the room has ended, and still takes its
/// place in the order ([`still_acts`]).
pub(crate) fn of_even_ignored(battle: &Battle<'_>, holder: PokemonId) -> Vec<(Effect, Hooks)> {
    held(battle, holder, false, false)
}

fn held(
    battle: &Battle<'_>,
    holder: PokemonId,
    ability_ignored: bool,
    item_ignored: bool,
) -> Vec<(Effect, Hooks)> {
    let pokemon = battle.state.pokemon(holder);
    let ability = ability(pokemon.ability())
        .filter(|_| !ability_ignored)
        .map(|hooks| (Effect::Ability(pokemon.ability()), hooks));
    let item = pokemon
        .item()
        .filter(|_| !item_ignored)
        .and_then(|id| item(id).map(|hooks| (Effect::Item(id), hooks)));
    ability.into_iter().chain(item).collect()
}

/// Whether a Pokémon still has an effect, which it may have lost since its turn to act
/// was set, as White Herb is used up.
pub(crate) fn still_has(battle: &Battle<'_>, holder: PokemonId, effect: Effect) -> bool {
    let pokemon = battle.state.pokemon(holder);
    !battle.fainted(holder)
        && match effect {
            Effect::Ability(id) => pokemon.ability() == id,
            Effect::Item(id) => pokemon.item() == Some(id),
            // A status that acts at the end of the turn, as burn does.
            Effect::Condition(id) => pokemon
                .status_condition()
                .is_some_and(|status| crate::conditions::ConditionKind::id(status) == id.as_str()),
            Effect::Move(_) => false,
        }
}

/// Whether a handler of a Pokémon's ability, item or status, found for an event, still
/// runs when its turn in the event comes. Showdown's `runEvent` finds every handler
/// first, then passes one over only if its holder's status has changed since
/// (`effect.effectType === 'Status' && effectHolder.status !== effect.id`), or if the
/// holder ignores an ability or item now (`ignoringAbility`, a move's Mold Breaker on a
/// breakable ability, and `ignoringItem` for every event but `Start`, `SwitchIn` and
/// `TakeItem`), which a Pokémon that isn't active does (`Battle::is_active`), as one off
/// the field or fainted. So an ability's or item's handler still runs after its holder
/// lost it earlier in the same event, as Poison Touch still rolls after Mummy or
/// Wandering Spirit took it away in `DamagingHit`: its own code asks again whatever it
/// needs. And a fainted holder's item still answers `TakeItem`, as a Mega Stone still
/// can't be taken by Magician from the Pokémon it has just knocked out. Showdown has no
/// other check for a fainted holder there, and the engine gathers no `Start` or
/// `SwitchIn` handler through the event runner (`switch_in.rs` skips fainted Pokémon
/// itself, as Showdown's `fieldEvent` does).
pub(crate) fn still_acts(
    battle: &Battle<'_>,
    holder: PokemonId,
    effect: Effect,
    handler: Handler,
) -> bool {
    match effect {
        Effect::Ability(id) => !battle.ability_handler_ignored(holder, id),
        Effect::Item(_) => {
            matches!(
                handler,
                Handler::Start | Handler::SwitchIn | Handler::TakeItem
            ) || !battle.ignoring_item(holder)
        }
        Effect::Condition(_) | Effect::Move(_) => still_has(battle, holder, effect),
    }
}

/// Showdown's sub-order for an ability's or an item's handler, which puts abilities
/// before items when all else is the same.
pub(crate) const fn sub_order(effect: Effect) -> u8 {
    match effect {
        Effect::Item(_) => 8,
        _ => 7,
    }
}

/// Abilities and items that need no hooks: Showdown's code for them can't do anything in
/// Champions, or the engine checks for them in place, where they matter.
const QUIET: &[&str] = &[
    // Abilities.
    "earlybird", // no code: sleep checks for it (conditions/sleep.rs)
    "gluttony",  // only marks its state for pinch berries, which Champions doesn't have
    "levitate",  // no code: being grounded checks for it (grounded.rs)
    // Items.
    "bindingband", // no code: partial trapping checks for it (conditions/partiallytrapped.rs)
    "damprock",    // no code: rain checks for it
    "heatrock",    // no code: sun checks for it
    "icyrock",     // no code: snow checks for it
    "smoothrock",  // no code: sandstorm checks for it
    "terrainextender", // no code: terrains check for it
];

/// What an ability does, or `None` if it isn't ported.
pub(crate) fn ability(id: AbilityId) -> Option<Hooks> {
    abilities::hooks(id.as_str()).or_else(|| quiet(Effect::Ability(id), id.as_str()))
}

/// What an item does, or `None` if it isn't ported.
pub(crate) fn item(id: ItemId) -> Option<Hooks> {
    items::hooks(id.as_str()).or_else(|| quiet(Effect::Item(id), id.as_str()))
}

/// How far the engine has an ability with code in Showdown (`porting.rs`).
pub(crate) fn ability_porting(id: AbilityId) -> Porting {
    porting(abilities::hooks(id.as_str()).is_some(), id.as_str())
}

/// How far the engine has an item with code in Showdown (`porting.rs`).
pub(crate) fn item_porting(id: ItemId) -> Porting {
    porting(items::hooks(id.as_str()).is_some(), id.as_str())
}

fn porting(ported: bool, id: &str) -> Porting {
    if ported {
        Porting::Ported
    } else if QUIET.contains(&id) {
        Porting::Quiet
    } else {
        Porting::Unported
    }
}

/// Nothing, for an effect with nothing to do yet, or `None` if it needs porting.
fn quiet(effect: Effect, id: &str) -> Option<Hooks> {
    (QUIET.contains(&id) || !effect.has_code()).then_some(Hooks::NONE)
}

/// The error for a Pokémon coming in with an ability or item the engine doesn't have.
pub(crate) fn unported(battle: &Battle<'_>, pokemon: PokemonId) -> Option<StepError> {
    let holder = battle.state.pokemon(pokemon);
    if ability(holder.ability()).is_none() {
        let name = &battle.patch.abilities[holder.ability().as_str()].name;
        return Some(StepError::Unported(Cow::Owned(format!("ability: {name}"))));
    }
    let item = holder.item()?;
    item_unported(battle, item)
}

fn item_unported(battle: &Battle<'_>, item: ItemId) -> Option<StepError> {
    if self::item(item).is_some() {
        return None;
    }
    let name = &battle.patch.items[item.as_str()].name;
    Some(StepError::Unported(Cow::Owned(format!("item: {name}"))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conditions::{Burn, Paralysis, Status};
    use crate::{ConditionId, MoveId, Position, Rolls, SideId, Slot, sample_battle};

    #[test]
    fn a_found_handler_still_acts_as_showdown_s_run_event_decides() {
        // Side 1's Snorlax holds Leftovers; side 2's has Mold Breaker.
        let mut state = sample_battle::holding("leftovers");
        let at = |side| {
            state
                .active()
                .into_iter()
                .find(|(position, _)| *position == Position::new(side, Slot::A))
                .unwrap()
                .1
        };
        let (holder, foe) = (at(SideId::P1), at(SideId::P2));
        let ability = |id| AbilityId::new(id).unwrap();
        state
            .pokemon_for_test(foe)
            .set_ability(ability("moldbreaker"));
        let mut battle = Battle::new(&state, Rolls::likeliest(), false);

        // A status's handler runs only while its holder still has that status.
        let burn = Effect::Condition(ConditionId::new("brn").unwrap());
        battle.start_status(holder, Status::Burn(Burn::default()));
        assert!(still_acts(&battle, holder, burn, Handler::Residual));
        battle.start_status(holder, Status::Paralysis(Paralysis::default()));
        assert!(!still_acts(&battle, holder, burn, Handler::Residual));

        // A Mold Breaker move passes over a handler for its breakable ability, whatever
        // ability its holder has now, and runs one for an ability that isn't breakable,
        // even once its holder has a breakable one.
        battle.start_active_move(foe, MoveId::new("bodyslam").unwrap());
        let (sturdy, rough_skin) = (Effect::Ability(ability("sturdy")), ability("roughskin"));
        battle
            .state
            .pokemon_for_test(holder)
            .set_ability(ability("roughskin"));
        assert!(!still_acts(&battle, holder, sturdy, Handler::DamagingHit));
        battle
            .state
            .pokemon_for_test(holder)
            .set_ability(ability("sturdy"));
        let rough_skin = Effect::Ability(rough_skin);
        assert!(still_acts(
            &battle,
            holder,
            rough_skin,
            Handler::DamagingHit
        ));
        // Nor on its own user's.
        assert!(still_acts(&battle, foe, sturdy, Handler::DamagingHit));
        battle.clear_active_move();
        assert!(still_acts(&battle, holder, sturdy, Handler::DamagingHit));

        // A holder that ignores its item, as Klutz's does, still runs the item's handlers
        // for Start, SwitchIn and TakeItem, and no other.
        let leftovers = Effect::Item(ItemId::new("leftovers").unwrap());
        assert!(still_acts(&battle, holder, leftovers, Handler::Residual));
        battle
            .state
            .pokemon_for_test(holder)
            .set_ability(ability("klutz"));
        for handler in [Handler::Start, Handler::SwitchIn, Handler::TakeItem] {
            assert!(
                still_acts(&battle, holder, leftovers, handler),
                "{handler:?}"
            );
        }
        assert!(!still_acts(&battle, holder, leftovers, Handler::Residual));

        // A fainted holder ignores its ability and its item, but its item still answers
        // TakeItem. One still waiting to faint doesn't yet.
        battle
            .state
            .pokemon_for_test(holder)
            .set_ability(ability("roughskin"));
        battle.set_hp(holder, 0);
        battle.queue_faint(holder, None, false);
        assert!(still_acts(
            &battle,
            holder,
            rough_skin,
            Handler::DamagingHit
        ));
        assert!(still_acts(&battle, holder, leftovers, Handler::Residual));
        battle.faint_queue.clear();
        assert!(!still_acts(
            &battle,
            holder,
            rough_skin,
            Handler::DamagingHit
        ));
        assert!(!still_acts(&battle, holder, leftovers, Handler::Residual));
        assert!(still_acts(&battle, holder, leftovers, Handler::TakeItem));
    }

    #[test]
    fn effects_even_ignored_keep_an_item_its_holder_ignores() {
        // Side 1's Snorlax holds Leftovers, and has Klutz: of leaves the item out, and
        // of_even_ignored keeps it, as Showdown's fieldEvent finds it.
        let mut state = sample_battle::holding("leftovers");
        let (_, holder) = state.active()[0];
        let klutz = AbilityId::new("klutz").unwrap();
        state.pokemon_for_test(holder).set_ability(klutz);
        let battle = Battle::new(&state, Rolls::likeliest(), false);
        let leftovers = Effect::Item(ItemId::new("leftovers").unwrap());
        let effects = |found: Vec<(Effect, Hooks)>| -> Vec<Effect> {
            found.into_iter().map(|(effect, _)| effect).collect()
        };
        assert!(!effects(of(&battle, holder)).contains(&leftovers));
        assert!(effects(of_even_ignored(&battle, holder)).contains(&leftovers));
    }

    #[test]
    fn quiet_effects_exist_and_arent_ported_too() {
        for id in QUIET {
            let effect = AbilityId::new(id)
                .map(Effect::Ability)
                .or_else(|| ItemId::new(id).map(Effect::Item))
                .unwrap_or_else(|| panic!("{id} isn't an ability or item"));
            assert!(
                effect.has_code(),
                "{id} has no code, so it needn't be listed"
            );
            assert!(abilities::hooks(id).is_none() && items::hooks(id).is_none());
        }
    }
}
