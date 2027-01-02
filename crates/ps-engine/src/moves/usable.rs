//! A move as it's being used: [`Usable`], its data and hooks, with the marks that
//! `onModifyType`, `onModifyMove` and `onPrepareHit` handlers can change for that use, as
//! Showdown's active move carries them: its type, which ability changed it to power it
//! up, which immunities it ignores, whether it ignores evasion or makes contact, how many
//! times it hits, whether it checks accuracy for each hit, and side effects added to its
//! data's. [`usable`] makes one from the data, if the engine can use the move: one with
//! code in Showdown only if it's ported, and only with data the engine acts on. Effects
//! change it as it's used (`modify_type.rs`, `modify_move.rs`, `prepare_hit.rs`). A move's
//! own code that asks events of it again rebuilds it with [`in_use`], which keeps the type
//! it's being used with.

use std::borrow::Cow;

use ps_data::{Move, MoveCategory, MultiHit, SecondaryEffect};

use super::{AttackHooks, MoveHooks, attack_hooks, hooks, struggle};
use crate::battle::Battle;
use crate::bounced_move::Bounced;
use crate::{AbilityId, BoostStat, Effect, MoveId, MoveTarget, PokemonId, StepError, TypeName};

/// A move the engine can use: its data, and what it does beyond that.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a separate mark on Showdown's active move, which effects set apart"
)]
pub(crate) struct Usable {
    pub id: MoveId,
    pub data: &'static Move,
    pub hooks: Option<MoveHooks>,
    /// What an attack does beyond its data.
    pub attack: Option<AttackHooks>,
    /// Its type, or `None` for Struggle, which Showdown makes typeless (`???`): it gets no
    /// same-type bonus, every type takes it normally, and nothing that acts on a type acts
    /// on it. `onModifyType` handlers can change it (`modify_type.rs`), and everything
    /// that reads the move's type reads it here.
    pub kind: Option<TypeName>,
    /// Its category: Showdown's `move.category`, from its data, which Shell Side Arm's
    /// `onModifyMove` can change (`moves/shellsidearm.rs`). Everything that asks whether
    /// a move is physical or special as it's used reads it here.
    pub category: MoveCategory,
    /// Who it's aimed at: Showdown's `move.target`, from its data, which its own
    /// `onModifyMove` can change, as Expanding Force's makes it hit both foes on Psychic
    /// Terrain. It's then aimed again (`use_move.rs`).
    pub target: MoveTarget,
    /// The ability that changed its type and powers it up for that, as Pixilate does to
    /// a Normal move: Showdown's `typeChangerBoosted`, which the ability's `onBasePower`
    /// checks.
    pub type_changer: Option<AbilityId>,
    /// Which types the target's types can't make it immune to: Showdown's
    /// `ignoreImmunity`, from its data, which `onModifyMove` handlers such as Scrappy's
    /// can change (`modify_move.rs`). Future Sight ignores them as it's used, but not as
    /// it lands (`moves/futuresight.rs`).
    pub ignored_immunity: IgnoredImmunity,
    /// Whether it ignores the target's evasion: Showdown's `ignoreEvasion`, from its data,
    /// which `onModifyMove` handlers such as Keen Eye's can set (`accuracy.rs`).
    pub ignores_evasion: bool,
    /// Whether it makes contact: its `contact` flag, which `onModifyMove` handlers such as
    /// Long Reach's can take away (`modify_move.rs`).
    pub contact: bool,
    /// How many times it hits, if more than once: its `multihit`, which `onModifyMove`
    /// handlers such as Skill Link's can change (`modify_move.rs`).
    pub multihit: Option<MultiHit>,
    /// Whether it checks its accuracy again before each hit after the first: its
    /// `multiaccuracy`, which Skill Link's `onModifyMove` takes away (`multiaccuracy.rs`).
    pub multiaccuracy: bool,
    /// Whether it hits twice, the second time weaker: Showdown's `multihitType` of
    /// `parentalbond`, which Parental Bond's `onPrepareHit` sets (`prepare_hit.rs`).
    pub parental_bond: bool,
    /// The Pokémon whose power each hit has, in order, as Beat Up's `onModifyMove` lists
    /// them (`moves/beatup.rs`): Showdown's `allies`. Empty for any other move.
    pub allies: Vec<PokemonId>,
    /// The move this use comes from: Showdown's `sourceEffect` for it, a move that used
    /// it from inside itself, as Sleep Talk does (`called_move.rs`), or moved its action
    /// up, as Round does (`prioritized.rs`). The `move` line names it, and Pressure takes
    /// its PP.
    pub source: Option<MoveId>,
    /// Whether Magic Bounce sent it back, and with what priority: Showdown's
    /// `hasBounced`, so it isn't sent back again (`bounced_move.rs`).
    pub bounced: Option<Bounced>,
    /// Whether Prankster boosted it, when that's decided by another move rather than by
    /// its own category: Showdown's `pranksterBoosted`, which a move used from inside
    /// another takes from it (`called_move.rs`) and a move Magic Bounce sent back never
    /// has (`bounced_move.rs`). `None` for a move used as chosen, which Prankster boosts
    /// if it's a status move (`hit_immunity::prankster_affects`).
    pub prankster_boosted: Option<bool>,
    /// Side effects its own `onPrepareHit` added to its data's, as Fling's adds a burn
    /// for a Flame Orb (`moves/fling.rs`). They're rolled after every other
    /// (`side_effects.rs`).
    pub added_secondaries: Vec<SecondaryEffect>,
    /// The stat changes it makes to its target, in order: Showdown's `move.boosts`, from
    /// its data, which its own `onModifyMove` can change, as Growth's doubles them in sun
    /// (`moves/growth.rs`). A status move makes them as it hits (`status_move.rs`).
    pub boosts: Vec<(BoostStat, i8)>,
    /// Whether it keeps its target, so nothing draws it elsewhere: Showdown's
    /// `tracksTarget`, from its data, as Snipe Shot's, which Stalwart's `onModifyMove`
    /// sets (`move_drawing.rs`).
    pub tracks_target: bool,
    /// Whether it gets past a substitute: its `bypasssub` flag, as sound moves have, which
    /// Champions' Stalwart's `onModifyMove` sets (`moves/substitute.rs`).
    pub bypasses_sub: bool,
    /// Whether it lands without being used, as Future Sight's hit does
    /// (`moves/futuresight.rs`): Showdown makes it from saved data, so no `ModifyMove`
    /// handler acts on it, and its user's King's Rock adds no chance to flinch
    /// (`side_effects.rs`).
    pub landing: bool,
}

/// Which types' immunities a move ignores: Showdown's `ignoreImmunity`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum IgnoredImmunity {
    /// Every type's: `true`, as a status move's is unless its data says otherwise.
    All,
    /// None: `false`.
    None,
    /// Normal's and Fighting's, as Scrappy's `onModifyMove` makes a move ignore that
    /// ignored none: `{ Normal: true, Fighting: true }`.
    NormalAndFighting,
}

impl Usable {
    /// Whether the target's types can't make it immune to the move, of its type:
    /// Showdown's check of `ignoreImmunity` in `runImmunity`.
    pub(crate) const fn ignores_immunity(&self, kind: TypeName) -> bool {
        match self.ignored_immunity {
            IgnoredImmunity::All => true,
            IgnoredImmunity::None => false,
            IgnoredImmunity::NormalAndFighting => {
                matches!(kind, TypeName::Normal | TypeName::Fighting)
            }
        }
    }
}

/// The move being used, rebuilt from its data for its own code to ask events with, as
/// Perish Song asks the `TryHit` event of each Pokémon on the field: [`usable`], with the
/// type it's being used with ([`ActiveMove::kind`]), which the `ModifyType` event may have
/// changed, so a Perish Song that Liquid Voice made Water is stopped by Water Absorb.
///
/// [`ActiveMove::kind`]: crate::broken_abilities::ActiveMove::kind
///
/// # Errors
///
/// If the engine can't use it, naming what it would need.
pub(crate) fn in_use(battle: &Battle<'_>, id: MoveId) -> Result<Usable, StepError> {
    let mut usable = usable(battle, id)?;
    if let Some(active) = battle.active_move.filter(|active| active.id == id) {
        usable.kind = active.kind;
    }
    Ok(usable)
}

/// The move, if the engine can use it.
///
/// # Errors
///
/// If it can't, naming what it would need.
pub(crate) fn usable(battle: &Battle<'_>, id: MoveId) -> Result<Usable, StepError> {
    let data: &'static Move = battle.patch.moves[id.as_str()];
    let unported = || StepError::Unported(Cow::Owned(format!("move: {}", data.name)));
    let attack = data.category != MoveCategory::Status;
    let hooks = hooks(id);
    let attack_hooks = attack_hooks(id).filter(|_| attack);
    if hooks.is_none() && attack_hooks.is_none() && Effect::Move(id).has_code() {
        return Err(unported());
    }
    let aimed = aimed(data, hooks.is_some(), attack_hooks.is_some());
    // Data the engine doesn't act on yet. A ported move's hooks do what its
    // `volatileStatus`, `sideCondition`, `pseudoWeather`, `weather` or `terrain` asks, and
    // a ported attack's hooks what its `volatileStatus` asks, as Smack Down's do.
    // A status move can give any status, and confuse its target, as Confuse Ray does
    // (`status_move.rs`).
    let confuses = !attack && data.volatile_status.as_deref() == Some("confusion");
    let more = (attack && data.status.is_some())
        || (data.volatile_status.is_some()
            && hooks.is_none()
            && !(attack && (partially_traps(data) || attack_hooks.is_some()))
            && !confuses)
        || (data.side_condition.is_some() && hooks.is_none())
        || (data.slot_condition.is_some() && hooks.is_none())
        || (data.pseudo_weather.is_some() && hooks.is_none())
        || (data.terrain.is_some() && hooks.is_none())
        || (data.weather.is_some() && hooks.is_none())
        || ((data.secondary.is_some() || data.secondaries.is_some() || data.self_.is_some())
            && !(attack
                && side_effects_ported(
                    data,
                    attack_hooks.is_some_and(|hooks| hooks.self_hit.is_some()),
                ))
            && !passes_on(data, hooks.is_some())
            && !(!attack && hooks.is_some() && self_volatile_only(data)))
        || (data.self_boost.is_some() && !attack)
        // A status move that makes its user faint if it hits, such as Memento, is ported.
        // So is an attack that makes its user faint whatever happens, such as Explosion.
        // So is Final Gambit, whose hooks make its user faint as its damage is worked
        // out, before its data's would after the hit.
        || (data.selfdestruct.is_some()
            && (attack != (data.selfdestruct == Some(ps_data::SelfDestruct::Always)))
            && !(attack && id.as_str() == "finalgambit"))
        // U-turn and the like are ported, and a ported move's hooks do the switching;
        // the rest do more than switch their user out, unless they're Baton Pass and
        // Shed Tail, whose hooks and the switch do the rest.
        || (data.self_switch.is_some()
            && !((attack || hooks.is_some())
                && data.self_switch == Some(ps_data::SelfSwitch::Yes))
            && !passes_on(data, hooks.is_some()))
        // A ported move of the Protect family checks the counter's odds itself.
        || (data.stalling_move.is_some() && hooks.is_none())
        // A move that uses another, as Sleep Talk does, is ported with its code.
        || (data.calls_move.is_some() && hooks.is_none())
        || (data.multihit.is_some() && !(attack && multihit_ported(data)))
        // Breaking protection is ported for attacks, as Feint's (`hit_steps.rs`).
        || (data.breaks_protect.is_some() && !attack)
        // Crash damage is ported with the move's code, as High Jump Kick's.
        || (data.has_crash_damage.is_some() && attack_hooks.is_none())
        // Recoil of half the user's HP is ported for attacks, as Steel Beam's.
        || (data.mind_blown_recoil.is_some() && !attack)
        // Struggle's recoil is ported (`moves/struggle.rs`).
        || (data.struggle_recoil.is_some() && !struggle::is(id))
        // A move that can be used while asleep, as Snore can, is ported with its code.
        || (data.sleep_usable.is_some() && hooks.is_none() && attack_hooks.is_none())
        // An attack's own `boosts` and `heal` aren't acted on: its stat changes come from
        // its side effects (`side_effects.rs`).
        || (attack && (data.boosts.is_some() || data.heal.is_some()))
        // Damage that doesn't depend on stats is only for attacks.
        || (!attack && data.damage.is_some());
    if !aimed || more {
        return Err(unported());
    }
    Ok(Usable {
        id,
        data,
        hooks,
        attack: attack_hooks,
        kind: (!struggle::is(id)).then_some(data.r#type),
        category: data.category,
        target: data.target,
        type_changer: None,
        // Showdown fills it in as it loads the move, so Scrappy finds a status move's
        // already ignoring every type's.
        ignored_immunity: if data
            .ignore_immunity
            .unwrap_or(data.category == MoveCategory::Status)
        {
            IgnoredImmunity::All
        } else {
            IgnoredImmunity::None
        },
        ignores_evasion: data.ignore_evasion == Some(true),
        contact: data.flags.contains(&ps_data::MoveFlag::Contact),
        multihit: data.multihit,
        multiaccuracy: data.multiaccuracy == Some(true),
        parental_bond: false,
        allies: Vec::new(),
        source: None,
        bounced: None,
        prankster_boosted: None,
        added_secondaries: Vec::new(),
        // Clangorous Soul makes its own changes, in its code.
        boosts: if super::clangoroussoul::is(id) {
            Vec::new()
        } else {
            super::boosts(data)
        },
        tracks_target: data.tracks_target == Some(true),
        bypasses_sub: data.flags.contains(&ps_data::MoveFlag::Bypasssub),
        landing: false,
    })
}

/// Whether the engine can aim a move the way its data says, given whether it has hooks,
/// as a move, and as an attack.
fn aimed(data: &Move, hooked: bool, attack_hooked: bool) -> bool {
    let attack = data.category != MoveCategory::Status;
    let aimed = matches!(
        data.target,
        MoveTarget::Self_
            | MoveTarget::Normal
            | MoveTarget::AdjacentFoe
            | MoveTarget::Any
            | MoveTarget::AdjacentAlly
            | MoveTarget::AdjacentAllyOrSelf
            | MoveTarget::Allies
    ) || (hooked
        && matches!(
            data.target,
            MoveTarget::All | MoveTarget::AllySide | MoveTarget::FoeSide | MoveTarget::AllyTeam
        ));
    // An attack aimed at a foe at random, as Struggle is.
    let aimed = aimed || (attack && data.target == MoveTarget::RandomNormal);
    // A spread move: any attack, and a status move that forces nobody out and doesn't
    // make its user faint, such as Sweet Scent, with no code or with ported code, as
    // Corrosive Gas has (`status_move.rs`).
    let spread = crate::targets::spread(data.target);
    let aimed = aimed
        || (spread && (attack || (data.force_switch.is_none() && data.selfdestruct.is_none())));
    // A ported attack aimed its own way (`scripted`), as Counter is.
    aimed || (attack_hooked && data.target == MoveTarget::Scripted)
}

/// Whether an attack partially traps its targets, as Whirlpool does
/// (`conditions/partiallytrapped.rs`).
pub(crate) fn partially_traps(data: &Move) -> bool {
    data.volatile_status.as_deref() == Some("partiallytrapped")
}

/// Whether a move is Baton Pass or Shed Tail, ported: its switch passes things on to
/// the Pokémon that comes in (`conditions/lifecycle.rs`), and its `self` effect has
/// only code, Showdown's `skipPursuit`, which the switch does (`self_switch.rs`).
fn passes_on(data: &Move, hooked: bool) -> bool {
    hooked
        && matches!(
            data.self_switch,
            Some(ps_data::SelfSwitch::CopyVolatile | ps_data::SelfSwitch::ShedTail)
        )
}

/// Whether a move's `self` effect only starts a condition on its user, as Roost's does,
/// which a ported status move's hooks start themselves (`moves/roost.rs`).
fn self_volatile_only(data: &Move) -> bool {
    data.self_.as_ref().is_some_and(|own| {
        own.volatile_status.is_some()
            && own.chance.is_none()
            && own.boosts.is_none()
            && own.status.is_none()
            && own.side_condition.is_none()
            && own.slot_condition.is_none()
            && own.pseudo_weather.is_none()
            && own.terrain.is_none()
            && own.weather.is_none()
            && own.self_.is_none()
            && own.handlers.is_none()
    })
}

/// Whether the engine can hit as many times as a multi-hit attack does: a set number,
/// or 2 to 5, each at the same target, with one accuracy check or, for a set number,
/// one for each hit. Dragon Darts hits a set number of times, which can be at two
/// targets (`smart_target.rs`).
fn multihit_ported(data: &Move) -> bool {
    let hits = match data.multihit {
        Some(MultiHit::Fixed(_)) => true,
        Some(MultiHit::Range(low, high)) => (low, high) == (2, 5),
        None => false,
    };
    // A move that checks accuracy for each hit, as Triple Axel does, hits a set number
    // of times (`attack.rs`).
    let fixed = matches!(data.multihit, Some(MultiHit::Fixed(_)));
    hits && (data.multiaccuracy.is_none() || fixed) && (data.smart_target.is_none() || fixed)
}

/// Whether the engine can do what an attack's side effects and stat changes to its user
/// do: change stats, give a status, or make its target flinch or confused. Code in
/// them, or anything else, isn't ported, except where the attack's hooks do what it
/// does, as Tri Attack's (`AttackHooks::side_effect`), and Burn Up's for its `self`
/// effect (`self_coded`, `AttackHooks::self_hit`).
fn side_effects_ported(data: &Move, self_coded: bool) -> bool {
    let secondaries = data
        .secondaries
        .iter()
        .flatten()
        .chain(data.secondary.as_ref());
    let plain = |effect: &SecondaryEffect, may_flinch: bool| {
        effect.handlers.is_none()
            && effect.side_condition.is_none()
            && effect.slot_condition.is_none()
            && effect.pseudo_weather.is_none()
            && effect.terrain.is_none()
            && effect.weather.is_none()
            && effect.volatile_status.as_deref().is_none_or(|volatile| {
                may_flinch
                    && (volatile == "flinch"
                        || volatile == "confusion"
                        || volatile == crate::conditions::healblock::ID
                        || volatile == super::saltcure::ID
                        || volatile == super::sparklingaria::ID
                        || volatile == super::syrupbomb::ID)
            })
            && effect.self_.as_ref().is_none_or(|own| {
                own.handlers.is_none()
                    && own.status.is_none()
                    && own.volatile_status.is_none()
                    && own.side_condition.is_none()
                    && own.slot_condition.is_none()
                    && own.pseudo_weather.is_none()
                    && own.terrain.is_none()
                    && own.weather.is_none()
            })
    };
    let own = data.self_.as_ref().is_none_or(|own| {
        let recharge = own.volatile_status.as_deref() == Some("mustrecharge");
        let plain_otherwise = own.status.is_none()
            && own.self_.is_none()
            && plain(
                &SecondaryEffect {
                    volatile_status: None,
                    handlers: own.handlers.clone().filter(|_| !self_coded),
                    ..own.clone()
                },
                false,
            );
        let only_code = self_coded && own.boosts.is_none() && !recharge;
        (own.boosts.is_some() != recharge || only_code) && plain_otherwise
    });
    own && secondaries.into_iter().all(|effect| plain(effect, true))
}
