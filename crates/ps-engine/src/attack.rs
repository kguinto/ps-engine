//! What an attack does once its targets are known: Showdown's `hitStepMoveHitLoop`.
//!
//! A multi-hit move rolls how many times it hits (`t1:p1a:bulletseed:hits`): 2 to 5,
//! likelier 2 or 3, as Showdown samples them. Each hit goes through every target
//! (`one_hit.rs`), and Showdown then checks for effects waiting to act (`Update`), such
//! as a Sitrus Berry to eat, named for the hit (`t1:p1a:bulletseed:hit2:effect-order`),
//! and once more after the last hit (`…:after-hits:effect-order`). After the last hit, a
//! multi-hit move says how many times it hit, a move with recoil hurts its user by a
//! share of all the damage, Steel Beam by half its maximum HP if it did any damage, a
//! one-hit knockout move that knocked its target out says so (`-ohko`), and a spread
//! move says which positions it hit. Once waiting effects have been checked, the
//! effects of the targets the last hit reached act, as freeze thaws after Scald
//! (Showdown's `AfterMoveSecondary`, `after_move_secondary.rs`), even when Sheer Force
//! took the move's side effects away, as in Champions from 2026.9.9, then the
//! `EmergencyExit` event runs for each target (`emergency_exit.rs`). An attack that
//! reached none of its targets, or whose first hit affected none of them, fails, which
//! costs Steel Beam's user half its HP and makes a move such as High Jump Kick crash
//! (`moves/highjumpkick.rs`). A move with nobody to aim at never gets here
//! (`use_move.rs`). An attack that didn't fail then has a move such as Scale Shot
//! change its user's stats, and last the user's effects that act once it has attacked
//! do, such as Life Orb (Showdown's `AfterMoveSecondarySelf`,
//! `after_move_secondary_self.rs`). The `EmergencyExit` event runs for the user after a
//! crash, and after those effects.
//!
//! Recoil and the effects that act once the attack is done, such as Shell Bell, go by
//! the HP the hits took, which is no more than their targets had. Each target the last
//! hit did damage to keeps a record of the attack (`attacked_by.rs`), and counts how many
//! times it was hit, which Rage Fist asks: each hit of a multi-hit move.
//!
//! A hit that affects none of its targets, as one become immune since the first hit,
//! fails and ends the hits, uncounted, with no check for waiting effects after it. If
//! it was the first hit, as one at a target revived and waiting in its slot, nothing
//! that comes after the last hit happens either, not even the hit count, as Showdown's
//! `hitStepMoveHitLoop` gives up then.
//! Hits also stop early once every target is out of HP, once the user is if it has one
//! target, or once the user has fallen asleep. A move such as Triple Axel checks its
//! accuracy before each hit after the first (`t1:p1a:tripleaxel:p2a:hit2:accuracy`,
//! `multiaccuracy.rs`), and stops at a miss. Pokémon knocked out faint after the last
//! hit, before the hit count and recoil (`faint.rs`).
//!
//! Dragon Darts, aimed at two, hits each once, the first then the second. Its first hit
//! makes the `move` line name the Pokémon hit, its second writes an `-anim` line naming
//! its own, and it never says how many times it hit (`smart_target.rs`).

use ps_data::{MoveFlag, MultiHit, StatusId};

use crate::after_move_secondary;
use crate::after_move_secondary_self;
use crate::battle::Battle;
use crate::drain_and_recoil;
use crate::effects;
use crate::emergency_exit;
use crate::moves::{self, Usable};
use crate::multiaccuracy;
use crate::one_hit;
use crate::smart_target;
use crate::trace::Bearer;
use crate::{
    Arg, Effect, EffectMoment, EffectName, Handler, LineKind, Moment, MoveId, PokemonId, Position,
    Question, RollId, RollTarget, RollValue, Stage, StepError, Tag,
};

/// An attack on the targets it reached.
pub(crate) struct Attack<'a> {
    pub usable: &'a Usable,
    pub user: PokemonId,
    /// Where its user is, for the names of its rolls.
    pub position: Position,
    /// Whom it reached, in order.
    pub targets: Vec<PokemonId>,
    /// The last of the Pokémon it was aimed at, whether it reached them or not.
    pub aimed_at: PokemonId,
    /// Whether it was aimed at more than one Pokémon, which weakens it.
    pub spread: bool,
    /// Whether it hits each of its targets once, as Dragon Darts can
    /// (`smart_target.rs`).
    pub smart: bool,
    /// Which use of the move this is in the turn.
    pub occurrence: u8,
}

/// When a roll during a move happens, for its name: who it's applied to, and which hit
/// of a multi-hit move.
pub(crate) fn moment(
    battle: &Battle<'_>,
    user_at: Position,
    effect: EffectName,
    user: PokemonId,
    target: PokemonId,
    hit: Option<u8>,
) -> EffectMoment {
    let target = if target == user {
        RollTarget::User
    } else {
        RollTarget::Position(battle.state.position(target).expect("it's on the field"))
    };
    EffectMoment {
        user: user_at,
        effect,
        target: Some(target),
        hit,
        stage: None,
    }
}

/// The attack's hits on its targets, then what its user's effects do once it's done.
/// Says whether any hit affected a target, which Showdown counts as the move working
/// (`move_result.rs`).
///
/// # Errors
///
/// If a roll can't be made, or a hit needs something that isn't ported.
pub(crate) fn run(battle: &mut Battle<'_>, attack: &Attack<'_>) -> Result<bool, StepError> {
    let data = attack.usable.data;
    let mut total = 0;
    let mut hit_any = false;
    if !attack.targets.is_empty() {
        let bond = attack.usable.parental_bond;
        if let Some(active) = &mut battle.active_move {
            active.multihit = attack.usable.multihit.is_some() || bond;
        }
        let hits = if bond { 2 } else { hits(battle, attack)? };
        let smart_move = smart_target::is(data);
        let each_once = attack.smart && attack.targets.len() > 1;
        let mut done: u8 = 0;
        // Whom the last hit did damage to, and how much, which they keep a record of: for
        // Dragon Darts aimed at two, each target's own hit.
        let mut last: Vec<(PokemonId, u32)> = Vec::new();
        // For Dragon Darts aimed at two: whom the hit made last affected, and how much.
        let mut smart_last = None;
        for hit in 1..=hits {
            // Hits stop once every target is out of HP, or once the user is, if it has
            // only one target, or once the user has fallen asleep, as from Effect Spore
            // (moves that can be used asleep, which go on, aren't ported).
            let asleep = battle.state.pokemon(attack.user).status() == Some(StatusId::Slp);
            if (hit > 1 && asleep)
                || attack
                    .targets
                    .iter()
                    .all(|&id| battle.state.pokemon(id).hp() == 0)
            {
                break;
            }
            let number = (attack.usable.multihit.is_some() || bond).then_some(hit);
            // Dragon Darts aimed at two hits one of them each time.
            let each = each_once.then(|| Attack {
                targets: vec![attack.targets[usize::from(hit - 1)]],
                ..*attack
            });
            let this_hit = each.as_ref().unwrap_or(attack);
            smart_last = None;
            if smart_move {
                show_hit(battle, this_hit, hit);
            }
            // A move such as Triple Axel checks its accuracy again before each later hit,
            // and stops at a miss without saying so.
            if hit > 1
                && attack.usable.multiaccuracy
                && !multiaccuracy::hits_again(battle, attack, number)?
            {
                break;
            }
            let Some(dealt) = one_hit::hit(battle, this_hit, number, bond && hit > 1, total)?
            else {
                // Showdown keeps no record of a hit that affected nobody, though Dragon
                // Darts aimed at two keeps each target's own hit.
                if each.is_none() {
                    last.clear();
                }
                break;
            };
            total += dealt.iter().map(|&(_, amount)| amount).sum::<u32>();
            smart_last = dealt.first().copied();
            if each.is_some() {
                last.extend(dealt);
            } else {
                last = dealt;
            }
            done += 1;
            if battle.state.pokemon(attack.user).hp() == 0 && attack.targets.len() == 1 {
                break;
            }
        }
        hit_any = done > 0;
        // Showdown's `hitStepMoveHitLoop` gives up on an attack whose first hit affected
        // nobody before anything below: no hit count, no records, no `Update`.
        if hit_any {
            // The hits' knockouts are told now, before the hit count and recoil.
            battle.resolve_hit_faints(attack.user)?;
            // Whom the last hit reached, which the effects that act once it's done ask.
            let reached: Vec<PokemonId> = last.iter().map(|&(target, _)| target).collect();
            let none_to_one = moves::struggle::costs_without_damage(battle, &last);
            // Then, as in Showdown, the targets keep their records, even one that fainted,
            // and count the hits for Rage Fist: Dragon Darts aimed at two hit each once.
            let times = if each_once { 1 } else { u16::from(done) };
            keep_records(battle, attack.user, &last, times);
            // Parental Bond says so only if it hit twice.
            if (attack.usable.multihit.is_some() && !smart_move) || (bond && done > 1) {
                let args = vec![
                    battle.pokemon_arg(attack.targets[0]),
                    Arg::Number(i32::from(done)),
                ];
                battle.add(LineKind::HitCount, args);
            }
            // Showdown takes it only when the hits did damage (`totalDamage`), or for Struggle
            // when the last did none to a target: a hit that did none isn't a failed move. That
            // has changed between patches (`moves/struggle.rs`).
            drain_and_recoil::recoil(battle, attack.user, attack.usable, total, none_to_one)?;
            // A one-hit knockout move says so once its target has fainted.
            if data.ohko.is_some() && battle.state.pokemon(attack.targets[0]).hp() == 0 {
                battle.add(LineKind::Ohko, Vec::new());
            }
            battle.check_waiting_in_move(attack, None, Some(Stage::AfterHits))?;
            // Before 2026.9.9, Sheer Force stops both (`after_move_secondary.rs`).
            if !after_move_secondary::suppressed(battle, attack) {
                after_move_secondary::run(battle, attack, &reached, total)?;
                let exits = emergency_exit::hits_damage(attack, smart_last, total, &last);
                emergency_exit::after_hits(battle, &exits)?;
            }
        }
    }
    // An attack whose first hit affected none of its targets reached none, as Showdown
    // says.
    if attack.spread {
        let reached = if hit_any { &attack.targets[..] } else { &[] };
        mark_spread(battle, reached)?;
    }
    if !hit_any {
        move_failed(battle, attack)?;
        return Ok(false);
    }
    boost_self(battle, attack)?;
    after_secondary_self(battle, attack, total)?;
    Ok(true)
}

/// A move such as Scale Shot changes its user's stats once it has attacked a target.
fn boost_self(battle: &mut Battle<'_>, attack: &Attack<'_>) -> Result<(), StepError> {
    if let Some(own) = &attack.usable.data.self_boost {
        let changes = moves::changes(&own.boosts, attack.usable.id.as_str());
        battle.boost(
            attack.user,
            &changes,
            Some(attack.user),
            Effect::Move(attack.usable.id),
            true,
        )?;
    }
    Ok(())
}

/// An attack that reached none of its targets, or whose first hit affected none of
/// them, failed: Showdown's `MoveFail`, as High Jump Kick crashes, then the
/// `EmergencyExit` event for the user, unless it was aimed at itself.
fn move_failed(battle: &mut Battle<'_>, attack: &Attack<'_>) -> Result<(), StepError> {
    let Some(move_fail) = attack.usable.attack.and_then(|hooks| hooks.move_fail) else {
        return Ok(());
    };
    let effect = Effect::Move(attack.usable.id);
    battle.trace_handler(effect, Bearer::Pokemon(attack.user), Handler::MoveFail);
    let before = battle.state.pokemon(attack.user).hp();
    move_fail(battle, attack.usable, attack.user)?;
    if attack.aimed_at != attack.user {
        emergency_exit::after_user_damage(battle, attack.user, before)?;
    }
    Ok(())
}

/// The targets the last hit affected keep a record of the attack and how much it did
/// (`attacked_by.rs`), and count `times` more hits, unless the user hit itself.
fn keep_records(battle: &mut Battle<'_>, user: PokemonId, last: &[(PokemonId, u32)], times: u16) {
    for &(target, damage) in last {
        if target != user {
            battle.record_attack(target, user, damage);
            let before = battle.state.pokemon(target).times_attacked();
            battle.write_times_attacked(target, before.saturating_add(times));
        }
    }
}

/// Showdown's `AfterMoveSecondarySelf`, once the attack has hit a target. Showdown
/// skips it for a move whose side effects Sheer Force took away, so Life Orb doesn't
/// hurt then, and for Future Sight's hit, which runs Life Orb's itself
/// (`moves/futuresight.rs`). If the attack wasn't aimed at its user, the
/// `EmergencyExit` event then runs for the user (`emergency_exit.rs`).
fn after_secondary_self(
    battle: &mut Battle<'_>,
    attack: &Attack<'_>,
    total: u32,
) -> Result<(), StepError> {
    if !attack.usable.data.flags.contains(&MoveFlag::Futuremove)
        && !effects::drops_side_effects(battle, attack.user, attack.usable.data)
    {
        let used = after_move_secondary_self::Used {
            usable: attack.usable,
            target: attack.aimed_at,
            targets: &attack.targets,
            total_damage: total,
        };
        let before = battle.state.pokemon(attack.user).hp();
        after_move_secondary_self::run(battle, attack.user, &used)?;
        if attack.aimed_at != attack.user {
            emergency_exit::after_user_damage(battle, attack.user, before)?;
        }
    }
    Ok(())
}

/// Shows whom a hit of Dragon Darts hits: the first makes the `move` line name it, a
/// later one writes an `-anim` line.
fn show_hit(battle: &mut Battle<'_>, this_hit: &Attack<'_>, hit: u8) {
    let target = this_hit.targets[0];
    if hit == 1 {
        battle.retarget_last_move(target);
    } else {
        let args = vec![
            battle.pokemon_arg(this_hit.user),
            Arg::Effect(Effect::Move(this_hit.usable.id)),
            battle.pokemon_arg(target),
        ];
        battle.add_anim_line(args);
    }
}

/// Marks a spread move's `move` line `[spread]`, with the positions of the targets it
/// reached once the steps of a hit were done, as Showdown's `trySpreadMoveHit`.
pub(crate) fn mark_spread(battle: &mut Battle<'_>, targets: &[PokemonId]) -> Result<(), StepError> {
    let hit: Vec<String> = targets
        .iter()
        .filter_map(|&id| battle.state.position(id))
        .map(|at| at.to_string())
        .collect();
    battle.attr_last_move(Tag::Spread, Some(Arg::Text(hit.join(",").into())))
}

/// How many times the attack hits. Showdown samples 2 to 5 hits from a list in which
/// 2 and 3 come seven times each and 4 and 5 three times each.
fn hits(battle: &mut Battle<'_>, attack: &Attack<'_>) -> Result<u8, StepError> {
    match attack.usable.multihit {
        None => Ok(1),
        Some(MultiHit::Fixed(hits)) => Ok(hits),
        Some(MultiHit::Range(..)) => {
            let list: Vec<RollValue> = [(2, 7), (3, 7), (4, 3), (5, 3)]
                .iter()
                .flat_map(|&(hits, times)| std::iter::repeat_n(RollValue::Number(hits), times))
                .collect();
            let name = RollId {
                turn: battle.state.turn(),
                moment: Moment::Effect(EffectMoment {
                    user: attack.position,
                    effect: Effect::Move(attack.usable.id).name(),
                    target: None,
                    hit: None,
                    stage: None,
                }),
                occurrence: attack.occurrence,
                question: Question::Hits,
            };
            match battle.dice.sample(name, &list)? {
                RollValue::Number(hits) => Ok(hits),
                _ => unreachable!("only numbers are listed"),
            }
        }
    }
}

impl Battle<'_> {
    /// Showdown's check for effects waiting to act (`Update`) during an attack: after
    /// each hit, named for that hit of a multi-hit move, and once more after the last,
    /// named `after-hits`.
    pub(crate) fn check_waiting_in_move(
        &mut self,
        attack: &Attack<'_>,
        hit: Option<u8>,
        stage: Option<Stage>,
    ) -> Result<(), StepError> {
        let used = (attack.position, attack.usable.id, attack.occurrence);
        self.check_waiting_in_use(used, hit, stage)
    }

    /// The same check during any move whose user is at a position, in the move's
    /// `occurrence`th use this turn: a status move checks after it has acted on its
    /// targets, and once more after that (`status_move.rs`), as Showdown's
    /// `hitStepMoveHitLoop` does for every move aimed at Pokémon.
    pub(crate) fn check_waiting_in_use(
        &mut self,
        (position, id, occurrence): (Position, MoveId, u8),
        hit: Option<u8>,
        stage: Option<Stage>,
    ) -> Result<(), StepError> {
        let name = RollId {
            turn: self.state.turn(),
            moment: Moment::Effect(EffectMoment {
                user: position,
                effect: Effect::Move(id).name(),
                target: None,
                hit,
                stage,
            }),
            occurrence,
            question: Question::EffectOrder,
        };
        effects::update(self, name)
    }
}
