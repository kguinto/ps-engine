//! What abilities and items do, as far as the engine has them, and which it hasn't
//! ported yet.
//!
//! Each ported effect is a constant in a file of its own under `effects/`, listing the
//! moments it acts at, each with Showdown's priority or order: when its holder comes in
//! (Showdown's `onStart`), when anyone does (`onAnySwitchIn`), after anyone's move
//! (`onAnyAfterMove`), when Showdown checks for effects waiting to act after each action
//! (`onUpdate`), at the end of the turn (`onResidual`), as the weather makes everyone
//! react to it (`onWeather`), as its holder or anyone attacks (`onBasePower`,
//! `onAnyBasePower`), as its holder attacks or is attacked (`onModifyAtk`,
//! `onModifySpA`, and `onSourceModifyAtk` and `onSourceModifySpA` for the attacker's
//! stat), as its Defense is used in an attack (`onModifyDef`), once an attack has hurt
//! it (`onDamagingHit`), before its stats change (`onTryBoost`) and before a move forces
//! it out (`onDragOut`). Some act only in a calculation, such as Choice Scarf on Speed or
//! Prankster on priority, and have no moments: their files say where the calculation is.
//!
//! An ability or item that Showdown has code for (`effects_with_code.rs`) and that isn't
//! listed here is unported: a battle stops with an error naming it as soon as a Pokémon
//! holding it comes in, rather than going on without it. [`QUIET`] lists those that need
//! nothing yet: their code in Showdown can't do anything in the battles the engine can
//! play, which have only some attacks, and no status but paralysis. Each was checked
//! against Showdown's code. As the engine plays more, they have to be ported or checked
//! again.

mod abilities;
mod items;

pub(crate) use abilities::drops_side_effects;

use std::borrow::Cow;

use crate::battle::Battle;
use crate::conditions::Weather;
use crate::damage::Hit;
use crate::modifier::Modifier;
use crate::speed::{self, Precedence, Ranked};
use crate::stat_changes::Attempt;
use crate::trace::Holding;
use crate::{AbilityId, Effect, Handler, ItemId, PokemonId, Question, RollId, StepError};

/// What an effect does at a moment, and its priority there: higher goes first.
#[derive(Clone, Copy)]
pub(crate) struct Hook {
    pub priority: i8,
    pub run: fn(&mut Battle<'_>, PokemonId) -> Result<(), StepError>,
}

/// The moments an effect acts at, each called with its holder.
#[derive(Clone, Copy)]
pub(crate) struct Hooks {
    /// Its holder comes onto the field: Showdown's `onStart`, run during `SwitchIn`.
    pub switch_in: Option<Hook>,
    /// Anyone comes onto the field: Showdown's `onAnySwitchIn`.
    pub any_switch_in: Option<Hook>,
    /// Anyone has used a move: Showdown's `onAnyAfterMove`.
    pub any_after_move: Option<Hook>,
    /// A check for effects waiting to act, after each action: Showdown's `onUpdate`.
    pub update: Option<Hook>,
    /// The end of the turn: Showdown's `onResidual`, with its order there.
    pub residual: Option<Residual>,
    /// Its holder attacks with a physical move: Showdown's `onModifyAtk`, which changes
    /// the attacking stat. Body Press asks it too (`damage.rs`).
    pub modify_atk: Option<ModifyStat>,
    /// Its holder attacks with a special move: Showdown's `onModifySpA`.
    pub modify_spa: Option<ModifyStat>,
    /// Its holder is hit by a physical move: Showdown's `onSourceModifyAtk`, which
    /// changes the attacker's stat, as Thick Fat does.
    pub source_modify_atk: Option<ModifyStat>,
    /// Its holder is hit by a special move: Showdown's `onSourceModifySpA`.
    pub source_modify_spa: Option<ModifyStat>,
    /// Its holder is hit by an attack that uses its Defense: Showdown's `onModifyDef`.
    /// Body Press attacks with its user's Defense, but asks `onModifyAtk` (`damage.rs`).
    pub modify_defense: Option<ModifyStat>,
    /// Its holder uses an attack: Showdown's `onBasePower`, which changes its power.
    pub base_power: Option<BasePower>,
    /// Anyone uses an attack: Showdown's `onAnyBasePower`, as Fairy Aura has.
    pub any_base_power: Option<BasePower>,
    /// The weather makes everyone on the field react to it at the end of the turn:
    /// Showdown's `onWeather`, called with the holder and the weather
    /// (`conditions/weather.rs`).
    pub weather: Option<WeatherHook>,
    /// Its holder was hurt by an attack: Showdown's `onDamagingHit`. Called with the
    /// holder and the hit.
    pub damaging_hit: Option<DamagingHit>,
    /// Its holder's stats are about to change: Showdown's `onTryBoost`, which can change
    /// what changes (`stat_changes.rs`).
    pub try_boost: Option<TryBoost>,
    /// A move is about to force its holder out: Showdown's `onDragOut`. It says whether
    /// its holder may be forced out. Every effect in Champions with one has the same
    /// priority, and only one of them, an ability, can be on a Pokémon at once.
    pub drag_out: Option<fn(&mut Battle<'_>, PokemonId) -> bool>,
}

/// What an effect does to a change to its holder's stats before it's made, and its
/// priority: higher goes first.
#[derive(Clone, Copy)]
pub(crate) struct TryBoost {
    /// Showdown's `onTryBoostPriority`.
    pub priority: i8,
    pub run: fn(&mut Battle<'_>, PokemonId, &mut Attempt),
}

/// How an effect reacts to the weather, called with its holder and the weather.
pub(crate) type WeatherHook = fn(&mut Battle<'_>, PokemonId, Weather) -> Result<(), StepError>;

/// What an effect does once an attack has hurt its holder, called with the holder and
/// the hit.
pub(crate) type DamagingHit = fn(&mut Battle<'_>, PokemonId, &Hit<'_>) -> Result<(), StepError>;

/// How an effect changes one of its holder's stats in an attack, and its priority:
/// higher goes first.
#[derive(Clone, Copy)]
pub(crate) struct ModifyStat {
    pub priority: i8,
    /// The multiplier, if it changes anything, for a hit its holder gives or takes.
    pub run: fn(&Battle<'_>, PokemonId, &Hit<'_>) -> Option<Modifier>,
}

/// How an effect changes the power of an attack, and its priority: higher goes first.
#[derive(Clone, Copy)]
pub(crate) struct BasePower {
    /// Showdown's `onBasePowerPriority`, or `onAnyBasePowerPriority`.
    pub priority: i8,
    /// The multiplier, if it changes anything, for a hit by the attacker, called with
    /// the holder, the hit and the multiplier the effects before it made together,
    /// which Technician needs.
    pub run: fn(&Battle<'_>, PokemonId, &Hit<'_>, Modifier) -> Option<Modifier>,
}

/// What an effect does at the end of the turn, and when. Lower orders go first.
#[derive(Clone, Copy)]
pub(crate) struct Residual {
    /// Showdown's `onResidualOrder`.
    pub order: u8,
    /// Showdown's `onResidualSubOrder`, or the default for the kind of effect: 7 for an
    /// ability and 8 for an item.
    pub sub_order: u8,
    pub run: fn(&mut Battle<'_>, PokemonId) -> Result<(), StepError>,
}

impl Hooks {
    /// Nothing at all.
    pub const NONE: Self = Self {
        switch_in: None,
        any_switch_in: None,
        any_after_move: None,
        update: None,
        residual: None,
        modify_atk: None,
        modify_spa: None,
        source_modify_atk: None,
        source_modify_spa: None,
        modify_defense: None,
        base_power: None,
        any_base_power: None,
        weather: None,
        damaging_hit: None,
        try_boost: None,
        drag_out: None,
    };
}

/// The ported effects of a Pokémon, its ability's first, with each one's hooks.
pub(crate) fn of(battle: &Battle<'_>, holder: PokemonId) -> Vec<(Effect, Hooks)> {
    let pokemon = battle.state.pokemon(holder);
    let ability =
        ability(pokemon.ability()).map(|hooks| (Effect::Ability(pokemon.ability()), hooks));
    let item = pokemon
        .item()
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
            Effect::Move(_) | Effect::Condition(_) => false,
        }
}

/// Runs the effects that act after anyone's move: Showdown's `AfterMove` event. They go
/// by priority, then recorded speed, abilities before items, with ties settled by the
/// roll `name`.
pub(crate) fn after_move(battle: &mut Battle<'_>, name: RollId) -> Result<(), StepError> {
    run_on_field(battle, name, Handler::AnyAfterMove, |hooks| {
        hooks.any_after_move
    })
}

/// Runs the effects waiting to act: Showdown's `Update`, which it runs on everyone on the
/// field after each action. They go as in [`after_move`].
pub(crate) fn update(battle: &mut Battle<'_>, name: RollId) -> Result<(), StepError> {
    run_on_field(battle, name, Handler::Update, |hooks| hooks.update)
}

/// Showdown's sub-order for an ability's or an item's handler, which puts abilities
/// before items when all else is the same.
pub(crate) const fn sub_order(effect: Effect) -> u8 {
    match effect {
        Effect::Item(_) => 8,
        _ => 7,
    }
}

impl Battle<'_> {
    /// Showdown's check for effects waiting to act (`Update`), made after each action
    /// and at set points in a turn: a moment, counted whether or not anything acts, then
    /// the effects that act at it.
    pub(crate) fn check_waiting(&mut self) -> Result<(), StepError> {
        let name = self.count_moment(Question::EffectOrder);
        update(self, name)
    }
}

/// Runs one hook of everyone on the field, by priority, then recorded speed, abilities
/// before items, with ties settled by the roll `name`.
fn run_on_field(
    battle: &mut Battle<'_>,
    name: RollId,
    handler: Handler,
    which: fn(&Hooks) -> Option<Hook>,
) -> Result<(), StepError> {
    let mut waiting = Vec::new();
    for (position, holder) in battle.state.active() {
        if battle.fainted(holder) {
            continue;
        }
        for (effect, hooks) in of(battle, holder) {
            if let Some(hook) = which(&hooks) {
                let speed = battle.state.pokemon(holder).recorded_speed();
                let precedence = Precedence::speed(speed)
                    .priority(hook.priority)
                    .sub_order(sub_order(effect));
                waiting.push((precedence, position, holder, effect, hook));
            }
        }
    }
    waiting.sort_by_key(|w| (w.0, w.1));
    let ranked: Vec<Ranked> = waiting
        .iter()
        .map(|w| Ranked::new(w.0, w.1).of(w.3))
        .collect();
    // Showdown runs `Update` on everyone on the field, sorted by recorded speed, so it
    // meets a tie between them even where nothing that acts is tied, and nothing is
    // rolled.
    if handler == Handler::Update && !speed::has_tie(&ranked) {
        battle.trace_field_ties(name);
    }
    if waiting.is_empty() {
        return Ok(());
    }
    let order = battle.speed_sort(ranked, name)?;
    // A holder with two effects is in the order twice: each time, its next one acts.
    let mut done = vec![false; waiting.len()];
    for position in order {
        let next = (0..waiting.len()).find(|&i| !done[i] && waiting[i].1 == position);
        let Some(i) = next else { continue };
        done[i] = true;
        let (_, _, holder, effect, hook) = waiting[i];
        if still_has(battle, holder, effect) {
            battle.trace_handler(effect, Holding::Pokemon(holder), handler);
            (hook.run)(battle, holder)?;
        }
    }
    Ok(())
}

/// Abilities and items whose code in Showdown can't do anything in the battles the
/// engine can play: it's only for things that can't happen yet, such as a side effect, or
/// a status a Pokémon can't have yet. Where it can matter, the engine checks for it.
const QUIET: [&str; 15] = [
    // Abilities.
    "earlybird",  // no code: sleep checks for it
    "immunity",   // only cures or prevents poison, which side effects check for (side_effects.rs)
    "levitate",   // no code: being grounded checks for it (grounded.rs)
    "lightmetal", // only changes weight
    "noguard",    // only changes accuracy and whether a move can hit (use_move.rs)
    "sandveil", // only changes accuracy, and stops sandstorm's damage (use_move.rs, end_of_turn.rs)
    "shielddust", // only stops moves' side effects, which they check for (side_effects.rs)
    // Items.
    "abomasite",   // a Mega Stone: only stops it being taken, and nothing takes items yet
    "aggronite",   // a Mega Stone: only stops it being taken, and nothing takes items yet
    "damprock",    // no code: rain checks for it
    "heatrock",    // no code: sun checks for it
    "icyrock",     // no code: snow checks for it
    "sitrusberry", // only acts at half HP or less: the engine stops where it would (field_countdown.rs, attack.rs)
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
