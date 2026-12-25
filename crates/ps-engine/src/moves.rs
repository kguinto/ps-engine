//! What the engine knows about moves: who they can be aimed at, and which it can use.
//!
//! Most status moves have no code of their own in Showdown: what they do is all in their
//! data, such as Swords Dance's `boosts` or Recover's `heal`. The engine uses any of
//! those whose data asks only for what it has: raising and lowering stats, healing the
//! user, giving a status, as Thunder Wave, Toxic and Spore do, and forcing the target
//! out, as Roar does, aimed at one Pokémon. Those that don't force anyone out can also
//! be aimed at more than one, as Sweet Scent is at both foes (`status_move.rs`). Powder
//! moves such as Spore don't affect Grass types (`hit_steps.rs`). A move with code of
//! its own (`effects_with_code.rs`) is used only if it's ported, in a file of its own under
//! `moves/`. Ported moves can also be aimed at the whole field or either side, as Trick
//! Room, Tailwind and Stealth Rock are, and their code does what their data's condition,
//! weather or switching asks, as Revival Blessing's and Chilly Reception's do, and Baton
//! Pass's and Shed Tail's switches pass things on to the Pokémon that comes in
//! (`self_switch.rs`). A ported move can also act before any move is used in the turn
//! (`priority_charge.rs`), and say something as its user goes to use it. Attacks with no
//! code are used if they hit one Pokémon or everyone next to their user, once or 2 to 5
//! times, with nothing more than damage, draining, recoil, changes to the user's stats,
//! switching the user out, as U-turn does, forcing the target out, breaking protection,
//! as Feint does, partially trapping the target, as Whirlpool does
//! (`conditions/partiallytrapped.rs`), and side effects that change stats, give a status,
//! or make the target flinch or confused, and one-hit knockout moves such as Fissure
//! (`hit_steps.rs`, `damage.rs`, `attack.rs`). An attack can be aimed at a foe at random,
//! as Struggle is, which a Pokémon uses when it has no other move it can
//! (`moves/struggle.rs`). Attacks with code of their own are used if it's ported too,
//! with hooks for the points of an attack it acts at (`AttackHooks`), as Dragon Energy's,
//! Pollen Puff's, Steel Beam's, Super Fang's, Throat Chop's, Thunder's and Tri Attack's
//! are, two-turn moves such as Bounce, which charge first (`two_turn.rs`), moves aimed
//! their own way that hit back at whoever hurt their user, as Counter and Comeuppance do
//! (`moves/counter.rs`, `moves/comeuppance.rs`), and Future Sight, which lands at the end
//! of a later turn (`moves/futuresight.rs`). Anything else stops the battle with an error
//! naming it when it's used.

mod batonpass;
pub(crate) mod bellydrum;
pub(crate) mod charge;
pub(crate) mod chillyreception;
pub(crate) mod comeuppance;
pub(crate) mod counter;
mod curse;
mod direclaw;
pub(crate) mod disable;
pub(crate) mod dragoncheer;
mod dragonenergy;
pub(crate) mod endure;
pub(crate) mod futuresight;
pub(crate) mod gravity;
mod growth;
mod haze;
pub(crate) mod helpinghand;
pub(crate) mod imprison;
pub(crate) mod ingrain;
mod lastresort;
pub(crate) mod lightscreen;
pub(crate) mod magnetrise;
mod meanlook;
mod partingshot;
pub(crate) mod perishsong;
mod pollenpuff;
pub(crate) mod protect;
pub(crate) mod reflect;
mod rest;
pub(crate) mod revivalblessing;
pub(crate) mod safeguard;
mod shedtail;
mod side_condition;
mod spite;
pub(crate) mod stealthrock;
mod steelbeam;
pub(crate) mod struggle;
pub(crate) mod substitute;
mod superfang;
pub(crate) mod tailwind;
pub(crate) mod taunt;
mod terrain;
pub(crate) mod throatchop;
mod thunder;
pub(crate) mod torment;
pub(crate) mod toxicspikes;
mod triattack;
pub(crate) mod trickroom;
mod tripleaxel;
pub(crate) mod wonderroom;
mod yawn;

use std::borrow::Cow;

use ps_data::{Accuracy, BoostsTable, Move, MoveCategory, MultiHit, SecondaryEffect};

use crate::battle::Battle;
use crate::damage::Hit;
use crate::effects::Hooks;
use crate::status_guards::Refusal;
use crate::{
    BoostStat, Effect, MoveId, MoveTarget, Pokemon, PokemonId, Position, StepError, TypeName,
};

/// What a ported move does beyond its data, each called with its user and target.
#[derive(Clone, Copy)]
pub(crate) struct MoveHooks {
    /// Whether it can be used at all, as Showdown's `onTry`, called with its user once
    /// the log says it was used: `None` if it can, or how it failed, having said why.
    /// Failing loudly writes `-fail` and marks the move `[still]`.
    pub try_use: Option<fn(&mut Battle<'_>, PokemonId) -> Option<Refusal>>,
    /// Whether it can hit, as Showdown's `onTryHit`. If not, the move fails.
    pub try_hit: Option<fn(&Battle<'_>, PokemonId, PokemonId) -> bool>,
    /// What it does on hitting, as Showdown's `onHit` or the condition it starts. It
    /// says whether it did anything.
    pub hit: fn(&mut Battle<'_>, PokemonId, PokemonId) -> Result<bool, StepError>,
}

/// What an attack does to a target on hitting it, given its user and the target.
pub(crate) type OnHit = fn(&mut Battle<'_>, PokemonId, PokemonId) -> Result<(), StepError>;

/// An attack's accuracy against a target, given its user and the target, if it changes.
pub(crate) type AccuracyFor = fn(&Battle<'_>, PokemonId, PokemonId) -> Option<Accuracy>;

/// What an attack's side effect does to the target of a hit.
pub(crate) type OnSideEffect = fn(&mut Battle<'_>, &Hit<'_>) -> Result<(), StepError>;

/// What a ported attack does beyond its data. Each is optional.
#[derive(Clone, Copy)]
pub(crate) struct AttackHooks {
    /// Whether it has no power against a target, given its user and the target, as
    /// Pollen Puff's `onTryHit` makes it against an ally. It then does no damage, and
    /// rolls nothing for damage, as Showdown's `getDamage` with no power.
    pub powerless: Option<fn(&Battle<'_>, PokemonId, PokemonId) -> bool>,
    /// Its accuracy against a target, given its user and the target, if not its data's,
    /// as Thunder's `onModifyMove` makes it in rain or sun.
    pub accuracy: Option<AccuracyFor>,
    /// Its power against a target on one hit, if not its data's, as Showdown's
    /// `basePowerCallback`: Triple Axel's grows with each hit.
    pub power: Option<fn(&Battle<'_>, &Hit<'_>) -> u32>,
    /// The damage it does to a target, given its user and the target, worked out its
    /// own way, as Showdown's `damageCallback`. Nothing is rolled for it.
    pub damage: Option<fn(&Battle<'_>, PokemonId, PokemonId) -> u32>,
    /// What it does to a target on hitting it, after any damage, as Showdown's `onHit`.
    pub hit: Option<OnHit>,
    /// What its side effect's code does once the side effect's chance comes up, as the
    /// side effect's `onHit`. ps-data has the side effect, but not its code.
    pub side_effect: Option<OnSideEffect>,
    /// What it does to its user when it reaches none of its targets, as Showdown's
    /// `onMoveFail`.
    pub move_fail: Option<MoveFail>,
    /// Whether it goes on once its `move` line is written, given its user, its id and
    /// the position it was aimed at, as Showdown's `onTryMove`. A two-turn move stops
    /// there as it charges (`two_turn.rs`).
    pub try_move: Option<TryMove>,
    /// Whether it can be used at all, as Showdown's `onTry`, called with its user once
    /// its targets are known: `None` if it can, or how it failed, as `MoveHooks::try_use`.
    pub try_use: Option<fn(&mut Battle<'_>, PokemonId) -> Option<Refusal>>,
    /// What it does instead of hitting, given its user and its target, as Future Sight's
    /// `onTry` sets up its attack to land later: `None` if it worked, or how it failed,
    /// having said why. Either way, the move hits nobody now.
    pub instead: Option<Instead>,
}

/// What an attack does to its user when it reaches none of its targets.
pub(crate) type MoveFail = fn(&mut Battle<'_>, PokemonId) -> Result<(), StepError>;

/// What a move does instead of hitting, called with its user and its target: `None` if
/// it worked, or how it failed.
pub(crate) type Instead = fn(&mut Battle<'_>, PokemonId, PokemonId) -> Option<Refusal>;

/// A move's `onTryMove`, called with its user, its id and the position it was aimed at.
/// It says whether the move goes on.
pub(crate) type TryMove =
    fn(&mut Battle<'_>, PokemonId, MoveId, Option<Position>) -> Result<bool, StepError>;

impl AttackHooks {
    /// No hooks, to fill in the rest of a move's.
    pub const NONE: Self = Self {
        powerless: None,
        accuracy: None,
        power: None,
        damage: None,
        hit: None,
        side_effect: None,
        move_fail: None,
        try_move: None,
        try_use: None,
        instead: None,
    };
}

/// Moves whose data lists the stats they change in an order other than ps-data's.
/// Showdown changes them in the order it lists them, which the log shows.
const LISTED_ORDER: [(&str, &[BoostStat]); 2] = [
    (
        "shellsmash",
        &[
            BoostStat::Def,
            BoostStat::Spd,
            BoostStat::Atk,
            BoostStat::Spa,
            BoostStat::Spe,
        ],
    ),
    ("shiftgear", &[BoostStat::Spe, BoostStat::Atk]),
];

/// What a ported move does beyond its data, or `None` if it has no code in Showdown.
fn hooks(id: MoveId) -> Option<MoveHooks> {
    Some(match id.as_str() {
        "batonpass" => batonpass::HOOKS,
        "bellydrum" => bellydrum::HOOKS,
        "charge" => charge::HOOKS,
        "curse" => curse::HOOKS,
        "disable" => disable::HOOKS,
        "dragoncheer" => dragoncheer::HOOKS,
        "endure" => endure::HOOKS,
        "gravity" => gravity::HOOKS,
        "chillyreception" => chillyreception::HOOKS,
        "growth" => growth::HOOKS,
        "haze" => haze::HOOKS,
        "helpinghand" => helpinghand::HOOKS,
        "imprison" => imprison::HOOKS,
        "ingrain" => ingrain::HOOKS,
        "lightscreen" => lightscreen::HOOKS,
        "magnetrise" => magnetrise::HOOKS,
        "block" | "meanlook" => meanlook::HOOKS,
        "partingshot" => partingshot::HOOKS,
        "perishsong" => perishsong::HOOKS,
        "protect" => protect::HOOKS,
        "reflect" => reflect::HOOKS,
        "rest" => rest::HOOKS,
        "revivalblessing" => revivalblessing::HOOKS,
        "safeguard" => safeguard::HOOKS,
        "shedtail" => shedtail::HOOKS,
        "spite" => spite::HOOKS,
        "stealthrock" => stealthrock::HOOKS,
        "substitute" => substitute::HOOKS,
        "tailwind" => tailwind::HOOKS,
        "taunt" => taunt::HOOKS,
        "torment" => torment::HOOKS,
        "toxicspikes" => toxicspikes::HOOKS,
        "trickroom" => trickroom::HOOKS,
        "electricterrain" => terrain::ELECTRIC,
        "grassyterrain" => terrain::GRASSY,
        "mistyterrain" => terrain::MISTY,
        "psychicterrain" => terrain::PSYCHIC,
        "wonderroom" => wonderroom::HOOKS,
        "yawn" => yawn::HOOKS,
        _ => return None,
    })
}

/// What a ported attack does beyond its data, or `None` if it has no code in Showdown.
fn attack_hooks(id: MoveId) -> Option<AttackHooks> {
    Some(match id.as_str() {
        "bounce" | "phantomforce" => crate::two_turn::HOOKS,
        "comeuppance" | "metalburst" => comeuppance::HOOKS,
        "counter" => counter::COUNTER,
        "direclaw" => direclaw::HOOKS,
        "dragonenergy" => dragonenergy::HOOKS,
        "futuresight" => futuresight::HOOKS,
        "mirrorcoat" => counter::MIRROR_COAT,
        "pollenpuff" => pollenpuff::HOOKS,
        "steelbeam" => steelbeam::HOOKS,
        "struggle" => struggle::HOOKS,
        "superfang" => superfang::HOOKS,
        "throatchop" => throatchop::HOOKS,
        "thunder" => thunder::HOOKS,
        "triattack" => triattack::HOOKS,
        "tripleaxel" => tripleaxel::HOOKS,
        _ => return None,
    })
}

/// Whether the engine has a move that Showdown has code for (`porting.rs`).
pub(crate) fn is_ported(id: MoveId) -> bool {
    hooks(id).is_some() || attack_hooks(id).is_some()
}

/// What a move does before any move is used in the turn, called with its user.
pub(crate) type Charge = fn(&mut Battle<'_>, PokemonId);

/// What a ported move does before any move is used in the turn, as Showdown's
/// `priorityChargeCallback` (`priority_charge.rs`), called with its user.
pub(crate) fn charge(id: MoveId) -> Option<Charge> {
    match id.as_str() {
        "chillyreception" => Some(chillyreception::charge),
        _ => None,
    }
}

/// A move's own hook table, for the moments the event runner runs (`event_runner.rs`),
/// such as its `onModifyMove` (`modify_move.rs`) and its `onTryImmunity`
/// (`hit_immunity.rs`), and for its own callbacks, such as `beforeTurnCallback`
/// (`before_turn.rs`). A move in a Pokémon's moveset that isn't ported can still have
/// one, for what it does before it's used, as Last Resort's `onDisableMove`.
pub(crate) fn events(id: MoveId) -> &'static Hooks {
    if struggle::is(id) {
        return &struggle::EVENTS;
    }
    match id.as_str() {
        "block" | "meanlook" => &meanlook::EVENTS,
        "comeuppance" | "metalburst" => &comeuppance::EVENTS,
        "counter" | "mirrorcoat" => &counter::EVENTS,
        "lastresort" => &lastresort::EVENTS,
        _ => &Hooks::NONE,
    }
}

/// Whether a ported move can go ahead once its targets are known, as Showdown's
/// `onPrepareHit`, called with its user, its id and which use of it this is in the
/// turn. If not, it fails.
pub(crate) type PrepareHit = fn(&mut Battle<'_>, PokemonId, MoveId, u8) -> Result<bool, StepError>;

/// A ported move's check that it can go ahead (`PrepareHit`), if it has one: Protect's
/// and Endure's, against the counter (`conditions/stall.rs`).
pub(crate) fn prepare_hit(id: MoveId) -> Option<PrepareHit> {
    match id.as_str() {
        "endure" | "protect" => Some(crate::conditions::stall_works),
        _ => None,
    }
}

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
    /// on it.
    pub kind: Option<TypeName>,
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
    let aimed = matches!(
        data.target,
        MoveTarget::Self_
            | MoveTarget::Normal
            | MoveTarget::AdjacentFoe
            | MoveTarget::Any
            | MoveTarget::AdjacentAlly
            | MoveTarget::AdjacentAllyOrSelf
    ) || (hooks.is_some()
        && matches!(
            data.target,
            MoveTarget::All | MoveTarget::AllySide | MoveTarget::FoeSide
        ));
    // An attack aimed at a foe at random, as Struggle is.
    let aimed = aimed || (attack && data.target == MoveTarget::RandomNormal);
    // A spread move: any attack, and a status move with no code that forces nobody out
    // and doesn't make its user faint, such as Sweet Scent (`status_move.rs`).
    let spread = crate::targets::spread(data.target);
    let aimed = aimed
        || (spread
            && (attack
                || (hooks.is_none()
                    && data.force_switch.is_none()
                    && data.selfdestruct.is_none())));
    // A ported attack aimed its own way (`scripted`), as Counter is.
    let aimed = aimed || (attack_hooks.is_some() && data.target == MoveTarget::Scripted);
    // Data the engine doesn't act on yet. A ported move's hooks do what its
    // `volatileStatus`, `sideCondition`, `pseudoWeather`, `weather` or `terrain` asks.
    // A status move can give any status.
    let more = (attack && data.status.is_some())
        || (data.volatile_status.is_some() && hooks.is_none() && !(attack && partially_traps(data)))
        || (data.side_condition.is_some() && hooks.is_none())
        || (data.slot_condition.is_some() && hooks.is_none())
        || (data.pseudo_weather.is_some() && hooks.is_none())
        || (data.terrain.is_some() && hooks.is_none())
        || (data.weather.is_some() && hooks.is_none())
        || ((data.secondary.is_some() || data.secondaries.is_some() || data.self_.is_some())
            && !(attack && side_effects_ported(data))
            && !passes_on(data, hooks.is_some()))
        || (data.self_boost.is_some() && !attack)
        // A status move that makes its user faint if it hits, such as Memento, is ported.
        // So is an attack that makes its user faint whatever happens, such as Explosion.
        || (data.selfdestruct.is_some()
            && (attack != (data.selfdestruct == Some(ps_data::SelfDestruct::Always))))
        // U-turn and the like are ported, and a ported move's hooks do the switching;
        // the rest do more than switch their user out, unless they're Baton Pass and
        // Shed Tail, whose hooks and the switch do the rest.
        || (data.self_switch.is_some()
            && !((attack || hooks.is_some())
                && data.self_switch == Some(ps_data::SelfSwitch::Yes))
            && !passes_on(data, hooks.is_some()))
        // A ported move of the Protect family checks the counter's odds itself.
        || (data.stalling_move.is_some() && hooks.is_none())
        || data.calls_move.is_some()
        || (data.multihit.is_some() && !(attack && multihit_ported(data)))
        // Breaking protection is ported for attacks, as Feint's (`hit_steps.rs`).
        || (data.breaks_protect.is_some() && !attack)
        || data.has_crash_damage.is_some()
        // Recoil of half the user's HP is ported for attacks, as Steel Beam's.
        || (data.mind_blown_recoil.is_some() && !attack)
        // Struggle's recoil is ported (`moves/struggle.rs`).
        || (data.struggle_recoil.is_some() && !struggle::is(id))
        || data.sleep_usable.is_some()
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
    })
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
/// does, as Tri Attack's (`AttackHooks::side_effect`).
fn side_effects_ported(data: &Move) -> bool {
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
                may_flinch && (volatile == "flinch" || volatile == "confusion")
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
                    ..own.clone()
                },
                false,
            );
        (own.boosts.is_some() != recharge) && plain_otherwise
    });
    own && secondaries.into_iter().all(|effect| plain(effect, true))
}

/// Who a move is aimed at when its user chooses it. Curse is a different move for
/// Ghost types, aimed at a foe, and in Champions at the user for anyone else.
pub(crate) fn target_type(
    battle_patch: &ps_data::Patch,
    pokemon: &Pokemon,
    id: MoveId,
) -> MoveTarget {
    if id.as_str() == "curse" && !pokemon.types().contains(&TypeName::Ghost) {
        return MoveTarget::Self_;
    }
    battle_patch.moves[id.as_str()].target
}

/// Whether a move aimed this way needs its target chosen in doubles, as Showdown's
/// `targetTypeChoices`.
pub(crate) const fn needs_target(target: MoveTarget) -> bool {
    matches!(
        target,
        MoveTarget::Normal
            | MoveTarget::Any
            | MoveTarget::AdjacentAlly
            | MoveTarget::AdjacentAllyOrSelf
            | MoveTarget::AdjacentFoe
    )
}

/// Whether a user can aim a move this way at a position, as Showdown's `validTargetLoc`
/// in doubles and singles, where every position is next to every other. The position has
/// to be one the battle has.
pub(crate) fn valid_target(kind: MoveTarget, user: Position, target: Position) -> bool {
    let is_self = user == target;
    let is_foe = user.side != target.side;
    match kind {
        MoveTarget::RandomNormal | MoveTarget::Scripted | MoveTarget::Normal | MoveTarget::Any => {
            !is_self
        }
        MoveTarget::AdjacentAlly => !is_self && !is_foe,
        MoveTarget::AdjacentAllyOrSelf => !is_foe,
        MoveTarget::AdjacentFoe => is_foe,
        _ => false,
    }
}

/// The stat changes in a move's data, in the order Showdown makes them.
pub(crate) fn boosts(data: &Move) -> Vec<(BoostStat, i8)> {
    data.boosts
        .as_ref()
        .map(|table| changes(table, &ps_data::to_id(&data.name)))
        .unwrap_or_default()
}

/// The stat changes in a table from a move's data, in the order Showdown makes them:
/// the order its data lists them, which is Showdown's usual order unless the move is
/// in [`LISTED_ORDER`].
pub(crate) fn changes(table: &BoostsTable, id: &str) -> Vec<(BoostStat, i8)> {
    let stage = |stat| match stat {
        BoostStat::Atk => table.atk,
        BoostStat::Def => table.def,
        BoostStat::Spa => table.spa,
        BoostStat::Spd => table.spd,
        BoostStat::Spe => table.spe,
        BoostStat::Accuracy => table.accuracy,
        BoostStat::Evasion => table.evasion,
    };
    let order = LISTED_ORDER
        .iter()
        .find(|(listed, _)| *listed == id)
        .map_or(&crate::Boosts::STATS[..], |(_, order)| order);
    order
        .iter()
        .filter_map(|&stat| stage(stat).map(|change| (stat, change)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listed_orders_have_every_stat_the_data_has() {
        let patch = ps_data::latest();
        for (id, order) in LISTED_ORDER {
            let data = patch.moves[id];
            let table = data.boosts.as_ref().unwrap();
            let count = [
                table.atk,
                table.def,
                table.spa,
                table.spd,
                table.spe,
                table.accuracy,
                table.evasion,
            ]
            .iter()
            .flatten()
            .count();
            assert_eq!(boosts(data).len(), count, "{id}");
            assert_eq!(order.len(), count, "{id}");
        }
    }
}
