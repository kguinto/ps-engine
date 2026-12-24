//! Damp: while its holder is on the field, nobody can use a move that blows its user up:
//! Explosion, Self-Destruct, Misty Explosion or Mind Blown. Its holder's own included.
//!
//! The check is Showdown's `onAnyTryMove`, at priority 0, so it comes before Metronome's
//! count at -2 (`move_result.rs`), which a stopped move never reaches. A stopped move is
//! marked `[still]`, which hides its target, and Damp says so with a `cant` line naming
//! the move and its user. It comes after PP is taken and before the user would faint,
//! so the move isn't used at all. The move's `TryMove` is the first one with a handler
//! that can stop it, so the first Damp to act stops the move: the fastest holder's.
//! Showdown shuffles holders tied for Speed, and the first of them stops the move and
//! is named in the `cant` line. The roll `t3:p1a:explosion:try-move:effect-order`
//! settles that, named after the move's use. Nothing else ported handles `TryMove` at
//! Damp's priority, so only holders can tie there. Armor Tail, Dazzling and Queenly
//! Majesty would, but they stop only moves with raised priority, which none of these
//! moves can have, so their place among holders changes nothing.
//!
//! Damp is breakable, so a move whose user has Mold Breaker ignores it
//! (`broken_abilities.rs`), and Explosion goes off.
//!
//! Damp's `onAnyDamage`, which stops the damage Aftermath does, isn't needed: Aftermath
//! isn't ported, so a battle with it stops before it could act. Porting Aftermath means
//! asking Damp there.

use crate::battle::Battle;
use crate::effects::Hooks;
use crate::trace::Bearer;
use crate::{
    AbilityId, Arg, Effect, EffectName, Handler, LineKind, MoveId, PokemonId, Position, RollId,
    StepError, Tag,
};

/// Nothing goes through its hooks: the check is made in place, as a move is used.
pub(super) const HOOKS: Hooks = Hooks::NONE;

/// The moves it stops, by Showdown's list.
const BLOWS_UP: [&str; 4] = ["explosion", "mindblown", "mistyexplosion", "selfdestruct"];

/// Stops `user`'s move if it blows its user up and anyone on the field has Damp, saying
/// so. Says whether it stopped it. A Speed tie between holders is settled by the roll
/// `name`.
///
/// # Errors
///
/// If the tie can't be rolled.
pub(crate) fn stops(
    battle: &mut Battle<'_>,
    user: PokemonId,
    id: MoveId,
    name: RollId,
) -> Result<bool, StepError> {
    if !BLOWS_UP.contains(&id.as_str()) {
        return Ok(false);
    }
    let damp = Effect::Ability(AbilityId::new("damp").expect("an ability"));
    let mut holders: Vec<(i32, Position, PokemonId)> = battle
        .state
        .active()
        .into_iter()
        .filter(|&(_, holder)| !battle.fainted(holder) && battle.has_ability(holder, "damp"))
        .map(|(position, holder)| {
            let speed = battle.state.pokemon(holder).recorded_speed();
            (speed, position, holder)
        })
        .collect();
    holders.sort_by_key(|&(speed, position, _)| (-speed, position));
    let Some(&(fastest, _, first)) = holders.first() else {
        return Ok(false);
    };
    let tied: Vec<(Position, EffectName)> = holders
        .iter()
        .take_while(|&&(speed, _, _)| speed == fastest)
        .map(|&(_, position, _)| (position, damp.name()))
        .collect();
    let holder = if tied.len() > 1 {
        let order = battle.dice.effect_order(name, &[tied])?.concat();
        let (position, _) = order[0];
        holders
            .iter()
            .find(|&&(_, at, _)| at == position)
            .map_or(first, |&(_, _, holder)| holder)
    } else {
        first
    };
    battle.trace_handler(damp, Bearer::Pokemon(holder), Handler::AnyTryMove);
    battle.attr_last_move(Tag::Still, None)?;
    let of = Arg::Pokemon(battle.pokemon_ref(user));
    let args = vec![
        Arg::Pokemon(battle.pokemon_ref(holder)),
        Arg::Effect(damp),
        Arg::Effect(Effect::Move(id)),
        Arg::Tag(Tag::Of, Some(Box::new(of))),
    ];
    battle.add(LineKind::Cant, args);
    Ok(true)
}
