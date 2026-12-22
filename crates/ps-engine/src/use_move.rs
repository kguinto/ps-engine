//! A Pokémon using a move: Showdown's `runMove`, `useMove` and the steps of a hit, for
//! the moves the engine can use (`moves.rs`).
//!
//! In order: paralysis may stop the move (`paralysis.rs`). PP is taken, or the move
//! can't be used if there's none left. The log says the move was used. The move's own
//! check that it can hit runs, then whether the target's types are immune to it, then
//! whether a Dark type is immune to it for being made faster by Prankster, then its
//! accuracy is rolled, unless it can't miss. Then an attack hits (`attack.rs`). A status
//! move changes stats, heals, gives a status, or does what its code does instead;
//! Showdown writes `-fail` for one only where something said it failed: healing at full
//! HP, a status that can't start (`changes.rs`), or its code. Stats that can't go any
//! further say so on their own lines. Last, effects that act after any move do.
//!
//! A move that fails or misses changes the `move` line already written: Showdown adds
//! `[still]` or `[miss]` to it, and `[still]` hides its target.
//!
//! Rolls during a move are named after its user's position, the move, and how many
//! times that position has used it this turn: `t1:p2a:spite:p1a:accuracy`.

use std::borrow::Cow;

use ps_data::{Accuracy, MoveCategory};

use crate::attack;
use crate::battle::Battle;
use crate::damage::Hit;
use crate::effects;
use crate::grounded::Grounded;
use crate::moves::{self, Usable};
use crate::paralysis;
use crate::type_chart;
use crate::{
    AbilityId, Arg, BoostStat, ConditionId, Effect, EffectMoment, EffectName, HpInfo, LineKind,
    Moment, MoveId, MoveTarget, PokemonId, Position, Question, RollId, RollTarget, Stage,
    StepError, Tag, TypeName,
};

/// A move chosen for this turn.
#[derive(Clone, Copy, Debug)]
pub(crate) struct MoveAction {
    pub user: PokemonId,
    pub id: MoveId,
    /// The position it's aimed at, for moves that need one chosen.
    pub target: Option<Position>,
}

/// Uses a move, if its user is still on the field.
pub(crate) fn run(battle: &mut Battle<'_>, action: MoveAction) -> Result<(), StepError> {
    let MoveAction { user, id, .. } = action;
    let Some(position) = battle.state.position(user) else {
        return Ok(());
    };
    if battle.state.pokemon(user).hp() == 0 {
        return Ok(());
    }
    let usable = moves::usable(battle, id)?;
    let target = target(battle, action, position)?;
    // Showdown's `BeforeMove` event: paralysis may stop the move before it's used.
    if paralysis::stops_move(battle, user, position)? {
        return Ok(());
    }

    let slot = battle
        .state
        .pokemon_mut(user)
        .moves_mut()
        .iter_mut()
        .find(|slot| slot.id == id)
        .expect("a chosen move is one of its user's");
    slot.used = true;
    if slot.pp == 0 {
        let args = vec![
            Arg::Pokemon(battle.pokemon_ref(user)),
            Arg::Text("nopp".into()),
            Arg::Effect(Effect::Move(id)),
        ];
        battle.add(LineKind::Cant, args);
        return Ok(());
    }
    slot.pp -= 1;
    battle.state.pokemon_mut(user).set_last_move(id);
    // A Choice item locks its holder into the move, as Showdown's `onModifyMove` for it.
    let choice = battle
        .state
        .pokemon(user)
        .item()
        .is_some_and(|item| battle.patch.items[item.as_str()].is_choice == Some(true));
    if choice {
        let lock = EffectName::new("choicelock").expect("an effect");
        battle
            .state
            .pokemon_mut(user)
            .volatiles_mut()
            .entry(lock)
            .or_insert(None);
    }
    let occurrence = battle.count_use(position, Effect::Move(id).name());
    let moment = |target, stage| EffectMoment {
        user: position,
        effect: Effect::Move(id).name(),
        target,
        hit: None,
        stage,
    };

    let args = vec![
        Arg::Pokemon(battle.pokemon_ref(user)),
        Arg::Effect(Effect::Move(id)),
        Arg::Pokemon(battle.pokemon_ref(target)),
    ];
    battle.add_move_line(args);

    let roll_target = if target == user {
        RollTarget::User
    } else {
        let at = battle
            .state
            .position(target)
            .expect("its target is on the field");
        RollTarget::Position(at)
    };
    let accuracy = RollId {
        turn: battle.state.turn(),
        moment: Moment::Effect(moment(Some(roll_target), None)),
        occurrence,
        question: Question::Accuracy,
    };
    if hits(battle, &usable, user, target, accuracy)? {
        if usable.data.category == MoveCategory::Status {
            apply(battle, &usable, user, target)?;
            battle.resolve_hit_faints(user);
        } else {
            let hit = Hit {
                usable: &usable,
                user,
                target,
                spread: false,
                moment: moment(Some(roll_target), None),
                occurrence,
            };
            attack::hit(battle, &hit)?;
        }
    }

    let after = RollId {
        turn: battle.state.turn(),
        moment: Moment::Effect(moment(None, Some(Stage::AfterMove))),
        occurrence,
        question: Question::EffectOrder,
    };
    effects::after_move(battle, after)?;
    battle.resolve_move_faints();
    Ok(())
}

/// Who the move is aimed at.
fn target(
    battle: &Battle<'_>,
    action: MoveAction,
    position: Position,
) -> Result<PokemonId, StepError> {
    let user = battle.state.pokemon(action.user);
    let kind = moves::target_type(battle.patch, user, action.id);
    // Moves aimed at the user, its side or the whole field show the user as their target.
    if matches!(
        kind,
        MoveTarget::Self_ | MoveTarget::AllySide | MoveTarget::All
    ) {
        return Ok(action.user);
    }
    let aimed = action
        .target
        .filter(|at| moves::valid_target(kind, position, *at))
        .and_then(|at| battle.state.at(at))
        .filter(|id| battle.state.pokemon(*id).hp() > 0);
    // Showdown picks another target at random if the one chosen has gone.
    aimed.ok_or(StepError::Unported(Cow::Borrowed(
        "a move whose target has gone",
    )))
}

/// The steps before a move hits: its own check, then accuracy. Writes why it didn't
/// hit, if it didn't.
fn hits(
    battle: &mut Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    target: PokemonId,
    name: RollId,
) -> Result<bool, StepError> {
    if let Some(try_hit) = usable.hooks.and_then(|hooks| hooks.try_hit)
        && !try_hit(battle, user, target)
    {
        battle.add(LineKind::Fail, vec![Arg::Pokemon(battle.pokemon_ref(user))]);
        battle.attr_last_move(Tag::Still);
        return Ok(false);
    }
    // Psychic Terrain stops a move with raised priority aimed at a foe, unless the foe
    // isn't grounded, which isn't ported.
    let psychic = MoveId::new("psychicterrain").expect("a move");
    if battle.state.terrain().is_some_and(|t| t.id == psychic)
        && moves::priority(&battle.state, user, usable.data) > 0
        && user.side != target.side
    {
        return Err(StepError::Unported(Cow::Borrowed(
            "Psychic Terrain stopping a move",
        )));
    }
    if !immunity(battle, usable, target) {
        return Ok(false);
    }
    if !prankster_affects(battle, usable, user, target) {
        return Ok(false);
    }
    let Some(accuracy) = accuracy(battle, usable, user, target)? else {
        return Ok(true);
    };
    if battle.dice.chance(name, accuracy, 100)? {
        return Ok(true);
    }
    battle.attr_last_move(Tag::Miss);
    let args = vec![
        Arg::Pokemon(battle.pokemon_ref(user)),
        Arg::Pokemon(battle.pokemon_ref(target)),
    ];
    battle.add(LineKind::Miss, args);
    Ok(false)
}

/// Whether the target's types let the move affect it, as Showdown's `runImmunity`, and
/// says so if not. Status moves ignore types unless their data says otherwise. A Ground
/// move affects only Pokémon on the ground.
fn immunity(battle: &mut Battle<'_>, usable: &Usable, target: PokemonId) -> bool {
    let data = usable.data;
    if data
        .ignore_immunity
        .unwrap_or(data.category == MoveCategory::Status)
    {
        return true;
    }
    let mut args = vec![Arg::Pokemon(battle.pokemon_ref(target))];
    if data.r#type == TypeName::Ground {
        match battle.grounded(target) {
            Grounded::Yes => return true,
            Grounded::Flying => {}
            Grounded::Levitate => {
                let levitate = AbilityId::new("levitate").expect("an ability");
                let from = Arg::Effect(Effect::Ability(levitate));
                args.push(Arg::Tag(Tag::From, Some(Box::new(from))));
            }
        }
    } else {
        let types = battle.state.pokemon(target).types();
        if !type_chart::immune(battle.patch, data.r#type, types) {
            return true;
        }
    }
    battle.add(LineKind::Immune, args);
    false
}

/// Whether a move made faster by Prankster can affect its target, and says so if not:
/// a Dark-type foe is immune, as Showdown's `hitStepTryImmunity`. Showdown adds a hint
/// first, unless the move's status is one the target's types couldn't have anyway.
fn prankster_affects(
    battle: &mut Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    target: PokemonId,
) -> bool {
    let prankster = AbilityId::new("prankster").expect("an ability");
    let boosted = usable.data.category == MoveCategory::Status
        && battle.state.pokemon(user).ability() == prankster;
    let types = battle.state.pokemon(target).types();
    if !boosted || user.side == target.side || !type_chart::immune_to_prankster(types) {
        return true;
    }
    let immune_anyway = usable
        .data
        .status
        .is_some_and(|status| type_chart::immune_to_status(status, types));
    if !immune_anyway {
        let hint = "Since gen 7, Dark is immune to Prankster moves.";
        battle.add(LineKind::Hint, vec![Arg::Text(hint.into())]);
    }
    battle.add(
        LineKind::Immune,
        vec![Arg::Pokemon(battle.pokemon_ref(target))],
    );
    false
}

/// A move's chance to hit out of 100, or `None` if it can't miss, as Showdown's
/// `hitStepAccuracy`. Its user's accuracy and its target's evasion change it by stage.
fn accuracy(
    battle: &Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    target: PokemonId,
) -> Result<Option<u32>, StepError> {
    let Accuracy::Percent(accuracy) = usable.data.accuracy else {
        return Ok(None);
    };
    if usable.data.target == MoveTarget::Self_ {
        return Ok(None);
    }
    let has = |id: PokemonId, ability: &str| {
        battle.state.pokemon(id).ability() == AbilityId::new(ability).expect("an ability")
    };
    let sandstorm = ConditionId::new("sandstorm").expect("a condition");
    if has(target, "sandveil") && battle.state.weather().is_some_and(|w| w.id == sandstorm) {
        return Err(StepError::Unported(Cow::Borrowed(
            "ability: Sand Veil's evasion in a sandstorm",
        )));
    }
    // No Guard makes moves by or at its holder always hit.
    if has(user, "noguard") || has(target, "noguard") {
        return Ok(None);
    }
    let mut accuracy = u32::from(accuracy);
    let mut net = i32::from(battle.state.pokemon(user).boosts().get(BoostStat::Accuracy));
    if usable.data.ignore_evasion != Some(true) {
        net -= i32::from(
            battle
                .state
                .pokemon(target)
                .boosts()
                .get(BoostStat::Evasion),
        );
    }
    let net = net.clamp(-6, 6);
    let stage = net.unsigned_abs();
    // Showdown: accuracy * (3 + stage) / 3 raised, accuracy * 3 / (3 + stage) lowered,
    // rounded down.
    if net > 0 {
        accuracy = accuracy * (3 + stage) / 3;
    } else if net < 0 {
        accuracy = accuracy * 3 / (3 + stage);
    }
    Ok(Some(accuracy))
}

/// What a move does on hitting, as Showdown's `runMoveEffects` for one target.
fn apply(
    battle: &mut Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    target: PokemonId,
) -> Result<(), StepError> {
    let id = usable.id;
    let boosts = moves::boosts(usable.data);
    if !boosts.is_empty() {
        battle.boost(target, &boosts, Effect::Move(id), false);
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
            battle.attr_last_move(Tag::Still);
            return Ok(());
        }
        // Showdown rounds to the nearest, halves up, and heals at least 1.
        let amount = ((max * numerator * 2 + denominator) / (denominator * 2)).max(1);
        let healed = u16::try_from((hp + amount).min(max)).expect("it's at most the maximum");
        battle.state.pokemon_mut(target).set_hp(healed);
        let line = vec![
            Arg::Pokemon(battle.pokemon_ref(target)),
            Arg::Hp(battle.hp_info(target)),
        ];
        battle.add_with_hp(target, LineKind::Heal, line);
    }
    // A status that can't start stops the rest of what the move does.
    if let Some(status) = usable.data.status
        && !battle.set_status_by_move(target, status, user)
    {
        return Ok(());
    }
    if let Some(hooks) = usable.hooks
        && !(hooks.hit)(battle, user, target)?
    {
        battle.add(LineKind::Fail, vec![Arg::Pokemon(battle.pokemon_ref(user))]);
        battle.attr_last_move(Tag::Still);
    }
    // Memento makes its user faint once it has hit, as Showdown's `faint`: straight to
    // 0 HP, with no line until the faint is told.
    if usable.data.selfdestruct == Some(ps_data::SelfDestruct::IfHit) {
        battle.state.pokemon_mut(user).set_hp(0);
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
