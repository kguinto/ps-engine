//! The hook table ([`Hooks`]): one optional entry for each moment an effect can act at,
//! named after Showdown's handler, which every ability, item, condition and move fills in
//! for the moments it has. Each field says which handler it is and where its moment is
//! run; the types of the entries are in `signatures.rs`, or beside their runner.

use super::{
    AddedSecondary, AfterBoost, AfterEachBoost, AfterSubDamage, AfterUseItem, AnyHook, BasePower,
    ChangeBoost, Damage, DamagingHit, DisableMove, Eat, EatItem, End, HitReaction, Hook, LockMove,
    ModifyAccuracy, ModifyCritRatio, ModifyDamage, ModifyStat, Residual, TakeItem, Trap,
    TrapPokemon, TryBoost, TryEatItem, TryHeal, WeatherHook,
};
use crate::TypeName;
use crate::status_guards::Guard;
#[cfg(doc)]
use crate::trace::Bearer;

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
    /// Its ability is given to its holder on the field (`ability_change.rs`), where that
    /// differs from [`Hooks::switch_in`]: Showdown's `onStart`, for an ability that also
    /// has an `onSwitchIn`, as Cloud Nine does. Without it, `switch_in` runs then.
    pub start: Option<Hook>,
    /// Its ability ends as its holder faints or takes another ability: Showdown's `onEnd`
    /// for an ability, run alone (`ability_end.rs`).
    pub end: Option<End>,
    /// Anyone comes onto the field: Showdown's `onAnySwitchIn`.
    pub any_switch_in: Option<Hook>,
    /// Anyone has used a move: Showdown's `onAnyAfterMove`, run by the event runner
    /// (`after_move.rs`).
    pub any_after_move: Option<AnyHook>,
    /// Anyone has just Mega Evolved: Showdown's `onAnyAfterMega`, as White Herb checks
    /// again (`mega.rs`).
    pub any_after_mega: Option<AnyHook>,
    /// Its holder's ally has just fainted, after its `faint` line: Showdown's
    /// `onAllyFaint`, in the `Faint` event (`faint.rs`). Called with the holder and the
    /// Pokémon that fainted.
    pub ally_faint: Option<crate::faint::AllyFaint>,
    /// Its holder has just fainted, after its `faint` line: Showdown's `onFaint`, in the
    /// `Faint` event (`faint.rs`), as Destiny Bond's condition takes the Pokémon that
    /// knocked its holder out down too. Called with the holder and the faint's cause.
    pub faint: Option<crate::faint::OwnFaint>,
    /// Its holder made the last Pokémon in the faint queue faint, once the queue is
    /// resolved: Showdown's `onSourceAfterFaint`, in the `AfterFaint` event
    /// (`after_faint.rs`). Called with the holder, how many fainted, and whether a move
    /// made the last one faint.
    pub source_after_faint: Option<crate::after_faint::SourceAfterFaint>,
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
    /// A foe of its holder is about to use a move, once the log says it was used:
    /// Showdown's `onFoeTryMove`, as Armor Tail has, run by the event runner
    /// (`try_move.rs`).
    pub foe_try_move: Option<crate::try_move::TryMove>,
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
    /// Its holder is attacked: Showdown's `onSourceBasePower`, as Dry Skin's, run by the
    /// event runner (`damage/base_power.rs`).
    pub source_base_power: Option<BasePower>,
    /// Its holder attacks, and the same-type bonus is worked out: Showdown's
    /// `onModifySTAB`, as Adaptability has (`damage/stab.rs`).
    pub modify_stab: Option<crate::damage::ModifyStab>,
    /// The weather makes everyone on the field react to it at the end of the turn:
    /// Showdown's `onWeather`, called with the holder and the weather
    /// (`conditions/weather.rs`).
    pub weather: Option<WeatherHook>,
    /// The terrain has started, changed or ended: Showdown's `onTerrainChange`, run on
    /// everyone on the field, fastest first (`terrain_change.rs`), as a terrain seed is
    /// used up.
    pub terrain_change: Option<crate::terrain_change::TerrainChange>,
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
    /// A foe's stats have just been changed, or asked to: Showdown's `onFoeAfterBoost`,
    /// run in the same event as [`Hooks::after_boost`] (`after_boost.rs`), as Mirror
    /// Herb notes a foe's raise. Called with the holder and the foe's change.
    pub foe_after_boost: Option<AfterBoost>,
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
    /// A move's effectiveness against one of its holder's types is worked out, or for a
    /// move, its own against one of its target's: Showdown's `onEffectiveness`, which can
    /// change it (`damage/effectiveness.rs`).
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
    pub trap_pokemon: Option<Trap>,
    /// Whether its holder might be trapped, as its player is told, is worked out as the
    /// turn starts: Showdown's `onMaybeTrapPokemon`, as Shed Shell has (`trap_pokemon.rs`).
    pub maybe_trap_pokemon: Option<Trap>,
    /// Whether a foe can switch out is worked out as the turn starts: Showdown's
    /// `onFoeTrapPokemon`, as Shadow Tag has (`trap_pokemon.rs`).
    pub foe_trap_pokemon: Option<TrapPokemon>,
    /// Whether a foe might be trapped, as its player is told, is worked out as the turn
    /// starts: Showdown's `onFoeMaybeTrapPokemon`, as Shadow Tag has (`trap_pokemon.rs`).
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
    /// A move aimed at a side or a team is about to act, and the first Pokémon it's aimed at
    /// is its holder or an ally: Showdown's `onAllyTryHitSide`, run by the event runner
    /// (`try_hit_side.rs`), as Soundproof answers Heal Bell.
    pub ally_try_hit_side: Option<crate::try_hit_side::AllyTryHitSide>,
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
    /// A status is about to start on anyone on the field: Showdown's `onAnySetStatus`, as
    /// Uproar's condition has (`status_guards.rs`).
    pub any_set_status: Option<Guard>,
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
    /// Its holder has just lost its item, used up or popped: Showdown's
    /// `onAfterUseItem` (`held_items.rs`), as Unburden has. Called with the holder twice.
    pub after_use_item: Option<AfterUseItem>,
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
    /// which may stop it (`item_transfer.rs`).
    pub take_item: Option<TakeItem>,
    /// Its holder is about to be healed: Showdown's `onTryHeal`, which may change how
    /// much (`try_heal.rs`).
    pub try_heal: Option<TryHeal>,
    /// A Pokémon is about to be healed by something its holder is the source of, as a
    /// draining move's target is: Showdown's `onSourceTryHeal` (`try_heal.rs`).
    pub source_try_heal: Option<TryHeal>,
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
    /// Its holder, or for a move its user, is about to use a move, just before its
    /// `onModifyMove`: Showdown's `onModifyType`, run by the event runner
    /// (`modify_type.rs`), which may change the move's type.
    pub modify_type: Option<crate::modify_type::ModifyType>,
    /// Anyone's move has its accuracy checked: Showdown's `onAnyAccuracy`, run by the event
    /// runner (`accuracy.rs`). Called with a [`Bearer`].
    pub any_accuracy: Option<crate::accuracy::AccuracyCheck>,
    /// Its holder's move has its accuracy checked: Showdown's `onSourceAccuracy`, as
    /// Lock-On's condition has, run by the event runner (`accuracy.rs`). Called with a
    /// [`Bearer`].
    pub source_accuracy: Option<crate::accuracy::AccuracyCheck>,
    /// A move aimed at its holder has its accuracy checked: Showdown's `onAccuracy`, as
    /// Minimize's condition has, run by the event runner (`accuracy.rs`). Called with a
    /// [`Bearer`].
    pub accuracy: Option<crate::accuracy::AccuracyCheck>,
    /// Its holder's move meets a protection of the Protect family at a target: Showdown's
    /// `onHitProtect`, as Unseen Fist has (`moves/protect.rs`). Called with the holder
    /// and the move at its target; says whether the move gets through.
    pub hit_protect: Option<crate::moves::HitProtect>,
    /// The weather has started or ended, or Cloud Nine has started or ended suppressing
    /// it: Showdown's `onWeatherChange`, as Forecast has, run on everyone on the field in
    /// turn (`conditions/weather_change.rs`). Called with the holder.
    pub weather_change: Option<crate::effects::Hook>,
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
    /// The weight of its holder is worked out: Showdown's `onModifyWeight`, run by the
    /// event runner (`weight.rs`).
    pub modify_weight: Option<crate::weight::ModifyWeight>,
    /// The Pokémon the event is asked about may have lost half its HP: Showdown's
    /// `onEmergencyExit`, run by the event runner (`emergency_exit.rs`), called with
    /// that Pokémon and its HP before.
    pub emergency_exit: Option<crate::emergency_exit::EmergencyExit>,
    /// Its holder is about to switch out with HP left: Showdown's `onSwitchOut`, run by
    /// the event runner (`switch_out.rs`).
    pub switch_out: Option<crate::switch_out::SwitchOut>,
}

impl Hooks {
    /// Nothing at all.
    pub const NONE: Self = Self {
        switch_in: None,
        start: None,
        end: None,
        any_switch_in: None,
        any_after_move: None,
        any_after_mega: None,
        ally_faint: None,
        faint: None,
        source_after_faint: None,
        after_move: None,
        move_aborted: None,
        try_move: None,
        any_try_move: None,
        foe_try_move: None,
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
        source_base_power: None,
        modify_stab: None,
        weather: None,
        terrain_change: None,
        damaging_hit: None,
        source_damaging_hit: None,
        try_boost: None,
        after_boost: None,
        foe_after_boost: None,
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
        maybe_trap_pokemon: None,
        foe_trap_pokemon: None,
        foe_maybe_trap_pokemon: None,
        lock_move: None,
        drag_out: None,
        set_status: None,
        ally_set_status: None,
        any_set_status: None,
        try_add_volatile: None,
        ally_try_add_volatile: None,
        modify_secondaries: None,
        source_modify_secondaries: None,
        try_hit: None,
        ally_try_hit_side: None,
        ally_try_boost: None,
        redirect: None,
        after_use_item: None,
        ally_after_use_item: None,
        try_eat_item: None,
        foe_try_eat_item: None,
        eat_item: None,
        eat: None,
        take_item: None,
        try_heal: None,
        source_try_heal: None,
        after_sub_damage: None,
        before_move: None,
        foe_before_move: None,
        modify_move: None,
        modify_type: None,
        any_accuracy: None,
        source_accuracy: None,
        accuracy: None,
        hit_protect: None,
        weather_change: None,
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
        modify_weight: None,
        emergency_exit: None,
        switch_out: None,
        after_move_secondary: None,
        after_set_status: None,
    };
}
