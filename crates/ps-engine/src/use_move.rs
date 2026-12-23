//! A Pokémon using a move: Showdown's `runMove`, `useMove` and the steps of a hit, for
//! the moves the engine can use (`moves.rs`).
//!
//! In order: its targets are found (`targets.rs`). Chilly Reception's joke is told
//! (`moves/chillyreception.rs`). Sleep, a flinch, Throat Chop, a foe's Imprison,
//! confusion or paralysis may stop the move (`move_checks.rs`). PP is taken, or the move
//! can't be used if there's none left. The log says the move was used. Damp may stop it,
//! and if not, Metronome's condition counts it (Showdown's `TryMove`, `move_result.rs`).
//! The move's own checks that it can be used come next, as Rest's and Protect's
//! (`move_checks.rs`). Then the steps that decide which targets it reaches run
//! (`hit_steps.rs`), unless it's aimed at the whole field or a side, which it always
//! reaches, as Showdown's `tryMoveHit`; the move counts as having worked if it reaches one
//! (`move_result.rs`). Then an attack hits them (`attack.rs`). A status move changes
//! stats, heals, gives a status, or does what its code does instead; Showdown writes
//! `-fail` for one only where something said it failed: healing at full HP, a status that
//! can't start (`set_status.rs`), forcing a switch with no one to bring in, or its code.
//! A move such as Roar marks its target to be forced out (`drag.rs`). Stats that can't go
//! any further say so on their own lines. Last, effects that act after any move do.
//!
//! An attack such as Explosion makes its user faint just after the log says it was used,
//! before anything is hit.
//!
//! A move with nobody to hit, as one aimed only at an ally in singles or at a partner
//! that has fainted, is marked `[notarget]` and fails, after its PP is taken. Its `move`
//! line names whom it was aimed at, or `null` for nobody.
//!
//! A move that fails or misses changes the `move` line already written: Showdown adds
//! `[still]` or `[miss]` to it, and `[still]` hides its target. A spread move adds
//! `[spread]` and the positions it hit.
//!
//! Rolls during a move are named after its user's position, the move, and how many
//! times that position has used it this turn: `t1:p2a:spite:p1a:accuracy`.

use ps_data::{MoveCategory, MoveFlag};
use serde::{Deserialize, Serialize};

use crate::attack::{self, Attack};
use crate::battle::Battle;
use crate::conditions::{ChoiceLock, Volatile};
use crate::drag;
use crate::effects;
use crate::hit_steps;
use crate::move_checks;
use crate::move_result;
use crate::moves::{self, Usable};
use crate::recharge;
use crate::set_status::Outcome;
use crate::targets;
use crate::trace::Holding;
use crate::{
    AbilityId, Arg, Effect, EffectMoment, Handler, HpInfo, LineKind, Moment, MoveId, MoveTarget,
    PokemonId, Position, Question, RollId, Stage, StepError, Tag,
};

/// A move chosen for this turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct MoveAction {
    pub user: PokemonId,
    pub id: Chosen,
    /// The position it's aimed at, for moves that need one chosen.
    pub target: Option<Position>,
    /// Its user Mega Evolves first (`mega.rs`).
    pub mega: bool,
}

/// What a Pokémon chose to use: a move, or Recharge, which Showdown chooses like a move
/// but isn't one (`recharge.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Chosen {
    Move(MoveId),
    Recharge,
}

/// Uses a move, if its user is still on the field.
pub(crate) fn run(battle: &mut Battle<'_>, action: MoveAction) -> Result<(), StepError> {
    let user = action.user;
    let id = match action.id {
        Chosen::Move(id) => id,
        Chosen::Recharge => return recharge::run(battle, user),
    };
    let Some(position) = battle.state.position(user) else {
        return Ok(());
    };
    if battle.state.pokemon(user).hp() == 0 {
        return Ok(());
    }
    let usable = moves::usable(battle, id)?;
    move_result::begin(battle, user);
    // Showdown's active move, which Mold Breaker makes ignore others' abilities until
    // the action ends (`turn.rs` clears it).
    battle.start_active_move(user);
    let name = Effect::Move(id).name();
    let aim = targets::aim(
        battle,
        user,
        id,
        action.target,
        battle.next_use(position, name),
    )?;
    // Chilly Reception's joke comes first in Showdown's `BeforeMove`, at priority 100.
    moves::before_move(battle, user, id);
    if move_checks::stopped_before(battle, user, position, id)? {
        // Showdown's `MoveAborted`.
        moves::charge::move_aborted(battle, user, id);
        return Ok(());
    }

    if !take_pp(battle, user, id) {
        return Ok(());
    }
    battle.state.pokemon_mut(user).set_last_move(id);
    lock_choice(battle, user, id);
    let occurrence = battle.count_use(position, name);
    let after = after_move_name(battle, position, name, occurrence);
    let shown = aim.shown.map_or(Arg::Text("null".into()), |shown| {
        Arg::Pokemon(battle.pokemon_ref(shown))
    });
    let args = vec![
        Arg::Pokemon(battle.pokemon_ref(user)),
        Arg::Effect(Effect::Move(id)),
        shown,
    ];
    moves::modify_move(battle, &usable, user);
    battle.add_move_line(args);
    say_drawn(battle, &aim);
    pressure(battle, &usable, user, &aim.targets);
    // With somebody to aim at, even if there's nobody to hit, Damp may stop the move, and
    // Explosion and the like make their user faint before anything is hit.
    let goes_on = aim.shown.is_none() || move_result::try_move(battle, user, &usable)?;
    if goes_on && aim.shown.is_some() {
        battle.self_destruct(&usable, user);
    }
    if goes_on && aim.targets.is_empty() {
        battle.attr_last_move(Tag::NoTarget, None);
        battle.add(LineKind::Fail, vec![Arg::Pokemon(battle.pokemon_ref(user))]);
    }
    // A move with no target ends here, as does one that's stopped or fails its own check.
    if !goes_on || aim.targets.is_empty() || !move_checks::passes_own_check(battle, &usable, user) {
        effects::after_move(battle, after, own_after_move(battle, user, id))?;
        battle.resolve_move_faints();
        return Ok(());
    }

    // Showdown decides a move is a spread move before any target is checked.
    let spread = aim.targets.len() > 1;
    let accuracy = |battle: &Battle<'_>, target| RollId {
        turn: battle.state.turn(),
        moment: Moment::Effect(attack::moment(battle, position, name, user, target, None)),
        occurrence,
        question: Question::Accuracy,
    };
    let reached = if !move_checks::prepared(battle, &usable, user, occurrence)? {
        Vec::new()
    } else if targets::at_field_or_side(usable.data.target) {
        aim.targets.clone()
    } else {
        hit_steps::reached(battle, &usable, user, &aim.targets, spread, accuracy)?
    };
    move_result::finish(battle, user, !reached.is_empty());
    if usable.data.category == MoveCategory::Status {
        if let Some(&target) = reached.first() {
            status_move(battle, &usable, user, target, occurrence)?;
            battle.resolve_hit_faints(user);
        }
    } else {
        let attack = Attack {
            usable: &usable,
            user,
            position,
            targets: reached,
            // Showdown's `target` once the targets are known is the last of them. With
            // none, the attack reaches nobody, and it isn't used.
            aimed_at: aim.targets.last().copied().or(aim.shown).unwrap_or(user),
            spread,
            occurrence,
        };
        attack::run(battle, &attack)?;
    }

    effects::after_move(battle, after, own_after_move(battle, user, id))?;
    battle.resolve_move_faints();
    Ok(())
}

/// The name of the check for effects that act once the move is done.
fn after_move_name(
    battle: &Battle<'_>,
    position: Position,
    name: crate::EffectName,
    occurrence: u8,
) -> RollId {
    RollId {
        turn: battle.state.turn(),
        moment: Moment::Effect(EffectMoment {
            user: position,
            effect: name,
            target: None,
            hit: None,
            stage: Some(Stage::AfterMove),
        }),
        occurrence,
        question: Question::EffectOrder,
    }
}

/// What a status move does to the target it reached. It fails if its own check that it
/// can hit says no, as Showdown's `onTryHit` for it, which runs as the move hits, after
/// accuracy; then at a substitute that it doesn't get past (`moves/substitute.rs`).
fn status_move(
    battle: &mut Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    target: PokemonId,
    occurrence: u8,
) -> Result<(), StepError> {
    if let Some(try_hit) = usable.hooks.and_then(|hooks| hooks.try_hit) {
        let effect = Effect::Move(usable.id);
        battle.trace_handler(effect, Holding::Pokemon(user), Handler::TryHit);
        if !try_hit(battle, user, target) {
            battle.add(LineKind::Fail, vec![Arg::Pokemon(battle.pokemon_ref(user))]);
            battle.attr_last_move(Tag::Still, None);
            return Ok(());
        }
    }
    if !targets::at_field_or_side(usable.data.target)
        && moves::substitute::hits_substitute(battle, usable, user, target)
    {
        battle.add(LineKind::Fail, vec![Arg::Pokemon(battle.pokemon_ref(user))]);
        battle.attr_last_move(Tag::Still, None);
        return Ok(());
    }
    apply(battle, usable, user, target, occurrence)
}

/// What the user's conditions do after its move, to run with the other effects that act
/// then: Charge ending after an Electric move.
fn own_after_move(
    battle: &Battle<'_>,
    user: PokemonId,
    id: MoveId,
) -> Option<(PokemonId, Effect, effects::Hook)> {
    moves::charge::after_move(battle, user, id).map(|(effect, hook)| (user, effect, hook))
}

/// A Choice item locks its holder into the move it uses, as Showdown's `onModifyMove`
/// for it, unless it's locked already. The lock keeps the move (`conditions/choicelock.rs`).
fn lock_choice(battle: &mut Battle<'_>, user: PokemonId, id: MoveId) {
    let choice = battle
        .state
        .pokemon(user)
        .item()
        .is_some_and(|item| battle.patch.items[item.as_str()].is_choice == Some(true));
    if choice
        && battle
            .state
            .pokemon(user)
            .volatiles()
            .get::<ChoiceLock>()
            .is_none()
    {
        let lock = Volatile::ChoiceLock(ChoiceLock { move_id: id });
        battle.start_volatile(user, lock, None);
    }
}

/// Says which Pokémon's ability drew the move to it, as Lightning Rod does, once the
/// `move` line names it (`targets.rs`).
fn say_drawn(battle: &mut Battle<'_>, aim: &targets::Aim) {
    if let Some((holder, ability)) = aim.drawn_by {
        let args = vec![
            Arg::Pokemon(battle.pokemon_ref(holder)),
            Arg::Effect(Effect::Ability(ability)),
        ];
        battle.add(LineKind::Activate, args);
    }
}

/// Takes another PP for each Pokémon the move is aimed at whose Pressure counts against
/// it, as Showdown's `DeductPP` event: a foe's, not an ally's. A move aimed at the whole
/// field counts its user's foes; one aimed at either side, none. Some moves, such as
/// those that strike later, name every foe in their data instead. A move with no target
/// left counts nobody.
fn pressure(battle: &mut Battle<'_>, usable: &Usable, user: PokemonId, targets: &[PokemonId]) {
    // Struggle has no PP to take.
    if targets.is_empty() || moves::struggle::is(usable.id) {
        return;
    }
    let pressured: Vec<PokemonId> = if usable.data.flags.contains(&MoveFlag::Mustpressure) {
        battle.foes(user)
    } else {
        match usable.data.target {
            MoveTarget::All => battle.foes(user),
            MoveTarget::AllySide | MoveTarget::FoeSide => Vec::new(),
            _ => targets.to_vec(),
        }
    };
    let pressure = AbilityId::new("pressure").expect("an ability");
    let extra = pressured
        .iter()
        .filter(|&&id| id.side != user.side && battle.state.pokemon(id).ability() == pressure)
        .count();
    if extra == 0 {
        return;
    }
    let id = usable.id;
    let pp = battle
        .state
        .pokemon(user)
        .moves()
        .iter()
        .find(|slot| slot.id == id)
        .expect("a chosen move is one of its user's")
        .pp;
    let extra = u8::try_from(extra).expect("at most a few foes");
    battle.set_pp(user, id, pp.saturating_sub(extra));
}

/// Takes a PP for the move, or says it can't be used if there's none left. The move
/// counts as used either way. Struggle isn't one of its user's moves, and takes none.
fn take_pp(battle: &mut Battle<'_>, user: PokemonId, id: MoveId) -> bool {
    if moves::struggle::is(id) {
        return true;
    }
    let slot = battle
        .state
        .pokemon_mut(user)
        .moves_mut()
        .iter_mut()
        .find(|slot| slot.id == id)
        .expect("a chosen move is one of its user's");
    slot.used = true;
    let pp = slot.pp;
    if pp == 0 {
        let args = vec![
            Arg::Pokemon(battle.pokemon_ref(user)),
            Arg::Text("nopp".into()),
            Arg::Effect(Effect::Move(id)),
        ];
        battle.add(LineKind::Cant, args);
        return false;
    }
    battle.set_pp(user, id, pp - 1);
    true
}

/// What a move does on hitting, as Showdown's `runMoveEffects` for one target, then
/// its forcing the target out, in the move's `occurrence`th use this turn.
fn apply(
    battle: &mut Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    target: PokemonId,
    occurrence: u8,
) -> Result<(), StepError> {
    let id = usable.id;
    let boosts = moves::boosts(usable.data);
    if !boosts.is_empty() {
        battle.boost(target, &boosts, Some(user), Effect::Move(id), false)?;
    }
    if let Some((numerator, denominator)) = usable.data.heal {
        let pokemon = battle.state.pokemon(target);
        let (hp, max) = (u32::from(pokemon.hp()), u32::from(pokemon.stats().hp));
        if hp >= max {
            let args = vec![
                Arg::Pokemon(battle.pokemon_ref(target)),
                Arg::Text("heal".into()),
            ];
            battle.add(LineKind::Fail, args);
            battle.attr_last_move(Tag::Still, None);
            return Ok(());
        }
        // Showdown rounds to the nearest, halves up, and heals at least 1.
        let amount = ((max * numerator * 2 + denominator) / (denominator * 2)).max(1);
        let healed = u16::try_from((hp + amount).min(max)).expect("it's at most the maximum");
        battle.set_hp(target, healed);
        let line = vec![
            Arg::Pokemon(battle.pokemon_ref(target)),
            Arg::Hp(battle.hp_info(target)),
        ];
        battle.add_with_hp(target, LineKind::Heal, line);
    }
    // A status that can't start stops the rest of what the move does, saying nothing
    // more.
    if let Some(status) = usable.data.status
        && battle.try_set_status(target, status, user, Effect::Move(id))? != Outcome::Started
    {
        return Ok(());
    }
    // Roar fails if there's no one to bring in. Nothing ported forces a switch and does
    // anything else.
    if usable.data.force_switch == Some(true) {
        if !battle.can_bring_in(target.side) {
            battle.add(LineKind::Fail, vec![Arg::Pokemon(battle.pokemon_ref(user))]);
            battle.attr_last_move(Tag::Still, None);
            return Ok(());
        }
        let position = battle
            .state
            .position(user)
            .expect("its user is on the field");
        let name = Effect::Move(usable.id).name();
        let moment = attack::moment(battle, position, name, user, target, None);
        let dragged_in = drag::roll_name(battle, moment, occurrence);
        battle.force_out(user, target, dragged_in);
    }
    let hit = usable.hooks.map(|hooks| hooks.hit);
    if hit.is_some() {
        battle.trace_handler(Effect::Move(id), Holding::Pokemon(user), Handler::Hit);
    }
    if let Some(hit) = hit
        && !hit(battle, user, target)?
    {
        battle.add(LineKind::Fail, vec![Arg::Pokemon(battle.pokemon_ref(user))]);
        battle.attr_last_move(Tag::Still, None);
    }
    // Memento makes its user faint once it has hit, as Showdown's `faint`: straight to
    // 0 HP, with no line until the faint is told.
    if usable.data.selfdestruct == Some(ps_data::SelfDestruct::IfHit) {
        battle.set_hp(user, 0);
        battle.queue_faint(user);
    }
    Ok(())
}

impl Battle<'_> {
    /// A Pokémon's HP and status now, for the log.
    pub(crate) fn hp_info(&self, id: PokemonId) -> HpInfo {
        let pokemon = self.state.pokemon(id);
        HpInfo {
            hp: pokemon.hp(),
            max_hp: pokemon.stats().hp,
            status: pokemon.status(),
        }
    }
}
