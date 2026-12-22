//! What an attack does once its targets are known: Showdown's `hitStepMoveHitLoop` and
//! `spreadMoveHit`.
//!
//! A multi-hit move rolls how many times it hits (`t1:p1a:bulletseed:hits`): 2 to 5,
//! likelier 2 or 3, as Showdown samples them. Each hit goes through every target in
//! steps: the damage to each is worked out (`damage.rs`), then dealt, writing a
//! `-damage` line even when it's 0, as Showdown does, with a draining move healing its
//! user after each. An attack with no power against a target, as Pollen Puff against an
//! ally, does no damage to it and writes no line. Then the attack's own code for hitting
//! runs, as Pollen Puff's healing (`moves.rs`'s `AttackHooks`). Then come changes to the
//! user's stats and side effects (`side_effects.rs`), with a move such as U-turn marking
//! its user to switch out before them (`self_switch.rs`), then a move such as Dragon
//! Tail marks its targets to be forced out (`drag.rs`), then the targets' effects that
//! react to being hurt (Showdown's `DamagingHit`), such as Rough Skin. Showdown then
//! checks for effects waiting to act (`Update`); of those, only Sitrus Berry could act,
//! so the battle stops where it would. After the last hit, a multi-hit move says how
//! many times it hit, a move with recoil hurts its user by a share of all the damage,
//! Steel Beam by half its maximum HP if it did any damage, a one-hit knockout move that
//! knocked its target out says so (`-ohko`), and a spread move says which positions it
//! hit. Last, a move such as Scale Shot changes its user's stats.
//!
//! Hits stop early once every target is out of HP, or once the user is if it has one
//! target. Pokémon knocked out faint after the last hit, before the hit count and
//! recoil (`faint.rs`).

use ps_data::{MultiHit, SelfSwitch};

use crate::battle::Battle;
use crate::damage::{self, Hit};
use crate::drag;
use crate::effects;
use crate::moves::{self, AttackHooks, Usable};
use crate::side_effects;
use crate::trace::Holding;
use crate::{
    Arg, ConditionId, Effect, EffectMoment, EffectName, Handler, ItemId, LineKind, Moment, MoveId,
    PokemonId, Position, Question, RollId, RollTarget, RollValue, StepError, Tag,
};

/// An attack on the targets it reached.
pub(crate) struct Attack<'a> {
    pub usable: &'a Usable,
    pub user: PokemonId,
    /// Where its user is, for the names of its rolls.
    pub position: Position,
    /// Whom it reached, in order.
    pub targets: Vec<PokemonId>,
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

/// The attack's hits on its targets.
///
/// # Errors
///
/// If a roll can't be made, or a hit needs something that isn't ported.
pub(crate) fn run(battle: &mut Battle<'_>, attack: &Attack<'_>) -> Result<(), StepError> {
    let data = attack.usable.data;
    if !attack.targets.is_empty() {
        let hits = hits(battle, attack)?;
        let mut total = 0;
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
            let number = data.multihit.is_some().then_some(hit);
            total += hit_once(battle, attack, number)?;
            done += 1;
            if battle.state.pokemon(attack.user).hp() == 0 && attack.targets.len() == 1 {
                break;
            }
        }
        // The hits' knockouts are told now, before the hit count and recoil.
        battle.resolve_hit_faints(attack.user);
        if data.multihit.is_some() {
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
        update(battle)?;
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
        );
    }
    Ok(())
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
            moment: moment(battle, attack.position, effect, attack.user, target, number),
            occurrence: attack.occurrence,
        })
        .collect();
    let hooks = attack.usable.attack.unwrap_or(AttackHooks::NONE);
    // `None` for no damage at all, from an attack with no power against the target.
    let mut dealt = Vec::with_capacity(hits.len());
    for hit in &hits {
        let powerless = hooks
            .powerless
            .is_some_and(|powerless| powerless(battle, attack.user, hit.target));
        dealt.push(if powerless {
            None
        } else {
            Some(damage::damage(battle, hit)?)
        });
    }
    let data = attack.usable.data;
    for (hit, &amount) in hits.iter().zip(&dealt) {
        let Some(amount) = amount else { continue };
        battle.damage(hit.target, amount, None);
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
    update(battle)?;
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

/// Showdown's check for effects waiting to act after a hit (`Update`). Of the effects the
/// engine allows, only Sitrus Berry acts then, once its holder is down to half its HP
/// but not out of it.
/// An effect ported later with an `onUpdate` (see `effects-with-code.txt` for those
/// Showdown has code for) has to be added here.
fn update(battle: &Battle<'_>) -> Result<(), StepError> {
    let sitrus = ItemId::new("sitrusberry").expect("an item");
    for (_, id) in battle.state.active() {
        let pokemon = battle.state.pokemon(id);
        // A Pokémon out of HP can't eat it, even before it faints.
        if pokemon.item() == Some(sitrus)
            && pokemon.hp() > 0
            && pokemon.hp() <= pokemon.stats().hp / 2
        {
            return Err(StepError::Unported("item: Sitrus Berry".into()));
        }
    }
    Ok(())
}
