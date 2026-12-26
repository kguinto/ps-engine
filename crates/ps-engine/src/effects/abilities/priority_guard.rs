//! Not an ability: what Armor Tail and Queenly Majesty share. While their holder is on the
//! field, a foe can't use a move with raised priority aimed at the holder or its ally, as
//! Showdown's `onFoeTryMove`, run by the event runner (`try_move.rs`) after the move's
//! `move` line and after its PP is taken.
//!
//! A stopped move is marked `[still]` and the holder says so with a `cant` line naming
//! the ability, the move and its user: `cant|p1a: Farigiraf|ability: Armor Tail|Quick
//! Attack|[of] p2a: Rattata`. A move aimed at the foes' side, such as Stealth Rock, isn't
//! stopped, nor is one aimed at the whole field, such as Rain Dance, except Perish Song,
//! Flower Shield and Rototiller, which are stopped wherever they're aimed. A move a foe
//! aims at itself or its own side isn't either, as its target isn't on the holder's side.
//!
//! The priority is the one the move was used with, as Prankster raises a status move's
//! (`move_priority.rs`). A move used from inside another, as by Copycat, has the priority
//! of the move that called it, as Showdown copies it from its active move. Mold Breaker's
//! moves ignore both abilities, as they're breakable (`broken_abilities.rs`).

use ps_data::MoveTarget;

use crate::battle::Battle;
use crate::move_priority;
use crate::moves::Usable;
use crate::trace::Bearer;
use crate::{AbilityId, Arg, Effect, LineKind, PokemonId, StepError, Tag};

/// The moves aimed at the whole field that are still stopped, by Showdown's list.
const STOPPED_ON_THE_FIELD: [&str; 3] = ["flowershield", "perishsong", "rototiller"];

/// The `onFoeTryMove` of the ability named `id`, held by `holder`: whether `user`'s
/// move, aimed at `target`, goes on, having said why not.
pub(super) fn guard(
    battle: &mut Battle<'_>,
    holder: Bearer,
    user: PokemonId,
    target: Option<PokemonId>,
    usable: &Usable,
    id: &str,
) -> Result<bool, StepError> {
    let Bearer::Pokemon(holder) = holder else {
        return Ok(true);
    };
    let kind = usable.data.target;
    let whole_field = kind == MoveTarget::All;
    if kind == MoveTarget::FoeSide
        || (whole_field && !STOPPED_ON_THE_FIELD.contains(&usable.id.as_str()))
    {
        return Ok(true);
    }
    let at_holders_side = target.is_some_and(|target| target.side == holder.side);
    if !(at_holders_side || whole_field) || priority(battle, user, usable) <= 0 {
        return Ok(true);
    }
    battle.attr_last_move(Tag::Still, None)?;
    let ability = Effect::Ability(AbilityId::new(id).expect("an ability"));
    let of = battle.pokemon_arg(user);
    let args = vec![
        battle.pokemon_arg(holder),
        Arg::Effect(ability),
        Arg::Effect(Effect::Move(usable.id)),
        Arg::of(of),
    ];
    battle.add(LineKind::Cant, args);
    Ok(false)
}

/// The priority `user`'s move has as it's used: that of the move it was used from inside,
/// if any, which is the move its action was for.
fn priority(battle: &Battle<'_>, user: PokemonId, usable: &Usable) -> i8 {
    let data = usable
        .source
        .map_or(usable.data, |source| battle.patch.moves[source.as_str()]);
    move_priority::as_used(battle, user, data)
}
