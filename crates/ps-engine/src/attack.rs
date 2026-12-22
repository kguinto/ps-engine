//! What an attack does once its targets are known: Showdown's `hitStepMoveHitLoop` and
//! `spreadMoveHit`.
//!
//! A multi-hit move rolls how many times it hits (`t1:p1a:bulletseed:hits`): 2 to 5,
//! likelier 2 or 3, as Showdown samples them. Each hit goes through every target in
//! steps: the user's effects act as it's about to hit each target, as a gem is used up
//! (Showdown's `TryPrimaryHit`), the damage to each is worked out (`damage.rs`), then
//! dealt, writing a `-damage` line even when it's 0, as Showdown does, with a draining
//! move healing its user after each by a share of the HP it took. An attack with no power against a target, as Pollen Puff against an ally, does no damage to it and writes no line. Then the attack's own code for hitting runs, as Pollen Puff's healing (`moves.rs`'s `AttackHooks`). Then come changes to the user's stats and side effects
//! (`side_effects.rs`), with a move such as U-turn marking its user to switch out before
//! them (`self_switch.rs`), then a move such as Dragon Tail marks its targets to be forced
//! out (`drag.rs`), then the targets' effects that react to being hurt (Showdown's
//! `DamagingHit`), such as Rough Skin. Showdown then checks for effects waiting to act
//! (`Update`), such as a Sitrus Berry to eat, named for the hit
//! (`t1:p1a:bulletseed:hit2:effect-order`), and once more after the last hit
//! (`…:after-hits:effect-order`). After the last hit, a multi-hit move says how many times it hit, a move with
//! recoil hurts its user by a share of all the damage, Steel Beam by half its maximum HP
//! if it did any damage, a one-hit knockout move that
//! knocked its target out says so (`-ohko`), and a spread move says which positions it
//! hit. An attack that reached none of its targets fails, which costs Steel Beam's user
//! half its HP. Then a move such as Scale Shot changes its user's stats. Last, the user's effects
//! that act once it has attacked do, such as Life Orb (Showdown's
//! `AfterMoveSecondarySelf`).
//!
//! Recoil and the effects that act once the attack is done, such as Shell Bell, go by
//! the HP the hits took, which is no more than their targets had.
//!
//! Hits stop early once every target is out of HP, or once the user is if it has one
//! target. A move such as Triple Axel checks its accuracy before each hit after the
//! first (`t1:p1a:tripleaxel:p2a:hit2:accuracy`), and stops at a miss. Pokémon knocked out faint after the last hit, before the hit count and
//! recoil (`faint.rs`).

use ps_data::{MoveFlag, MultiHit, SelfSwitch};

use crate::battle::Battle;
use crate::damage::{self, Hit};
use crate::drag;
use crate::effects;
use crate::hit_steps;
use crate::moves::{self, AttackHooks, Usable};
use crate::side_effects;
use crate::trace::Holding;
use crate::{
    AbilityId, Arg, ConditionId, Effect, EffectMoment, EffectName, Handler, LineKind, Moment,
    MoveId, PokemonId, Position, Question, RollId, RollTarget, RollValue, Stage, StepError, Tag,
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
///
/// # Errors
///
/// If a roll can't be made, or a hit needs something that isn't ported.
pub(crate) fn run(battle: &mut Battle<'_>, attack: &Attack<'_>) -> Result<(), StepError> {
    let data = attack.usable.data;
    let mut total = 0;
    if !attack.targets.is_empty() {
        let bond = parental_bond(battle, attack);
        let hits = if bond { 2 } else { hits(battle, attack)? };
        let mut done: u8 = 0;
        for hit in 1..=hits {
            // Hits stop once every target is out of HP, or once the user is, if it has
            // only one target.
            if attack
                .targets
                .iter()
                .all(|&id| battle.state.pokemon(id).hp() == 0)
            {
                break;
            }
            let number = (data.multihit.is_some() || bond).then_some(hit);
            // A move such as Triple Axel checks its accuracy again before each later hit,
            // and stops at a miss without saying so.
            if hit > 1 && data.multiaccuracy == Some(true) && !hits_again(battle, attack, number)? {
                break;
            }
            total += hit_once(battle, attack, number, bond && hit > 1)?;
            done += 1;
            if battle.state.pokemon(attack.user).hp() == 0 && attack.targets.len() == 1 {
                break;
            }
        }
        // The hits' knockouts are told now, before the hit count and recoil.
        battle.resolve_hit_faints(attack.user);
        // Parental Bond says so only if it hit twice.
        if data.multihit.is_some() || (bond && done > 1) {
            let args = vec![
                Arg::Pokemon(battle.pokemon_ref(attack.targets[0])),
                Arg::Number(i32::from(done)),
            ];
            battle.add(LineKind::HitCount, args);
        }
        if let Some((numerator, denominator)) = data.recoil
            && total > 0
        {
            let amount = ((total * numerator * 2 + denominator) / (denominator * 2)).max(1);
            let recoil = Effect::Condition(ConditionId::new("recoil").expect("a condition"));
            battle.damage(attack.user, amount, Some((recoil, attack.user)));
        }
        // Showdown takes it only when the hits did damage (`totalDamage`): a hit that did
        // none costs nothing, and isn't a failed move either.
        if data.mind_blown_recoil == Some(true) && total > 0 {
            half_hp_recoil(battle, attack.user, attack.usable.id);
        }
        // A one-hit knockout move says so once its target has fainted.
        if data.ohko.is_some() && battle.state.pokemon(attack.targets[0]).hp() == 0 {
            battle.add(LineKind::Ohko, Vec::new());
        }
        battle.check_waiting_in_move(attack, None, Some(Stage::AfterHits))?;
    }
    if attack.spread {
        let hit: Vec<String> = attack
            .targets
            .iter()
            .filter_map(|&id| battle.state.position(id))
            .map(|at| at.to_string())
            .collect();
        battle.attr_last_move(Tag::Spread, Some(Arg::Text(hit.join(",").into())));
    }
    // An attack that reached none of its targets failed: Showdown's `MoveFail`.
    if let Some(move_fail) = attack.usable.attack.and_then(|hooks| hooks.move_fail)
        && attack.targets.is_empty()
    {
        let effect = Effect::Move(attack.usable.id);
        battle.trace_handler(effect, Holding::Pokemon(attack.user), Handler::MoveFail);
        move_fail(battle, attack.user);
    }
    if let Some(own) = &data.self_boost
        && !attack.targets.is_empty()
    {
        let changes = moves::changes(&own.boosts, attack.usable.id.as_str());
        battle.boost(
            attack.user,
            &changes,
            Some(attack.user),
            Effect::Move(attack.usable.id),
            true,
        )?;
    }
    // Showdown's `AfterMoveSecondarySelf`, once the attack has reached a target. Showdown
    // skips it for a move whose side effects Sheer Force took away, so Life Orb doesn't
    // hurt then, and for Future Sight's hit, which isn't ported.
    if !attack.targets.is_empty()
        && !effects::drops_side_effects(battle, attack.user, attack.usable.data)
    {
        let used = effects::Used {
            usable: attack.usable,
            target: attack.aimed_at,
            total_damage: total,
        };
        effects::after_move_secondary_self(battle, attack.user, &used);
    }
    Ok(())
}

/// Whether Parental Bond makes the attack hit twice, as Showdown's `onPrepareHit` for
/// it.
fn parental_bond(battle: &Battle<'_>, attack: &Attack<'_>) -> bool {
    let data = attack.usable.data;
    let parental_bond = AbilityId::new("parentalbond").expect("an ability");
    let flags = [
        MoveFlag::Noparentalbond,
        MoveFlag::Charge,
        MoveFlag::Futuremove,
    ];
    battle.state.pokemon(attack.user).ability() == parental_bond
        && data.multihit.is_none()
        && !attack.spread
        && data.ohko.is_none()
        && !flags.iter().any(|flag| data.flags.contains(flag))
}

/// Whether a move that checks its accuracy for each hit reaches its target again, at
/// hit `number` (`hit_steps.rs`).
fn hits_again(
    battle: &mut Battle<'_>,
    attack: &Attack<'_>,
    number: Option<u8>,
) -> Result<bool, StepError> {
    let target = attack.targets[0];
    let effect = Effect::Move(attack.usable.id).name();
    let name = RollId {
        turn: battle.state.turn(),
        moment: Moment::Effect(moment(
            battle,
            attack.position,
            effect,
            attack.user,
            target,
            number,
        )),
        occurrence: attack.occurrence,
        question: Question::Accuracy,
    };
    hit_steps::hits_again(battle, attack.usable, attack.user, target, name)
}

/// How many times the attack hits. Showdown samples 2 to 5 hits from a list in which
/// 2 and 3 come seven times each and 4 and 5 three times each.
fn hits(battle: &mut Battle<'_>, attack: &Attack<'_>) -> Result<u8, StepError> {
    match attack.usable.data.multihit {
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

/// One hit on every target, returning the damage dealt.
fn hit_once(
    battle: &mut Battle<'_>,
    attack: &Attack<'_>,
    number: Option<u8>,
    bond_again: bool,
) -> Result<u32, StepError> {
    let effect = Effect::Move(attack.usable.id).name();
    let hits: Vec<Hit<'_>> = attack
        .targets
        .iter()
        .map(|&target| Hit {
            usable: attack.usable,
            user: attack.user,
            target,
            spread: attack.spread,
            bond_again,
            moment: moment(battle, attack.position, effect, attack.user, target, number),
            occurrence: attack.occurrence,
        })
        .collect();
    for hit in &hits {
        try_primary_hit(battle, hit);
    }
    let hooks = attack.usable.attack.unwrap_or(AttackHooks::NONE);
    // `None` for no damage at all, from an attack with no power against the target.
    let mut amounts = Vec::with_capacity(hits.len());
    for hit in &hits {
        let powerless = hooks
            .powerless
            .is_some_and(|powerless| powerless(battle, attack.user, hit.target));
        amounts.push(if powerless {
            None
        } else {
            Some(damage::damage(battle, hit)?)
        });
    }
    let data = attack.usable.data;
    let mut dealt = Vec::with_capacity(hits.len());
    for (hit, &amount) in hits.iter().zip(&amounts) {
        let Some(amount) = amount else {
            dealt.push(None);
            continue;
        };
        let amount = battle.damage(hit.target, amount, None);
        dealt.push(Some(amount));
        if let Some((numerator, denominator)) = data.drain
            && amount > 0
        {
            // Showdown rounds to the nearest, halves up.
            let healed = (amount * numerator * 2 + denominator) / (denominator * 2);
            drain(battle, attack.user, healed, hit.target);
        }
    }
    if let Some(hit_hook) = hooks.hit {
        for hit in &hits {
            let effect = Effect::Move(attack.usable.id);
            battle.trace_handler(effect, Holding::Pokemon(attack.user), Handler::Hit);
            hit_hook(battle, attack.user, hit.target)?;
        }
    }
    // U-turn marks its user to switch out, as Showdown's `runMoveEffects` does.
    if data.self_switch == Some(SelfSwitch::Yes) {
        battle.switch_out(attack.user, attack.usable.id);
    }
    // The user's stat changes come once per hit, whatever the number of targets.
    side_effects::self_drops(battle, &hits[0])?;
    for hit in &hits {
        side_effects::secondaries(battle, hit)?;
    }
    if data.force_switch == Some(true) {
        for hit in &hits {
            let name = drag::roll_name(battle, hit.moment, attack.occurrence);
            battle.force_out(attack.user, hit.target, name);
        }
    }
    // Effects of the targets' that react to being hurt. Showdown runs them as one event,
    // sorted by `onDamagingHitOrder` across every target, then from the left; this goes
    // target by target. Only Rough Skin and Cursed Body are ported: Rough Skin has order
    // 1 and Cursed Body none, so a spread hit on Cursed Body to the left of Rough Skin
    // runs them the other way round from Showdown. That can't change a battle yet:
    // Rough Skin rolls nothing, Cursed Body's roll is made either way, even if Rough Skin
    // has knocked the attacker out, and Cursed Body stops the battle if it disables.
    // Porting Disable, or another effect with an order, has to sort them as Showdown.
    // Only a hit that did damage, even 0, counts.
    let damaged = hits
        .iter()
        .zip(&dealt)
        .filter(|(_, amount)| amount.is_some());
    for (hit, _) in damaged {
        for (effect, hooks) in effects::of(battle, hit.target) {
            if let Some(react) = hooks.damaging_hit
                && effects::still_has(battle, hit.target, effect)
            {
                let holder = Holding::Pokemon(hit.target);
                battle.trace_handler(effect, holder, Handler::DamagingHit);
                react(battle, hit.target, hit)?;
            }
        }
    }
    battle.check_waiting_in_move(attack, number, None)?;
    Ok(dealt.iter().flatten().sum())
}

/// Hurts an attack's user by half its maximum HP, rounded, as Steel Beam does. Showdown
/// says it's from a condition named after the move, which doesn't exist, so the log
/// shows the move's id: `[from] steelbeam`.
pub(crate) fn half_hp_recoil(battle: &mut Battle<'_>, user: PokemonId, id: MoveId) {
    let max = u32::from(battle.state.pokemon(user).stats().hp);
    let cause = ConditionId::new(id.as_str())
        .expect("every move ported with this recoil has its id among the conditions");
    let cause = Effect::Condition(cause);
    battle.damage(user, max.div_ceil(2), Some((cause, user)));
}

/// What the user's effects do as it's about to hit a target, before the damage is
/// worked out: Showdown's `TryPrimaryHit`, as a gem is used up. Substitute, which
/// answers it as the target's, isn't ported.
fn try_primary_hit(battle: &mut Battle<'_>, hit: &Hit<'_>) {
    for (effect, hooks) in effects::of(battle, hit.user) {
        if let Some(hook) = hooks.source_try_primary_hit
            && effects::still_has(battle, hit.user, effect)
        {
            let holder = Holding::Pokemon(hit.user);
            battle.trace_handler(effect, holder, Handler::SourceTryPrimaryHit);
            hook(battle, hit.user, hit);
        }
    }
}

/// Heals the user of a draining move, as Showdown's `heal` for `drain`: by at least 1,
/// unless the share is 0, and not at full HP.
fn drain(battle: &mut Battle<'_>, user: PokemonId, amount: u32, target: PokemonId) {
    let pokemon = battle.state.pokemon(user);
    let (hp, max) = (u32::from(pokemon.hp()), u32::from(pokemon.stats().hp));
    if amount == 0 || hp == 0 || hp >= max {
        return;
    }
    let healed = u16::try_from((hp + amount).min(max)).expect("it's at most the maximum");
    battle.set_hp(user, healed);
    let args = vec![
        Arg::Pokemon(battle.pokemon_ref(user)),
        Arg::Hp(battle.hp_info(user)),
        Arg::Tag(Tag::From, Some(Box::new(Arg::Text("drain".into())))),
        Arg::Tag(
            Tag::Of,
            Some(Box::new(Arg::Pokemon(battle.pokemon_ref(target)))),
        ),
    ];
    battle.add_with_hp(user, LineKind::Heal, args);
}

impl Battle<'_> {
    /// Showdown's check for effects waiting to act (`Update`) during an attack: after
    /// each hit, named for that hit of a multi-hit move, and once more after the last,
    /// named `after-hits`.
    fn check_waiting_in_move(
        &mut self,
        attack: &Attack<'_>,
        hit: Option<u8>,
        stage: Option<Stage>,
    ) -> Result<(), StepError> {
        let name = RollId {
            turn: self.state.turn(),
            moment: Moment::Effect(EffectMoment {
                user: attack.position,
                effect: Effect::Move(attack.usable.id).name(),
                target: None,
                hit,
                stage,
            }),
            occurrence: attack.occurrence,
            question: Question::EffectOrder,
        };
        effects::update(self, name)
    }
}
