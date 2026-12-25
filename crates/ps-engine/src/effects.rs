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

mod abilities;
mod items;

pub use abilities::FlashFire;
pub(crate) use abilities::drops_side_effects;
pub(crate) use abilities::{FLASH_FIRE_CONDITION, FLASH_FIRE_EVENTS, flash_fire_took};
pub(crate) use items::halves_a_hit;

use std::borrow::Cow;

use ps_data::SecondaryEffect;

use crate::arithmetic::Modifier;
use crate::battle::Battle;
use crate::conditions::Weather;
use crate::damage::{Hit, Landed};
use crate::hp_loss::DamageCause;
use crate::moves::Usable;
use crate::porting::Porting;
use crate::speed::{self, Precedence, Ranked};
use crate::stat_changes::Attempt;
use crate::status_guards::Guard;
use crate::trace::Bearer;
use crate::{AbilityId, Effect, Handler, ItemId, PokemonId, Question, RollId, StepError, TypeName};

/// What an effect does at a moment, and its priority there: higher goes first.
#[derive(Clone, Copy)]
pub(crate) struct Hook {
    pub priority: i8,
    pub run: fn(&mut Battle<'_>, PokemonId) -> Result<(), StepError>,
}

/// The moments an effect acts at, each called with its holder. The hooks that a slot's,
/// a side's or the field's condition answers through the event runner
/// (`event_runner.rs`), so far [`BasePower`], [`ModifyDamage`] and [`ModifyAccuracy`], are
/// called with a [`Bearer`], which is a Pokémon for an ability, an item or a Pokémon's
/// condition; the rest with the Pokémon, so only an ability's, an item's or a Pokémon's
/// condition's table may set them: a runner event that reads one of those from another
/// kind of table has to give it a `Bearer` first.
#[derive(Clone, Copy)]
pub(crate) struct Hooks {
    /// Its holder comes onto the field: Showdown's `onStart`, run during `SwitchIn`.
    pub switch_in: Option<Hook>,
    /// Its ability ends as its holder faints or takes another ability: Showdown's `onEnd`
    /// for an ability, run alone (`ability_end.rs`).
    pub end: Option<End>,
    /// Anyone comes onto the field: Showdown's `onAnySwitchIn`.
    pub any_switch_in: Option<Hook>,
    /// Anyone has used a move: Showdown's `onAnyAfterMove`, run by the event runner
    /// (`after_move.rs`).
    pub any_after_move: Option<Hook>,
    /// Anyone has just Mega Evolved: Showdown's `onAnyAfterMega`, as White Herb checks
    /// again (`mega.rs`).
    pub any_after_mega: Option<Hook>,
    /// Its holder, or for a move its user, has used a move: Showdown's `onAfterMove`,
    /// run by the event runner (`after_move.rs`), called with the user and the move.
    pub after_move: Option<crate::after_move::AfterMove>,
    /// Its holder's move was stopped before it was used: Showdown's `onMoveAborted`, run
    /// by the event runner (`move_aborted.rs`). Called with a [`Bearer`].
    pub move_aborted: Option<crate::move_aborted::MoveAborted>,
    /// Its holder is about to use a move, once the log says it was used: Showdown's
    /// `onTryMove`, run by the event runner (`try_move.rs`), which may stop it. Called
    /// with a [`Bearer`]. A move's own `onTryMove` is in its attack hooks instead
    /// (`moves.rs`).
    pub try_move: Option<crate::try_move::TryMove>,
    /// Anyone is about to use a move, once the log says it was used: Showdown's
    /// `onAnyTryMove`, as Damp has, run by the event runner (`try_move.rs`).
    pub any_try_move: Option<crate::try_move::TryMove>,
    /// A move is aimed at its holder, once the log says it was used: Showdown's
    /// `onDeductPP`, run by the event runner (`pp.rs`), which may take more PP.
    pub deduct_pp: Option<crate::pp::DeductPp>,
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
    /// Its holder or an ally uses an attack: Showdown's `onAllyBasePower`, as Steely
    /// Spirit has (`damage/base_power.rs`).
    pub ally_base_power: Option<BasePower>,
    /// Its holder attacks, and the same-type bonus is worked out: Showdown's
    /// `onModifySTAB`, as Adaptability has (`damage/stab.rs`).
    pub modify_stab: Option<crate::damage::ModifyStab>,
    /// The weather makes everyone on the field react to it at the end of the turn:
    /// Showdown's `onWeather`, called with the holder and the weather
    /// (`conditions/weather.rs`).
    pub weather: Option<WeatherHook>,
    /// Its holder was hurt by an attack: Showdown's `onDamagingHit`, run by the event
    /// runner (`one_hit.rs`). Called with the holder, the hit and the HP it took.
    pub damaging_hit: Option<DamagingHit>,
    /// An attack by its holder hurt a target: Showdown's `onSourceDamagingHit`, run in
    /// the same event as [`Hooks::damaging_hit`] (`one_hit.rs`). Called with the holder,
    /// the hit and the HP it took.
    pub source_damaging_hit: Option<DamagingHit>,
    /// Its holder's stats are about to change: Showdown's `onTryBoost`, which can change
    /// what changes (`stat_changes.rs`).
    pub try_boost: Option<TryBoost>,
    /// Its holder's stats have just been changed, or asked to: Showdown's
    /// `onAfterBoost` (`stat_changes.rs`).
    pub after_boost: Option<AfterBoost>,
    /// Its holder's stats are about to change, before the change is capped: Showdown's
    /// `onChangeBoost`, which can turn or double it, as Contrary and Simple do
    /// (`stat_changes.rs`).
    pub change_boost: Option<ChangeBoost>,
    /// One of its holder's stats has just changed: Showdown's `onAfterEachBoost`, run
    /// for each stat that moved (`stat_changes.rs`), as Defiant reacts to a drop.
    pub after_each_boost: Option<AfterEachBoost>,
    /// The stat stages a calculation uses are worked out for anyone: Showdown's
    /// `onAnyModifyBoost`, as Unaware has (`modify_boost.rs`).
    pub any_modify_boost: Option<crate::modify_boost::AnyModifyBoost>,
    /// A move has hit its holder, after the move's own `onHit`: Showdown's `onHit` for
    /// an ability, item or condition, run by the event runner (`one_hit.rs`), as Anger
    /// Point reacts to a critical hit.
    pub hit: Option<HitReaction>,
    /// Its holder is hit by an attack that uses its Special Defense: Showdown's
    /// `onModifySpD`.
    pub modify_special_defense: Option<ModifyStat>,
    /// Its holder attacks: Showdown's `onModifyCritRatio`, which changes the critical-hit
    /// stage, given and returned.
    pub modify_crit_ratio: Option<ModifyCritRatio>,
    /// Its holder is about to take a critical hit: Showdown's `onCriticalHit`, which can
    /// make it an ordinary hit (`damage/crit.rs`).
    pub critical_hit: Option<crate::damage::CriticalHit>,
    /// Its holder has just flinched, after its `cant` line: Showdown's `onFlinch`, run by
    /// the event runner (`conditions/flinch.rs`).
    pub flinch: Option<Hook>,
    /// A move's effectiveness against one of its holder's types is worked out: Showdown's
    /// `onEffectiveness`, which can change it (`damage/effectiveness.rs`).
    pub effectiveness: Option<crate::damage::Effectiveness>,
    /// A move with an accuracy is aimed at its holder, or anyone for the field's:
    /// Showdown's `onModifyAccuracy`, run by the event runner (`accuracy.rs`). Called with a
    /// [`Bearer`].
    pub modify_accuracy: Option<ModifyAccuracy>,
    /// Its holder uses a move with an accuracy: Showdown's `onSourceModifyAccuracy`, run by
    /// the event runner (`accuracy.rs`). Called with a [`Bearer`].
    pub source_modify_accuracy: Option<ModifyAccuracy>,
    /// Its holder attacks: Showdown's `onModifyDamage`, the final change to damage.
    pub modify_damage: Option<ModifyDamage>,
    /// Its holder is attacked: Showdown's `onSourceModifyDamage`, the final change to
    /// damage.
    pub source_modify_damage: Option<ModifyDamage>,
    /// Anyone is attacked: Showdown's `onAnyModifyDamage`, the final change to damage,
    /// as Friend Guard has.
    pub any_modify_damage: Option<ModifyDamage>,
    /// Its holder is about to hit a target with a move, before the damage is worked
    /// out: Showdown's `onSourceTryPrimaryHit`, run by the event runner
    /// (`try_primary_hit.rs`).
    pub source_try_primary_hit: Option<crate::try_primary_hit::TryPrimaryHit>,
    /// A move is about to hit its holder, before the damage is worked out: Showdown's
    /// `onTryPrimaryHit`, run by the event runner (`try_primary_hit.rs`), as a
    /// substitute takes the hit instead.
    pub try_primary_hit: Option<crate::try_primary_hit::TryPrimaryHit>,
    /// Its holder is about to lose HP: Showdown's `onDamage`, which can change how much
    /// (`hp_loss.rs`).
    pub damage: Option<Damage>,
    /// Anyone is about to lose HP: Showdown's `onAnyDamage`, which can stop it, as Damp
    /// stops Aftermath's (`hp_loss.rs`). Called with the Pokémon losing HP.
    pub any_damage: Option<Damage>,
    /// Its holder has used an attack that reached a target: Showdown's
    /// `onAfterMoveSecondarySelf`, run by the event runner (`after_move_secondary_self.rs`).
    /// A move's own runs alone first.
    pub after_move_secondary_self: Option<crate::after_move_secondary_self::AfterMoveSecondarySelf>,
    /// An attack that reached its holder is done: Showdown's `onAfterMoveSecondary`, run
    /// by the event runner (`after_move_secondary.rs`), as freeze thaws after Scald.
    pub after_move_secondary: Option<crate::after_move_secondary::AfterMoveSecondary>,
    /// Its holder's attack has side effects worked out: Showdown's `onModifyMove`, for
    /// an effect that adds one, as King's Rock does (`side_effects.rs`).
    pub added_secondary: Option<AddedSecondary>,
    /// Its holder's moves are checked for being disabled as the turn starts: Showdown's
    /// `onDisableMove`, run by the event runner (`disable_move.rs`). Called with a
    /// [`Bearer`], as a field's condition answers it too.
    pub disable_move: Option<DisableMove>,
    /// A foe's moves are checked for being disabled as the turn starts: Showdown's
    /// `onFoeDisableMove`, as Imprison has (`disable_move.rs`).
    pub foe_disable_move: Option<DisableMove>,
    /// Whether its holder can switch out is worked out as the turn starts: Showdown's
    /// `onTrapPokemon`, run by the event runner (`trap_pokemon.rs`).
    pub trap_pokemon: Option<TrapPokemon>,
    /// Whether a foe can switch out is worked out as the turn starts: Showdown's
    /// `onFoeTrapPokemon`, as Shadow Tag has (`trap_pokemon.rs`).
    pub foe_trap_pokemon: Option<TrapPokemon>,
    /// Whether a foe might be trapped, as its player is told, is worked out as the turn
    /// starts: Showdown's `onFoeMaybeTrapPokemon`, as Shadow Tag has (`trap_pokemon.rs`).
    /// No ported effect has an `onMaybeTrapPokemon` of its own.
    pub foe_maybe_trap_pokemon: Option<TrapPokemon>,
    /// What its holder is locked into, asked as the turn's choices are made and as a move
    /// is used: Showdown's `onLockMove`, run by the event runner (`options/lock.rs`).
    pub lock_move: Option<LockMove>,
    /// A move is about to force its holder out: Showdown's `onDragOut`, run by the event
    /// runner (`drag.rs`). It says whether its holder may be forced out.
    pub drag_out: Option<crate::drag::DragOut>,
    /// A move is about to hit its holder, or a Pokémon on its side or on the field:
    /// Showdown's `onTryHit`, before type immunity, run by the event runner
    /// (`try_hit.rs`).
    pub try_hit: Option<crate::try_hit::TryHit>,
    /// The stats of its holder or a Pokémon beside it are about to change: Showdown's
    /// `onAllyTryBoost`. Called with the holder; the attempt names whose stats change.
    pub ally_try_boost: Option<TryBoost>,
    /// Anyone uses a move of this type aimed at one Pokémon: Showdown's
    /// `onAnyRedirectTarget`, which draws the move to its holder if it could have been
    /// aimed there (`targets.rs`), as Lightning Rod does.
    pub redirect: Option<TypeName>,
    /// A status is about to start on its holder, or on anyone on its side for a side's
    /// condition, or anyone for the field's: Showdown's `onSetStatus`, run by the event
    /// runner (`status_guards.rs`), which may stop it. Called with a [`Bearer`].
    pub set_status: Option<Guard>,
    /// A status is about to start on its holder or an ally: Showdown's
    /// `onAllySetStatus` (`status_guards.rs`).
    pub ally_set_status: Option<Guard>,
    /// A status has just started on its holder: Showdown's `onAfterSetStatus`
    /// (`after_set_status.rs`).
    pub after_set_status: Option<crate::after_set_status::AfterSetStatus>,
    /// A condition is about to start on its holder, or on anyone on its side for a side's
    /// condition, or anyone for the field's: Showdown's `onTryAddVolatile`, run by the
    /// event runner (`status_guards.rs`), which may stop it. Called with a [`Bearer`].
    pub try_add_volatile: Option<Guard>,
    /// A condition is about to start on its holder or an ally: Showdown's
    /// `onAllyTryAddVolatile` (`status_guards.rs`).
    pub ally_try_add_volatile: Option<Guard>,
    /// An attack's side effects on its holder are about to be rolled: Showdown's
    /// `onModifySecondaries`, run by the event runner (`side_effects.rs`), which may take
    /// some away, as Shield Dust does.
    pub modify_secondaries: Option<crate::side_effects::ModifySecondaries>,
    /// Its holder's attack's side effects are about to be rolled: Showdown's
    /// `onSourceModifySecondaries`, as Parental Bond has (`side_effects.rs`).
    pub source_modify_secondaries: Option<crate::side_effects::ModifySecondaries>,
    /// Its holder or an ally has just lost its item, used up or popped: Showdown's
    /// `onAllyAfterUseItem` (`held_items.rs`). Called with the holder and the Pokémon
    /// that lost its item.
    pub ally_after_use_item: Option<AfterUseItem>,
    /// Its holder is about to eat a berry: Showdown's `onTryEatItem`, run by the event
    /// runner (`held_items.rs`), which may stop it.
    pub try_eat_item: Option<TryEatItem>,
    /// A foe of its holder is about to eat a berry: Showdown's `onFoeTryEatItem`, as
    /// Unnerve has.
    pub foe_try_eat_item: Option<TryEatItem>,
    /// Its holder has just eaten a berry: Showdown's `onEatItem`, run by the event runner
    /// (`held_items.rs`).
    pub eat_item: Option<EatItem>,
    /// For a berry, being eaten: Showdown's `onEat`, the berry's own effect, run alone
    /// (`held_items.rs`).
    pub eat: Option<Eat>,
    /// An item is about to be taken from its holder, or given: Showdown's `onTakeItem`,
    /// which may stop it (`held_items.rs`).
    pub take_item: Option<TakeItem>,
    /// Its holder is about to be healed: Showdown's `onTryHeal`, which may change how
    /// much (`try_heal.rs`).
    pub try_heal: Option<TryHeal>,
    /// A move hit its holder's substitute: Showdown's `onAfterSubDamage`, run by the
    /// event runner, or alone for a move's own (`moves/substitute.rs`).
    pub after_sub_damage: Option<AfterSubDamage>,
    /// Its holder is about to use a move: Showdown's `onBeforeMove`, run by the event
    /// runner (`move_checks.rs`). Called with a [`Bearer`].
    pub before_move: Option<crate::move_checks::BeforeMove>,
    /// A foe of its holder is about to use a move: Showdown's `onFoeBeforeMove`, as
    /// Imprison has, run by the event runner (`move_checks.rs`).
    pub foe_before_move: Option<crate::move_checks::BeforeMove>,
    /// Its holder, or for a move its user, is about to use a move, just before its `move`
    /// line: Showdown's `onModifyMove`, run by the event runner (`modify_move.rs`), for
    /// the handlers ported there, which may change the move. Called with a [`Bearer`].
    pub modify_move: Option<crate::modify_move::ModifyMove>,
    /// Anyone's move has its accuracy checked: Showdown's `onAnyAccuracy`, run by the event
    /// runner (`accuracy.rs`). Called with a [`Bearer`].
    pub any_accuracy: Option<crate::accuracy::AccuracyCheck>,
    /// Its holder's move has its accuracy checked: Showdown's `onSourceAccuracy`, as
    /// Lock-On's condition has, run by the event runner (`accuracy.rs`). Called with a
    /// [`Bearer`].
    pub source_accuracy: Option<crate::accuracy::AccuracyCheck>,
    /// A move checks whether its holder is out of its reach: Showdown's
    /// `onInvulnerability`, run by the event runner (`invulnerability.rs`).
    pub invulnerability: Option<crate::invulnerability::Invulnerability>,
    /// A move checks whether anyone is out of its reach: Showdown's
    /// `onAnyInvulnerability`, run by the event runner (`invulnerability.rs`).
    pub any_invulnerability: Option<crate::invulnerability::Invulnerability>,
    /// Its holder's move checks whether its target is out of its reach: Showdown's
    /// `onSourceInvulnerability`, as Lock-On's condition has, run by the event runner
    /// (`invulnerability.rs`).
    pub source_invulnerability: Option<crate::invulnerability::Invulnerability>,
    /// The fraction of priority its holder's move gets this turn, worked out as choices
    /// are made: Showdown's `onFractionalPriority`, run by the event runner
    /// (`move_priority.rs`).
    pub fractional_priority: Option<crate::move_priority::FractionalPriority>,
    /// Its holder's move is put in order: Showdown's `onModifyPriority`, which changes
    /// the move's priority, run by the event runner (`move_priority.rs`).
    pub modify_priority: Option<crate::move_priority::ModifyPriority>,
    /// A move's own check that it can affect a target, before accuracy: Showdown's
    /// `onTryImmunity`, run alone (`hit_immunity.rs`). Only a move's table sets it.
    pub try_immunity: Option<crate::hit_immunity::TryImmunity>,
    /// A move's own code before anything else in the turn, once it's chosen: Showdown's
    /// `beforeTurnCallback`, called straight from the move (`before_turn.rs`). Only a
    /// move's table sets it.
    pub before_turn: Option<crate::before_turn::BeforeTurn>,
    /// A move's own choice of whom it's aimed at: Showdown's `onModifyTarget`, run by the
    /// event runner (`scripted_target.rs`). Only a move's table sets it.
    pub modify_target: Option<crate::scripted_target::ModifyTarget>,
    /// Its holder's move is aimed somewhere else: Showdown's `onRedirectTarget`, asked as
    /// a `priorityEvent` (`scripted_target.rs`). Called with a [`Bearer`].
    pub redirect_target: Option<crate::scripted_target::RedirectTarget>,
    /// Its status has just started, after its `-status` line: what else the status's
    /// `onStart` does, run alone (`singleEvent`) as the status is set (`set_status.rs`).
    /// Only a status's table sets it.
    pub status_start: Option<Hook>,
    /// Its holder is checked for being immune to a status or a weather's harm:
    /// Showdown's `onImmunity`, run by the event runner (`status_immunity.rs`). Called
    /// with a [`Bearer`].
    pub immunity: Option<crate::status_immunity::Immunity>,
    /// Its holder's move is about to hit, once it's passed its own `onPrepareHit`:
    /// Showdown's `onPrepareHit`, run by the event runner (`prepare_hit.rs`), which may
    /// change the move. Called with a [`Bearer`].
    pub prepare_hit: Option<crate::prepare_hit::PrepareHit>,
    /// The Speed of its holder, or for a side's condition of a Pokémon on its side, is
    /// worked out: Showdown's `onModifySpe`, run by the event runner (`speed.rs`).
    pub modify_spe: Option<crate::speed::ModifySpe>,
    /// The Pokémon the event is asked about may have lost half its HP: Showdown's
    /// `onEmergencyExit`, run by the event runner (`emergency_exit.rs`), called with
    /// that Pokémon and its HP before.
    pub emergency_exit: Option<crate::emergency_exit::EmergencyExit>,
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
    /// The damage it lets through, given the damage and what deals it, or `None` to let
    /// none through and say nothing, as Rock Head does for
    /// recoil. It can return an error, as Focus Sash can when it's used up.
    pub run: DamageRun,
}

/// A [`Damage`] hook's function.
pub(crate) type DamageRun =
    fn(&mut Battle<'_>, PokemonId, u32, DamageCause) -> Result<Option<u32>, StepError>;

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
/// effect's holder and the Pokémon worked out for. No ported `TrapPokemon` or
/// `MaybeTrapPokemon` handler has a priority (Shed Shell's would), so every one has 0.
pub(crate) type TrapPokemon = fn(&Battle<'_>, Bearer, PokemonId, &mut crate::trap_pokemon::Traps);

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

/// What an effect does once its holder has eaten a berry, called with the holder and the
/// berry.
pub(crate) type EatItem = fn(&mut Battle<'_>, PokemonId, ItemId) -> Result<(), StepError>;

/// What an ability does as it ends, called with its holder.
pub(crate) type End = fn(&mut Battle<'_>, PokemonId);

/// What a berry does as it's eaten, called with the Pokémon eating it.
pub(crate) type Eat = fn(&mut Battle<'_>, PokemonId) -> Result<(), StepError>;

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
    /// The multiplier, if it changes anything, called with the holder and what heals it.
    pub run: fn(&mut Battle<'_>, PokemonId, crate::changes::HealedBy) -> ModifierResult,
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
    /// the holder, the hit and the multiplier the effects before it made together,
    /// which Technician needs. It may mark the move being used, as Fairy Aura does.
    pub run: fn(&mut Battle<'_>, Bearer, &Hit<'_>, Modifier) -> ModifierResult,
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
        end: None,
        any_switch_in: None,
        any_after_move: None,
        any_after_mega: None,
        after_move: None,
        move_aborted: None,
        try_move: None,
        any_try_move: None,
        deduct_pp: None,
        update: None,
        residual: None,
        modify_atk: None,
        modify_spa: None,
        source_modify_atk: None,
        source_modify_spa: None,
        modify_defense: None,
        any_base_power: None,
        ally_base_power: None,
        modify_stab: None,
        weather: None,
        damaging_hit: None,
        source_damaging_hit: None,
        try_boost: None,
        after_boost: None,
        change_boost: None,
        after_each_boost: None,
        any_modify_boost: None,
        hit: None,
        modify_special_defense: None,
        base_power: None,
        modify_crit_ratio: None,
        critical_hit: None,
        flinch: None,
        effectiveness: None,
        modify_accuracy: None,
        source_modify_accuracy: None,
        modify_damage: None,
        source_modify_damage: None,
        any_modify_damage: None,
        source_try_primary_hit: None,
        try_primary_hit: None,
        damage: None,
        any_damage: None,
        after_move_secondary_self: None,
        added_secondary: None,
        disable_move: None,
        foe_disable_move: None,
        trap_pokemon: None,
        foe_trap_pokemon: None,
        foe_maybe_trap_pokemon: None,
        lock_move: None,
        drag_out: None,
        set_status: None,
        ally_set_status: None,
        try_add_volatile: None,
        ally_try_add_volatile: None,
        modify_secondaries: None,
        source_modify_secondaries: None,
        try_hit: None,
        ally_try_boost: None,
        redirect: None,
        ally_after_use_item: None,
        try_eat_item: None,
        foe_try_eat_item: None,
        eat_item: None,
        eat: None,
        take_item: None,
        try_heal: None,
        after_sub_damage: None,
        before_move: None,
        foe_before_move: None,
        modify_move: None,
        any_accuracy: None,
        source_accuracy: None,
        invulnerability: None,
        any_invulnerability: None,
        source_invulnerability: None,
        fractional_priority: None,
        modify_priority: None,
        try_immunity: None,
        before_turn: None,
        modify_target: None,
        redirect_target: None,
        status_start: None,
        immunity: None,
        prepare_hit: None,
        modify_spe: None,
        emergency_exit: None,
        after_move_secondary: None,
        after_set_status: None,
    };
}

/// The ported effects of a Pokémon, its ability's first, with each one's hooks. Its
/// ability is left out while a move being used ignores it, as Mold Breaker's does
/// (`broken_abilities.rs`).
pub(crate) fn of(battle: &Battle<'_>, holder: PokemonId) -> Vec<(Effect, Hooks)> {
    let pokemon = battle.state.pokemon(holder);
    let ability = ability(pokemon.ability())
        .filter(|_| !battle.ability_ignored(holder))
        .map(|hooks| (Effect::Ability(pokemon.ability()), hooks));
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
            // A status that acts at the end of the turn, as burn does.
            Effect::Condition(id) => pokemon
                .status_condition()
                .is_some_and(|status| crate::conditions::ConditionKind::id(status) == id.as_str()),
            Effect::Move(_) => false,
        }
}

/// Runs the effects waiting to act: Showdown's `Update`, which it runs on everyone on the
/// field after each action. They go by priority, then recorded speed, an ability before
/// an item, with ties settled by the roll `name`.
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

/// Runs one hook of everyone on the field, by priority, then recorded speed, then
/// sub-order, with ties settled by the roll `name`.
///
/// This is Showdown's `eachEvent`, not one `runEvent`: it sorts the Pokémon on the field
/// by recorded speed with `speedSort`, which the harness names as a sort of Pokémon, and
/// then runs the event on each in turn. So it's sorted here as Pokémon are, rather than
/// by the event runner. Each Pokémon's own handlers are its ability's and item's, which
/// never tie with each other, and every ported hook has priority 0, so sorting them all
/// together comes to the same order.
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
            battle.trace_handler(effect, Bearer::Pokemon(holder), handler);
            (hook.run)(battle, holder)?;
        }
    }
    Ok(())
}

/// Abilities and items that need no hooks: Showdown's code for them is only for things
/// the engine doesn't play yet, such as weight, or the engine checks for them in place,
/// where they matter.
const QUIET: &[&str] = &[
    // Abilities.
    "earlybird",  // no code: sleep checks for it (conditions/sleep.rs)
    "levitate",   // no code: being grounded checks for it (grounded.rs)
    "lightmetal", // only changes weight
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
