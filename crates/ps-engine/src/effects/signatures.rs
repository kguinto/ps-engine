//! The type of each moment's hook in the hook table ([`Hooks`]): the function an effect
//! gives for it and, where Showdown sorts its handlers, the struct that carries the
//! priority or order with it.
//!
//! These are the shapes shared by several kinds of effect, or not yet owned by the code
//! that runs their moment. A moment whose runner has a file of its own often keeps its
//! hook's type there instead, as `after_move.rs` and `try_hit.rs` do, and [`Hooks`] names
//! it by that path.

use ps_data::SecondaryEffect;

#[cfg(doc)]
use super::Hooks;
use crate::arithmetic::Modifier;
use crate::battle::Battle;
use crate::conditions::Weather;
use crate::damage::{Hit, Landed};
use crate::hp_loss::DamageCause;
use crate::moves::Usable;
use crate::stat_changes::Attempt;
use crate::trace::Bearer;
use crate::{ItemId, PokemonId, StepError};

/// What an effect does at a moment, and its priority there: higher goes first.
#[derive(Clone, Copy)]
pub(crate) struct Hook {
    pub priority: i8,
    pub run: fn(&mut Battle<'_>, PokemonId) -> Result<(), StepError>,
}

/// What an effect does at a moment about someone else, and its priority there: higher
/// goes first. Called with its holder and the Pokémon the moment is about, as the user
/// of the move for `onAnyAfterMove`: Showdown's `event.target`, which some effects use
/// as the cause of what they do (`effects/items/mirrorherb.rs`).
#[derive(Clone, Copy)]
pub(crate) struct AnyHook {
    pub priority: i8,
    pub run: fn(&mut Battle<'_>, PokemonId, PokemonId) -> Result<(), StepError>,
}

/// How an effect changes a move's accuracy, and its priority: higher goes first.
#[derive(Clone, Copy)]
pub(crate) struct ModifyAccuracy {
    /// Showdown's `onModifyAccuracyPriority` or `onSourceModifyAccuracyPriority`.
    pub priority: i8,
    /// The multiplier, if it changes anything, given the holder, the move and its target.
    pub run: fn(&Battle<'_>, Bearer, &Usable, PokemonId) -> ModifierResult,
}

/// The multiplier a handler in a calculation gives, if it changes anything.
pub(crate) type ModifierResult = Result<Option<Modifier>, StepError>;

/// How an effect changes the damage of a hit, and its priority: higher goes first. It
/// can do something else as it does, as a berry is eaten, so it can change the battle.
#[derive(Clone, Copy)]
pub(crate) struct ModifyDamage {
    /// Showdown's `onModifyDamagePriority`, `onSourceModifyDamagePriority` or
    /// `onAnyModifyDamagePriority`.
    pub priority: i8,
    /// The multiplier, if it changes anything, given its holder, the hit and what the
    /// calculation has found of it.
    pub run: fn(&mut Battle<'_>, Bearer, &Hit<'_>, Landed) -> ModifierResult,
}

/// How an effect changes its holder's critical-hit stage, given and returned.
pub(crate) type ModifyCritRatio = fn(&Battle<'_>, PokemonId, &Hit<'_>, u8) -> u8;

/// The side effect an effect adds to its holder's move, if any, given what's left of the
/// move's own.
pub(crate) type AddedSecondary =
    fn(&Battle<'_>, PokemonId, &Usable, &[&SecondaryEffect]) -> Option<SecondaryEffect>;

/// How an effect changes damage its holder is about to take, and its priority: higher
/// goes first.
#[derive(Clone, Copy)]
pub(crate) struct Damage {
    /// Showdown's `onDamagePriority`.
    pub priority: i8,
    /// The damage it lets through, given the damage, what deals it and who, if anyone
    /// is named as its source, or `None` to let none through, as Rock Head does for
    /// recoil. It can return an error, as Focus Sash can when it's used up.
    pub run: DamageRun,
}

/// A [`Damage`] hook's function.
pub(crate) type DamageRun = fn(
    &mut Battle<'_>,
    PokemonId,
    u32,
    DamageCause,
    Option<PokemonId>,
) -> Result<Option<u32>, StepError>;

/// What an effect does once its holder's stats have been changed, or asked to, called
/// with the holder and the change as made, each stat's change capped and after the
/// effects that could alter it. None of the handlers ported has a priority.
pub(crate) type AfterBoost =
    fn(&mut Battle<'_>, PokemonId, &crate::stat_changes::Attempt) -> Result<(), StepError>;

/// What an effect does to a change to its holder's stats before it's capped, called with
/// the holder and the change, each stat's as asked. None of the handlers in Champions
/// has a priority.
pub(crate) type ChangeBoost = fn(&mut Battle<'_>, PokemonId, &mut Attempt) -> Result<(), StepError>;

/// What an effect does once one of its holder's stats has changed, called with the
/// holder, the change as a whole, and the one stat that moved, with how far. None of the
/// handlers in Champions has a priority.
pub(crate) type AfterEachBoost = fn(
    &mut Battle<'_>,
    PokemonId,
    &crate::stat_changes::Attempt,
    (crate::BoostStat, i8),
) -> Result<(), StepError>;

/// What an effect does once a move has hit its holder, called with the holder and the
/// hit, and whether it was a critical hit. None of the handlers in Champions has a
/// priority.
pub(crate) type HitReaction =
    fn(&mut Battle<'_>, PokemonId, &Hit<'_>, bool) -> Result<(), StepError>;

/// What an effect does to a change to its holder's stats before it's made, and its
/// priority: higher goes first.
#[derive(Clone, Copy)]
pub(crate) struct TryBoost {
    /// Showdown's `onTryBoostPriority`.
    pub priority: i8,
    pub run: fn(&mut Battle<'_>, PokemonId, &mut Attempt) -> Result<(), StepError>,
}

/// What an effect disables of a Pokémon's moves as the turn starts, called with the
/// effect's holder and the Pokémon whose moves are checked. Showdown gives no
/// `DisableMove` handler a priority, so every one has 0.
pub(crate) type DisableMove = fn(
    &mut Battle<'_>,
    Bearer,
    PokemonId,
    &mut crate::disable_move::DisabledMoves,
) -> Result<(), StepError>;

/// Whether an effect traps a Pokémon as the turn starts, or might, called with the
/// effect's holder and the Pokémon worked out for.
pub(crate) type TrapPokemon = fn(&Battle<'_>, Bearer, PokemonId, &mut crate::trap_pokemon::Traps);

/// A Pokémon's own effect's handler for whether it's trapped as the turn starts, or
/// might be, and its priority: higher goes first. Only Shed Shell's has one, -10, so it
/// comes after every other. No foe's handler has one.
#[derive(Clone, Copy)]
pub(crate) struct Trap {
    /// Showdown's `onTrapPokemonPriority` or `onMaybeTrapPokemonPriority`.
    pub priority: i8,
    pub run: TrapPokemon,
}

/// What an effect locks a Pokémon into, if anything, called with the Pokémon whose lock
/// is asked. Showdown gives no `LockMove` handler a priority, so none has one here.
pub(crate) type LockMove = fn(&crate::BattleState, PokemonId) -> Option<crate::Locked>;

/// What an effect does once its holder or an ally has lost its item, and its priority:
/// higher goes first.
#[derive(Clone, Copy)]
pub(crate) struct AfterUseItem {
    /// Showdown's `onAllyAfterUseItemPriority`, which no effect in Champions sets.
    pub priority: i8,
    /// Called with the holder and the Pokémon that lost its item.
    pub run: fn(&mut Battle<'_>, PokemonId, PokemonId) -> Result<(), StepError>,
}

/// Whether an effect lets a Pokémon eat its berry, and its priority: higher goes first.
#[derive(Clone, Copy)]
pub(crate) struct TryEatItem {
    /// Showdown's `onTryEatItemPriority`.
    pub priority: i8,
    /// Called with the effect's holder, the Pokémon about to eat and the berry. `false`
    /// stops the berry being eaten, and the event.
    pub run: fn(&mut Battle<'_>, Bearer, PokemonId, ItemId) -> Result<bool, StepError>,
}

/// What an effect does once its holder has eaten a berry, called with the holder, the
/// berry and how it came to eat it.
pub(crate) type EatItem = fn(&mut Battle<'_>, PokemonId, ItemId, Eating) -> Result<(), StepError>;

/// How a Pokémon came to eat a berry, for the effects that react (`EatItem`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Eating {
    /// Who Showdown names as the source of the eating, which a heal then names with
    /// `[of]` if it isn't the eater: the eater itself, as a berry is eaten in its own
    /// time, the attacker for a berry that halves its hit, and the Pokémon a move's event
    /// is at for one a move makes it eat (`moves/teatime.rs`). The eater where Showdown
    /// has none, as Cud Chew's second helping.
    pub source: PokemonId,
    /// Whether the eater took the berry from another, as Bug Bite and Pluck do.
    pub stolen: bool,
}

/// What an ability does as it ends, called with its holder and why it ends
/// (`ability_end.rs`). It can fail, as Cloud Nine's, after which everyone reacts to the
/// weather.
pub(crate) type End =
    fn(&mut Battle<'_>, PokemonId, crate::ability_end::Ending) -> Result<(), StepError>;

/// What a berry does as it's eaten, called with the Pokémon eating it, the berry, which
/// it may not hold, and how it came to eat it.
pub(crate) type Eat = fn(&mut Battle<'_>, PokemonId, ItemId, Eating) -> Result<(), StepError>;

/// Whether an effect lets an item be taken, called with the item, the Pokémon it's taken
/// from or, for the item's own handler as it's given, the Pokémon getting it, and the
/// Pokémon taking it.
pub(crate) type TakeItem =
    fn(&mut Battle<'_>, ItemId, PokemonId, PokemonId) -> Result<bool, StepError>;

/// How an effect changes how much its holder is about to be healed, and its priority:
/// higher goes first.
#[derive(Clone, Copy)]
pub(crate) struct TryHeal {
    /// Showdown's `onTryHealPriority`.
    pub priority: i8,
    /// How it changes the amount, if it does, called with the holder and the healing.
    pub run: fn(
        &mut Battle<'_>,
        PokemonId,
        &crate::try_heal::Healing,
    ) -> Result<Option<crate::try_heal::HealChange>, StepError>,
}

/// What an effect does once a move has hit its holder's substitute, called with the
/// holder.
pub(crate) type AfterSubDamage = fn(&mut Battle<'_>, PokemonId) -> Result<(), StepError>;

/// How an effect reacts to the weather, called with its holder and the weather.
pub(crate) type WeatherHook = fn(&mut Battle<'_>, PokemonId, Weather) -> Result<(), StepError>;

/// What an effect does once an attack has hurt its holder, and when.
#[derive(Clone, Copy)]
pub(crate) struct DamagingHit {
    /// Showdown's `onDamagingHitOrder`: lower goes first, and none goes last.
    pub order: Option<u8>,
    /// Called with the holder, the hit and the HP it took, which may be 0.
    pub run: fn(&mut Battle<'_>, PokemonId, &Hit<'_>, u32) -> Result<(), StepError>,
}

/// How an effect changes one of the numbers of an attack: a stat or the power. Its
/// priority: higher goes first.
#[derive(Clone, Copy)]
pub(crate) struct ModifyStat {
    pub priority: i8,
    /// The multiplier, if it changes anything, for a hit its holder gives or takes.
    pub run: fn(&Battle<'_>, PokemonId, &Hit<'_>) -> ModifierResult,
}

/// How an effect changes the power of an attack, and its priority: higher goes first.
#[derive(Clone, Copy)]
pub(crate) struct BasePower {
    /// Showdown's `onBasePowerPriority`, or `onAnyBasePowerPriority`.
    pub priority: i8,
    /// The multiplier, if it changes anything, for a hit by the attacker, called with
    /// the holder, the hit and the power so far, which Technician needs. It may mark
    /// the move being used, as Fairy Aura does.
    pub run: fn(&mut Battle<'_>, Bearer, &Hit<'_>, PowerSoFar) -> ModifierResult,
}

/// The power of an attack as a `BasePower` handler finds it: what it started from and
/// the multiplier the handlers before made together, Showdown's `this.event.modifier`.
#[derive(Clone, Copy)]
pub(crate) struct PowerSoFar {
    /// The power before any handler, from the move's data or its own code.
    pub base: u32,
    /// The handlers' multipliers so far, chained.
    pub modifier: Modifier,
}

impl PowerSoFar {
    /// The power as the multiplier so far would leave it, as Showdown's
    /// `this.modify(basePower, this.event.modifier)`.
    pub(crate) fn power(self) -> u32 {
        self.modifier.apply(self.base)
    }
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
